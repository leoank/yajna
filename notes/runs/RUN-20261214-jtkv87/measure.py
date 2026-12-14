"""Time a node's answers at a base URL (EXP-20261214-g3c206): through a hub
(http://<hub>/m/<node>) or straight at a node's port. Standard library only.

  python3 -I measure.py --base URL --token-file FILE [--label NAME] [--n 20]

Prints one line per measurement and a ===RESULT=== line."""
import argparse, json, statistics, threading, time, urllib.request

ap = argparse.ArgumentParser()
ap.add_argument("--base", required=True)
ap.add_argument("--token-file", required=True)
ap.add_argument("--label", default="")
ap.add_argument("--n", type=int, default=20)
o = ap.parse_args()
token = open(o.token_file).read().split()[0]
H = {"Authorization": f"Bearer {token}", "X-Yajna-Token": token}

def get(path, stream=None):
    req = urllib.request.Request(o.base.rstrip("/") + path, headers=H)
    t0 = time.perf_counter()
    with urllib.request.urlopen(req, timeout=60) as r:
        if stream:
            return stream(r, t0)
        body = r.read()
    return time.perf_counter() - t0, len(body)

ms = lambda s: round(1000 * s, 1)
summ = lambda xs: {"median": ms(statistics.median(xs)), "p90": ms(sorted(xs)[int(0.9 * (len(xs) - 1))]), "max": ms(max(xs))}

get("/api/info")  # warm: the connection, the hub's link
small = [get("/api/info")[0] for _ in range(o.n)]
print("small GET", summ(small))

def ticks(r, t0):
    times = []
    for line in r:
        if line.startswith(b"data:"):
            times.append(time.perf_counter() - t0)
    return times
first, gaps = [], []
for _ in range(5):
    t = get("/api/hub/tick?n=10&ms=200", stream=ticks)
    first.append(t[0])
    gaps += [b - a for a, b in zip(t, t[1:])]
print("SSE first event", summ(first), "gaps", summ(gaps))

big, during = [], []
for _ in range(5):
    box = {}
    def side():
        time.sleep(0.05)
        box["t"] = get("/api/info")[0]
    th = threading.Thread(target=side); th.start()
    t, n = get("/api/hub/bytes?n=1048576")
    th.join()
    big.append(n / t / 1e6)
    during.append(box["t"])
print("1 MB", [round(x, 2) for x in big], "MB/s; small GET during it", summ(during))

print("===RESULT===", json.dumps({
    "label": o.label, "small_ms": summ(small), "sse_first_ms": summ(first), "sse_gap_ms": summ(gaps),
    "mb_s_median": round(statistics.median(big), 2), "small_during_big_ms": summ(during),
}))
