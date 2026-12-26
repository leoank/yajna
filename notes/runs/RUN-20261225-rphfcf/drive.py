#!/usr/bin/env python3
"""The lessons of EXP-20261225-rpfj9c: `drive.py <this directory> <a work directory> <out>`. Each scene has a hub, a node and a
notebook of its own, all at once; result.json has what each saw, and the exit code whether the predictions held."""
import json, os, re, shutil, signal, socket, subprocess, sys, threading, time, traceback, urllib.error, urllib.request, uuid

here, work, out = map(os.path.realpath, sys.argv[1:4])
E = os.environ
SAARTHI = {"0.30": (E["HUB30"], E["NODE30"]), "0.29": (E["HUB29"], E["NODE29"])}
YAJNA = {"new": E["YAJNA_BIN"], "0.74.1": f"{E['YAJNA_OLD']}/bin/yajna"}
CLEAN = {k: v for k, v in E.items() if not k.startswith(("CLAUDE", "YAJNA_", "SAARTHI", "XDG_", "HUB", "NODE"))}


def port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def until(what, f, limit=30):
    end = time.time() + limit
    while time.time() < end:
        got = f()
        if got:
            return got
        time.sleep(0.1)
    raise AssertionError(f"never: {what}")


class Scene:
    def __init__(self, name):
        self.dir, self.name, self.up, self.seen = f"{work}/{name}", name, {}, {}
        self.hub_port, self.hooks, self.db = port(), port(), f"{self.dir}/hub.db"
        for d in ("home", "claude", "state", "root/nb", "cfg/yajna"):
            os.makedirs(f"{self.dir}/{d}")
        self.env = CLEAN | {"HOME": f"{self.dir}/home", "SHELL": "/bin/sh", "STAND_IN_HOME": f"{self.dir}/claude",
                            "XDG_CONFIG_HOME": f"{self.dir}/cfg", "XDG_STATE_HOME": f"{self.dir}/state", "XDG_CACHE_HOME": f"{self.dir}/cache"}
        self.nb = f"{self.dir}/root/nb"
        self.write("nodes", "bench t-node\n"), self.write("node", "t-node\n")
        self.write("clients", "yajna-bench t-yajna\n"), self.write("client", "t-yajna\n")
        self.write("cfg/yajna/learn.toml", f'teacher = "saarthi"\nhub = "http://127.0.0.1:{self.hub_port}"\ntoken_file = "{self.dir}/client"\nnode = "bench"\n')
        subprocess.run(["git", "init", "-q"], cwd=self.nb, check=True)
        self.yajna("new", "init", "project", "--root", ".", "--author", "ada", "A small tool")

    def write(self, name, text):
        with open(f"{self.dir}/{name}", "w") as f:
            f.write(text)
        os.chmod(f"{self.dir}/{name}", 0o600)

    def yajna(self, which, *args):
        return subprocess.run([YAJNA[which], *args], cwd=self.nb, env=self.env, capture_output=True, text=True)

    def begin(self, what, *cmd, cwd=None):
        # what a server prints has the token of its address
        log = open(f"{self.dir if what.startswith('serve') else out}/{self.name}-{what}.log", "a")
        self.up[what] = subprocess.Popen(cmd, cwd=cwd or self.dir, env=self.env, stdout=log, stderr=log, start_new_session=True)

    def stop(self, *what):
        for w in what or list(self.up):
            p = self.up.pop(w)
            p.send_signal(signal.SIGTERM)
            try:
                p.wait(5)
            except subprocess.TimeoutExpired:
                p.kill()

    def saarthi(self, v):
        hub, node = SAARTHI[v]
        d = self.dir
        hooks = subprocess.run([f"{node}/bin/saarthi-node", "hooks", "--hook-addr", f"127.0.0.1:{self.hooks}"], env=self.env, capture_output=True, text=True, check=True)
        self.write("claude/settings.json", hooks.stdout)
        self.begin("hub", f"{hub}/bin/saarthi-hub", "--listen", f"127.0.0.1:{self.hub_port}", "--db", self.db, "--node-tokens", f"{d}/nodes", "--client-tokens", f"{d}/clients")
        self.begin("node", f"{node}/bin/saarthi-node", "serve", "--hub", f"http://127.0.0.1:{self.hub_port}", "--token-file", f"{d}/node", "--name", "bench",
                   "--state-dir", f"{d}/state/node", "--claude-dir", f"{d}/claude", "--hook-addr", f"127.0.0.1:{self.hooks}", "--shells-socket", f"{d}/shells.sock",
                   "--wrapper-socket", f"{d}/wrapper.sock", "--hook-socket", f"{d}/hook.sock", "--spawn-root", f"{d}/root", "--claude", f"{here}/claude")
        until("the node", lambda: re.search(r"^.*\bbench\b.*$", self.ctl(v, "nodes"), re.M) and "true" in self.ctl(v, "nodes").lower() or "connected" in self.ctl(v, "nodes"))

    def ctl(self, v, *args):
        r = subprocess.run([f"{SAARTHI[v][1]}/bin/saarthi", "ctl", "--direct", "--hub", f"http://127.0.0.1:{self.hub_port}", "--token-file", f"{self.dir}/client", *args], env=self.env, capture_output=True, text=True)
        return r.stdout + r.stderr

    def serve(self, which):
        log = f"{self.dir}/{self.name}-serve-{which}.log"
        self.begin(f"serve-{which}", YAJNA[which], "serve", "--review", "--port", "0", cwd=self.nb)
        url = until("the server", lambda: re.search(r"^reviews, writable: (\S+)", open(log).read(), re.M))[1]
        self.at, _, self.token = url.partition("/?token=")

    def ask(self, path, body=None):
        headers = {"content-type": "application/json", "origin": self.at, "x-yajna-token": self.token}
        data = None if body is None else json.dumps({"id": str(time.time()), **body}).encode()
        try:
            return json.load(urllib.request.urlopen(urllib.request.Request(self.at + path, data, headers), timeout=60))
        except urllib.error.HTTPError as e:
            return json.load(e)

    def start(self):
        self.lesson = self.ask("/api/lessons", {"goal": "Why does the tool exist?"})["id"]

    def get(self):
        return self.ask(f"/api/lessons/{self.lesson}")

    def teacher(self):
        return self.get()["teacher"] or {}

    def on_page(self):
        d = f"{self.nb}/notes/lessons"
        text = open(next(f"{d}/{f}" for f in os.listdir(d) if f.startswith(self.lesson) and f.endswith(".md"))).read()
        m = re.search(r"^session_id: *([^ #\n]*)", text, re.M)
        # `null` until the start has answered
        return m[1] if m and m[1] != "null" else ""

    def put_on_page(self, sid):
        d = f"{self.nb}/notes/lessons"
        p = next(f"{d}/{f}" for f in os.listdir(d) if f.startswith(self.lesson) and f.endswith(".md"))
        text = open(p).read()
        open(p, "w").write(re.sub(r"^session_id: \S+", f"session_id: {sid}", text, flags=re.M))

    def question(self, limit=30):
        """The question that is open, once its teacher has put it and ended its turn."""
        l = until("a question", lambda: (l := self.get()) and l["open"] and l, limit)
        until("that the teacher rests", lambda: self.teacher().get("state") == "away", limit)
        return next(b["question"] for b in l["blocks"] if b["n"] == l["open"])

    def answer(self, text="because"):
        self.ask(f"/api/lessons/{self.lesson}/answer", {"to": self.get()["open"], "text": text})

    def saw(self, what, value):
        self.seen[what] = value
        print(f"{time.strftime('%H:%M:%S')} {self.name}: {what}: {value}", flush=True)
        return value

    def holds(self, what, value):
        assert self.saw(what, value), what


def hub_id(s, harness):
    """The hub's ID of the one session there is."""
    listed = s.ctl("0.30", "sessions", "--all")
    return re.search(r"s_[0-9a-f]{24}", listed)[0]


def new(s):
    s.saarthi("0.30"), s.serve("new"), s.start()
    sid = until("a session on the page", s.on_page)
    s.saw("the page has, before the teacher attached", "the hub's ID" if sid.startswith("s_") else "the harness's ID")
    s.holds("the teacher is the session on the page", s.question() == f"What next? By {sid}" and s.on_page() == sid)
    s.answer()
    s.holds("nudged after an answer, the same session", s.question() == f"What next? By {sid}")
    s.answer("held")
    held = until("what it asks", lambda: s.teacher().get("held"))
    s.saw("while it asks", [s.teacher()["state"], held[0]["tool"], held[0]["input"]])
    s.ask(f"/api/lessons/{s.lesson}/teacher", {"request": held[0]["id"], "allow": True})
    s.holds("allowed by a click", "allow" in s.question())
    hub = hub_id(s, sid)
    s.saw("ended", s.ctl("0.30", "kill", "bench", hub).strip()), time.sleep(1)
    s.answer()
    s.holds("resumed after its end, the same session", s.question() == f"What next? By {sid}")
    s.put_on_page(hub)
    s.holds("a page with the hub's ID has its teacher", until("a state", lambda: s.teacher().get("state")) == "away")
    s.answer()
    s.holds("nudged by the hub's ID", s.question() == f"What next? By {sid}")
    s.holds("and the page has the harness's again", s.on_page() == sid)
    doctor = s.yajna("new", "learn", "doctor")
    s.holds("doctor", doctor.returncode == 0 and doctor.stdout.strip().splitlines())
    s.answer("limit")
    why = until("why it stopped", lambda: (t := s.teacher()) and t["state"] == "stopped" and t["why"])
    s.holds("why it stopped", why)
    s.stop("hub")
    s.holds("with the hub away", until("the silence", lambda: s.teacher().get("why") != why and s.teacher()["why"]))
    hub30 = SAARTHI["0.30"][0]
    s.begin("hub", f"{hub30}/bin/saarthi-hub", "--listen", f"127.0.0.1:{s.hub_port}", "--db", s.db, "--node-tokens", f"{s.dir}/nodes", "--client-tokens", f"{s.dir}/clients")
    s.holds("heard again when it is back", until("the hub again", lambda: s.teacher().get("why") == why))
    sessions = set(re.findall(r"s_[0-9a-f]{24}", s.ctl("0.30", "sessions", "--all")))
    s.holds("one session in all", len(sessions) == 1)


def tangent(s):
    """Tangents, each taught by a fork: of a teacher that waits inside a turn, and of one at rest."""
    s.saarthi("0.30"), s.serve("new"), s.start()
    s.question()
    sid = s.on_page()
    s.answer("stay")
    until("the question inside the turn", lambda: any("while it waits" in b.get("question", "") for b in s.get()["blocks"]))
    s.holds("the teacher waits inside a turn", until("its state", lambda: s.teacher().get("state") == "waiting"))
    # no learner asks sooner: the node reads a transcript every so often, and the hub has what was said a moment after
    time.sleep(3)

    def off(what):
        t = s.ask(f"/api/lessons/{s.lesson}/tangent", {"on": 1, "quote": "What next", "text": "And why?"})["made"]
        said = until(f"what {what} knows", lambda: next((b["text"] for b in s.ask(f"/api/lessons/{t}")["blocks"] if b["kind"] == "say"), None))
        d = f"{s.nb}/notes/lessons"
        text = open(next(f"{d}/{f}" for f in os.listdir(d) if f.startswith(t) and f.endswith(".md"))).read()
        own = re.search(r"^session_id: *([^ #\n]*)", text, re.M)[1]
        s.holds(f"{what} has a session and a label of its own", own != sid and s.ctl("0.30", "sessions", "--all", "--label", f"yajna.lesson={t}").count("s_") >= 1
                and own[:8] and len(set(re.findall(r"s_[0-9a-f]{24}", s.ctl("0.30", "sessions", "--all", "--label", f"yajna.lesson={s.lesson}")))) == 1)
        return s.saw(f"{what} knows", json.loads(said))

    inside = off("a fork of the teacher that waits")
    s.holds("it knows the unfinished turn, and its command as ended", inside["the word"] and inside["commands"] == inside["of them ended"] == 1)
    s.holds("the teacher still waits", s.teacher().get("state") == "waiting" and s.on_page() == sid)
    s.answer()
    s.holds("and goes on in its turn", s.question().endswith(f"By {sid}"))
    rest = off("a fork of the teacher at rest")
    s.holds("that one knows it too", rest["the word"])
    s.answer()
    s.holds("the lesson goes on after both", s.question() == f"What next? By {sid}" and s.on_page() == sid)
    s.holds("three sessions in all", len(set(re.findall(r"s_[0-9a-f]{24}", s.ctl("0.30", "sessions", "--all")))) == 3)


def apart(s):
    """A teacher that can go on only as another session: the node's transcript of it and the hub's went different ways."""
    s.saarthi("0.30"), s.serve("new"), s.start()
    s.question()
    sid = s.on_page()
    s.ctl("0.30", "kill", "bench", hub_id(s, sid)), time.sleep(1.5)
    folder = f"{s.dir}/claude/projects"
    path = next(f"{d}/{f}" for d, _, fs in os.walk(folder) for f in fs if f == f"{sid}.jsonl")
    *lines, last = open(path).readlines()
    with open(path, "w") as f:
        f.writelines([*lines, json.dumps(json.loads(last) | {"uuid": str(uuid.uuid4())}) + "\n"])
    s.answer()
    said = s.question()
    s.holds("another session goes on with the lesson", said.startswith("What next? By ") and sid not in said)
    s.holds("and is the one on the page", s.on_page() == said.split()[-1])
    s.answer()
    s.holds("nudged after the next answer, the same", s.question() == said)
    s.holds("two sessions in all", len(set(re.findall(r"s_[0-9a-f]{24}", s.ctl("0.30", "sessions", "--all")))) == 2)


def moved(s):
    """The hub's record moved, and hub and node of 0.30 in place of those of 0.29."""
    s.stop("node", "hub")
    was, s.db = s.db, f"{s.dir}/hub30.db"
    r = subprocess.run([f"{SAARTHI['0.30'][0]}/bin/saarthi-hub", "migrate-v1", was, s.db], env=s.env, capture_output=True, text=True)
    s.saw("moving the hub's record says", (r.stdout + r.stderr).strip().splitlines()[-3:])
    s.saarthi("0.30")


def switch(s):
    s.saarthi("0.29"), s.serve("0.74.1"), s.start()
    s.question()
    sid = s.on_page()
    s.answer()
    s.holds("on 0.29 with 0.74.1", s.question() == f"What next? By {sid}")
    # the evening: the hub and the node, then yajna
    s.stop("serve-0.74.1"), moved(s), s.serve("new")
    s.saw("after the switch", until("a state", lambda: (t := s.teacher()) and not t["why"] and t["state"]))
    s.answer()
    s.holds("on 0.30 with the new yajna, the same session", s.question() == f"What next? By {sid}")
    s.holds("the page has the ID it had", s.on_page() == sid)


def before(s):
    """yajna as it is, on the new hub."""
    s.saarthi("0.30"), s.serve("0.74.1"), s.start()
    until("a question", lambda: s.get()["open"]), time.sleep(2)
    s.saw("the page and the teacher's line, 2 s after its question", [s.on_page()[:3], s.teacher()["state"], s.teacher()["line"]])
    n = s.get()["blocks"][-1]["n"]
    s.answer(), time.sleep(12)
    s.holds("0.74.1 leaves the answer unread for 12 s", s.get()["blocks"][-1]["n"] == n + 1)
    # and the new yajna takes that lesson up
    s.stop("serve-0.74.1"), s.serve("new")
    s.holds("the new yajna wakes the teacher it lost", s.question().startswith("What next?"))


def older(s):
    s.saarthi("0.29"), s.serve("new"), s.start()
    s.holds("the new yajna on 0.29", until("why", lambda: s.teacher().get("why")))
    s.holds("its doctor", [x for x in s.yajna("new", "learn", "doctor").stdout.splitlines() if x.startswith("no")])
    # a server that ran before its hub was changed
    moved(s)
    until("a teacher at a click", lambda: s.get()["open"] or (s.ask(f"/api/lessons/{s.lesson}/teacher", {}), time.sleep(1))[2:])
    s.holds("it hears the hub of 0.30 without being started again", until("the hub", lambda: s.teacher()["why"] is None))
    s.answer()
    s.holds("and wakes the teacher it started there", s.question().startswith("What next?"))


results = {}


def play(f):
    s = Scene(f.__name__)
    results[s.name] = r = {"held": False, "saw": s.seen}
    try:
        f(s)
        r["held"] = True
    except Exception as e:
        r["broke"] = "".join(traceback.format_exception(e))[-900:]
        r["last"] = s.teacher() if hasattr(s, "lesson") and any(k.startswith("serve") for k in s.up) else None
    finally:
        s.stop()
        page = shutil.copytree(f"{s.nb}/notes/lessons", f"{out}/{s.name}-lessons", dirs_exist_ok=True, ignore=lambda d, fs: [f for f in fs if f.endswith(".md")])


scenes = [f for f in (new, tangent, apart, switch, before, older) if f.__name__ in E.get("ONLY", "new tangent apart switch before older").split()]
threads = [threading.Thread(target=play, args=(f,)) for f in scenes]
[t.start() for t in threads], [t.join() for t in threads]
text = json.dumps(results, indent=1, ensure_ascii=False).replace(work, "WORK")
open(f"{out}/result.json", "w").write(text + "\n")
print(text)
sys.exit(not all(r["held"] for r in results.values()))
