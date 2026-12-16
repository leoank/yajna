"""Time what a phase review costs on a long history: the inbox (CLI and server), the review's
diff, and the git commands under them. Median of five after one warm-up (one try over 20 s).
Also counts the git processes one inbox starts, through a wrapper first on PATH.

usage: python3 -I measure.py <notebook dir> <label>
"""
import os, re, statistics, subprocess, sys, time, urllib.request, tempfile, shutil

root, label = sys.argv[1], sys.argv[2]
env = dict(os.environ, YAJNA_AUTHOR="ank", YAJNA_CACHE=os.path.join(root, "..", "cache-" + label))
pid = [f for f in os.listdir(f"{root}/notes/phases")][0][:19]
rid = [f for f in os.listdir(f"{root}/notes/reviews")][0][:19]
page = "notes/phases/" + os.listdir(f"{root}/notes/phases")[0]
since = subprocess.run(["git", "-C", root, "log", "-1", "--format=%H", "--", page], capture_output=True, text=True).stdout  # newest; since is read below
since = re.search(r"^since: *(\S+)", open(f"{root}/{page}").read(), re.M).group(1)

def timed(fn, reps=5):
    t = time.perf_counter(); fn(); first = time.perf_counter() - t
    if first > 20:
        return first, 1
    out = []
    for _ in range(reps):
        t = time.perf_counter(); fn(); out.append(time.perf_counter() - t)
    return statistics.median(out), reps

def run(*cmd, e=None):
    return lambda: subprocess.run(list(cmd), cwd=root, env=e or env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

def report(op, r):
    print(f"{label}\t{op}\t{r[0]:.4f}\t{r[1]}", flush=True)

def git_count():
    shim = tempfile.mkdtemp()
    real = shutil.which("git")
    calls = os.path.join(shim, "calls")
    with open(os.path.join(shim, "git"), "w") as f:
        f.write(f'#!/bin/sh\necho "$3" >> {calls}\nexec {real} "$@"\n')
    os.chmod(os.path.join(shim, "git"), 0o755)
    e = dict(env, PATH=shim + ":" + env["PATH"])
    run("yajna", "review", "inbox", e=e)()
    n = sum(1 for _ in open(calls)) if os.path.exists(calls) else 0
    shutil.rmtree(shim)
    return n

def measure(tag):
    report(f"git rev-list --topo-order HEAD{tag}", timed(run("git", "rev-list", "--topo-order", "HEAD")))
    report(f"git log -- <phase page> since..HEAD{tag}", timed(run("git", "log", "--no-merges", "--format=%H", f"{since}..HEAD", "--", page)))
    report(f"git log -- <phase page> whole history{tag}", timed(run("git", "log", "--no-merges", "--format=%H", "HEAD", "--", page)))
    report(f"cli review inbox{tag}", timed(run("yajna", "review", "inbox")))
    report(f"cli phase log{tag}", timed(run("yajna", "phase", "log", pid)))
    report(f"cli review show --diff{tag}", timed(run("yajna", "review", "show", rid, "--diff")))
    print(f"{label}\tgit processes per inbox{tag}\t{git_count()}\t1", flush=True)

measure("")
t = time.perf_counter()
subprocess.run(["git", "-C", root, "commit-graph", "write", "--reachable", "--changed-paths"], check=True, capture_output=True)
report("git commit-graph write --changed-paths", (time.perf_counter() - t, 1))
measure(" (commit-graph)")

srv = subprocess.Popen(["yajna", "serve", "--root", root, "--port", "0"], env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
base = None
for line in srv.stdout:
    m = re.search(r"serving (http://\S+/)", line)
    if m:
        base = m.group(1); break
try:
    for op, path in [("GET /api/inbox (commit-graph)", "api/inbox"), (f"GET /api/reviews/<id> (commit-graph)", f"api/reviews/{rid}")]:
        report(op, timed(lambda: urllib.request.urlopen(base + path, timeout=900).read()))
finally:
    srv.terminate(); srv.wait()
