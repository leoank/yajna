"""Time yajna's operations on a generated notebook: CLI and `yajna serve`, warm and after one
page changed. Median of five after one warm-up (one try when an operation takes over 20 s).

usage: python3 -I measure.py <notebook dir> <label>
Prints one TSV line per operation: label, operation, median seconds, tries.
"""
import json, os, re, statistics, subprocess, sys, time, urllib.request

root, label = sys.argv[1], sys.argv[2]
env = dict(os.environ, YAJNA_AUTHOR="ank", YAJNA_CACHE=os.path.join(root, "..", "cache-" + label))
exps = sorted(f for f in os.listdir(f"{root}/notes/experiments"))
mid = exps[len(exps) // 2]
mid_id = mid[:19]
touch_path = f"{root}/notes/experiments/{exps[1]}"

def touch():
    with open(touch_path, "a") as f:
        f.write("\n")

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

def cli(*args):
    return lambda: subprocess.run(["yajna", "--root", root, *args] if args[0] not in ("validate",) else ["yajna", *args, "--root", root],
                                  env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

def report(op, r):
    print(f"{label}\t{op}\t{r[0]:.4f}\t{r[1]}", flush=True)

for op, args in [("cli tasks (reads every page)", ("tasks",)),
                 ("cli show <id> (index open, warm)", ("show", mid_id)),
                 ("cli validate", ("validate",))]:
    report(op, timed(cli(*args)))
report("cli show <id> after one page changed (index rebuild)", timed(cli("show", mid_id), before=touch))

# the server, as the app reaches it
t = time.perf_counter()
srv = subprocess.Popen(["yajna", "serve", "--root", root, "--port", "0"], env=env,
                       stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
base = None
for line in srv.stdout:
    m = re.search(r"serving (http://\S+/)", line)
    if m:
        base = m.group(1); break
report("serve start (eager site render)", (time.perf_counter() - t, 1))
def get(path):
    return lambda: urllib.request.urlopen(base + path, timeout=600).read()
try:
    for op, path in [("GET /api/info", "api/info"),
                     ("GET /api/pages/<id>", f"api/pages/{mid_id}"),
                     ("GET /api/notebook", "api/notebook"),
                     ("GET /api/log?limit=100", "api/log?limit=100"),
                     ("GET /api/search?q=kinase", "api/search?q=kinase"),
                     ("GET /api/tasks", "api/tasks"),
                     ("GET /api/inbox", "api/inbox")]:
        report(op, timed(get(path)))
    report("GET /api/pages/<id> after one page changed", timed(get(f"api/pages/{mid_id}"), before=touch))
finally:
    srv.terminate(); srv.wait()
