"""D2's fallback for the readers RUN-20261216-fbt1h7 found over budget, on its database:
counts kept per worktree and updated with each manifest change, search with the project
inside FTS5 or in newest-first order, and project membership asked per page, not for all.

usage: python3 -I fallback.py <join.db>
Seeded (13). Prints a table and one ===RESULT=== line.
"""
import json, random, re, sqlite3, statistics, sys, time

dbp = sys.argv[1]
rng = random.Random(13)
WTS, PROJECTS, REPS = 7, 7, 30
ID = re.compile(r"\[\[([A-Z]{3}-[0-9a-z-]+)")
db = sqlite3.connect(dbp, isolation_level=None)


def timed(fn):
    t = time.perf_counter()
    r = fn()
    return (time.perf_counter() - t) * 1000, r


# --- maintained tables ---------------------------------------------------------------------
build = {}
build["counts"], _ = timed(lambda: db.executescript("""
BEGIN;
CREATE TABLE wt_count(wt INTEGER, type TEXT, project TEXT, status TEXT, n INTEGER,
  PRIMARY KEY(wt, type, project, status)) WITHOUT ROWID;
INSERT INTO wt_count SELECT m.wt, coalesce(p.type,''), coalesce(p.project,''), coalesce(p.status,''), count(*)
  FROM manifest m JOIN page p ON p.rid=m.rid GROUP BY 1,2,3,4;
CREATE TABLE page_open(rid INTEGER PRIMARY KEY, n INTEGER NOT NULL);
INSERT INTO page_open SELECT rid, count(*) FROM task WHERE done=0 GROUP BY rid;
CREATE TABLE wt_open(wt INTEGER PRIMARY KEY, n INTEGER NOT NULL);
INSERT INTO wt_open SELECT m.wt, sum(o.n) FROM manifest m JOIN page_open o ON o.rid=m.rid GROUP BY m.wt;
COMMIT;"""))
build["fts_project"], _ = timed(lambda: db.executescript("""
BEGIN;
CREATE VIRTUAL TABLE fts2 USING fts5(title, body, project, content='', contentless_delete=1);
INSERT INTO fts2(rowid, title, body, project) SELECT rid, coalesce(title,''), body, coalesce(project,'') FROM page;
COMMIT;"""))
db.execute("ANALYZE")


def facts(rid):
    return db.execute("SELECT coalesce(type,''), coalesce(project,''), coalesce(status,''),"
                      " coalesce((SELECT n FROM page_open WHERE rid=?1),0) FROM page WHERE rid=?1", (rid,)).fetchone()


def bump(wt, f, d):
    t, p, s, o = f
    db.execute("INSERT INTO wt_count VALUES(?,?,?,?,?) ON CONFLICT DO UPDATE SET n=n+excluded.n", (wt, t, p, s, d))
    db.execute("UPDATE wt_open SET n=n+? WHERE wt=?", (d * o, wt))


# --- readers -------------------------------------------------------------------------------
log_ids = [r[0] for r in db.execute("SELECT DISTINCT p.rid FROM page p WHERE p.type='log'")]


def q_overview(c, wt):
    c.execute("SELECT type, sum(n) FROM wt_count WHERE wt=? GROUP BY type", (wt,)).fetchall()
    c.execute("SELECT n FROM wt_open WHERE wt=?", (wt,)).fetchall()
    c.execute("SELECT e.date,e.time,e.text FROM log_entry e JOIN manifest m ON m.rid=e.rid AND m.wt=?"
              " ORDER BY e.date DESC, e.time DESC LIMIT 12", (wt,)).fetchall()
    return c.execute("SELECT project, status, n FROM wt_count WHERE wt=? AND type='experiment'", (wt,)).fetchall()


def search(term, how):
    def q(c, wt):
        prj = f"PRJ-{rng.randrange(PROJECTS) + 1:04d}"
        if how == "fts_project":
            return c.execute("SELECT p.id FROM fts2 JOIN page p ON p.rid=fts2.rowid JOIN manifest m ON m.rid=p.rid AND m.wt=?"
                             " WHERE fts2 MATCH ? ORDER BY fts2.rank LIMIT 20",
                             (wt, f'project:"{prj}" AND ({term})')).fetchall()
        if how == "newest":
            return c.execute("SELECT p.id FROM fts JOIN page p ON p.rid=fts.rowid JOIN manifest m ON m.rid=p.rid AND m.wt=?"
                             " WHERE fts MATCH ? AND p.project=? ORDER BY fts.rowid DESC LIMIT 20",
                             (wt, term, prj)).fetchall()
    return q


def owner(c, wt, rid):
    rows = c.execute("SELECT DISTINCT t.project FROM link l JOIN page t ON t.id=l.dst"
                     " JOIN manifest m ON m.rid=t.rid AND m.wt=? WHERE l.rid=? AND t.project IS NOT NULL",
                     (wt, rid)).fetchall()
    return rows[0][0] if len(rows) == 1 else None


def q_membership_one(c, wt):
    return owner(c, wt, rng.choice(log_ids))


def q_log_scoped(c, wt):
    """50 log lines that name a page of one project, newest first, read in pages of 200."""
    prj = f"PRJ-{rng.randrange(PROJECTS) + 1:04d}"
    found, off, cache = [], 0, {}
    while len(found) < 50:
        rows = c.execute("SELECT e.date,e.time,e.text FROM log_entry e JOIN manifest m ON m.rid=e.rid AND m.wt=?"
                         " ORDER BY e.date DESC, e.time DESC LIMIT 200 OFFSET ?", (wt, off)).fetchall()
        if not rows:
            break
        off += len(rows)
        for r in rows:
            for i in ID.findall(r[2]):
                if i not in cache:
                    x = c.execute("SELECT p.project FROM page p JOIN manifest m ON m.rid=p.rid AND m.wt=? WHERE p.id=?",
                                  (wt, i)).fetchone()
                    cache[i] = x and x[0]
                if cache[i] == prj:
                    found.append(r)
                    break
    return len(found)


READERS = [
    ("overview_maintained", q_overview, 50),
    ("search_common_fts_project", search("kinase", "fts_project"), 50),
    ("search_two_fts_project", search("kinase lysate", "fts_project"), 50),
    ("search_common_newest", search("kinase", "newest"), 50),
    ("search_two_newest", search("kinase lysate", "newest"), 50),
    ("membership_one", q_membership_one, 5),
    ("log_scoped", q_log_scoped, 20),
]
results = {}
for name, fn, budget in READERS:
    firsts, rest = [], []
    for wt in range(WTS):
        c = sqlite3.connect(dbp)
        for k in range(REPS + 1):
            ms, _ = timed(lambda: fn(c, wt))
            (firsts if k == 0 else rest).append(ms)
        c.close()
    rest.sort()
    results[name] = {"first_max": max(firsts), "median": statistics.median(rest),
                     "p95": rest[int(len(rest) * 0.95)], "budget": budget}

# --- replace, keeping the counts and the FTS row; every second one in a path just replaced,
# so the first replace's hash is collected
paths = [r[0] for r in db.execute("SELECT path FROM manifest WHERE wt=0 AND path LIKE 'notes/runs/%'")]
reps, collected, first = [], 0, None
for k in range(50):
    if k % 2 == 0:
        wt, p = rng.randrange(WTS), rng.choice(paths)
    old = db.execute("SELECT m.rid, p.hash, p.title, p.body, p.meta FROM manifest m JOIN page p ON p.rid=m.rid"
                     " WHERE m.wt=? AND m.path=?", (wt, p)).fetchone()
    if old is None:
        continue
    orid, _, title, body, meta = old
    body = body + f"\nEdit {k} {rng.random()}.\n- [ ] follow up {k}\n"
    h = f"synthetic-{k}-{rng.random()}"
    t = time.perf_counter()
    db.execute("BEGIN IMMEDIATE")
    before = facts(orid)
    m = json.loads(meta)
    nrid = db.execute("INSERT INTO page(hash,id,type,title,status,project,experiment,created,author,meta,body)"
                      " SELECT ?,id,type,title,status,project,experiment,created,author,meta,? FROM page WHERE rid=?",
                      (h, body, orid)).lastrowid
    db.execute("INSERT INTO link SELECT ?, dst, context FROM link WHERE rid=?", (nrid, orid))
    db.execute("INSERT INTO task SELECT ?, line, done, text FROM task WHERE rid=?", (nrid, orid))
    db.execute("INSERT INTO task VALUES(?,?,0,?)", (nrid, 999, f"follow up {k}"))
    db.execute("INSERT INTO page_open SELECT ?, count(*) FROM task WHERE rid=? AND done=0", (nrid, nrid))
    db.execute("INSERT INTO fts(rowid,title,body) VALUES(?,?,?)", (nrid, title or "", body))
    db.execute("INSERT INTO fts2(rowid,title,body,project) VALUES(?,?,?,?)", (nrid, title or "", body, m.get("project") or ""))
    db.execute("UPDATE manifest SET rid=? WHERE wt=? AND path=?", (nrid, wt, p))
    bump(wt, before, -1)
    bump(wt, facts(nrid), 1)
    if not db.execute("SELECT 1 FROM manifest WHERE rid=? LIMIT 1", (orid,)).fetchone():
        for tb in ("link", "task", "log_entry", "page_open"):
            db.execute(f"DELETE FROM {tb} WHERE rid=?", (orid,))
        db.execute("DELETE FROM fts WHERE rowid=?", (orid,))
        db.execute("DELETE FROM fts2 WHERE rowid=?", (orid,))
        db.execute("DELETE FROM page WHERE rid=?", (orid,))
        collected += 1
    db.execute("COMMIT")
    ms = (time.perf_counter() - t) * 1000
    first = ms if first is None else first
    reps.append(ms)
reps.sort()
results["replace_maintained"] = {"first_max": first, "median": statistics.median(reps),
                                 "p95": reps[int(len(reps) * 0.95)], "budget": 100}

# the maintained counts still equal the join's after the replaces
check = all(
    db.execute("SELECT type, sum(n) FROM wt_count WHERE wt=? AND n<>0 GROUP BY type ORDER BY 1", (wt,)).fetchall()
    == db.execute("SELECT coalesce(p.type,''), count(*) FROM manifest m JOIN page p ON p.rid=m.rid WHERE m.wt=?"
                  " GROUP BY 1 ORDER BY 1", (wt,)).fetchall()
    and db.execute("SELECT n FROM wt_open WHERE wt=?", (wt,)).fetchone()[0]
    == db.execute("SELECT count(*) FROM manifest m JOIN task t ON t.rid=m.rid WHERE m.wt=? AND t.done=0", (wt,)).fetchone()[0]
    for wt in range(WTS))

print(f"built: counts in {build['counts']:.0f} ms, FTS with the project in {build['fts_project'] / 1000:.1f} s")
print(f"{'reader':<28}{'first':>9}{'median':>9}{'p95':>9}{'budget':>8}  ok")
ok = True
for name, r in results.items():
    within = r["median"] <= r["budget"]
    ok &= within
    print(f"{name:<28}{r['first_max']:>9.2f}{r['median']:>9.2f}{r['p95']:>9.2f}{r['budget']:>8}  {'yes' if within else 'NO'}")
print(f"replace: {len(reps)} replaces, {collected} old hashes collected; counts equal the join's: {check}")
print("===RESULT===", json.dumps({
    "all_within": ok, "counts_equal_join": check, "collected": collected,
    "build_counts_ms": round(build["counts"]), "build_fts_project_s": round(build["fts_project"] / 1000, 1),
    **{f"{k}_median_ms": round(v["median"], 2) for k, v in results.items()},
    **{f"{k}_p95_ms": round(v["p95"], 2) for k, v in results.items()},
}))
