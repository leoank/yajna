"""EXP-20261218-crmb4p: how fast each profile's binary is on the report's generated
100 k-page notebook: the first index build once, then validate, show and, through serve,
ranked search and a list of 80 k runs, medians of five.

usage: python3 -I speed.py <notebook> <label> <binary>
"""
import os, re, statistics, subprocess, sys, time, urllib.request

root, label, yajna = sys.argv[1], sys.argv[2], sys.argv[3]
env = dict(os.environ, YAJNA_AUTHOR="ank", YAJNA_CACHE=os.path.join(root, "..", "cache-" + label))
mid = sorted(os.listdir(f"{root}/notes/experiments"))[10000][:19]

def med(fn, reps=5):
    fn()
    out = []
    for _ in range(reps):
        t = time.perf_counter(); fn(); out.append(time.perf_counter() - t)
    return statistics.median(out)

def cli(*a):
    return lambda: subprocess.run([yajna, "--root", root, *a], env=env, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)

def report(op, s):
    print(f"{label}\t{op}\t{s:.4f}", flush=True)

t = time.perf_counter(); cli("index")()
report("cli index (first build)", time.perf_counter() - t)
report("cli validate", med(cli("validate")))
report("cli show <id>", med(cli("show", mid)))
srv = subprocess.Popen([yajna, "serve", "--root", root, "--port", "0"], env=env, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True)
base = next(m.group(1) for line in srv.stdout if (m := re.search(r"serving (http://\S+/)", line)))
get = lambda p: (lambda: urllib.request.urlopen(base + p, timeout=900).read())
try:
    get("api/info")()
    report("GET /api/search?q=kinase&order=rank", med(get("api/search?q=kinase&order=rank")))
    report("GET /api/pages?type=run", med(get("api/pages?type=run")))
finally:
    srv.terminate(); srv.wait()
