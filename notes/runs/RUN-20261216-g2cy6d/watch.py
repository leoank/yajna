"""How good a hint is a recursive watcher at 100 k files: editor saves, a git checkout of
thousands of files, appends to a file kept open. Matches every change to its first event.

usage: python3 -I watch.py <notebook> <watchprobe binary> <work dir>
The notebook is a git repo whose branch `other` changes CHECKOUT runs (run.sh makes it).
Seeded (31). Prints a table and one ===RESULT=== line.
"""
import json, os, platform, random, statistics, subprocess, sys, time

nb, probe, work = sys.argv[1], sys.argv[2], sys.argv[3]
notes = os.path.realpath(os.path.join(nb, "notes"))
rng = random.Random(31)
events_path = os.path.join(work, "events.tsv")
SETTLE = 5


def now():
    return time.time_ns()


def events():
    out = []
    for line in open(events_path):
        ns, kind, rescan, path = line.rstrip("\n").split("\t", 3)
        out.append((int(ns), kind, rescan == "true", path))
    return out


def match(changes, since_ns):
    """changes: [(path, start_ns, done_ns)]. The first event naming each path at or after the
    change began; its delay is counted from when the change was done (negative when the
    event came while the write was still returning)."""
    evs = [e for e in events() if e[0] >= since_ns]
    by_path = {}
    for ns, _, _, p in evs:
        by_path.setdefault(os.path.realpath(p) if p != "-" else p, []).append(ns)
    delays, missed = [], []
    for p, start, done in changes:
        later = [ns for ns in by_path.get(os.path.realpath(p), []) if ns >= start]
        if later:
            delays.append((min(later) - done) / 1e6)
        else:
            missed.append(p)
    rescans = sum(1 for e in evs if e[2])
    return delays, missed, len(evs), rescans


def summary(name, changes, since):
    delays, missed, n, rescans = match(changes, since)
    d = sorted(delays)
    r = {"changes": len(changes), "missed": len(missed), "events": n, "rescans": rescans,
         "delay_p50_ms": round(d[len(d) // 2], 1) if d else None,
         "delay_p99_ms": round(d[min(len(d) - 1, int(len(d) * 0.99))], 1) if d else None,
         "delay_max_ms": round(d[-1], 1) if d else None, "missed_examples": [os.path.relpath(p, nb) for p in missed[:3]]}
    r["before_done"] = sum(1 for x in delays if x < 0)
    print(f"{name:<22}{r['changes']:>8}{r['missed']:>8}{r['events']:>9}{r['rescans']:>8}"
          f"{str(r['delay_p50_ms']):>10}{str(r['delay_p99_ms']):>10}{str(r['delay_max_ms']):>10}", flush=True)
    return r


p = subprocess.Popen([probe, notes, events_path], stdout=subprocess.DEVNULL, stderr=subprocess.PIPE, text=True)
import atexit
atexit.register(p.kill)
ready = p.stderr.readline().split()
assert ready and ready[0] == "ready", ready
res = {"os": platform.system(), "machine": platform.machine(), "ready_s": float(ready[1])}
files = sorted(os.path.join(d, f) for d, _, fs in os.walk(notes) for f in fs if f.endswith(".md"))
res["files"] = len(files)
time.sleep(2)
print(f"watching {len(files)} files on {res['os']} {res['machine']}, ready in {res['ready_s']} s")
print(f"{'scenario':<22}{'changes':>8}{'missed':>8}{'events':>9}{'rescans':>8}{'p50 ms':>10}{'p99 ms':>10}{'max ms':>10}")

# A. editor saves: 2 000 in 20 s, half in place, half to a temporary file renamed over
since, changes = now(), []
pool = [f for f in files if "/runs/" in f]
for k in range(2000):
    f = rng.choice(pool)
    start = now()
    text = open(f).read() + f"\nsaved {k}\n"
    if k % 2:
        open(f, "w").write(text)
    else:
        tmp = os.path.join(os.path.dirname(f), f".{os.path.basename(f)}.swp{k}")
        open(tmp, "w").write(text)
        os.replace(tmp, f)
    changes.append((f, start, now()))
    time.sleep(0.01)
time.sleep(SETTLE)
res["saves"] = summary("editor saves", changes, since)

# B. git checkout of a branch that differs in many files, and back; A's saves are committed
# first (no file changes on disk) so the checkout is allowed
subprocess.run(["git", "-C", nb, "-c", "user.name=bench", "-c", "user.email=bench@example.invalid",
                "commit", "-qam", "saves"], check=True)
time.sleep(SETTLE)
for name, branch in (("checkout other", "other"), ("checkout back", "main")):
    since = now()
    changed = subprocess.run(["git", "-C", nb, "diff", "--name-only", "HEAD", branch], capture_output=True, text=True,
                             check=True).stdout.split()
    t = time.perf_counter()
    subprocess.run(["git", "-C", nb, "checkout", "-q", branch], check=True)
    took = time.perf_counter() - t
    done = now()
    time.sleep(SETTLE)
    # every file of the checkout is done by `done`; measure from the moment the checkout ended
    r = summary(name, [(os.path.join(nb, c), since, since) for c in changed], since)
    delays, _, _, _ = match([(os.path.join(nb, c), since, since) for c in changed], since)
    r["checkout_s"] = round(took, 2)
    r["last_after_end_ms"] = round(max(delays) - (done - since) / 1e6, 1) if delays else None
    res[name.replace(" ", "_")] = r

# C. appends through one handle kept open: one every 100 ms for 10 s, then close
f = rng.choice(pool)
since, changes = now(), []
h = open(f, "a")
for k in range(100):
    h.write(f"appended {k}\n")
    h.flush()
    os.fsync(h.fileno())
    changes.append((f, None, now()))
    time.sleep(0.1)
before_close = now()
time.sleep(SETTLE)
h.close()
closed = now()
time.sleep(SETTLE)
evs = [e for e in events() if e[0] >= since and os.path.realpath(e[3]) == os.path.realpath(f)]
seen = sum(1 for i, (_, _, done) in enumerate(changes)
           if any(done <= e[0] < (changes[i + 1][2] if i + 1 < len(changes) else before_close) for e in evs))
after_close = [e for e in evs if e[0] >= closed]
res["appends"] = {"appends": len(changes), "seen_before_next": seen,
                  "events_while_open": sum(1 for e in evs if e[0] < closed),
                  "events_after_close": len(after_close),
                  "close_delay_ms": round((after_close[0][0] - closed) / 1e6, 1) if after_close else None}
print(f"appends to an open file: {seen} of {len(changes)} seen before the next append; "
      f"{res['appends']['events_while_open']} events while open, {len(after_close)} after the close")
p.terminate()
p.wait()
print("===RESULT===", json.dumps(res))
