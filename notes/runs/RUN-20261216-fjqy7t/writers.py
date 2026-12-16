"""Two writers on one index (D1): a node updater, three CLI commands and two readers on one
SQLite file in WAL while two editors change the files, then the manifest checked against the
true blob ID of every file.

usage: python3 -I writers.py <notebook> <db> <rule|no_racy|no_txn_stat|control> <seconds>
The rule arm stats, reads and stats again, stats a third time inside the write transaction,
and marks entries racy whose mtime is within SLACK of the moment they are written; the
control arm reads, then stats once, and marks nothing; the other two arms are the rule
without its racy mark or without its third stat. Prints one ===RESULT=== line.
"""
import hashlib, json, multiprocessing as mp, os, random, sqlite3, statistics, sys, time

SLACK_NS = 1_000_000_000  # the coarsest mtime the rule allows for: 1 s
WORKSET = 500

DDL = """
PRAGMA journal_mode=WAL;
CREATE TABLE page(rid INTEGER PRIMARY KEY, hash TEXT UNIQUE NOT NULL, type TEXT, title TEXT, open INTEGER NOT NULL);
CREATE TABLE manifest(path TEXT PRIMARY KEY, rid INTEGER NOT NULL, size INTEGER NOT NULL,
  mtime INTEGER NOT NULL, racy INTEGER NOT NULL) WITHOUT ROWID;
CREATE INDEX manifest_rid ON manifest(rid);
CREATE TABLE wt_count(type TEXT PRIMARY KEY, n INTEGER NOT NULL) WITHOUT ROWID;
"""


def blob(b):
    return hashlib.sha1(b"blob %d\0" % len(b) + b).hexdigest()


def connect(dbp):
    c = sqlite3.connect(dbp, timeout=5, isolation_level=None)
    c.execute("PRAGMA busy_timeout=5000")
    c.execute("PRAGMA synchronous=NORMAL")
    return c


def facts(b):
    text = b.decode(errors="replace")
    t, title = "", ""
    for line in text.split("\n---\n", 1)[0].splitlines():
        if line.startswith("type:"):
            t = line[5:].split("#")[0].strip()
        elif line.startswith("title:"):
            title = line[6:].strip()
    return t, title, text.count("- [ ] ")


def scan(vault):
    out = {}
    for d, _, fs in os.walk(vault):
        for f in fs:
            if f.endswith(".md"):
                p = os.path.join(d, f)
                try:
                    st = os.stat(p)
                except FileNotFoundError:
                    continue
                out[os.path.relpath(p, vault)] = (st.st_size, st.st_mtime_ns)
    return out


def stat(p):
    st = os.stat(p)
    return (st.st_size, st.st_mtime_ns)


def put(c, h, b):
    r = c.execute("SELECT rid FROM page WHERE hash=?", (h,)).fetchone()
    if r:
        return r[0]
    t, title, opn = facts(b)
    return c.execute("INSERT INTO page(hash,type,title,open) VALUES(?,?,?,?)", (h, t, title, opn)).lastrowid


def count(c, rid, d):
    t = c.execute("SELECT coalesce(type,'') FROM page WHERE rid=?", (rid,)).fetchone()[0]
    c.execute("INSERT INTO wt_count VALUES(?,?) ON CONFLICT DO UPDATE SET n=n+excluded.n", (t, d))


def collect(c, rid):
    if not c.execute("SELECT 1 FROM manifest WHERE rid=? LIMIT 1", (rid,)).fetchone():
        c.execute("DELETE FROM page WHERE rid=?", (rid,))


def one_pass(c, vault, arm, st):
    """Bring the index up to date with the files: the code every updater shares."""
    rule = arm != "control"
    txn_stat = rule and arm != "no_txn_stat"
    use_racy = rule and arm != "no_racy"
    rows = {p: (s, m, r, y) for p, s, m, r, y in c.execute("SELECT path,size,mtime,rid,racy FROM manifest")}
    disk = scan(vault)
    todo = [p for p, s in disk.items() if p not in rows or rows[p][:2] != s or rows[p][3]]
    gone = [p for p in rows if p not in disk]
    reads = []
    for p in todo:
        full = os.path.join(vault, p)
        try:
            if rule:
                s1 = stat(full)
                b = open(full, "rb").read()
                if stat(full) != s1:
                    st["unsettled"] += 1
                    continue
            else:
                b = open(full, "rb").read()
                s1 = stat(full)
        except FileNotFoundError:
            continue
        reads.append((p, s1, b))
    if not reads and not gone:
        return
    t = time.perf_counter()
    c.execute("BEGIN IMMEDIATE")
    st["lock_wait"].append((time.perf_counter() - t) * 1000)
    now = time.time_ns()
    for p, s1, b in reads:
        if txn_stat:
            try:
                if stat(os.path.join(vault, p)) != s1:
                    st["changed_in_txn"] += 1
                    continue
            except FileNotFoundError:
                continue
        cur = c.execute("SELECT rid FROM manifest WHERE path=?", (p,)).fetchone()
        rid = put(c, blob(b), b)
        racy = int(use_racy and s1[1] >= now - SLACK_NS)
        c.execute("INSERT INTO manifest VALUES(?,?,?,?,?) ON CONFLICT DO UPDATE SET rid=excluded.rid,"
                  " size=excluded.size, mtime=excluded.mtime, racy=excluded.racy", (p, rid, s1[0], s1[1], racy))
        if cur:
            count(c, cur[0], -1)
        count(c, rid, 1)
        if cur and cur[0] != rid:
            collect(c, cur[0])
        st["applied"] += 1
    for p in gone:
        if rule and os.path.exists(os.path.join(vault, p)):
            continue
        cur = c.execute("SELECT rid FROM manifest WHERE path=?", (p,)).fetchone()
        if cur:
            c.execute("DELETE FROM manifest WHERE path=?", (p,))
            count(c, cur[0], -1)
            collect(c, cur[0])
    c.execute("COMMIT")
    st["txn_ms"].append((time.perf_counter() - t) * 1000)


def read_once(c, rng, st):
    t = time.perf_counter()
    try:
        c.execute("BEGIN")
        kept = c.execute("SELECT coalesce(sum(n),0) FROM wt_count").fetchone()[0]
        real = c.execute("SELECT count(*) FROM manifest").fetchone()[0]
        c.execute("SELECT m.path, p.title, p.open FROM manifest m JOIN page p ON p.rid=m.rid"
                  " WHERE m.path >= ? ORDER BY m.path LIMIT 1", (f"runs/RUN-2020{rng.randrange(10)}",)).fetchall()
        c.execute("SELECT type, n FROM wt_count").fetchall()
        c.execute("COMMIT")
        if kept != real:
            st["torn"] += 1
    except sqlite3.Error as e:
        st["errors"] += 1
        st["error_kinds"].add(str(e))
        try:
            c.execute("ROLLBACK")
        except sqlite3.Error:
            pass
    st["read_ms"].append((time.perf_counter() - t) * 1000)


def new_stats():
    return {"lock_wait": [], "txn_ms": [], "read_ms": [], "applied": 0, "passes": 0, "errors": 0,
            "error_kinds": set(), "torn": 0, "unsettled": 0, "changed_in_txn": 0}


def updater(role, cfg, stop, q):
    rng = random.Random(f"{cfg['seed']}-{role}")
    c = connect(cfg["db"])
    st = new_stats()
    while not stop.is_set():
        try:
            one_pass(c, cfg["vault"], cfg["arm"], st)
            st["passes"] += 1
        except sqlite3.Error as e:
            st["errors"] += 1
            st["error_kinds"].add(str(e))
            try:
                c.execute("ROLLBACK")
            except sqlite3.Error:
                pass
        if role.startswith("cli"):
            read_once(c, rng, st)
            time.sleep(rng.uniform(0, 0.2))
        else:
            time.sleep(0.05)
    st["error_kinds"] = sorted(st["error_kinds"])
    q.put((role, st))


def reader(role, cfg, stop, q):
    rng = random.Random(f"{cfg['seed']}-{role}")
    c = connect(cfg["db"])
    st = new_stats()
    while not stop.is_set():
        read_once(c, rng, st)
    st["error_kinds"] = sorted(st["error_kinds"])
    q.put((role, st))


def editor(role, cfg, stop, q):
    rng = random.Random(f"{cfg['seed']}-{role}")
    vault, files = cfg["vault"], list(cfg["workset"])
    ops = {"rewrite": 0, "append": 0, "same_tick": 0, "create": 0, "delete": 0}
    k = 0

    def text(n):
        words = "cell sample buffer assay gradient column kinase lysate signal noise".split()
        body = " ".join(rng.choice(words) for _ in range(n))
        tasks = "".join(f"- [ ] task {i}\n" for i in range(rng.randrange(3)))
        return f"---\ntype: run\ntitle: edited by {role} {k}\n---\n\n{body}\n{tasks}"

    while not stop.is_set():
        k += 1
        op = rng.choices(list(ops), weights=[40, 20, 20, 10, 10])[0]
        p = os.path.join(vault, rng.choice(files))
        try:
            if op == "rewrite":
                open(p, "w").write(text(rng.randrange(20, 400)))
            elif op == "append":
                with open(p, "a") as f:
                    f.write(f"\nappended {role} {k}\n")
            elif op == "same_tick":
                a = text(200)
                open(p, "w").write(a)
                t = os.stat(p).st_mtime_ns
                time.sleep(rng.uniform(0, 0.02))
                b = a.replace("edited by", "EDITED BY", 1)  # same size, other bytes
                open(p, "w").write(b)
                os.utime(p, ns=(t, t))
            elif op == "create":
                rel = f"runs/RUN-20991231-{role}{k:06d}.md"
                files.append(rel)
                open(os.path.join(vault, rel), "w").write(text(100))
            elif op == "delete":
                os.remove(p)
        except FileNotFoundError:
            pass
        ops[op] += 1
        time.sleep(rng.uniform(0.002, 0.01))
    q.put((role, {"ops": ops}))


def main():
    nb, dbp, arm, secs = sys.argv[1], sys.argv[2], sys.argv[3], float(sys.argv[4])
    vault = os.path.join(nb, "notes")
    rng = random.Random(23)
    runs = sorted(p for p in scan(vault) if p.startswith("runs/"))
    cfg = {"db": dbp, "vault": vault, "arm": arm, "seed": 23, "workset": rng.sample(runs, WORKSET)}
    c = connect(dbp)
    c.executescript(DDL)
    t = time.perf_counter()
    boot = new_stats()
    one_pass(c, vault, arm, boot)
    print(f"[{arm}] indexed {boot['applied']} files in {time.perf_counter() - t:.1f} s")

    q = mp.Queue()
    stop_edit, stop_all = mp.Event(), mp.Event()
    eds = [mp.Process(target=editor, args=(f"ed{i}", cfg, stop_edit, q)) for i in range(2)]
    ups = [mp.Process(target=updater, args=("node", cfg, stop_all, q))]
    ups += [mp.Process(target=updater, args=(f"cli{i}", cfg, stop_all, q)) for i in range(3)]
    ups += [mp.Process(target=reader, args=(f"reader{i}", cfg, stop_all, q)) for i in range(2)]
    for p in eds + ups:
        p.start()
    wal, end = [], time.time() + secs
    while time.time() < end:
        try:
            wal.append(os.path.getsize(dbp + "-wal"))
        except FileNotFoundError:
            pass
        time.sleep(0.2)
    stop_edit.set()
    time.sleep(3)  # every updater passes again, after every racy entry's slack has run out
    stop_all.set()
    got = dict(q.get() for _ in eds + ups)
    for p in eds + ups:
        p.join()

    truth = {}
    for rel in scan(vault):
        truth[rel] = blob(open(os.path.join(vault, rel), "rb").read())
    have = {p: h for p, h in c.execute("SELECT m.path, p.hash FROM manifest m JOIN page p ON p.rid=m.rid")}
    wrong = sorted(p for p in truth if p in have and have[p] != truth[p])
    missing = sorted(p for p in truth if p not in have)
    extra = sorted(p for p in have if p not in truth)
    kept = dict(c.execute("SELECT type, n FROM wt_count WHERE n<>0"))
    real = dict(c.execute("SELECT coalesce(p.type,''), count(*) FROM manifest m JOIN page p ON p.rid=m.rid GROUP BY 1"))
    orphans = c.execute("SELECT count(*) FROM page WHERE rid NOT IN (SELECT rid FROM manifest)").fetchone()[0]

    def pct(xs, f):
        xs = sorted(xs)
        return round(xs[min(len(xs) - 1, int(len(xs) * f))], 2) if xs else None

    every = [s for r, s in got.items() if not r.startswith("ed")]
    reads = [x for s in every for x in s["read_ms"]]
    waits = [x for s in every for x in s["lock_wait"]]
    txns = [x for s in every for x in s["txn_ms"]]
    res = {
        "arm": arm, "seconds": secs,
        "edits": {k: sum(got[e]["ops"][k] for e in ("ed0", "ed1")) for k in got["ed0"]["ops"]},
        "lost": len(wrong) + len(missing) + len(extra), "wrong_hash": len(wrong), "missing": len(missing), "extra": len(extra),
        "counts_equal": kept == real, "orphan_pages": orphans,
        "reader_errors": sum(s["errors"] for s in every), "error_kinds": sorted({k for s in every for k in s["error_kinds"]}),
        "torn_reads": sum(s["torn"] for s in every),
        "reads": len(reads), "read_p50_ms": pct(reads, 0.5), "read_p99_ms": pct(reads, 0.99), "read_max_ms": pct(reads, 1),
        "write_txns": len(txns), "lock_wait_p99_ms": pct(waits, 0.99), "lock_wait_max_ms": pct(waits, 1),
        "txn_p99_ms": pct(txns, 0.99), "txn_max_ms": pct(txns, 1),
        "passes": {r: s["passes"] for r, s in got.items() if r.startswith(("node", "cli"))},
        "applied": sum(s["applied"] for s in every),
        "unsettled_reads": sum(s["unsettled"] for s in every), "changed_in_txn": sum(s["changed_in_txn"] for s in every),
        "wal_max_mb": round(max(wal, default=0) / 1e6, 1),
        "examples_wrong": wrong[:3],
    }
    for k, v in res.items():
        print(f"[{arm}] {k}: {v}")
    print("===RESULT===", json.dumps(res))


if __name__ == "__main__":
    main()
