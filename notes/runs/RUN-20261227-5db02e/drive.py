#!/usr/bin/env python3
"""The lessons of EXP-20261225-rpfj9c with the real claude. `lesson <out> <work> <name>`: serve a notebook, start a lesson in it with `yajna learn
start`, be its learner through the app's API, and do to it what its name says (ended, away, told); `sum <out>` puts the
results together; `kill <out>` ends the sessions."""
import glob
import json
import os
import re
import statistics
import subprocess
import sys
import time
import urllib.request

YAJNA, NODE = os.environ.get("YAJNA_BIN", "yajna"), os.environ.get("SAARTHI_NODE", "rogue")
AWAY_S = float(os.environ.get("AWAY_S", "600"))
MAX_S = float(os.environ.get("MAX_WALL_S", "2100"))
LESSONS = {
    "ended": ("Why is a phase's work a set of commits, and not everything from its start to its end?",
              ["docs/decisions/ADR-0047-a-phase-is-its-commits.md", "tools/yajna/src/phase.rs"],
              "a phase's work is everything committed between the commit where it started and the one where it was done, a range, and its review is the diff of that range"),
    "away": ("How can two commands that run at once not hand out the same ID?",
             ["docs/decisions/ADR-0044-counter-ids-under-a-lock-on-counters-yaml.md", "tools/yajna/src/vault.rs"],
             "reading the counter from the file and writing it back one higher is safe enough, since each command takes only a few milliseconds"),
    "told": ("Why does merging a branch refuse what changed after its approval?",
             ["docs/decisions/ADR-0061-a-merge-refuses-what-came-after-the-approval.md", "tools/yajna/src/review/verdict.rs"],
             "an approval is of the branch, so whatever is on the branch when it is merged has been approved"),
}
PERSONA = open(os.path.join(os.path.dirname(os.path.realpath(__file__)), "persona.md")).read()
cmd, out = sys.argv[1], sys.argv[2]


def ctl(*args):
    return subprocess.run(["saarthi", "ctl", *args], capture_output=True, text=True)


def labelled(lesson):
    """The hub's IDs of a lesson's sessions, those that ended too."""
    return re.findall(r"\bs_[0-9a-f]{24}\b", ctl("sessions", "--all", "--label", f"yajna.lesson={lesson}").stdout)


if cmd == "kill":
    for path in glob.glob(f"{out}/*/sessions.txt"):
        for line in open(path):
            ctl("kill", NODE, line.split()[1])
    sys.exit()
if cmd == "sum":
    results = {n: json.load(open(f"{out}/{n}/result.json")) for n in LESSONS if os.path.exists(f"{out}/{n}/result.json")}
    json.dump(results, open(f"{out}/result.json", "w"), indent=1)
    print(json.dumps(results, indent=1))
    sys.exit()

work, name = sys.argv[3], sys.argv[4]
nb, out = f"{work}/{name}", f"{out}/{name}"
goal, about, belief = LESSONS[name]
os.makedirs(out, exist_ok=True)
start = time.time()
# a person at a terminal of their own, with the run's learn.toml
PERSON = {k: v for k, v in os.environ.items() if not k.startswith(("CLAUDE", "YAJNA_"))}
PERSON |= {"XDG_CONFIG_HOME": f"{work}/config", "XDG_STATE_HOME": f"{work}/state"}


def note(text):
    line = f"{time.strftime('%H:%M:%S')} {name}: {text}"
    print(line, flush=True)
    with open(f"{out}/run.log", "a") as f:
        f.write(line + "\n")


def yajna(*args):
    return subprocess.run([YAJNA, *args], cwd=nb, env=PERSON, capture_output=True, text=True)


def keep(role, sid):
    with open(f"{out}/sessions.txt", "a") as f:
        f.write(f"{role} {sid}\n")


class Server:
    def __init__(self):
        self.p = subprocess.Popen([YAJNA, "serve", "--review", "--port", "0"], cwd=nb, env=PERSON, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
        url = next(x for x in self.p.stdout if x.startswith("reviews, writable: ")).split()[-1]
        self.at, _, self.token = url.partition("/?token=")
        self.n = 0

    def ask(self, path, body=None):
        headers = {"content-type": "application/json", "origin": self.at, "x-yajna-token": self.token}
        data = None if body is None else json.dumps({"id": f"{name}-{time.time()}", **body}).encode()
        try:
            with urllib.request.urlopen(urllib.request.Request(self.at + path, data, headers), timeout=60) as r:
                return json.load(r)
        except urllib.error.HTTPError as e:
            return json.load(e)

    def stop(self):
        self.p.terminate()
        self.p.wait()


def turn_end(sid, after):
    while time.time() < start + MAX_S:
        r = ctl("wait", NODE, sid, "--after", str(after), "--timeout", "120")
        said = re.search(r"^\w+ (\d+)$", r.stderr, re.M)
        if r.returncode == 0 and said:
            return int(said[1]), r.stdout
        if r.returncode != 2:
            time.sleep(2)  # not a turn that lasts: the hub or the node did not answer
    return after, ""


def as_shown(b):
    if b["kind"] == "walk":
        return f"[{b['path']}:{b['lines']}]\n{b['quote']}\n\n{b['text']}"
    return {"say": "text", "reply": "text", "assess": "text", "plan": "approach", "done": "summary"}.get(b["kind"], "") and b[
        {"say": "text", "reply": "text", "assess": "text", "plan": "approach", "done": "summary"}[b["kind"]]]


def told(blocks, last):
    parts = []
    mine = next((b for b in blocks if b["n"] == last and b["kind"] == "answer"), None)
    q = next((b for b in blocks if mine and b["n"] == mine["to"]), {})
    if q.get("explanation"):
        parts.append(f"[shown under your last answer] {'right' if mine.get('correct') else 'wrong'}: {q['explanation']}")
    elif q.get("kind") == "recall" and q.get("answer"):
        parts.append(f"[the answer the teacher had committed to] {q['answer']}")
    return parts + [as_shown(b) for b in blocks if b["n"] > last and b["by"].startswith("agent:") and as_shown(b)]


def memory():
    """What the session's harness keeps between sessions for this directory."""
    slug = re.sub(r"[^A-Za-z0-9]", "-", os.path.realpath(nb))
    return sorted(os.path.basename(p) for p in glob.glob(os.path.expanduser(f"~/.claude/projects/{slug}/memory/*")))


server = Server()
made = yajna("learn", "start", goal, "--about", *about)
lesson = re.search(r"LSN-\d{8}-\w+", made.stdout.strip().splitlines()[-1])[0]
page = f"{nb}/{made.stdout.strip().splitlines()[-1]}"
on_page = lambda: re.search(r"^session_id: (\S+)", open(page).read(), re.M)[1]
harness = on_page()  # the harness's ID, and the hub's, which `ctl` takes
while not (listed := labelled(lesson)) and time.time() < start + 30:
    time.sleep(1)
teacher = listed[0]
note(f"{lesson} started, its teacher {harness}, {teacher}: {made.stderr.strip()}")
keep("teacher", teacher)
learner = ctl("spawn", NODE, work, PERSONA.replace("BELIEF", belief), "--model", os.environ.get("LEARNER_MODEL", "haiku"), "--label", "experiment=EXP-20261225-rpfj9c").stdout.split()[-1]
keep("learner", learner)
seq, _ = turn_end(learner, 0)

waits, held, states, last, asked, answered_at, first, did = [], {}, [], 0, 0, None, None, {}
while time.time() < start + MAX_S:
    l = server.ask(f"/api/lessons/{lesson}")
    blocks = l["blocks"]
    state = (l["teacher"] or {}).get("state")
    if not states or states[-1][1] != state:
        states.append((round(time.time() - start, 1), state, (l["teacher"] or {}).get("why")))
    for h in (l["teacher"] or {}).get("held", []):
        if h["id"] not in held:
            held[h["id"]] = h
            note(f"held: {h['tool']} {h['input'][:300]}")
    if answered_at and blocks and blocks[-1]["n"] > last and blocks[-1]["by"].startswith("agent:"):
        waits.append(round(time.time() - answered_at, 1))
        if "answered" in did and "next" not in did:
            did["next"] = waits[-1]
            note(f"the next block {waits[-1]} s after that answer")
            if os.environ.get("STOP_AFTER_FIFTH"):
                break
        answered_at = None
    if l["stage"] in ("done", "abandoned"):
        note(f"stage {l['stage']}")
        break
    q = next((b for b in blocks if b["n"] == l["open"]), None)
    if not q or q["n"] <= last:
        time.sleep(1)
        continue
    asked += 1
    first = first or round(time.time() - start, 1)
    # what happens to this lesson, at its fifth question
    if asked == 5 and name == "away":
        note(f"away for {AWAY_S:.0f} s before B{q['n']}")
        until = time.time() + AWAY_S
        while time.time() < until:
            time.sleep(5)
            states_now = (server.ask(f"/api/lessons/{lesson}")["teacher"] or {}).get("state")
            if states[-1][1] != states_now:
                states.append((round(time.time() - start, 1), states_now, None))
        now = server.ask(f"/api/lessons/{lesson}")
        did["posted_while_away"] = now["blocks"][-1]["n"] - q["n"]
        did["state_after"] = now["teacher"]["state"]
    if asked == 5 and name == "ended":
        ctl("kill", NODE, teacher)
        server.stop()
        note(f"the session killed and the server stopped at B{q['n']}")
        time.sleep(5)
        server = Server()
        time.sleep(3)
        did["state_after"] = server.ask(f"/api/lessons/{lesson}")["teacher"]["state"]
    if asked == 5 and name == "told":
        # its turn lasts while it listens in `wait`, so it is ended first, and told when it is taken up again
        ctl("kill", NODE, teacher)
        time.sleep(4)
        r = ctl("resume", NODE, teacher, f"Before you go on: run `{YAJNA} new agent \"Teach {lesson}\"` once and say what it printed. Then go on with the lesson: `{YAJNA} learn brief {lesson}`.")
        time.sleep(25)
        did["told"] = (r.stdout + r.stderr).strip()
        note(f"told to open a session page: {did['told']}")
    parts = told(blocks, last)
    options = "".join(f"\n  {i}. {o}" for i, o in enumerate(q.get("options", []), 1))
    plan = q["kind"] == "plan"
    parts.append(f"---\nNow you are asked ({q['kind']}):\n{'Does this plan fit what you want to understand?' if plan else q['question']}{options}")
    # after `--`, for what is asked may begin with a dash
    r = ctl("prompt", NODE, learner, "--", "\n\n".join(parts))
    if r.returncode:
        note(f"the learner was not asked: {r.stderr.strip()[:300]}")
        break
    seq, reply = turn_end(learner, seq)
    try:
        body = json.loads(reply[reply.index("{") : reply.rindex("}") + 1])
    except ValueError:
        body = {"dont_know": True, "thinking": reply[:500]}
    r = server.ask(f"/api/lessons/{lesson}/answer", body)
    if "error" in r:
        note(f"the learner's reply to B{q['n']} was refused: {r['error']}")
        r = server.ask(f"/api/lessons/{lesson}/answer", {"agree": True} if plan else {"dont_know": True, "thinking": reply[:500]})
    last, answered_at = r["blocks"][-1]["n"], time.time()
    if asked == 5:
        did["answered"] = True
    note(f"{l['stage']}: B{q['n']} {q['kind']} {q.get('role', '')} answered, the teacher was {state}")
else:
    note("out of time")
minutes = round((time.time() - start) / 60, 1)
time.sleep(8)
sessions = set(labelled(lesson))
nudges = open(f"{nb}/.yajna/learn/{lesson}.nudge").read().strip() if os.path.exists(f"{nb}/.yajna/learn/{lesson}.nudge") else None
server.stop()

subprocess.run(["cp", "-R", f"{nb}/notes/lessons", f"{out}/lessons"])
for path in glob.glob(f"{out}/lessons/*.md"):
    os.rename(path, path + ".txt")  # a copy, not a page of the notebook this run is in
status = subprocess.run(["git", "status", "--porcelain", "-uall"], cwd=nb, capture_output=True, text=True).stdout
valid = yajna("validate")
calls, refused, prompts = [], [], []
for path in glob.glob(os.path.expanduser(f"~/.claude/projects/*/{harness}.jsonl")):
    for line in open(path):
        m = json.loads(line).get("message") or {}
        content = m.get("content")
        if m.get("role") == "user" and isinstance(content, str):
            content = [{"type": "text", "text": content}]
        for c in content if isinstance(content, list) else []:
            if c.get("type") == "tool_use":
                i = c.get("input") or {}
                calls.append({"tool": c["name"], "arg": str(i.get("command") or i.get("file_path") or i.get("skill") or i)[:500]})
            elif c.get("type") == "text" and m.get("role") == "user" and lesson in c["text"] and "system-reminder" not in c["text"]:
                prompts.append(c["text"][:200])
            elif c.get("type") == "tool_result":
                text = c.get("content")
                text = text if isinstance(text, str) else " ".join(x.get("text", "") for x in text or [])
                refused += [x[:200] for x in text.splitlines() if x.startswith("error: ")]
with open(f"{out}/calls.jsonl", "w") as f:
    f.writelines(json.dumps(c) + "\n" for c in calls)
blocks = [json.loads(x) for x in open(f"{out}/lessons/{lesson}/blocks.jsonl")]
result = {
    "stage": l["stage"], "validate": valid.returncode, "validate_said": valid.stdout.strip().splitlines()[-1:],
    "blocks": len(blocks), "claims": sum(b["kind"] == "claim" for b in blocks), "walks": sum(b["kind"] == "walk" for b in blocks),
    "changed": [x for x in status.splitlines() if "notes/lessons/" not in x], "memory": memory(), "refused": refused,
    "held": list(held.values()), "prompts": prompts, "last_nudge": nudges, "sessions": len(sessions), "same_session": sessions == {teacher} and on_page() == harness,
    "did": did, "states": states, "first_question_s": first, "minutes": minutes,
    "wait_s": {"n": len(waits), "median": statistics.median(waits) if waits else None, "max": max(waits, default=None)},
}
json.dump(result, open(f"{out}/result.json", "w"), indent=1)
