"""EXP-20261217-cj6z69, RUN B: what a phase review costs on a long history, as the acceptance
asks: the CLI's inbox, phase log and review diff, then `yajna serve` keeping the notebook:
the inbox, the review, the overview and the phase's page, warm and after one page changed.
Median of five after one warm-up (one try over 20 s); the git processes of one CLI inbox
counted through a wrapper first on PATH. Extends RUN-20261216-c0e34y's measure.py.

usage: python3 -I measure.py <notebook dir> <label>   (YAJNA_BIN: the binary to time)
"""
import os, re, shutil, statistics, subprocess, sys, tempfile, time, urllib.request

root, label = sys.argv[1], sys.argv[2]
yajna = os.environ.get("YAJNA_BIN", "yajna")
env = dict(os.environ, YAJNA_AUTHOR="ank")
pid = os.listdir(f"{root}/notes/phases")[0][:19]
rid = os.listdir(f"{root}/notes/reviews")[0][:19]
logs = [os.path.join(d, f) for d, _, fs in os.walk(f"{root}/notes/log") for f in fs if f.endswith(".md")]
n = [0]

def touch():
    # one page edited: a line appended to the day's log, a different one each time
    n[0] += 1
    with open(logs[0], "a") as f:
        f.write(f"- 23:59 edit {n[0]} of [[{pid}]]\n")

def timed(fn, before=None, reps=5):
    if before: before()
    t = time.perf_counter(); fn(); first = time.perf_counter() - t
    if first > 20:
        return first, 1
    out = []
    for _ in range(reps):
        if before: before()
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
    run(yajna, "review", "inbox", e=dict(env, PATH=shim + ":" + env["PATH"]))()
    c = sum(1 for _ in open(calls)) if os.path.exists(calls) else 0
    shutil.rmtree(shim)
    return c

report("cli review inbox", timed(run(yajna, "review", "inbox")))
report("cli phase log", timed(run(yajna, "phase", "log", pid)))
report("cli review show --diff", timed(run(yajna, "review", "show", rid, "--diff")))
report("cli review inbox after one page changed", timed(run(yajna, "review", "inbox"), before=touch))
print(f"{label}\tgit processes per cli inbox (warm)\t{git_count()}\t1", flush=True)

srv = subprocess.Popen([yajna, "serve", "--root", root, "--port", "0"], cwd=root, env=env,
                       stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
base = None
for line in srv.stdout:
    m = re.search(r"serving (http://\S+/)", line)
    if m:
        base = m.group(1); break
def get(path):
    return lambda: urllib.request.urlopen(base + path, timeout=900).read()
try:
    t = time.perf_counter(); get("api/inbox")()
    report("serve first inbox (first walk, git cache cold)", (time.perf_counter() - t, 1))
    for op, path in [("GET /api/inbox", "api/inbox"),
                     ("GET /api/reviews/<id>", f"api/reviews/{rid}"),
                     ("GET /api/reviews", "api/reviews"),
                     ("GET /api/notebook", "api/notebook"),
                     ("GET /api/pages/<phase>", f"api/pages/{pid}"),
                     ("GET /api/log", "api/log")]:
        report(op, timed(get(path)))
    for op, path in [("GET /api/inbox after one page changed", "api/inbox"),
                     ("GET /api/reviews/<id> after one page changed", f"api/reviews/{rid}"),
                     ("GET /api/pages/<phase> after one page changed", f"api/pages/{pid}")]:
        report(op, timed(get(path), before=touch))
finally:
    srv.terminate(); srv.wait()
