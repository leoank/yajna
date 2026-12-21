"""Which signal marks where an agent session ended (EXP-20261221-dxqex6).

Reads every session page in the notebooks given on the command line (worktree roots), and
for each computes when it was last active by four signals; compares them with `finished`
on `done` sessions and with the Claude Code transcript on `pending` ones. Read-only.
"""
import csv, glob, os, re, statistics, subprocess, sys, json
from datetime import datetime, timedelta, timezone
from zoneinfo import ZoneInfo

NOW = datetime.fromisoformat(os.environ.get("NOW", "2026-12-21T13:00+00:00"))
STALE = timedelta(days=3)
TSV = os.environ.get("SESSIONS_TSV")  # the per-session table, kept out of the repo (it names other notebooks' sessions)


def frontmatter(text):
    if not text.startswith("---\n"):
        return {}
    fm = text[4:].split("\n---\n", 1)[0]
    out, key = {}, None
    for line in fm.split("\n"):
        m = re.match(r"^([A-Za-z_]+):\s*(.*?)\s*(#.*)?$", line)
        if m:
            key, v = m[1], m[2].strip().strip('"').strip("'")
            if v.startswith("[") and v.endswith("]"):
                v = [x.strip().strip('"').strip("'") for x in v[1:-1].split(",") if x.strip()]
            elif v == "":
                v = []  # a block list may follow
            out[key] = v
        elif key and re.match(r"^\s+- ", line) and isinstance(out.get(key), list):
            out[key].append(line.strip()[2:].strip().strip('"').strip("'"))
    return out


def when(s):
    if not s or s in ("null", "~") or isinstance(s, list):
        return None
    try:
        return datetime.fromisoformat(s.replace("Z", "+00:00"))
    except ValueError:
        return None


def notebook(root):
    tz = "UTC"
    try:
        m = re.search(r'^timezone\s*=\s*"([^"]+)"', open(f"{root}/yajna.toml").read(), re.M)
        tz = m[1] if m else tz
    except OSError:
        pass
    tz = ZoneInfo(tz)
    # every commit time per path under notes/
    commits = {}
    out = subprocess.run(["git", "-C", root, "log", "--format=C %cI", "--name-only", "--", "notes"],
                         capture_output=True, text=True).stdout
    t = None
    for line in out.split("\n"):
        if line.startswith("C "):
            t = datetime.fromisoformat(line[2:])
        elif line and t:
            commits.setdefault(line, []).append(t)
    # page paths by ID
    paths = {}
    for p in glob.glob(f"{root}/notes/**/*.md", recursive=True):
        m = re.match(r"^([A-Z]{2,4}-(?:\d{8}-[0-9a-z]{4,6}|\d{4}))", os.path.basename(p))
        if m:
            paths.setdefault(m[1], os.path.relpath(p, root))
    # log lines: (author file stem, time, text)
    logs = []
    for p in glob.glob(f"{root}/notes/log/*/*.md"):
        m = re.match(r"^(\d{4}-\d{2}-\d{2})\.(.+)\.md$", os.path.basename(p))
        if not m:
            continue
        day, who = m[1], m[2]
        for line in open(p, errors="replace"):
            lm = re.match(r"^- (\d{2}):(\d{2}) (.*)", line)
            if lm:
                t = datetime.fromisoformat(f"{day}T{lm[1]}:{lm[2]}").replace(tzinfo=tz)
                logs.append((who, t, lm[3]))
    return commits, paths, logs


def transcript(sid):
    if not sid:
        return None
    hits = glob.glob(os.path.expanduser(f"~/.claude/projects/*/{sid}.jsonl"))
    if not hits:
        return None
    return datetime.fromtimestamp(max(os.path.getmtime(h) for h in hits), timezone.utc)


def latest(ts, since):
    ts = [t for t in ts if t >= since]
    return max(ts) if ts else None


rows, seen = [], set()
for root in sys.argv[1:]:
    root = os.path.abspath(root)
    commits, paths, logs = notebook(root)
    for p in sorted(glob.glob(f"{root}/notes/agents/AGS-*.md")):
        fm = frontmatter(open(p, errors="replace").read())
        sid = fm.get("id")
        if not sid or sid in seen:
            continue
        seen.add(sid)
        started = when(fm.get("started"))
        if not started:
            continue
        who = str(fm.get("author", "")).replace(":", "-")
        rel = os.path.relpath(p, root)
        ents = [e for k in ("created_entities", "edited_entities") for e in (fm.get(k) or []) if isinstance(e, str)]
        sig = {
            "log": latest([t for w, t, _ in logs if w == who], started),
            "page": latest(commits.get(rel, []), started),
            "made": latest([t for e in ents for t in commits.get(paths.get(e, ""), [])], started),
            "named": latest([t for _, t, x in logs if sid in x], started),
        }
        both = [t for t in (sig["page"], sig["named"]) if t]
        sig["page+named"] = max(both) if both else None
        rows.append({"notebook": root, "id": sid, "outcome": fm.get("outcome") or "", "started": started,
                     "finished": when(fm.get("finished")), "transcript": transcript(fm.get("session_id")),
                     **sig})

SIGNALS = ["log", "page", "made", "named", "page+named"]
with open(TSV or os.devnull, "w", newline="") as f:
    w = csv.writer(f, delimiter="\t")
    w.writerow(["notebook", "id", "outcome", "started", "finished", "transcript", *SIGNALS])
    for r in rows:
        w.writerow([os.path.basename(os.path.dirname(r["notebook"])) + "/" + os.path.basename(r["notebook"]),
                    r["id"], r["outcome"]] + [r[k].isoformat() if r[k] else "" for k in ["started", "finished", "transcript", *SIGNALS]])

done = [r for r in rows if r["outcome"] == "done" and r["finished"]]
pending = [r for r in rows if r["outcome"] == "pending"]
print(f"sessions {len(rows)}: done with finished {len(done)}, pending {len(pending)}")
print(f"\n{'signal':<11} {'defined':>8} {'median h':>9} {'<=24h':>6} {'>3d late':>9}   (done sessions, signal - finished)")
result = {"sessions": len(rows), "done": len(done), "pending": len(pending)}
for s in SIGNALS:
    errs = [(r[s] - r["finished"]).total_seconds() / 3600 for r in done if r[s]]
    d = len(errs) / len(done)
    med = statistics.median(errs) if errs else float("nan")
    w24 = sum(abs(e) <= 24 for e in errs) / len(done)
    late = sum(e > 72 for e in errs) / len(done)
    print(f"{s:<11} {d:>8.0%} {med:>9.1f} {w24:>6.0%} {late:>9.0%}")
    result[f"{s}_defined"] = round(d, 3)
    result[f"{s}_within24h"] = round(w24, 3)
    result[f"{s}_late3d"] = round(late, 3)

tp = [r for r in pending if r["transcript"]]
print(f"\npending sessions: {len(pending)}, with a transcript on this machine: {len(tp)}"
      f" (idle > 3 d: {sum(NOW - r['transcript'] > STALE for r in tp)})")
print(f"{'signal':<11} {'stale':>6} {'stale, transcript live':>23} {'live, transcript idle':>22}")
for s in SIGNALS:
    act = lambda r: r[s] or r["started"]
    stale = sum(NOW - act(r) > STALE for r in pending)
    wrong = sum(NOW - act(r) > STALE and NOW - r["transcript"] <= STALE for r in tp)
    missed = sum(NOW - act(r) <= STALE and NOW - r["transcript"] > STALE for r in tp)
    print(f"{s:<11} {stale:>6} {wrong:>23} {missed:>22}")
    result[f"{s}_stale"] = stale
    result[f"{s}_stale_wrong"] = wrong
print("===RESULT=== " + json.dumps(result))
