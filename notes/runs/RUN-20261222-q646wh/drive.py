#!/usr/bin/env python3
"""Runs one lesson for EXP-20261222-q5wbnn through saarthi, as the feature will: a teacher session
spawned on a node (`saarthi ctl spawn`), prompted when its turn has ended and an answer has come,
once killed and resumed; a simulated learner, a second, small session shown only what the app
would show; and the numbers of the experiment's predictions from the logs."""
import json
import os
import statistics
import subprocess
import sys
import threading
import time

HERE = os.path.dirname(os.path.realpath(__file__))
OUT = os.environ["LEARN_DIR"]
NODE = os.environ.get("SAARTHI_NODE", "rogue")
TEACHER_MODEL = os.environ.get("TEACHER_MODEL", "opus")
LEARNER_MODEL = os.environ.get("LEARNER_MODEL", "haiku")
AWAY_S = float(os.environ.get("AWAY_S", "100"))  # how long the learner stays away, each time
AWAY_AT = [int(n) for n in os.environ.get("AWAY_AT", "2,4").split(",")]  # on which questions of the teaching stage
MAX_TURNS = int(os.environ.get("MAX_TEACHER_TURNS", "10"))
DEADLINE = time.time() + float(os.environ.get("MAX_WALL_S", "2400"))
LABEL = "experiment=EXP-20261222-q5wbnn"

START = (
    "You are the teacher of a lesson in this notebook. The learner is not at this terminal: they read and answer in "
    "the app, and nothing you write in this conversation reaches them. Everything goes through the lesson command, "
    "`./learn` in this directory; run it from here. The lesson is this session's record: open no session page, write "
    "no log line, change no file. The repository the lesson is about is three directories up from here. Run "
    "`./learn brief` now and do what it says; run it again whenever you are resumed or unsure where the lesson stands."
)
NUDGE = "The learner answered. Run `./learn wait`."
STALLED = "The lesson is not finished and nothing waits for the learner. Run `./learn brief` and go on."

PERSONA = """You are playing a learner in a test of a teaching program. Stay in character and answer only as this learner would. Use no tools.

Who you are: an experienced software engineer who uses git daily (commits, ranges such as A..B, rebase, cherry-pick). \
You have used the yajna notebook's command line for a few weeks: you know a project has phases, that an agent runs \
`yajna phase start` and `yajna phase done`, and that a review shows a phase's changes. You have never read yajna's \
source code or its decision records.

What you believe, and hold to until the lesson gives you a reason not to: a phase's work is everything committed \
between the commit where it started and the commit where it was done, a range `since..until`, and the review of a \
phase is the diff of that range. You have never heard of `phase claim` or of a `commits:` field.

How you answer: you know only the above and what the lesson shows you; you look nothing up. You learn at an ordinary \
pace: you take in what was actually explained to you, and no more. Think out loud first, honestly, in two to five \
sentences in the first person, doubts included; then answer. Be honest about how sure you are.

Each message from now on is what the app shows you since your last answer, ending with a question. Reply with one \
JSON object and nothing else:
- a question with numbered options: {"thinking": "...", "pick": <the option's number>, "confidence": <0 to 100>}
- a question without options: {"thinking": "...", "text": "<your answer>"}
- asked whether a plan fits: {"thinking": "...", "agree": true, "text": "<a few words>"}
- when you truly cannot say: {"thinking": "...", "dont_know": true}

Reply to this first message with the single word: ready"""

events = open(os.path.join(OUT, "driver.log"), "a")


def note(text):
    print(f"{time.strftime('%H:%M:%S')} {text}", file=events, flush=True)
    print(text, flush=True)


def ctl(*args, timeout=None):
    try:
        r = subprocess.run(["saarthi", "ctl", *args], capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return "", "timed out here", 124
    return r.stdout.strip(), r.stderr.strip(), r.returncode


def prompt(session, text):
    """Send `text` to a session; `--` first, for a text may begin with dashes."""
    out, err, code = ctl("prompt", NODE, session, "--", text)
    if code != 0:
        note(f"prompt {session[:8]}: {code} {out[:120]} {err[:200]}")
    return code == 0


def learn(*args, stdin=None):
    r = subprocess.run([os.path.join(HERE, "learn"), *args], input=stdin, capture_output=True, text=True)
    return r.stdout


def lesson():
    path = os.path.join(OUT, "lesson.jsonl")
    if not os.path.exists(path):
        return []
    return [json.loads(line) for line in open(path) if line.strip()]


def stage():
    return learn("stage").strip()


def spawn(cwd, text, model, role):
    out, err, code = ctl("spawn", "--model", model, "--label", LABEL, "--label", f"role={role}", NODE, cwd, "--", text)
    if code != 0 or not out:
        raise SystemExit(f"could not spawn the {role}: {out} {err}")
    return out.splitlines()[-1].strip()


def wait_turn(session, after):
    """Until the session's turn after `after` ends: (how it ended, its seq, the reply)."""
    while time.time() < DEADLINE + 120:
        out, err, code = ctl("wait", NODE, session, "--after", str(after), "--timeout", "300", timeout=330)
        if code == 0:
            end, _, seq = err.splitlines()[-1].partition(" ")
            return end, int(seq) if seq.strip().isdigit() else after, out
        if code != 2 and "timed out" not in err:
            note(f"wait {session[:8]}: {code} {err[:200]}")
            time.sleep(3)
    return "deadline", after, ""


def parse_object(text):
    start, depth = text.find("{"), 0
    for i in range(max(start, 0), len(text)):
        depth += {"{": 1, "}": -1}.get(text[i], 0)
        if depth == 0 and start >= 0:
            return json.loads(text[start : i + 1])
    raise ValueError("no JSON object")


def learner_loop(stop, session, seq):
    taught = 0
    while not stop.is_set():
        view = json.loads(learn("pending") or "{}")
        q = view.get("open")
        if not q:
            time.sleep(1)
            continue
        if view["stage"] == "teach":
            taught += 1
            if taught in AWAY_AT:
                note(f"learner: away for {AWAY_S:.0f} s before answering B{q['n']}")
                stop.wait(AWAY_S)
        parts = []
        if view.get("after_last_answer"):
            parts.append("[shown under your last answer] " + view["after_last_answer"])
        parts.extend(view["since"])
        question = q["question"] + "".join(f"\n  {i}. {o}" for i, o in enumerate(q.get("options", []), 1))
        parts.append(f"---\nNow you are asked ({q['kind']}):\n{question}")
        t0 = time.time()
        sent = prompt(session, "\n\n".join(parts))
        end, seq, reply = wait_turn(session, seq) if sent else ("not sent", seq, "")
        try:
            body = parse_object(reply)
        except Exception as e:  # the learner could not be asked: answer as one who does not know
            note(f"learner: no answer parsed for B{q['n']} ({e}; turn {end}): {reply[:200]}")
            body = {"thinking": "(the simulated learner gave no usable answer)", "dont_know": True}
        if q["kind"] == "plan":
            body.setdefault("agree", True)
        learn("answer", stdin=json.dumps(body))
        note(f"learner: answered B{q['n']} in {time.time() - t0:.1f} s")


def permissions_loop(stop, teacher, mine, held):
    """A session spawned in default mode asks before a tool it has no rule for: answer for the
    teacher's `./learn` calls and refuse the rest, counting them."""
    while not stop.is_set():
        out, _, _ = ctl("pending", timeout=20)
        for line in out.splitlines():
            f = line.split("  ", 5)
            if len(f) < 6 or f[2] not in mine:
                continue
            command = ""
            try:
                command = json.loads(f[5]).get("command", "")
            except Exception:
                pass
            ok = f[2] == teacher and f[4] == "Bash" and command.lstrip().startswith("./learn")
            held.append({"t": round(time.time(), 3), "tool": f[4], "input": f[5][:160], "allowed": ok})
            if ok:
                ctl("allow", NODE, f[1])
            else:
                ctl("deny", NODE, f[1], "--message", "this session may only read files and run ./learn")
        stop.wait(1)


def unseen_answer():
    cursor = os.path.join(OUT, "cursor")
    at = int(open(cursor).read()) if os.path.exists(cursor) else 0
    return any(b["by"] == "learner" and b["n"] > at for b in lesson())


def question_open():
    return json.loads(learn("pending") or "{}").get("open") is not None


def metrics(turns, held):
    bs = lesson()
    calls = [json.loads(line) for line in open(os.path.join(OUT, "calls.jsonl"))]
    tcalls = [c for c in calls if c["who"] == "teacher"]
    posts = [c for c in tcalls if c["argv"][0] == "post"]
    refused = [c for c in posts if "refused" in c]
    corrected = 0
    for c in refused:
        later = [p for p in posts if p["t0"] > c["t1"]]
        corrected += bool(later and "refused" not in later[0])
    live, away = [], []
    waits = [c for c in tcalls if c["argv"][0] == "wait"]
    for a in (b for b in bs if b["by"] == "learner"):
        nxt = next((p for p in posts if "n" in p and p["t1"] > a["t"]), None)
        if not nxt:
            continue
        got = any(w["t0"] <= a["t"] <= w["t1"] and w.get("wait") == "answered" for w in waits)
        (live if got else away).append(round(nxt["t1"] - a["t"], 1))
    nudges = []
    for t in turns:
        if not t.get("nudge"):
            continue
        nxt = next((p for p in posts if "n" in p and p["t1"] > t["nudge_t"]), None)
        nudges.append({"how": t["nudge"], "to_next_block_s": round(nxt["t1"] - t["nudge_t"], 1) if nxt else None})
    kinds = {}
    for b in bs:
        key = b["kind"] + (":" + b["role"] if b.get("role") else "")
        kinds[key] = kinds.get(key, 0) + 1
    graded = [a for a in bs if a["kind"] == "answer" and "correct" in a]
    span = (bs[-1]["t"] - bs[0]["t"]) if bs else 0
    out = {
        "stage": stage(),
        "blocks": len(bs),
        "kinds": kinds,
        "check_steps": kinds.get("quiz:check", 0) + kinds.get("recall:check", 0),
        "walks": kinds.get("walk", 0),
        "claims": kinds.get("claim", 0),
        "refused": len(refused),
        "refused_corrected": corrected,
        "refusals": [c["refused"][:140] for c in refused],
        "answer_to_next_block_s": live,
        "median_s": round(statistics.median(live), 1) if live else None,
        "p90_s": sorted(live)[max(0, -(-len(live) * 9 // 10) - 1)] if live else None,
        "max_s": max(live) if live else None,
        "nudges": nudges,
        "waits_away": sum(1 for w in waits if w.get("wait") == "away"),
        "teacher_turns": len(turns),
        "turn_ends": [t["end"] for t in turns],
        "stalled_turns": sum(1 for t in turns if t.get("nudge") == "stalled"),
        "permissions_held": len(held),
        "permissions_refused": sum(1 for h in held if not h["allowed"]),
        "quiz_right_answer_positions": [b["answer"] for b in bs if b["kind"] == "quiz"],
        "learner_right": sum(1 for a in graded if a["correct"]),
        "learner_graded": len(graded),
        "reply_chars_per_turn": [len(t.get("reply") or "") for t in turns],
        "lesson_minutes": round(span / 60, 1),
    }
    json.dump(out, open(os.path.join(OUT, "metrics.json"), "w"), indent=1)
    json.dump(held, open(os.path.join(OUT, "permissions.json"), "w"), indent=1)
    json.dump(turns, open(os.path.join(OUT, "teacher-turns.json"), "w"), indent=1, ensure_ascii=False)
    print("===RESULT=== " + json.dumps({k: v for k, v in out.items() if not isinstance(v, (list, dict))}))


def main():
    stop, held, turns = threading.Event(), [], []
    learner = spawn(os.path.join(OUT, "learner"), PERSONA, LEARNER_MODEL, "learner")
    _, lseq, ready = wait_turn(learner, 0)
    note(f"learner {learner} says: {ready[:40]}")
    teacher = spawn(os.path.join(OUT, "teacher"), START, TEACHER_MODEL, "teacher")
    note(f"teacher {teacher}")
    json.dump({"teacher": teacher, "learner": learner, "node": NODE}, open(os.path.join(OUT, "sessions.json"), "w"))
    threading.Thread(target=permissions_loop, args=(stop, teacher, {teacher, learner}, held), daemon=True).start()
    threading.Thread(target=learner_loop, args=(stop, learner, lseq), daemon=True).start()
    seq, resumed = 0, False
    try:
        while True:
            end, seq, reply = wait_turn(teacher, seq)
            if end in ("ended", "killed") and turns and turns[-1].get("nudge") == "kill, then resume" and not turns[-1].get("passed"):
                turns[-1]["passed"] = True  # that was the kill itself; the resumed turn is the next to end
                continue
            turn = {"end": end, "seq": seq, "t": round(time.time(), 3), "reply": reply}
            turns.append(turn)
            note(f"teacher turn {len(turns)} ended ({end}); stage {stage()}; its reply: {reply[:120]!r}")
            if stage() == "done" or len(turns) >= MAX_TURNS or time.time() >= DEADLINE or end in ("deadline", "ended", "killed"):
                break
            # the teacher is idle: prompt it when an answer it has not seen is there
            quiet = time.time()
            while not unseen_answer() and time.time() < DEADLINE:
                if not question_open() and time.time() - quiet > 20:
                    break
                time.sleep(1)
            if time.time() >= DEADLINE:
                break
            turn["nudge_t"] = round(time.time(), 3)
            if not unseen_answer():
                turn["nudge"] = "stalled"
                prompt(teacher, STALLED)
            elif len(turns) >= 2 and not resumed:
                # the stored-and-restarted path: the session is ended, then resumed with the nudge
                resumed = True
                turn["nudge"] = "kill, then resume"
                note("teacher: " + " ".join(ctl("kill", NODE, teacher)[:2]))
                time.sleep(3)
                turn["nudge_t"] = round(time.time(), 3)
                out, err, code = ctl("resume", NODE, teacher, "--", NUDGE)
                note(f"teacher: resume -> {code} {out[:80]} {err[:160]}")
                if out and out.splitlines()[-1].strip() not in ("ok", teacher) and len(out.splitlines()[-1].strip()) == len(teacher):
                    teacher = out.splitlines()[-1].strip()  # a resume that forked is a new session
                    seq = 0
            else:
                turn["nudge"] = "prompt"
                prompt(teacher, NUDGE)
            note(f"teacher: nudged ({turn['nudge']})")
    finally:
        stop.set()
        for s in (teacher, learner):
            ctl("kill", NODE, s)
        metrics(turns, held)
    return 0


if __name__ == "__main__":
    sys.exit(main())
