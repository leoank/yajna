"""EXP-20261217-cj6z69: time yajna on a generated notebook as the acceptance asks: the CLI's
query commands, then `yajna serve` keeping the notebook (ADR-0055), every screen's endpoint
warm and the first request after one page changed. Median of five after one warm-up (one
try when an operation takes over 20 s). Extends RUN-20261216-c0e283's measure.py.

usage: python3 -I measure.py <notebook dir> <label>   (YAJNA_BIN: the binary to time)
Prints one TSV line per operation: label, operation, median seconds, tries.
"""
import os, re, statistics, subprocess, sys, time, urllib.request

root, label = sys.argv[1], sys.argv[2]
yajna = os.environ.get("YAJNA_BIN", "yajna")
env = dict(os.environ, YAJNA_AUTHOR="ank", YAJNA_CACHE=os.path.join(root, "..", "cache-" + label))
exps = sorted(f for f in os.listdir(f"{root}/notes/experiments"))
mid, edited = exps[len(exps) // 2], exps[1]
mid_id, edited_id = mid[:19], edited[:19]
runs = sorted(f for f in os.listdir(f"{root}/notes/runs") if f.endswith(".md"))
n = [0]

def touch():
    # one page edited: a line appended, a different one each time
    n[0] += 1
    with open(f"{root}/notes/experiments/{edited}", "a") as f:
        f.write(f"\nedit {n[0]}\n")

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
    return lambda: subprocess.run([yajna, "--root", root, *args], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

def report(op, r):
    print(f"{label}\t{op}\t{r[0]:.4f}\t{r[1]}", flush=True)

t = time.perf_counter(); cli("index")()
report("cli index (first build)", (time.perf_counter() - t, 1))
for op, args in [("cli show <id>", ("show", mid_id)),
                 ("cli timeline <id>", ("timeline", mid_id)),
                 ("cli tree PRJ-0001", ("tree", "PRJ-0001")),
                 ("cli runs <exp>", ("runs", mid_id)),
                 ("cli tasks", ("tasks",)),
                 ("cli validate", ("validate",))]:
    report(op, timed(cli(*args)))
report("cli show <id> after one page changed", timed(cli("show", edited_id), before=touch))

t = time.perf_counter()
srv = subprocess.Popen([yajna, "serve", "--root", root, "--port", "0"], env=env,
                       stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
base = None
for line in srv.stdout:
    m = re.search(r"serving (http://\S+/)", line)
    if m:
        base = m.group(1); break
report("serve start (listening)", (time.perf_counter() - t, 1))
def get(path):
    return lambda: urllib.request.urlopen(base + path, timeout=900).read()
try:
    t = time.perf_counter(); get("api/info")(); get(f"api/pages/{mid_id}")()
    report("serve first page (waits for the first walk)", (time.perf_counter() - t, 1))
    for op, path in [("GET /api/notebook", "api/notebook"),
                     ("GET /api/pages/<id>", f"api/pages/{mid_id}"),
                     ("GET /<id>.html", f"{mid_id}.html"),
                     ("GET /api/pages?type=run", "api/pages?type=run"),
                     ("GET /api/pages?type=experiment&project=PRJ-0001", "api/pages?type=experiment&project=PRJ-0001"),
                     ("GET /api/log", "api/log"),
                     ("GET /api/search?q=kinase", "api/search?q=kinase"),
                     ("GET /api/search?q=kinase&order=rank", "api/search?q=kinase&order=rank"),
                     ("GET /api/search?in=log&q=kinase", "api/search?in=log&q=kinase"),
                     ("GET /api/tasks", "api/tasks"),
                     ("GET /api/reviews", "api/reviews"),
                     ("GET /api/inbox", "api/inbox"),
                     ("GET /index.html", "index.html")]:
        report(op, timed(get(path)))
    for op, path in [("GET /api/pages/<edited> after one page changed", f"api/pages/{edited_id}"),
                     ("GET /api/notebook after one page changed", "api/notebook"),
                     ("GET /<edited>.html after one page changed", f"{edited_id}.html")]:
        report(op, timed(get(path), before=touch))
finally:
    srv.terminate(); srv.wait()
