#!/usr/bin/env python3
"""One lesson for EXP-20261223-1g8dz9: `lesson <out> <notebook>` starts it, its teacher and its learner, a small
session shown what the app would show, and writes what happened to <out>; `kill <out>` ends the sessions."""
import glob
import json
import os
import re
import statistics
import subprocess
import sys
import time

APP, YAJNA = os.environ["APP_BIN"], os.environ.get("YAJNA_BIN", "yajna")
NODE = os.environ.get("SAARTHI_NODE", "rogue")
TEACHER, LEARNER = os.environ.get("TEACHER_MODEL", "opus"), os.environ.get("LEARNER_MODEL", "haiku")
DEADLINE = time.time() + float(os.environ.get("MAX_WALL_S", "1500"))
EXPERIMENT = "EXP-20261223-1g8dz9"
GOAL = (
    "Why is a phase's work a set of commits, and not everything from its start to its end? "
    "I want to understand what `yajna phase claim` is for."
)
ABOUT = ["docs/decisions/ADR-0047-a-phase-is-its-commits.md", "docs/rules/phases.md", "tools/yajna/src/phase.rs"]
PERSONA = open(os.path.join(os.path.dirname(os.path.realpath(__file__)), "persona.md")).read()
# a person at a terminal of their own: nothing of the harness this script may run in
PERSON = {k: v for k, v in os.environ.items() if not k.startswith(("CLAUDE", "YAJNA_"))}

cmd, out = sys.argv[1], sys.argv[2]


def app(*args):
    r = subprocess.run([APP, *args], capture_output=True, text=True)
    lines = [json.loads(x) for x in r.stdout.splitlines() if x.startswith("{")]
    if r.returncode != 0:
        note(f"app {args[0]}: {r.stderr.strip()[:300]}")
    return lines


def note(text):
    line = f"{time.strftime('%H:%M:%S')} {text}"
    print(line, flush=True)
    with open(f"{out}/run.log", "a") as f:
        f.write(line + "\n")


def spawned(role, cwd, prompt, model):
    got = app("spawn", NODE, cwd, prompt, "--model", model, "--label", f"experiment={EXPERIMENT}", "--label", f"role={role}")
    sid = got[0]["session_id"] if got else ""
    if not sid:
        sys.exit(f"no {role}: {got}")
    with open(f"{out}/sessions.txt", "a") as f:
        f.write(f"{role} {sid}\n")
    return sid


if cmd == "kill":
    if os.path.exists(f"{out}/sessions.txt"):
        for line in open(f"{out}/sessions.txt"):
            app("kill", NODE, line.split()[1])
    sys.exit()

nb = sys.argv[3]


def yajna(*args, stdin=None):
    return subprocess.run([YAJNA, *args], cwd=nb, env=PERSON, input=stdin, capture_output=True, text=True)


made = yajna("learn", "start", GOAL, "--about", *ABOUT)
page = made.stdout.strip().splitlines()[-1]
lesson = re.search(r"LSN-\d{8}-\w+", page)[0]
note(f"{lesson} made")


def seen():
    return json.loads(yajna("learn", "show", lesson, "--json").stdout)


def turn_end(sid, after):
    while time.time() < DEADLINE:
        got = app("await", NODE, sid, str(after), "120")
        if got and got[0]["done"]:
            return got[0]["seq"], got[0]["reply"]
    return after, ""


def as_shown(b, blocks):
    """A block as the app shows it to the learner, in text."""
    k = b["kind"]
    if k == "walk":
        return f"[{b['path']}:{b['lines']}]\n{b['quote']}\n\n{b['text']}"
    if k in ("say", "reply", "assess"):
        return b["text"]
    if k == "plan":
        return f"{b['approach']}\n{b['map']}"
    if k == "done":
        return b["summary"]
    return ""


def told(blocks, last):
    """What came since the learner's block `last`, with what the card of that answer shows."""
    parts = []
    mine = next((b for b in blocks if b["n"] == last and b["kind"] == "answer"), None)
    q = next((b for b in blocks if mine and b["n"] == mine["to"]), {})
    if q.get("explanation"):
        parts.append(f"[shown under your last answer] {'right' if mine.get('correct') else 'wrong'}: {q['explanation']}")
    elif q.get("kind") == "recall" and q.get("answer"):
        parts.append(f"[the answer the teacher had committed to] {q['answer']}")
    parts += [as_shown(b, blocks) for b in blocks if b["n"] > last and b["by"].startswith("agent:")]
    return [p for p in parts if p]


def question(blocks):
    done = {b["to"] for b in blocks if b["kind"] == "answer"}
    agreed = any(b.get("agree") for b in blocks)
    asks = [b for b in blocks if b["kind"] in ("ask", "quiz", "recall") or (b["kind"] == "plan" and not agreed)]
    return asks[-1] if asks and asks[-1]["n"] not in done else None


learner = spawned("learner", os.path.dirname(nb), PERSONA, LEARNER)
seq, _ = turn_end(learner, 0)
teacher = spawned(
    "teacher", nb,
    f"You are the teacher of lesson {lesson} in this notebook. Run `{YAJNA} learn teach {lesson}` and do what it prints.",
    TEACHER,
)
note(f"teacher {teacher}")
t_spawn, waits, first, held, nudges, last, quiet = time.time(), [], None, {}, 0, 0, 0
answered_at = None
while time.time() < DEADLINE:
    v = seen()
    blocks = v["blocks"]
    if answered_at and blocks and blocks[-1]["n"] > last and blocks[-1]["by"].startswith("agent:"):
        waits.append(time.time() - answered_at)
        answered_at = None
    if v["stage"] in ("done", "abandoned"):
        note(f"stage {v['stage']}")
        break
    q = question(blocks)
    if q:
        quiet = 0
        first = first or time.time() - t_spawn
        parts = told(blocks, last)
        options = "".join(f"\n  {i}. {o}" for i, o in enumerate(q.get("options", []), 1))
        ask = "Does this plan fit what you want to learn?" if q["kind"] == "plan" else q["question"]
        parts.append(f"---\nNow you are asked ({'plan' if q['kind'] == 'plan' else q['kind']}):\n{ask}{options}")
        app("prompt", NODE, learner, "\n\n".join(parts))
        seq, reply = turn_end(learner, seq)
        try:
            body = json.loads(reply[reply.index("{") : reply.rindex("}") + 1])
        except ValueError:
            body = {"dont_know": True, "thinking": reply[:500]}
        r = yajna("learn", "answer", lesson, stdin=json.dumps(body))
        if r.returncode != 0:
            note(f"the learner's reply to B{q['n']} was refused: {r.stderr.strip()} {json.dumps(body)[:200]}")
            fallback = {"agree": True} if q["kind"] == "plan" else {"dont_know": True, "thinking": reply[:500]}
            r = yajna("learn", "answer", lesson, stdin=json.dumps(fallback))
        last = seen()["blocks"][-1]["n"]
        answered_at = time.time()
        note(f"{v['stage']}: B{q['n']} {q['kind']} {q.get('role', '')} answered")
    for p in app("pending"):
        if p["session_id"] == teacher and p["id"] not in held:
            held[p["id"]] = p  # recorded and left: it is the owner's to answer
            note(f"held: {p['tool']} {p['input'][:200]}")
    status = next((s["status"] for s in app("sessions", "--mine", "--label", f"experiment={EXPERIMENT}") if s["id"] == teacher), "gone")
    listening = subprocess.run([sys.executable, "-c", (
        "import fcntl,sys\ntry:\n f=open(sys.argv[1]); fcntl.flock(f, fcntl.LOCK_SH|fcntl.LOCK_NB); print('')\n"
        "except BlockingIOError: print('waiting')\nexcept OSError: print('')"), f"{nb}/.yajna/learn/{lesson}.wait"],
        capture_output=True, text=True).stdout.strip()
    if status == "Idle" and not listening and not question(seen()["blocks"]):
        quiet += 1
        if quiet >= 3:
            quiet, nudges = 0, nudges + 1
            app("prompt", NODE, teacher, f"The learner answered in {lesson}. Run: {YAJNA} learn wait {lesson}")
            note("teacher prompted")
    time.sleep(1)
else:
    note("out of time")
turn_end(teacher, 0) if time.time() < DEADLINE else None
time.sleep(5)
took = time.time() - t_spawn

subprocess.run(["cp", "-R", f"{nb}/notes/lessons", f"{out}/lessons"])
for path in glob.glob(f"{out}/lessons/*.md"):
    os.rename(path, path + ".txt")  # a copy, not a page of the notebook this run is in
status = subprocess.run(["git", "status", "--porcelain", "-uall"], cwd=nb, capture_output=True, text=True).stdout
open(f"{out}/git-status.txt", "w").write(status)
valid = yajna("validate")
open(f"{out}/validate.txt", "w").write(valid.stdout + valid.stderr)
calls, refused, said = [], [], []
for path in glob.glob(os.path.expanduser(f"~/.claude/projects/*/{teacher}.jsonl")):
    for line in open(path):
        m = json.loads(line).get("message") or {}
        for c in m.get("content") if isinstance(m.get("content"), list) else []:
            if c.get("type") == "tool_use":
                i = c.get("input") or {}
                calls.append({"tool": c["name"], "arg": str(i.get("command") or i.get("file_path") or i.get("skill") or i)[:600]})
            elif c.get("type") == "text" and m.get("role") == "assistant" and c["text"].strip():
                said.append(c["text"][:1000])
            elif c.get("type") == "tool_result":
                text = c.get("content")
                text = text if isinstance(text, str) else " ".join(x.get("text", "") for x in text or [])
                refused += [x for x in text.splitlines() if x.startswith("error: ")]
with open(f"{out}/calls.jsonl", "w") as f:
    f.writelines(json.dumps(c) + "\n" for c in calls)
blocks = [json.loads(x) for x in open(f"{out}/lessons/{lesson}/blocks.jsonl")]
kinds = {k: sum(b["kind"] == k for b in blocks) for k in sorted({b["kind"] for b in blocks})}
result = {
    "stage": seen()["stage"], "validate": valid.returncode, "blocks": len(blocks), "kinds": kinds,
    "changed": [x for x in status.splitlines() if "notes/lessons/" not in x], "refused": refused, "said": said,
    "held": list(held.values()), "nudges": nudges, "first_question_s": round(first or -1, 1), "minutes": round(took / 60, 1),
    "wait_s": {"n": len(waits), "median": round(statistics.median(waits), 1) if waits else None, "max": round(max(waits), 1) if waits else None},
}
json.dump(result, open(f"{out}/result.json", "w"), indent=1)
print(json.dumps(result, indent=1))
