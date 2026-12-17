"""EXP-20261217-cj6z69, RUN C: the node's home across this machine's notebooks, warm. Starts
`yajna node run` on a socket and a free port in <dir>, reads its token from its state, and
times /api/home and /api/home/waiting: median of five after one warm-up; the first request
(every notebook's first walk) once. The real notebooks are only read.

usage: python3 -I measure.py <dir>   (YAJNA_BIN, XDG_STATE_HOME, YAJNA_CACHE from run.sh)
"""
import os, re, statistics, subprocess, sys, time, urllib.request

d = sys.argv[1]
yajna = os.environ.get("YAJNA_BIN", "yajna")
node = subprocess.Popen([yajna, "node", "run", "--socket", f"{d}/node.sock", "--port", "0"],
                        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
addr, served = None, []
for line in node.stdout:
    m = re.match(r"notebook: (\S+) -> (.+)$", line.strip())
    if m:
        served.append(m.group(1))
    m = re.search(r"node on (http://[^/\s]+)/", line)
    if m:
        addr = m.group(1); break
token = open(os.path.join(os.environ["XDG_STATE_HOME"], "yajna", "node.token")).read().strip()
print(f"node\tnotebooks served\t{len(served)}\t{' '.join(served)}", flush=True)

def get(path):
    req = urllib.request.Request(addr + path, headers={"Cookie": f"yajna_node={token}"})
    return lambda: urllib.request.urlopen(req, timeout=900).read()

def timed(fn, reps=5):
    fn()
    out = []
    for _ in range(reps):
        t = time.perf_counter(); fn(); out.append(time.perf_counter() - t)
    return statistics.median(out), reps

try:
    t = time.perf_counter(); get("/api/home")()
    print(f"node\tfirst GET /api/home (every notebook's first walk)\t{time.perf_counter() - t:.4f}\t1", flush=True)
    for op, path in [("GET /api/home/waiting", "/api/home/waiting"), ("GET /api/home", "/api/home")]:
        r = timed(get(path))
        print(f"node\t{op}\t{r[0]:.4f}\t{r[1]}", flush=True)
finally:
    node.terminate(); node.wait()
