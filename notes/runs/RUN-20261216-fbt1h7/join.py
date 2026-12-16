"""D2's join, prototyped: parsed pages keyed by the git blob ID of their bytes, one manifest
per worktree, every reader a join of the two. Loads a notebook from gen.py as worktree 0,
derives six more that each edit 300 pages, add 50 and remove 20, then times the readers.

usage: python3 -I join.py <notebook> <db>
Prints a table and one ===RESULT=== line. Seeded (11); the timings are the machine's.
"""
import hashlib, json, os, random, re, sqlite3, statistics, sys, time

nb, dbp = sys.argv[1], sys.argv[2]
rng = random.Random(11)
WTS, EDITS, ADDS, REMOVES, PROJECTS, REPS = 7, 300, 50, 20, 7, 30

LINK = re.compile(r"\[\[([^\]|]+)(?:\|[^\]]*)?\]\]")
TASK = re.compile(r"^\s*- \[( |x|X)\] (.+?)\s*$")
LOGL = re.compile(r"^- (\d\d:\d\d) (.*)$")
EXPNO = re.compile(r"-e(\d+)\.md$")
LAB_WIDE = ("protocol", "material", "equipment")

DDL = """
PRAGMA journal_mode=WAL;
PRAGMA synchronous=NORMAL;
CREATE TABLE page(rid INTEGER PRIMARY KEY, hash TEXT UNIQUE NOT NULL, id TEXT, type TEXT,
  title TEXT, status TEXT, project TEXT, experiment TEXT, created TEXT, author TEXT,
  meta TEXT NOT NULL, body TEXT NOT NULL);
CREATE INDEX page_id ON page(id);
CREATE TABLE link(rid INTEGER NOT NULL, dst TEXT NOT NULL, context TEXT NOT NULL);
CREATE INDEX link_dst ON link(dst, rid);
CREATE INDEX link_rid ON link(rid);
CREATE TABLE task(rid INTEGER NOT NULL, line INTEGER NOT NULL, done INTEGER NOT NULL, text TEXT NOT NULL);
CREATE INDEX task_rid ON task(rid, done);
CREATE TABLE log_entry(rid INTEGER NOT NULL, line INTEGER NOT NULL, date TEXT NOT NULL,
  time TEXT NOT NULL, author TEXT NOT NULL, text TEXT NOT NULL);
CREATE INDEX log_order ON log_entry(date DESC, time DESC);
CREATE INDEX log_rid ON log_entry(rid);
CREATE VIRTUAL TABLE fts USING fts5(title, body, content='', contentless_delete=1);
CREATE TABLE manifest(wt INTEGER NOT NULL, path TEXT NOT NULL, rid INTEGER NOT NULL,
  size INTEGER NOT NULL, mtime INTEGER NOT NULL, PRIMARY KEY(wt, path)) WITHOUT ROWID;
CREATE INDEX manifest_rid ON manifest(rid, wt);
"""


def blob(b):
    return hashlib.sha1(b"blob %d\0" % len(b) + b).hexdigest()


def parse(path, text, project_of):
    """The facts of one file: a pure function of its bytes (and, in this prototype only, of
    the synthetic project assignment, which a real notebook writes in the frontmatter)."""
    meta, body = {}, text
    if text.startswith("---\n"):
        end = text.index("\n---\n", 4)
        for line in text[4:end].splitlines():
            k, _, v = line.partition(":")
            meta[k.strip()] = v.split(" #")[0].strip()
        body = text[end + 5:]
    name = os.path.basename(path)
    if "/log/" in path:
        meta = {"type": "log", "id": None, "title": name, "date": name.split(".")[0],
                "author": name.split(".")[1]}
    t = meta.get("type")
    if t == "experiment":
        meta["project"] = project_of.get(meta.get("id"), meta.get("project"))
    elif t == "run":
        meta["project"] = project_of.get(meta.get("experiment"), meta.get("project"))
    links, tasks, logs, section = [], [], [], ""
    for i, line in enumerate(body.splitlines(), 1):
        if line.startswith("## "):
            section = line[3:]
        for m in LINK.finditer(line):
            links.append((m.group(1).split("@")[0], section))
        m = TASK.match(line)
        if m:
            tasks.append((i, int(m.group(1) != " "), m.group(2)))
        if t == "log":
            m = LOGL.match(line)
            if m:
                logs.append((i, meta["date"], m.group(1), meta["author"], m.group(2)))
    return meta, body, links, tasks, logs


class Store:
    def __init__(self, path):
        self.db = sqlite3.connect(path, isolation_level=None)
        self.db.executescript(DDL)
        self.rid_of = {}

    def put(self, path, text, project_of):
        """The rid for these bytes, parsing and inserting them if they are new."""
        b = text.encode()
        h = blob(b)
        rid = self.rid_of.get(h)
        if rid is not None:
            return rid, len(b)
        meta, body, links, tasks, logs = parse(path, text, project_of)
        c = self.db.execute(
            "INSERT INTO page(hash,id,type,title,status,project,experiment,created,author,meta,body)"
            " VALUES(?,?,?,?,?,?,?,?,?,?,?)",
            (h, meta.get("id"), meta.get("type"), meta.get("title"), meta.get("status"),
             meta.get("project"), meta.get("experiment"), meta.get("created"),
             meta.get("author"), json.dumps(meta), body))
        rid = c.lastrowid
        self.db.executemany("INSERT INTO link VALUES(?,?,?)", [(rid, d, s) for d, s in links])
        self.db.executemany("INSERT INTO task VALUES(?,?,?,?)", [(rid, *t) for t in tasks])
        self.db.executemany("INSERT INTO log_entry VALUES(?,?,?,?,?,?)", [(rid, *l) for l in logs])
        self.db.execute("INSERT INTO fts(rowid,title,body) VALUES(?,?,?)",
                        (rid, meta.get("title") or "", body))
        self.rid_of[h] = rid
        return rid, len(b)

    def collect(self, rid):
        """Drop a rid's rows when no manifest points at it."""
        if self.db.execute("SELECT 1 FROM manifest WHERE rid=? LIMIT 1", (rid,)).fetchone():
            return False
        h = self.db.execute("SELECT hash FROM page WHERE rid=?", (rid,)).fetchone()[0]
        for t in ("link", "task", "log_entry"):
            self.db.execute(f"DELETE FROM {t} WHERE rid=?", (rid,))
        self.db.execute("DELETE FROM fts WHERE rowid=?", (rid,))
        self.db.execute("DELETE FROM page WHERE rid=?", (rid,))
        del self.rid_of[h]
        return True


def sentence(k=10):
    words = "cell sample buffer assay gradient column protocol kinase lysate signal".split()
    return " ".join(rng.choice(words) for _ in range(k)).capitalize() + "."


# --- load ---------------------------------------------------------------------------------
t0 = time.time()
files = []
for d, _, fs in os.walk(os.path.join(nb, "notes")):
    for f in fs:
        if f.endswith(".md"):
            p = os.path.join(d, f)
            files.append((os.path.relpath(p, nb), open(p, encoding="utf-8").read()))
files.sort()
project_of = {}
for path, text in files:
    m = EXPNO.search(path)
    if m and "/experiments/" in path:
        eid = text.split("\nid: ", 1)[1].split("\n", 1)[0].strip()
        project_of[eid] = f"PRJ-{int(m.group(1)) % PROJECTS + 1:04d}"
st = Store(dbp)
contents = {}  # (wt, path) -> text, for the derived worktrees' edits
st.db.execute("BEGIN")
for path, text in files:
    rid, size = st.put(path, text, project_of)
    st.db.execute("INSERT INTO manifest VALUES(0,?,?,?,?)", (path, rid, size, 0))
st.db.execute("COMMIT")
base = dict(files)
paths = sorted(base)
run_paths = [p for p in paths if "/runs/" in p]
load0 = time.time() - t0
t1 = time.time()
for wt in range(1, WTS):
    st.db.execute("BEGIN")
    st.db.execute("INSERT INTO manifest SELECT ?, path, rid, size, mtime FROM manifest WHERE wt=0", (wt,))
    for p in rng.sample(paths, EDITS):
        text = base[p] + "\n" + sentence() + "\n"
        contents[(wt, p)] = text
        rid, size = st.put(p, text, project_of)
        st.db.execute("UPDATE manifest SET rid=?, size=?, mtime=? WHERE wt=? AND path=?", (rid, size, wt, wt, p))
    for i in range(ADDS):
        src = rng.choice(run_paths)
        old = base[src].split("\nid: ", 1)[1].split("\n", 1)[0].strip()
        new = f"RUN-20991231-w{wt}a{i:03d}"
        p = f"notes/runs/{new}.md"
        text = base[src].replace(old, new) + f"\nAdded in worktree {wt}.\n"
        contents[(wt, p)] = text
        rid, size = st.put(p, text, project_of)
        st.db.execute("INSERT INTO manifest VALUES(?,?,?,?,?)", (wt, p, rid, size, wt))
    for p in rng.sample(run_paths, REMOVES):
        st.db.execute("DELETE FROM manifest WHERE wt=? AND path=?", (wt, p))
    st.db.execute("COMMIT")
load_rest = time.time() - t1
st.db.execute("ANALYZE")
st.db.execute("PRAGMA wal_checkpoint(TRUNCATE)")
pages_rows = st.db.execute("SELECT count(*) FROM page").fetchone()[0]
manifest_rows = st.db.execute("SELECT count(*) FROM manifest").fetchone()[0]
db_mb = os.path.getsize(dbp) / 1e6
print(f"loaded {len(files)} files as worktree 0 in {load0:.1f} s; six more in {load_rest:.1f} s; "
      f"{pages_rows} parsed pages, {manifest_rows} manifest rows, {db_mb:.0f} MB")

# --- readers ------------------------------------------------------------------------------
exp_ids = [r[0] for r in st.db.execute("SELECT id FROM page WHERE type='experiment'")]
run_ids = [r[0] for r in st.db.execute("SELECT id FROM page WHERE type='run'")]
log_rows = st.db.execute("SELECT count(*) FROM log_entry e JOIN manifest m ON m.rid=e.rid AND m.wt=0").fetchone()[0]


def q_page(db, wt):
    i = rng.choice(exp_ids)
    p = db.execute("SELECT p.id,p.title,p.meta,p.body FROM page p JOIN manifest m ON m.rid=p.rid AND m.wt=?"
                   " WHERE p.id=?", (wt, i)).fetchall()
    b = db.execute("SELECT DISTINCT s.id, s.title FROM link l JOIN manifest m ON m.rid=l.rid AND m.wt=?"
                   " JOIN page s ON s.rid=l.rid WHERE l.dst=?", (wt, i)).fetchall()
    assert p and b, i
    return len(b)


def q_overview(db, wt):
    db.execute("SELECT p.type, count(*) FROM manifest m JOIN page p ON p.rid=m.rid WHERE m.wt=? GROUP BY p.type", (wt,)).fetchall()
    db.execute("SELECT count(*) FROM manifest m JOIN task t ON t.rid=m.rid WHERE m.wt=? AND t.done=0", (wt,)).fetchall()
    db.execute("SELECT e.date,e.time,e.text FROM log_entry e JOIN manifest m ON m.rid=e.rid AND m.wt=?"
               " ORDER BY e.date DESC, e.time DESC LIMIT 12", (wt,)).fetchall()
    return len(db.execute("SELECT p.project, p.status, count(*) FROM manifest m JOIN page p ON p.rid=m.rid"
                          " WHERE m.wt=? AND p.type='experiment' GROUP BY 1,2", (wt,)).fetchall())


def q_overview_types(db, wt):
    return len(db.execute("SELECT p.type, count(*) FROM manifest m JOIN page p ON p.rid=m.rid WHERE m.wt=? GROUP BY p.type", (wt,)).fetchall())


def q_overview_tasks(db, wt):
    return db.execute("SELECT count(*) FROM manifest m JOIN task t ON t.rid=m.rid WHERE m.wt=? AND t.done=0", (wt,)).fetchone()[0]


def q_overview_projects(db, wt):
    return len(db.execute("SELECT p.project, p.status, count(*) FROM manifest m JOIN page p ON p.rid=m.rid"
                          " WHERE m.wt=? AND p.type='experiment' GROUP BY 1,2", (wt,)).fetchall())


def log_at(offset):
    def q(db, wt):
        return len(db.execute("SELECT e.date,e.time,e.text FROM log_entry e JOIN manifest m ON m.rid=e.rid AND m.wt=?"
                              " ORDER BY e.date DESC, e.time DESC LIMIT 50 OFFSET ?", (wt, offset)).fetchall())
    return q


def search(term):
    def q(db, wt):
        prj = f"PRJ-{rng.randrange(PROJECTS) + 1:04d}"
        t = term() if callable(term) else term
        return len(db.execute(
            "SELECT p.id, p.title FROM fts JOIN page p ON p.rid=fts.rowid"
            " JOIN manifest m ON m.rid=p.rid AND m.wt=? WHERE fts MATCH ? AND p.project=?"
            " ORDER BY fts.rank LIMIT 20", (wt, t, prj)).fetchall())
    return q


def q_membership(db, wt):
    return len(db.execute("""
      WITH own AS (SELECT p.id, p.project FROM manifest m JOIN page p ON p.rid=m.rid
                   WHERE m.wt=?1 AND p.project IS NOT NULL),
           orphan AS (SELECT p.rid FROM manifest m JOIN page p ON p.rid=m.rid
                      WHERE m.wt=?1 AND p.project IS NULL AND p.type NOT IN ('protocol','material','equipment'))
      SELECT o.rid, min(own.project) FROM orphan o JOIN link l ON l.rid=o.rid JOIN own ON own.id=l.dst
      GROUP BY o.rid HAVING count(DISTINCT own.project)=1""", (wt,)).fetchall())


READERS = [
    ("page_backlinks", q_page, 5),
    ("overview", q_overview, 50),
    ("overview_types", q_overview_types, None),
    ("overview_tasks", q_overview_tasks, None),
    ("overview_projects", q_overview_projects, None),
    ("log_first", log_at(0), 20),
    ("log_deep", log_at(log_rows // 2), 20),
    ("search_rare", search(lambda: '"' + rng.choice(run_ids) + '"'), 50),
    ("search_common", search("kinase"), 50),
    ("search_two", search("kinase lysate"), 50),
    ("membership", q_membership, 50),
]

results = {}
for name, fn, budget in READERS:
    firsts, rest = [], []
    for wt in range(WTS):
        db = sqlite3.connect(dbp)
        for k in range(REPS + 1):
            t = time.perf_counter()
            fn(db, wt)
            ms = (time.perf_counter() - t) * 1000
            (firsts if k == 0 else rest).append(ms)
        db.close()
    rest.sort()
    results[name] = {"first_max": max(firsts), "median": statistics.median(rest),
                     "p95": rest[int(len(rest) * 0.95)], "budget": budget}

# --- replace ------------------------------------------------------------------------------
db = st.db
reps, collected = [], 0
for k in range(50):
    wt = rng.randrange(WTS)
    p = rng.choice(paths)
    text = contents.get((wt, p), base[p]) + "\n" + sentence() + "\n"
    t = time.perf_counter()
    db.execute("BEGIN IMMEDIATE")
    old = db.execute("SELECT rid FROM manifest WHERE wt=? AND path=?", (wt, p)).fetchone()
    if old is None:
        db.execute("ROLLBACK")
        continue
    rid, size = st.put(p, text, project_of)
    db.execute("UPDATE manifest SET rid=?, size=?, mtime=? WHERE wt=? AND path=?", (rid, size, 100 + k, wt, p))
    collected += st.collect(old[0])
    db.execute("COMMIT")
    reps.append((time.perf_counter() - t) * 1000)
    contents[(wt, p)] = text
first = reps[0]
reps.sort()
results["replace"] = {"first_max": first, "median": statistics.median(reps),
                      "p95": reps[int(len(reps) * 0.95)], "max": reps[-1], "budget": 100,
                      "collected": collected, "n": len(reps)}

print(f"{'reader':<20}{'first':>9}{'median':>9}{'p95':>9}{'budget':>8}  ok")
ok = True
for name, r in results.items():
    within = r["budget"] is None or r["median"] <= r["budget"]
    ok &= within
    print(f"{name:<20}{r['first_max']:>9.2f}{r['median']:>9.2f}{r['p95']:>9.2f}{str(r['budget'] or '-'):>8}  {'yes' if within else 'NO'}")
print(f"replace: {results['replace']['n']} replaces, {collected} old hashes collected, max {results['replace']['max']:.1f} ms")
print("===RESULT===", json.dumps({
    "pages": len(files), "parsed_pages": pages_rows, "manifest_rows": manifest_rows, "db_mb": round(db_mb),
    "load_s": round(load0, 1), "all_within": ok,
    **{f"{k}_median_ms": round(v["median"], 2) for k, v in results.items()},
    **{f"{k}_p95_ms": round(v["p95"], 2) for k, v in results.items()},
}))
