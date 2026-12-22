//! The derived SQLite index (architecture 5.4; ADR-0052, `docs/index-by-content.md`):
//! markdown in, tables out. It is a cache, never the truth: it lives outside the repo, one
//! file per notebook in a repository, shared by its worktrees. What a file's bytes say is
//! parsed once and kept under the file's git blob ID; each worktree has a manifest of its
//! paths, and readers see the old tables as views of one worktree's manifest joined with
//! the parsed rows. Whoever opens it brings it up to date with a `stat` walk and reads only
//! the files that changed.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use sha1::{Digest, Sha1};

use crate::refs;
use crate::validate::{self, ids_in, parse_steps};
use crate::vault::{is_path_field, rel, split_frontmatter, Res, Vault, LINK_RE, NS_ID_RE};

/// The binary's version names the file: tables and parser change together, and a parse
/// is never read by another version than the one that wrote it.
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Bumped with the tables or the parser between releases, so a build of the same version
/// does not read another build's rows.
const SCHEMA: u32 = 6;

/// An entry whose `stat` was taken less than this after its mtime may change again without
/// its size or mtime changing (git's racy-clean problem); it is hashed again on the next
/// walk (EXP-20261216-fjqymm).
const RACY_NS: i64 = 1_000_000_000;

static LOG_LINE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^- (\d\d:\d\d) (.*)$").unwrap());
/// `- [[ID]] one line about it`: a link with its description, as project pages list
/// experiments and experiment pages list runs.
static LISTED_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^\s*[-*]\s+\[\[([^\]|]+)(?:\|[^\]]*)?\]\]\s*(.*?)\s*$").unwrap()
});
static TASK_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*- \[( |x|X)\] (.+?)\s*$").unwrap());

/// Rows keyed by `rid` are a pure function of a blob's bytes and its kind; `manifest` is
/// the only thing an edit changes.
const DDL: &str = "
PRAGMA journal_mode=WAL;
PRAGMA synchronous=NORMAL;
CREATE TABLE IF NOT EXISTS blob(rid INTEGER PRIMARY KEY, hash TEXT NOT NULL, kind TEXT NOT NULL,
  UNIQUE(hash, kind));
CREATE TABLE IF NOT EXISTS page(rid INTEGER PRIMARY KEY, id TEXT NOT NULL, type TEXT NOT NULL,
  title TEXT NOT NULL, status TEXT, kind TEXT, outcome TEXT, project TEXT, experiment TEXT,
  created TEXT, author TEXT, tags TEXT, review TEXT);
CREATE INDEX IF NOT EXISTS page_id ON page(id);
CREATE INDEX IF NOT EXISTS page_review ON page(review) WHERE review IS NOT NULL;
CREATE INDEX IF NOT EXISTS page_type ON page(type, project, status);
CREATE INDEX IF NOT EXISTS page_experiment ON page(experiment, type);
CREATE TABLE IF NOT EXISTS plink(rid INTEGER NOT NULL, src TEXT NOT NULL, dst TEXT NOT NULL,
  ns TEXT, version TEXT, context TEXT NOT NULL, note TEXT);
CREATE INDEX IF NOT EXISTS plink_rid ON plink(rid);
CREATE INDEX IF NOT EXISTS plink_dst ON plink(dst);
CREATE INDEX IF NOT EXISTS plink_src ON plink(src);
CREATE TABLE IF NOT EXISTS plog(lid INTEGER PRIMARY KEY, rid INTEGER NOT NULL, line INTEGER NOT NULL,
  date TEXT NOT NULL, author TEXT NOT NULL, time TEXT NOT NULL, text TEXT NOT NULL);
-- search (ADR-0053): a page's words under its rid, a log line's under its lid
CREATE VIRTUAL TABLE IF NOT EXISTS pfts USING fts5(id, title, tags, body, content='', contentless_delete=1);
CREATE VIRTUAL TABLE IF NOT EXISTS plogfts USING fts5(text, author, content='', contentless_delete=1);
CREATE INDEX IF NOT EXISTS plog_rid ON plog(rid, line);
CREATE TABLE IF NOT EXISTS pmention(rid INTEGER NOT NULL, line INTEGER NOT NULL, id TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS pmention_rid ON pmention(rid);
CREATE INDEX IF NOT EXISTS pmention_id ON pmention(id);
CREATE TABLE IF NOT EXISTS ptask(rid INTEGER NOT NULL, line INTEGER NOT NULL, id TEXT,
  section TEXT, done INTEGER NOT NULL, text TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS ptask_rid ON ptask(rid);
CREATE TABLE IF NOT EXISTS pcitation(rid INTEGER NOT NULL, src TEXT NOT NULL, key TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS pcitation_rid ON pcitation(rid);
CREATE TABLE IF NOT EXISTS presult(rid INTEGER NOT NULL, run TEXT NOT NULL, finished TEXT,
  key TEXT NOT NULL, value TEXT NOT NULL, num REAL);
CREATE INDEX IF NOT EXISTS presult_rid ON presult(rid);
CREATE TABLE IF NOT EXISTS ptext(rid INTEGER PRIMARY KEY, meta TEXT, body TEXT NOT NULL, checks TEXT);
CREATE TABLE IF NOT EXISTS worktree(wt INTEGER PRIMARY KEY, root TEXT UNIQUE NOT NULL,
  generation INTEGER NOT NULL DEFAULT 0);
CREATE TABLE IF NOT EXISTS manifest(wt INTEGER NOT NULL, path TEXT NOT NULL, rid INTEGER NOT NULL,
  size INTEGER NOT NULL, mtime INTEGER NOT NULL, seen INTEGER NOT NULL, role TEXT NOT NULL,
  owner TEXT, PRIMARY KEY (wt, path)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS manifest_rid ON manifest(rid, wt);
-- kept in the transaction that changes the manifest (ADR-0053): pages by type, project
-- and status, and checkboxes, per worktree; '' for a missing project or status
CREATE TABLE IF NOT EXISTS wt_count(wt INTEGER NOT NULL, type TEXT NOT NULL, project TEXT NOT NULL,
  status TEXT NOT NULL, n INTEGER NOT NULL, PRIMARY KEY (wt, type, project, status)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS wt_task(wt INTEGER PRIMARY KEY, open INTEGER NOT NULL, total INTEGER NOT NULL);
";

/// The tables readers know, as views of worktree `{wt}`; a `doc` is a page in a registered
/// docs directory outside the vault, kept only when it is a yajna page. `+m.wt` keeps
/// SQLite from scanning the worktree's manifest for a lookup by ID; the task and log views,
/// read in path order, want that scan.
const VIEWS: &str = "
CREATE TEMP VIEW entity AS SELECT p.id, p.type, p.title, p.status, p.kind, p.outcome,
  p.project, p.experiment, p.created, p.author, p.tags, m.path, x.meta, x.body
  FROM main.manifest m JOIN main.page p ON p.rid = m.rid JOIN main.ptext x ON x.rid = m.rid
  WHERE +m.wt = {wt} AND m.role IN ('page', 'doc');
CREATE TEMP VIEW link AS SELECT l.src, l.dst, l.ns, l.version, l.context, l.note
  FROM main.manifest m JOIN main.plink l ON l.rid = m.rid WHERE +m.wt = {wt} AND m.role IN ('page', 'doc');
CREATE TEMP VIEW log_entry AS SELECT m.path, e.line, e.date, e.author, e.time, e.text
  FROM main.manifest m JOIN main.plog e ON e.rid = m.rid WHERE m.wt = {wt} AND m.role IN ('page', 'doc');
CREATE TEMP VIEW mention AS SELECT m.path, x.line, x.id
  FROM main.manifest m JOIN main.pmention x ON x.rid = m.rid WHERE +m.wt = {wt} AND m.role IN ('page', 'doc');
CREATE TEMP VIEW task AS SELECT m.path, t.line, t.id, t.section, t.done, t.text
  FROM main.manifest m JOIN main.ptask t ON t.rid = m.rid
  WHERE m.wt = {wt} AND m.role IN ('page', 'doc', 'tasks');
CREATE TEMP VIEW citation AS SELECT c.src, c.key
  FROM main.manifest m JOIN main.pcitation c ON c.rid = m.rid WHERE +m.wt = {wt} AND m.role IN ('page', 'doc');
CREATE TEMP VIEW page_text AS SELECT m.path, x.meta, x.body, x.checks
  FROM main.manifest m JOIN main.ptext x ON x.rid = m.rid WHERE m.wt = {wt} AND m.role IN ('page', 'doc');
CREATE TEMP VIEW run_result AS SELECT r.run, m.owner AS experiment, r.finished, r.key, r.value, r.num
  FROM main.manifest m JOIN main.presult r ON r.rid = m.rid WHERE +m.wt = {wt} AND m.role = 'results';
";

pub struct Index {
    pub conn: Connection,
    pub path: PathBuf,
    /// this worktree's row
    wt: i64,
}

/// Where the index for this repo lives: `$YAJNA_CACHE`, else `$XDG_CACHE_HOME/yajna`, else
/// `~/.cache/yajna`, else the temp dir.
pub fn cache_dir() -> PathBuf {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("YAJNA_CACHE") {
        candidates.push(PathBuf::from(p));
    }
    if let Ok(p) = std::env::var("XDG_CACHE_HOME") {
        candidates.push(PathBuf::from(p).join("yajna"));
    }
    if let Ok(p) = std::env::var("HOME") {
        candidates.push(PathBuf::from(p).join(".cache").join("yajna"));
    }
    candidates.push(std::env::temp_dir().join("yajna"));
    for c in candidates {
        if fs::create_dir_all(&c).is_ok() {
            return c;
        }
    }
    std::env::temp_dir()
}

/// A name for this checkout alone, from a hash of its root: what the rendered site is kept
/// under.
pub fn checkout_path(vault: &Vault) -> PathBuf {
    let mut h = DefaultHasher::new();
    vault.root.hash(&mut h);
    cache_dir().join(format!("{:016x}.sqlite", h.finish()))
}

/// The index file of the notebook `vault` is a checkout of: named after its repository and
/// its place inside it (`history::repo_key`), so every worktree shares it, or after its
/// path outside git; and after this binary's version.
pub fn index_path(vault: &Vault) -> PathBuf {
    cache_dir().join(format!(
        "index-{VERSION}-s{SCHEMA}-{:016x}.sqlite",
        notebook_key(vault)
    ))
}

fn notebook_key(vault: &Vault) -> u64 {
    crate::history::repo_key(&vault.root).unwrap_or_else(|| {
        let mut h = DefaultHasher::new();
        vault
            .root
            .canonicalize()
            .unwrap_or_else(|_| vault.root.clone())
            .hash(&mut h);
        h.finish()
    })
}

/// Index files of this notebook written by other versions and unused for a day.
fn remove_old_versions(vault: &Vault) {
    let suffix = format!("-{:016x}.sqlite", notebook_key(vault));
    let mine = index_path(vault);
    let Ok(rd) = fs::read_dir(cache_dir()) else {
        return;
    };
    let day_ago = SystemTime::now() - Duration::from_secs(86_400);
    for e in rd.flatten() {
        let p = e.path();
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if p == mine || !name.starts_with("index-") || !name.ends_with(&suffix) {
            continue;
        }
        let used = ["", "-wal"]
            .iter()
            .filter_map(|x| {
                fs::metadata(format!("{}{x}", p.display()))
                    .and_then(|m| m.modified())
                    .ok()
            })
            .max();
        if used.map(|t| t < day_ago).unwrap_or(false) {
            for x in ["", "-wal", "-shm"] {
                let _ = fs::remove_file(format!("{}{x}", p.display()));
            }
        }
    }
}

/// Git's blob ID of these bytes: what `git hash-object` prints, computed here.
pub fn blob_id(bytes: &[u8]) -> String {
    let mut h = Sha1::new();
    h.update(format!("blob {}\0", bytes.len()).as_bytes());
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn now_ns() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as i64)
        .unwrap_or(0)
}

fn stat(p: &Path) -> Option<(i64, i64)> {
    let m = fs::metadata(p).ok()?;
    let mtime = m
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as i64)
        .unwrap_or(0);
    Some((m.len() as i64, mtime))
}

/// A file the index reads: its path relative to the vault root, what it is to the
/// notebook, and its `stat`.
struct Input {
    rel: String,
    abs: PathBuf,
    role: &'static str,
    owner: Option<String>,
    size: i64,
    mtime: i64,
}

impl Input {
    /// How its bytes are parsed: the same bytes are a page, a task list or a results table
    /// by where they are.
    fn kind(&self) -> &'static str {
        match self.role {
            "tasks" => "tasks",
            "results" => "results",
            _ => "md",
        }
    }
}

/// Every file the index reads, with one `stat` each: markdown and `results.tsv` under the
/// vault, `notes/tasks.md` as the task list, and markdown in the registered docs
/// directories outside it.
fn inputs(vault: &Vault) -> Vec<Input> {
    fn walk(dir: &Path, root: &Path, docs: bool, tasks: &Path, out: &mut Vec<Input>) {
        let Ok(rd) = fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            let Ok(m) = fs::metadata(&p) else { continue };
            if m.is_dir() {
                walk(&p, root, docs, tasks, out);
                continue;
            }
            out.extend(input_of(p, &m, root, docs, tasks));
        }
    }
    let mut out = Vec::new();
    let tasks = vault.notes.join("tasks.md");
    walk(&vault.notes, &vault.root, false, &tasks, &mut out);
    for d in &vault.cfg.docs.dirs {
        let dir = vault.root.join(d);
        if !dir.starts_with(&vault.notes) {
            walk(&dir, &vault.root, true, &tasks, &mut out);
        }
    }
    out
}

/// A page's row: its ID, type and title, the optional columns (status, kind, outcome,
/// project, experiment, created, author) and its tags; its frontmatter and body are in
/// `ptext`.
struct PageRow {
    id: String,
    ptype: String,
    title: String,
    cols: Vec<Option<String>>,
    tags: String,
    /// `review:`, `pending` for a page waiting for a human
    review: Option<String>,
}

/// src, dst, namespace, version, context, the listed line's note.
type LinkRow = (
    String,
    String,
    Option<String>,
    Option<String>,
    String,
    Option<String>,
);
/// line, the page's ID, section, done, text.
type TaskRow = (i64, Option<String>, Option<String>, bool, String);

/// The file at `p` as the index reads it, when it is one: markdown (a page, the task list,
/// or a docs directory's page) or a `results.tsv` under the vault.
fn input_of(p: PathBuf, m: &fs::Metadata, root: &Path, docs: bool, tasks: &Path) -> Option<Input> {
    let name = p
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let (role, owner) = if p.extension().map(|e| e == "md").unwrap_or(false) {
        (
            if docs {
                "doc"
            } else if p == tasks {
                "tasks"
            } else {
                "page"
            },
            None,
        )
    } else if !docs && name == "results.tsv" {
        let experiment = p
            .parent()
            .and_then(|d| d.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        ("results", Some(experiment))
    } else {
        return None;
    };
    let mtime = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_nanos() as i64)
        .unwrap_or(0);
    Some(Input {
        rel: rel(&p, root).to_string(),
        abs: p,
        role,
        owner,
        size: m.len() as i64,
        mtime,
    })
}

/// The files `rels` (relative to the vault root) as the index reads them: those that exist
/// and are inputs.
fn inputs_at(vault: &Vault, rels: &BTreeSet<String>) -> Vec<Input> {
    let tasks = vault.notes.join("tasks.md");
    let docs: Vec<PathBuf> = vault
        .cfg
        .docs
        .dirs
        .iter()
        .map(|d| vault.root.join(d))
        .filter(|d| !d.starts_with(&vault.notes))
        .collect();
    rels.iter()
        .filter_map(|r| {
            let p = vault.root.join(r);
            let in_docs = if p.starts_with(&vault.notes) {
                false
            } else if docs.iter().any(|d| p.starts_with(d)) {
                true
            } else {
                return None;
            };
            let m = fs::metadata(&p).ok().filter(|m| m.is_file())?;
            input_of(p, &m, &vault.root, in_docs, &tasks)
        })
        .collect()
}

/// What an update looks at: every file (a walk; `force` reads them all again), or only these
/// paths, relative to the vault root (what a watcher reported).
pub(crate) enum Scope<'a> {
    Walk { force: bool },
    Paths(&'a BTreeSet<String>),
}

/// What one file's bytes say, before it is written.
#[derive(Default)]
struct Parsed {
    page: Option<PageRow>,
    /// any markdown: its frontmatter as JSON, its body, and what `validate` keeps of it
    text: Option<(Option<String>, String, Option<String>)>,
    links: Vec<LinkRow>,
    logs: Vec<(i64, String, String, String, String)>,
    mentions: Vec<(i64, String)>,
    tasks: Vec<TaskRow>,
    citations: Vec<(String, String)>,
    results: Vec<(String, String, String, String, Option<f64>)>,
}

/// A change the walk found, to be written: the file's bytes as of `stat`, or `None` when
/// only the entry's racy mark is cleared.
struct Change {
    input: Input,
    seen: i64,
    hash: String,
    /// `None`: only the racy mark is cleared; `Some(None)`: the blob was parsed already.
    parsed: Option<Option<Parsed>>,
}

impl Index {
    /// The index for `vault`, brought up to date with the files: one `stat` walk, the files
    /// that differ from this worktree's manifest read and written in one short
    /// transaction. `force` reads every file again, as `yajna index` does. A page with
    /// problems is indexed like any other (ADR-0052); `validate` reports them.
    pub fn open(vault: &Vault, force: bool) -> Res<Index> {
        let path = index_path(vault);
        let conn = match Self::connect(&path) {
            Ok(c) => c,
            Err(_) => {
                // unreadable: it is a cache, start it again
                for x in ["", "-wal", "-shm"] {
                    let _ = fs::remove_file(format!("{}{x}", path.display()));
                }
                Self::connect(&path)?
            }
        };
        remove_old_versions(vault);
        let root = vault
            .root
            .canonicalize()
            .unwrap_or_else(|_| vault.root.clone());
        let root = root.to_string_lossy().to_string();
        conn.execute("INSERT OR IGNORE INTO worktree(root) VALUES (?1)", [&root])
            .map_err(|e| e.to_string())?;
        let wt: i64 = conn
            .query_row("SELECT wt FROM worktree WHERE root = ?1", [&root], |r| {
                r.get(0)
            })
            .map_err(|e| e.to_string())?;
        forget_lost_worktrees(&conn);
        // a served notebook's watcher says what changed; anything else walks (D3)
        match (force, crate::keeper::take(&vault.root)) {
            (false, Some(crate::keeper::Taken::Paths(paths))) => {
                if !paths.is_empty() {
                    match update(&conn, vault, wt, Scope::Paths(&paths)) {
                        Ok(skipped) => crate::keeper::again(&vault.root, skipped),
                        Err(e) => {
                            crate::keeper::walk_next(&vault.root);
                            return Err(e);
                        }
                    }
                }
            }
            (_, taken) => {
                let done = update(&conn, vault, wt, Scope::Walk { force });
                let walked = matches!(taken, Some(crate::keeper::Taken::Walk));
                if walked {
                    crate::keeper::walked(&vault.root);
                }
                match done {
                    Ok(skipped) if taken.is_some() => crate::keeper::again(&vault.root, skipped),
                    Ok(_) => {}
                    Err(e) => {
                        if taken.is_some() {
                            crate::keeper::walk_next(&vault.root);
                        }
                        return Err(e);
                    }
                }
            }
        }
        conn.execute_batch(&VIEWS.replace("{wt}", &wt.to_string()))
            .map_err(|e| e.to_string())?;
        let ix = Index { conn, path, wt };
        #[cfg(debug_assertions)]
        ix.check_counts();
        Ok(ix)
    }

    fn connect(path: &Path) -> Res<Connection> {
        let conn = Connection::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        conn.busy_timeout(Duration::from_secs(5))
            .map_err(|e| e.to_string())?;
        conn.execute_batch(DDL)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(conn)
    }
}

/// A docs directory's file is kept as `doc` or `ignored` by what it says; the walk sees `doc`.
fn same_role(kept: &str, walked: &str) -> bool {
    kept == walked || walked == "doc" && kept == "ignored"
}

/// Worktrees whose root is gone, with their manifests and what only they pointed at.
fn forget_lost_worktrees(conn: &Connection) {
    let roots: Vec<(i64, String)> = conn
        .prepare("SELECT wt, root FROM worktree")
        .and_then(|mut st| {
            st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map(|rows| rows.flatten().collect())
        })
        .unwrap_or_default();
    let lost: Vec<i64> = roots
        .into_iter()
        .filter(|(_, root)| !Path::new(root).is_dir())
        .map(|(wt, _)| wt)
        .collect();
    if lost.is_empty() {
        return;
    }
    let Ok(()) = conn.execute_batch("BEGIN IMMEDIATE") else {
        return;
    };
    for wt in lost {
        let _ = conn.execute("DELETE FROM manifest WHERE wt = ?1", [wt]);
        let _ = conn.execute("DELETE FROM wt_count WHERE wt = ?1", [wt]);
        let _ = conn.execute("DELETE FROM wt_task WHERE wt = ?1", [wt]);
        let _ = conn.execute("DELETE FROM worktree WHERE wt = ?1", [wt]);
    }
    let _ = conn.execute_batch(
        "CREATE TEMP TABLE IF NOT EXISTS orphan(rid INTEGER PRIMARY KEY);
         DELETE FROM temp.orphan;
         INSERT INTO temp.orphan SELECT rid FROM blob WHERE rid NOT IN (SELECT rid FROM manifest);",
    );
    let _ = collect_orphans(conn);
    let _ = conn.execute_batch("COMMIT");
}

/// Rows of the blobs listed in `temp.orphan` that no manifest points at.
fn collect_orphans(conn: &Connection) -> Res<()> {
    conn.execute_batch(
        "DELETE FROM temp.orphan WHERE rid IN (SELECT rid FROM main.manifest);
         DELETE FROM pfts WHERE rowid IN (SELECT rid FROM temp.orphan);
         DELETE FROM plogfts WHERE rowid IN (SELECT lid FROM plog WHERE rid IN (SELECT rid FROM temp.orphan));
         DELETE FROM page WHERE rid IN (SELECT rid FROM temp.orphan);
         DELETE FROM plink WHERE rid IN (SELECT rid FROM temp.orphan);
         DELETE FROM plog WHERE rid IN (SELECT rid FROM temp.orphan);
         DELETE FROM pmention WHERE rid IN (SELECT rid FROM temp.orphan);
         DELETE FROM ptask WHERE rid IN (SELECT rid FROM temp.orphan);
         DELETE FROM pcitation WHERE rid IN (SELECT rid FROM temp.orphan);
         DELETE FROM presult WHERE rid IN (SELECT rid FROM temp.orphan);
         DELETE FROM ptext WHERE rid IN (SELECT rid FROM temp.orphan);
         DELETE FROM blob WHERE rid IN (SELECT rid FROM temp.orphan);
         DELETE FROM temp.orphan;",
    )
    .map_err(|e| e.to_string())
}

/// Brings worktree `wt`'s manifest up to date with the files (design section 5.1): stat,
/// read, stat; parse outside the write lock; a third stat inside `BEGIN IMMEDIATE`; an
/// entry seen within `RACY_NS` of its mtime is hashed again next time; an unchanged hash
/// is not written.
/// A manifest entry as an update finds it: (rid, hash, size, mtime, seen, role).
type Kept = (i64, String, i64, i64, i64, String);

fn update(conn: &Connection, vault: &Vault, wt: i64, scope: Scope) -> Res<Vec<String>> {
    let force = matches!(scope, Scope::Walk { force: true });
    // what each update looked at, for the tests: `walk`, or `paths <n>`
    if let Some(f) = std::env::var_os("YAJNA_TRACE_INDEX") {
        use std::io::Write;
        let line = match &scope {
            Scope::Walk { .. } => "walk".to_string(),
            Scope::Paths(p) => format!("paths {}", p.len()),
        };
        if let Ok(mut out) = fs::OpenOptions::new().create(true).append(true).open(f) {
            let _ = writeln!(out, "{line}");
        }
    }
    let mut known: HashMap<String, Kept> = HashMap::new();
    {
        let sql = "SELECT m.path, m.rid, b.hash, m.size, m.mtime, m.seen, m.role
                 FROM manifest m JOIN blob b ON b.rid = m.rid WHERE m.wt = ?1";
        let mut st = conn
            .prepare(&match scope {
                Scope::Walk { .. } => sql.to_string(),
                Scope::Paths(_) => format!("{sql} AND m.path = ?2"),
            })
            .map_err(|e| e.to_string())?;
        let row = |r: &rusqlite::Row| -> rusqlite::Result<(String, Kept)> {
            Ok((
                r.get(0)?,
                (
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                ),
            ))
        };
        match scope {
            Scope::Walk { .. } => {
                for r in st
                    .query_map([wt], row)
                    .map_err(|e| e.to_string())?
                    .flatten()
                {
                    known.insert(r.0, r.1);
                }
            }
            Scope::Paths(rels) => {
                for p in rels {
                    for r in st
                        .query_map(params![wt, p], row)
                        .map_err(|e| e.to_string())?
                        .flatten()
                    {
                        known.insert(r.0, r.1);
                    }
                }
            }
        }
    }
    let files = match scope {
        Scope::Walk { .. } => inputs(vault),
        Scope::Paths(rels) => inputs_at(vault, rels),
    };
    let present: BTreeSet<&str> = files.iter().map(|f| f.rel.as_str()).collect();
    let gone: Vec<(String, i64)> = known
        .iter()
        .filter(|(p, _)| !present.contains(p.as_str()))
        .map(|(p, k)| (p.clone(), k.0))
        .collect();
    // files being written while looked at: whoever reported them looks again
    let mut skipped: Vec<String> = Vec::new();
    let mut changes: Vec<Change> = Vec::new();
    for f in files {
        let entry = known.get(&f.rel);
        if let Some((_, _, size, mtime, seen, role)) = entry {
            let racy = *seen < *mtime + RACY_NS;
            if !force && !racy && *size == f.size && *mtime == f.mtime && same_role(role, f.role) {
                continue;
            }
        }
        let seen = now_ns();
        let Ok(bytes) = fs::read(&f.abs) else {
            skipped.push(f.rel.clone());
            continue;
        };
        // being written: the next walk looks again
        if stat(&f.abs) != Some((f.size, f.mtime)) {
            skipped.push(f.rel.clone());
            continue;
        }
        let hash = blob_id(&bytes);
        if let Some((_, h, size, mtime, _, role)) = entry {
            if *h == hash
                && *size == f.size
                && *mtime == f.mtime
                && same_role(role, f.role)
                && !force
            {
                if seen >= f.mtime + RACY_NS {
                    changes.push(Change {
                        input: f,
                        seen,
                        hash,
                        parsed: None,
                    });
                }
                continue;
            }
        }
        let known_blob: bool = conn
            .query_row(
                "SELECT 1 FROM blob WHERE hash = ?1 AND kind = ?2",
                params![hash, f.kind()],
                |_| Ok(()),
            )
            .optional()
            .map_err(|e| e.to_string())?
            .is_some();
        // a blob already parsed is not parsed again; `None` inside marks that
        let parsed = (!known_blob).then(|| parse(&f, &bytes));
        changes.push(Change {
            input: f,
            seen,
            hash,
            parsed: Some(parsed),
        });
    }
    if changes.is_empty() && gone.is_empty() {
        return Ok(skipped);
    }
    conn.execute_batch(
        "BEGIN IMMEDIATE;
         CREATE TEMP TABLE IF NOT EXISTS orphan(rid INTEGER PRIMARY KEY);
         DELETE FROM temp.orphan;",
    )
    .map_err(|e| e.to_string())?;
    let result = write(conn, wt, &changes, &gone, &mut skipped);
    match result {
        Ok(()) => conn
            .execute_batch("COMMIT")
            .map(|_| skipped)
            .map_err(|e| e.to_string()),
        Err(e) => {
            let _ = conn.execute_batch("ROLLBACK");
            Err(e)
        }
    }
}

fn write(
    conn: &Connection,
    wt: i64,
    changes: &[Change],
    gone: &[(String, i64)],
    skipped: &mut Vec<String>,
) -> Res<()> {
    let err = |e: rusqlite::Error| e.to_string();
    for c in changes {
        let f = &c.input;
        // a slower writer must not put older bytes over a newer entry
        if stat(&f.abs) != Some((f.size, f.mtime)) {
            skipped.push(f.rel.clone());
            continue;
        }
        let Some(parsed) = &c.parsed else {
            conn.execute(
                "UPDATE manifest SET seen = ?3 WHERE wt = ?1 AND path = ?2 AND size = ?4 AND mtime = ?5",
                params![wt, f.rel, c.seen, f.size, f.mtime],
            )
            .map_err(err)?;
            continue;
        };
        let inserted = conn
            .execute(
                "INSERT OR IGNORE INTO blob(hash, kind) VALUES (?1, ?2)",
                params![c.hash, f.kind()],
            )
            .map_err(err)?
            == 1;
        let rid: i64 = conn
            .query_row(
                "SELECT rid FROM blob WHERE hash = ?1 AND kind = ?2",
                params![c.hash, f.kind()],
                |r| r.get(0),
            )
            .map_err(err)?;
        if inserted {
            match parsed {
                Some(p) => insert_parsed(conn, rid, p)?,
                // collected by another writer since the walk looked: parse it now
                None => {
                    let bytes =
                        fs::read(&f.abs).map_err(|e| format!("{}: {e}", f.abs.display()))?;
                    insert_parsed(conn, rid, &parse(f, &bytes))?;
                }
            }
        }
        // a docs directory's markdown counts only when it is a yajna page
        let role = if f.role == "doc" {
            let ours: Option<(String, String)> = conn
                .query_row("SELECT id, type FROM page WHERE rid = ?1", [rid], |r| {
                    Ok((r.get(0)?, r.get(1)?))
                })
                .optional()
                .map_err(err)?;
            match ours {
                Some((id, t)) if !id.starts_with('@') && !t.is_empty() => "doc",
                _ => "ignored",
            }
        } else {
            f.role
        };
        let before: Option<(i64, String)> = conn
            .query_row(
                "SELECT rid, role FROM manifest WHERE wt = ?1 AND path = ?2",
                params![wt, f.rel],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .map_err(err)?;
        if let Some((old, old_role)) = &before {
            tally(conn, wt, *old, old_role, -1)?;
        }
        tally(conn, wt, rid, role, 1)?;
        let old = before.map(|(r, _)| r);
        conn.execute(
            "INSERT OR REPLACE INTO manifest(wt, path, rid, size, mtime, seen, role, owner)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![wt, f.rel, rid, f.size, f.mtime, c.seen, role, f.owner],
        )
        .map_err(err)?;
        if let Some(old) = old.filter(|o| *o != rid) {
            conn.execute("INSERT OR IGNORE INTO temp.orphan VALUES (?1)", [old])
                .map_err(err)?;
        }
    }
    let changed = !changes.iter().all(|c| c.parsed.is_none()) || !gone.is_empty();
    for (path, rid) in gone {
        // gone at the walk; still gone now?
        let role: Option<String> = conn
            .query_row(
                "SELECT role FROM manifest WHERE wt = ?1 AND path = ?2 AND rid = ?3",
                params![wt, path, rid],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        if let Some(role) = &role {
            tally(conn, wt, *rid, role, -1)?;
        }
        let n = conn
            .execute(
                "DELETE FROM manifest WHERE wt = ?1 AND path = ?2 AND rid = ?3",
                params![wt, path, rid],
            )
            .map_err(err)?;
        if n > 0 {
            conn.execute("INSERT OR IGNORE INTO temp.orphan VALUES (?1)", [rid])
                .map_err(err)?;
        }
    }
    // what was rendered from the worktree before this is stale (ADR-0054)
    if changed {
        conn.execute(
            "UPDATE worktree SET generation = generation + 1 WHERE wt = ?1",
            [wt],
        )
        .map_err(err)?;
    }
    collect_orphans(conn)
}

/// Adds (`sign` 1) or takes away (-1) what the file `rid` counts for in worktree `wt` as
/// `role`: its page by type, project and status, and its checkboxes.
fn tally(conn: &Connection, wt: i64, rid: i64, role: &str, sign: i64) -> Res<()> {
    let err = |e: rusqlite::Error| e.to_string();
    if matches!(role, "page" | "doc") {
        conn.execute(
            "INSERT INTO wt_count(wt, type, project, status, n)
             SELECT ?1, type, COALESCE(project, ''), COALESCE(status, ''), ?3 FROM page WHERE rid = ?2
             ON CONFLICT(wt, type, project, status) DO UPDATE SET n = n + excluded.n",
            params![wt, rid, sign],
        )
        .map_err(err)?;
    }
    if matches!(role, "page" | "doc" | "tasks") {
        conn.execute(
            "INSERT INTO wt_task(wt, open, total)
             SELECT ?1, ?3 * COALESCE(sum(done = 0), 0), ?3 * count(*) FROM ptask WHERE rid = ?2
             ON CONFLICT(wt) DO UPDATE SET open = open + excluded.open, total = total + excluded.total",
            params![wt, rid, sign],
        )
        .map_err(err)?;
    }
    Ok(())
}

fn insert_parsed(conn: &Connection, rid: i64, p: &Parsed) -> Res<()> {
    let err = |e: rusqlite::Error| e.to_string();
    if let Some(PageRow {
        id,
        ptype,
        title,
        cols,
        tags,
        review,
    }) = &p.page
    {
        conn.execute(
            "INSERT INTO page VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)",
            params![
                rid, id, ptype, title, cols[0], cols[1], cols[2], cols[3], cols[4], cols[5],
                cols[6], tags, review
            ],
        )
        .map_err(err)?;
    }
    if let Some((meta, body, checks)) = &p.text {
        conn.execute(
            "INSERT INTO ptext VALUES (?1,?2,?3,?4)",
            params![rid, meta, body, checks],
        )
        .map_err(err)?;
    }
    for (src, dst, ns, version, context, note) in &p.links {
        conn.execute(
            "INSERT INTO plink VALUES (?1,?2,?3,?4,?5,?6,?7)",
            params![rid, src, dst, ns, version, context, note],
        )
        .map_err(err)?;
    }
    for (line, date, author, time, text) in &p.logs {
        conn.execute(
            "INSERT INTO plog(rid, line, date, author, time, text) VALUES (?1,?2,?3,?4,?5,?6)",
            params![rid, line, date, author, time, text],
        )
        .map_err(err)?;
        conn.execute(
            "INSERT INTO plogfts(rowid, text, author) VALUES (last_insert_rowid(), ?1, ?2)",
            params![text, author],
        )
        .map_err(err)?;
    }
    if let (Some(page), Some((_, body, _))) = (&p.page, &p.text) {
        conn.execute(
            "INSERT INTO pfts(rowid, id, title, tags, body) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![rid, page.id, page.title, page.tags, body],
        )
        .map_err(err)?;
    }
    for (line, id) in &p.mentions {
        conn.execute(
            "INSERT INTO pmention VALUES (?1,?2,?3)",
            params![rid, line, id],
        )
        .map_err(err)?;
    }
    for (line, id, section, done, text) in &p.tasks {
        conn.execute(
            "INSERT INTO ptask VALUES (?1,?2,?3,?4,?5,?6)",
            params![rid, line, id, section, *done as i64, text],
        )
        .map_err(err)?;
    }
    for (src, key) in &p.citations {
        conn.execute(
            "INSERT INTO pcitation VALUES (?1,?2,?3)",
            params![rid, src, key],
        )
        .map_err(err)?;
    }
    for (run, finished, key, value, num) in &p.results {
        conn.execute(
            "INSERT INTO presult VALUES (?1,?2,?3,?4,?5,?6)",
            params![rid, run, finished, key, value, num],
        )
        .map_err(err)?;
    }
    Ok(())
}

/// What a file's bytes say, as rows; a function of the bytes and how they are read alone.
fn parse(f: &Input, bytes: &[u8]) -> Parsed {
    let mut out = Parsed::default();
    let Ok(text) = std::str::from_utf8(bytes) else {
        return out;
    };
    let text = if text.contains('\r') {
        text.replace("\r\n", "\n")
    } else {
        text.to_string()
    };
    match f.kind() {
        "tasks" => parse_tasks(&mut out, None, &text),
        "results" => parse_results(&mut out, &text),
        _ => parse_page(&mut out, &text),
    }
    out
}

fn parse_page(out: &mut Parsed, text: &str) {
    let (meta, body) = split_frontmatter(text);
    let Some(meta) = meta else {
        out.text = Some((None, body, None));
        return;
    };
    let checks = validate::checks(&meta, &body, text.lines().count());
    out.text = Some((
        Some(Value::Object(meta.clone()).to_string()),
        body.clone(),
        Some(serde_json::to_string(&checks).unwrap_or_default()),
    ));
    let ptype = meta.get("type").and_then(|v| v.as_str()).unwrap_or("");
    if ptype == "log" {
        // line numbers count from the top of the file, frontmatter included
        let offset = text.lines().count().saturating_sub(body.lines().count());
        parse_log(out, &meta, &body, offset);
        return;
    }
    // Reference notes have no ID; `@citekey` is their key in every table.
    let id = match meta.get("id").and_then(|v| v.as_str()) {
        Some(id) => id.to_string(),
        None if ptype == "reference" => format!(
            "@{}",
            meta.get("citekey").and_then(|v| v.as_str()).unwrap_or("")
        ),
        None => return,
    };
    let s = |k: &str| meta.get(k).and_then(|v| v.as_str()).map(str::to_string);
    let title = s("title").unwrap_or_else(|| id.clone());
    let tags: Vec<String> = meta
        .get("tags")
        .and_then(|v| v.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|t| t.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    out.page = Some(PageRow {
        id: id.clone(),
        ptype: ptype.to_string(),
        title,
        cols: [
            "status",
            "kind",
            "outcome",
            "project",
            "experiment",
            "created",
            "author",
        ]
        .iter()
        .map(|k| s(k))
        .collect(),
        tags: tags.join(" "),
        review: s("review"),
    });

    // Links: frontmatter fields, body [[links]], protocol step attributes.
    let page_type = meta.get("type").and_then(|v| v.as_str());
    for (k, v) in &meta {
        if k == "id" || is_path_field(page_type, k) {
            continue;
        }
        let mut local = BTreeSet::new();
        let mut ns = Vec::new();
        ids_in(v, &mut local, &mut ns);
        for dst in local {
            out.links
                .push((id.clone(), dst, None, None, k.clone(), None));
        }
        for (n, dst) in ns {
            out.links
                .push((id.clone(), dst, Some(n), None, k.clone(), None));
        }
    }
    let prose = crate::vault::without_code(&body);
    // the one-line descriptions of listed links, by target
    let mut notes: BTreeMap<String, String> = BTreeMap::new();
    for m in LISTED_RE.captures_iter(&prose) {
        let target = m[1].trim().split('@').next().unwrap_or("").to_string();
        if !m[2].is_empty() {
            notes.insert(target, m[2].to_string());
        }
    }
    for m in LINK_RE.captures_iter(&prose) {
        let target = m[1].trim();
        let (target, version) = match target.split_once('@') {
            Some((t, v)) => (t, Some(v.to_string())),
            None => (target, None),
        };
        let Some(c) = NS_ID_RE.captures(target) else {
            continue;
        };
        if c.get(0).map(|m| m.as_str()) != Some(target) {
            continue;
        }
        let ns = c.get(1).map(|m| m.as_str().to_string());
        let note = notes.get(target).cloned();
        out.links.push((
            id.clone(),
            c[2].to_string(),
            ns,
            version,
            "body".into(),
            note,
        ));
    }
    if ptype == "protocol" {
        let (steps, _) = parse_steps(&body);
        for step in steps {
            let Some(attrs) = step.attrs else { continue };
            let mut local = BTreeSet::new();
            let mut ns = Vec::new();
            ids_in(&Value::Object(attrs), &mut local, &mut ns);
            for dst in local {
                out.links.push((
                    id.clone(),
                    dst,
                    None,
                    None,
                    format!("step {}", step.number),
                    None,
                ));
            }
        }
    }
    for key in refs::citations(&prose) {
        out.citations.push((id.clone(), key));
    }
    parse_tasks(out, Some(&id), &body);
}

fn parse_log(out: &mut Parsed, meta: &serde_json::Map<String, Value>, body: &str, offset: usize) {
    let date = meta
        .get("date")
        .map(|v| match v {
            Value::String(s) => s.clone(),
            other => other.to_string(),
        })
        .unwrap_or_default();
    let author = meta
        .get("author")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    for (i, line) in body.lines().enumerate() {
        let Some(m) = LOG_LINE_RE.captures(line) else {
            continue;
        };
        let lineno = (offset + i + 1) as i64;
        out.logs.push((
            lineno,
            date.clone(),
            author.clone(),
            m[1].to_string(),
            m[2].to_string(),
        ));
        let mut seen = BTreeSet::new();
        for c in NS_ID_RE.captures_iter(&m[2]) {
            if c.get(1).is_some() {
                continue;
            }
            if seen.insert(c[2].to_string()) {
                out.mentions.push((lineno, c[2].to_string()));
            }
        }
    }
}

fn parse_tasks(out: &mut Parsed, id: Option<&str>, text: &str) {
    let mut section: Option<String> = None;
    for (i, line) in text.lines().enumerate() {
        if line.starts_with('#') {
            section = Some(line.trim_start_matches('#').trim().to_string());
            continue;
        }
        let Some(m) = TASK_RE.captures(line) else {
            continue;
        };
        out.tasks.push((
            (i + 1) as i64,
            id.map(str::to_string),
            section.clone(),
            m[1].eq_ignore_ascii_case("x"),
            m[2].to_string(),
        ));
    }
}

/// A `results.tsv`: one row per run per metric.
fn parse_results(out: &mut Parsed, text: &str) {
    let mut reader = csv::ReaderBuilder::new()
        .delimiter(b'\t')
        .flexible(true)
        .from_reader(text.as_bytes());
    let Ok(headers) = reader
        .headers()
        .map(|h| h.iter().map(str::to_string).collect::<Vec<String>>())
    else {
        return;
    };
    for rec in reader.records().flatten() {
        let cell = |name: &str| {
            headers
                .iter()
                .position(|h| h == name)
                .and_then(|i| rec.get(i))
                .unwrap_or("")
                .to_string()
        };
        let run = cell("run");
        let finished = cell("finished");
        for (i, h) in headers.iter().enumerate() {
            if h == "run" || h == "finished" {
                continue;
            }
            let value = rec.get(i).unwrap_or("");
            if value.is_empty() {
                continue;
            }
            out.results.push((
                run.clone(),
                finished.clone(),
                h.clone(),
                value.to_string(),
                value.parse::<f64>().ok(),
            ));
        }
    }
}

impl Index {
    /// How many pages of each type there are, kept (ADR-0053).
    pub fn type_counts(&self) -> BTreeMap<String, usize> {
        self.counts(
            "SELECT type, sum(n) FROM wt_count WHERE wt = ?1 GROUP BY type",
            params![self.wt],
        )
    }

    /// How many pages of a type a project has, by status, kept.
    pub fn status_counts(&self, ptype: &str, project: &str) -> BTreeMap<String, usize> {
        self.counts(
            "SELECT status, sum(n) FROM wt_count WHERE wt = ?1 AND type = ?2 AND project = ?3 GROUP BY status",
            params![self.wt, ptype, project],
        )
    }

    /// How many pages of a type, of a project too when given, kept.
    pub fn kept_count(&self, ptype: &str, project: Option<&str>) -> usize {
        let sql = "SELECT COALESCE(sum(n), 0) FROM wt_count WHERE wt = ?1 AND type = ?2 AND (?3 IS NULL OR project = ?3)";
        self.conn
            .query_row(sql, params![self.wt, ptype, project], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap_or(0) as usize
    }

    /// Open checkboxes and all of them, kept.
    pub fn task_counts(&self) -> (usize, usize) {
        self.conn
            .query_row(
                "SELECT open, total FROM wt_task WHERE wt = ?1",
                [self.wt],
                |r| Ok((r.get::<_, i64>(0)? as usize, r.get::<_, i64>(1)? as usize)),
            )
            .unwrap_or((0, 0))
    }

    /// The pages waiting for a human: `review: pending` (a draft conclusion among them).
    pub fn pending(&self) -> Vec<Entity> {
        let Ok(mut st) = self.conn.prepare(
            "SELECT p.id,p.type,p.title,p.status,p.kind,p.outcome,p.project,p.experiment,p.created,p.author,p.tags,m.path,x.meta,x.body
             FROM main.page p JOIN main.manifest m ON m.rid = p.rid AND +m.wt = ?1 AND m.role IN ('page', 'doc')
             JOIN main.ptext x ON x.rid = p.rid WHERE p.review = 'pending' ORDER BY p.created, p.id",
        ) else {
            return Vec::new();
        };
        st.query_map([self.wt], Entity::from_row)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    fn counts(&self, sql: &str, args: impl rusqlite::Params) -> BTreeMap<String, usize> {
        let Ok(mut st) = self.conn.prepare(sql) else {
            return BTreeMap::new();
        };
        st.query_map(args, |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?)))
            .map(|rows| {
                rows.flatten()
                    .filter(|(_, n)| *n > 0)
                    .map(|(k, n)| (k, n as usize))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// In a debug build, the kept counts against a count of the views: the tests' check that
    /// keeping them is right.
    #[cfg(debug_assertions)]
    fn check_counts(&self) {
        // one snapshot: another process may write between the two reads
        let _ = self.conn.execute_batch("BEGIN");
        let kept = self.counts(
            "SELECT type || '/' || project || '/' || status, n FROM wt_count WHERE wt = ?1",
            [self.wt],
        );
        let counted = self.counts(
            "SELECT type || '/' || COALESCE(project, '') || '/' || COALESCE(status, ''), count(*) FROM entity GROUP BY 1",
            [],
        );
        assert_eq!(kept, counted, "kept page counts");
        let (open, total) = self.task_counts();
        let counted_tasks = (self.tasks_count(false), self.tasks_count(true));
        // every page and log line searchable once, and nothing else
        let n = |sql: &str| {
            self.conn
                .query_row(sql, [], |r| r.get::<_, i64>(0))
                .unwrap_or(-1)
        };
        let searchable = (
            n("SELECT count(*) FROM pfts"),
            n("SELECT count(*) FROM plogfts"),
        );
        let parsed = (
            n("SELECT count(*) FROM page p JOIN ptext x ON x.rid = p.rid"),
            n("SELECT count(*) FROM plog"),
        );
        let _ = self.conn.execute_batch("COMMIT");
        assert_eq!(searchable, parsed, "search rows");
        assert_eq!((open, total), counted_tasks, "kept task counts");
    }

    /// A number that changes whenever this worktree's indexed files do: what a page
    /// rendered from the index is kept under.
    pub fn generation(&self) -> i64 {
        self.conn
            .query_row(
                "SELECT generation FROM worktree WHERE wt = ?1",
                [self.wt],
                |r| r.get(0),
            )
            .unwrap_or(0)
    }

    pub fn count(&self, table: &str) -> i64 {
        self.conn
            .query_row(&format!("SELECT count(*) FROM {table}"), [], |r| r.get(0))
            .unwrap_or(0)
    }

    pub fn entity(&self, id: &str) -> Option<Entity> {
        self.conn
            .query_row(
                "SELECT id,type,title,status,kind,outcome,project,experiment,created,author,tags,path,meta,body FROM entity WHERE id = ?1",
                [id],
                Entity::from_row,
            )
            .ok()
    }

    /// The page with this ID, or the one that had it before `yajna migrate-ids`: (its ID,
    /// its path relative to the vault root).
    pub fn path_of(&self, ident: &str) -> Option<(String, String)> {
        self.conn
            .query_row(
                "SELECT id, path FROM entity WHERE id = ?1 ORDER BY path LIMIT 1",
                [ident],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .or_else(|_| {
                self.conn.query_row(
                    "SELECT id, path FROM entity WHERE json_extract(meta, '$.previous_id') = ?1 ORDER BY path LIMIT 1",
                    [ident],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
            })
            .ok()
    }

    /// The current ID for `ident`: itself, or the ID of the page it was migrated to.
    pub fn canonical_id(&self, ident: &str) -> String {
        self.path_of(ident)
            .map(|(id, _)| id)
            .unwrap_or_else(|| ident.to_string())
    }

    /// Every markdown page of the worktree with what `validate` keeps of it, in the order
    /// `Vault::pages` gives: the vault's, then the docs directories', each by path.
    pub fn pages(&self, vault: &Vault) -> Vec<(crate::vault::Page, Option<validate::Checks>)> {
        let Ok(mut st) = self
            .conn
            .prepare("SELECT path, meta, body, checks FROM page_text")
        else {
            return Vec::new();
        };
        let mut rows: Vec<(String, Option<String>, String, Option<String>)> = st
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default();
        let notes = rel(&vault.notes, &vault.root).to_string();
        let under = format!("{notes}/");
        rows.sort_by_cached_key(|(p, ..)| {
            let outside = !(notes.is_empty() || p.starts_with(&under));
            (
                outside,
                p.split('/').map(str::to_string).collect::<Vec<_>>(),
            )
        });
        rows.into_iter()
            .map(|(p, meta, body, checks)| {
                let meta = meta.and_then(|m| match serde_json::from_str(&m) {
                    Ok(Value::Object(m)) => Some(m),
                    _ => None,
                });
                let page = crate::vault::Page {
                    path: vault.root.join(p),
                    meta,
                    body,
                };
                (page, checks.and_then(|c| serde_json::from_str(&c).ok()))
            })
            .collect()
    }

    /// The frontmatter and kept checks of the page with this ID: (path, frontmatter, checks).
    pub fn page_checks(
        &self,
        id: &str,
    ) -> Option<(String, serde_json::Map<String, Value>, validate::Checks)> {
        let (path, meta, checks): (String, String, String) = self
            .conn
            .query_row(
                "SELECT t.path, t.meta, t.checks FROM entity e JOIN page_text t ON t.path = e.path
                 WHERE e.id = ?1 ORDER BY e.path LIMIT 1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .ok()?;
        let Value::Object(meta) = serde_json::from_str(&meta).ok()? else {
            return None;
        };
        Some((path, meta, serde_json::from_str(&checks).ok()?))
    }

    /// Another page with this ID than the one at `path`, the first by path.
    pub fn other_path(&self, id: &str, path: &str) -> Option<String> {
        self.conn
            .query_row(
                "SELECT path FROM entity WHERE id = ?1 AND path <> ?2 ORDER BY path LIMIT 1",
                [id, path],
                |r| r.get(0),
            )
            .ok()
    }

    pub fn entities(&self, where_sql: &str, args: &[&dyn rusqlite::ToSql]) -> Vec<Entity> {
        let sql = format!(
            "SELECT id,type,title,status,kind,outcome,project,experiment,created,author,tags,path,meta,body FROM entity {where_sql} ORDER BY created, id"
        );
        let Ok(mut st) = self.conn.prepare(&sql) else {
            return Vec::new();
        };
        st.query_map(args, Entity::from_row)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// At most `n` entities matching `where_sql` (which may be empty, its parameters
    /// numbered from 1), newest first (`created`, then ID, both descending), after the one
    /// whose key is `after` (ADR-0053).
    pub fn entities_window(
        &self,
        where_sql: &str,
        args: &[&dyn rusqlite::ToSql],
        after: Option<(&str, &str)>,
        n: usize,
    ) -> Vec<Entity> {
        let k = args.len();
        let mut clause = where_sql.trim().to_string();
        let mut all: Vec<&dyn rusqlite::ToSql> = args.to_vec();
        if let Some((created, id)) = &after {
            let cond = format!("(COALESCE(created, ''), id) < (?{}, ?{})", k + 1, k + 2);
            clause = if clause.is_empty() {
                format!("WHERE {cond}")
            } else {
                format!("{clause} AND {cond}")
            };
            all.push(created);
            all.push(id);
        }
        let sql = format!(
            "SELECT id,type,title,status,kind,outcome,project,experiment,created,author,tags,path,meta,body FROM entity {clause} ORDER BY COALESCE(created, '') DESC, id DESC LIMIT {n}"
        );
        let Ok(mut st) = self.conn.prepare(&sql) else {
            return Vec::new();
        };
        st.query_map(all.as_slice(), Entity::from_row)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// How many entities match `where_sql`.
    pub fn count_where(&self, where_sql: &str, args: &[&dyn rusqlite::ToSql]) -> usize {
        self.conn
            .query_row(
                &format!("SELECT count(*) FROM entity {where_sql}"),
                args,
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n as usize)
            .unwrap_or(0)
    }

    /// At most `n` pages whose words match `query` (an FTS5 query), newest first after the
    /// key `after`, or by rank (`rank` gives the offset to start at) (ADR-0053).
    pub fn search_pages(
        &self,
        query: &str,
        rank: Option<usize>,
        after: Option<(&str, &str)>,
        n: usize,
    ) -> Vec<Entity> {
        let from = "FROM pfts f JOIN main.page p ON p.rid = f.rowid
             JOIN main.manifest m ON m.rid = p.rid AND +m.wt = ?1 AND m.role IN ('page', 'doc')
             JOIN main.ptext x ON x.rid = p.rid WHERE pfts MATCH ?2";
        let cols = "p.id,p.type,p.title,p.status,p.kind,p.outcome,p.project,p.experiment,p.created,p.author,p.tags,m.path,x.meta,x.body";
        let (sql, a, b) = match (rank, after) {
            (Some(off), _) => (
                format!("SELECT {cols} {from} ORDER BY bm25(pfts, 10.0, 6.0, 4.0, 1.0), p.created DESC LIMIT {n} OFFSET {off}"),
                String::new(),
                String::new(),
            ),
            (None, Some((c, i))) => (
                format!("SELECT {cols} {from} AND (COALESCE(p.created, ''), p.id) < (?3, ?4) ORDER BY COALESCE(p.created, '') DESC, p.id DESC LIMIT {n}"),
                c.to_string(),
                i.to_string(),
            ),
            (None, None) => (
                format!("SELECT {cols} {from} AND ?3 = ?4 ORDER BY COALESCE(p.created, '') DESC, p.id DESC LIMIT {n}"),
                String::new(),
                String::new(),
            ),
        };
        let run = || -> rusqlite::Result<Vec<Entity>> {
            let mut st = self.conn.prepare(&sql)?;
            let rows = if rank.is_some() {
                st.query_map(params![self.wt, query], Entity::from_row)?
                    .flatten()
                    .collect()
            } else {
                st.query_map(params![self.wt, query, a, b], Entity::from_row)?
                    .flatten()
                    .collect()
            };
            Ok(rows)
        };
        run().unwrap_or_default()
    }

    /// How many pages match `query`, counted up to `cap`.
    pub fn search_count(&self, query: &str, cap: usize) -> usize {
        self.conn
            .query_row(
                &format!(
                    "SELECT count(*) FROM (SELECT 1 FROM pfts f JOIN main.manifest m ON m.rid = f.rowid AND +m.wt = ?1
                     AND m.role IN ('page', 'doc') WHERE pfts MATCH ?2 LIMIT {cap})"
                ),
                params![self.wt, query],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0) as usize
    }

    /// At most `n` log lines whose words match `query`, newest first after `after`, and how
    /// many match, counted up to `cap`.
    pub fn search_log(
        &self,
        query: &str,
        after: Option<&LogKey>,
        n: usize,
        cap: usize,
    ) -> (Vec<LogEntry>, usize) {
        let from = "FROM plogfts f JOIN main.plog e ON e.lid = f.rowid
             JOIN main.manifest m ON m.rid = e.rid AND +m.wt = ?1 AND m.role IN ('page', 'doc') WHERE plogfts MATCH ?2";
        let k = after
            .cloned()
            .unwrap_or_else(|| ("\u{10ffff}".into(), String::new(), String::new(), 0));
        let sql = format!(
            "SELECT m.path, e.line, e.date, e.author, e.time, e.text {from}
             AND ((e.date, e.time) < (?3, ?4) OR ((e.date, e.time) = (?3, ?4) AND (m.path, e.line) > (?5, ?6)))
             ORDER BY e.date DESC, e.time DESC, m.path, e.line LIMIT {n}"
        );
        let rows = self
            .conn
            .prepare(&sql)
            .and_then(|mut st| {
                st.query_map(
                    params![self.wt, query, k.0, k.1, k.2, k.3],
                    LogEntry::from_row,
                )
                .map(|r| r.flatten().collect::<Vec<_>>())
            })
            .unwrap_or_default();
        let total = self
            .conn
            .query_row(
                &format!("SELECT count(*) FROM (SELECT 1 {from} LIMIT {cap})"),
                params![self.wt, query],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0) as usize;
        (rows, total)
    }

    /// The projects the pages `src` links to belong to: a project page to itself, any
    /// other to its `project:`. What decides the scope of a page that names none (ADR-0043),
    /// asked for the one page about to be shown (ADR-0053).
    pub fn link_owners(&self, src: &str) -> BTreeSet<String> {
        let Ok(mut st) = self.conn.prepare(
            "SELECT DISTINCT CASE WHEN d.type = 'project' THEN d.id ELSE d.project END
             FROM link l JOIN entity d ON d.id = l.dst WHERE l.src = ?1 AND l.ns IS NULL",
        ) else {
            return BTreeSet::new();
        };
        st.query_map([src], |r| r.get::<_, Option<String>>(0))
            .map(|rows| rows.flatten().flatten().collect())
            .unwrap_or_default()
    }

    /// At most `n` checkboxes, open ones or all, in file order after `(path, line)`.
    pub fn tasks_window(&self, done: bool, after: Option<(&str, i64)>, n: usize) -> Vec<Task> {
        let (p, l) = after.unwrap_or(("", 0));
        let Ok(mut st) = self.conn.prepare(&format!(
            "SELECT path, line, id, section, done, text FROM task WHERE (done = 0 OR ?1) AND (path, line) > (?2, ?3) ORDER BY path, line LIMIT {n}"
        )) else {
            return Vec::new();
        };
        st.query_map(params![done, p, l], |r| {
            Ok(Task {
                path: r.get(0)?,
                line: r.get(1)?,
                id: r.get(2)?,
                section: r.get(3)?,
                done: r.get::<_, i64>(4)? != 0,
                text: r.get(5)?,
            })
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    }

    /// How many checkboxes, open ones or all, counted: what the kept counts are checked
    /// against.
    #[cfg(debug_assertions)]
    pub fn tasks_count(&self, done: bool) -> usize {
        self.conn
            .query_row(
                "SELECT count(*) FROM task WHERE done = 0 OR ?1",
                [done],
                |r| r.get::<_, i64>(0),
            )
            .map(|n| n as usize)
            .unwrap_or(0)
    }

    /// At most `n` log lines, newest first (date and time descending; within a minute in
    /// file order), after the one whose key is `after`: (date, time, path, line).
    pub fn log_window(&self, after: Option<&LogKey>, n: usize) -> Vec<LogEntry> {
        let cols = "path, line, date, author, time, text";
        let order = "ORDER BY date DESC, time DESC, path, line";
        let rows = match after {
            None => self.conn.prepare(&format!("SELECT {cols} FROM log_entry {order} LIMIT {n}")).and_then(|mut st| {
                st.query_map([], LogEntry::from_row).map(|r| r.flatten().collect::<Vec<_>>())
            }),
            Some(k) => self
                .conn
                .prepare(&format!(
                    "SELECT {cols} FROM log_entry WHERE (date, time) < (?1, ?2) OR ((date, time) = (?1, ?2) AND (path, line) > (?3, ?4)) {order} LIMIT {n}"
                ))
                .and_then(|mut st| {
                    st.query_map(params![k.0, k.1, k.2, k.3], LogEntry::from_row)
                        .map(|r| r.flatten().collect::<Vec<_>>())
                }),
        };
        rows.unwrap_or_default()
    }

    /// How many log lines there are.
    pub fn log_count(&self) -> usize {
        self.count("log_entry") as usize
    }

    /// The first `n` distinct pages linking to `id`, with the context of each link, and
    /// how many there are.
    pub fn backlinks_first(&self, id: &str, n: usize) -> (Vec<(String, String)>, usize) {
        let total = self
            .conn
            .query_row(
                "SELECT count(DISTINCT src) FROM link WHERE dst = ?1 AND ns IS NULL",
                [id],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0) as usize;
        let Ok(mut st) = self.conn.prepare(&format!(
            "SELECT src, min(context) FROM link WHERE dst = ?1 AND ns IS NULL GROUP BY src ORDER BY src LIMIT {n}"
        )) else {
            return (Vec::new(), total);
        };
        let rows = st
            .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default();
        (rows, total)
    }

    /// The latest `n` log entries mentioning `id`, oldest first, and how many there are.
    pub fn mentions_latest(&self, id: &str, n: usize) -> (Vec<LogEntry>, usize) {
        let total = self
            .conn
            .query_row("SELECT count(*) FROM mention WHERE id = ?1", [id], |r| {
                r.get::<_, i64>(0)
            })
            .unwrap_or(0) as usize;
        let Ok(mut st) = self.conn.prepare(&format!(
            "SELECT l.path, l.line, l.date, l.author, l.time, l.text FROM log_entry l JOIN mention m ON m.path = l.path AND m.line = l.line WHERE m.id = ?1 ORDER BY l.date DESC, l.time DESC, l.path DESC LIMIT {n}"
        )) else {
            return (Vec::new(), total);
        };
        let mut rows: Vec<LogEntry> = st
            .query_map([id], LogEntry::from_row)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default();
        rows.reverse();
        (rows, total)
    }

    /// Links into `id`: (src, context).
    pub fn backlinks(&self, id: &str) -> Vec<(String, String)> {
        let Ok(mut st) = self
            .conn
            .prepare("SELECT DISTINCT src, context FROM link WHERE dst = ?1 AND ns IS NULL ORDER BY src, context")
        else {
            return Vec::new();
        };
        st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// Links out of `id`: (dst with namespace, version, context).
    pub fn links(&self, id: &str) -> Vec<(String, Option<String>, String)> {
        let Ok(mut st) = self.conn.prepare(
            "SELECT CASE WHEN ns IS NULL THEN dst ELSE ns || '/' || dst END, version, context FROM link WHERE src = ?1 ORDER BY context, dst",
        ) else {
            return Vec::new();
        };
        st.query_map([id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// Every link within this notebook: (src, dst).
    pub fn local_links(&self) -> Vec<(String, String)> {
        let Ok(mut st) = self
            .conn
            .prepare("SELECT DISTINCT src, dst FROM link WHERE ns IS NULL")
        else {
            return Vec::new();
        };
        st.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// Log entries mentioning `id`, oldest first.
    pub fn mentions(&self, id: &str) -> Vec<LogEntry> {
        let Ok(mut st) = self.conn.prepare(
            "SELECT l.path, l.line, l.date, l.author, l.time, l.text FROM log_entry l JOIN mention m ON m.path = l.path AND m.line = l.line WHERE m.id = ?1 ORDER BY l.date, l.time, l.path",
        ) else {
            return Vec::new();
        };
        st.query_map([id], LogEntry::from_row)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    pub fn log(&self) -> Vec<LogEntry> {
        let Ok(mut st) = self
            .conn
            .prepare("SELECT path, line, date, author, time, text FROM log_entry ORDER BY date, time, path, line")
        else {
            return Vec::new();
        };
        st.query_map([], LogEntry::from_row)
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    }

    /// Metrics of an experiment's runs: run -> (finished, [(key, value, num)]).
    pub fn results(&self, experiment: &str) -> Vec<RunRow> {
        let Ok(mut st) = self.conn.prepare(
            "SELECT run, finished, key, value, num FROM run_result WHERE experiment = ?1 ORDER BY finished, run",
        ) else {
            return Vec::new();
        };
        let mut rows: Vec<RunRow> = Vec::new();
        let it = st
            .query_map([experiment], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<f64>>(4)?,
                ))
            })
            .map(|x| x.flatten().collect::<Vec<_>>())
            .unwrap_or_default();
        for (run, finished, key, value, num) in it {
            match rows.iter_mut().find(|r| r.run == run) {
                Some(row) => row.metrics.push((key, value, num)),
                None => rows.push(RunRow {
                    run,
                    finished: finished.unwrap_or_default(),
                    metrics: vec![(key, value, num)],
                }),
            }
        }
        rows
    }

    /// The one line on `dst` in its parent `src`'s list: its own `asks:` and `found:`
    /// (ADR-0056), or, before a notebook is migrated, the line `src` gives it in a
    /// `- [[dst]] ...` list item.
    pub fn note(&self, src: &str, dst: &str) -> Option<String> {
        if let Some(line) = self.entity(dst).and_then(|e| own_line(&e.meta)) {
            return Some(line);
        }
        self.conn
            .query_row(
                "SELECT note FROM link WHERE src = ?1 AND dst = ?2 AND note IS NOT NULL LIMIT 1",
                [src, dst],
                |r| r.get(0),
            )
            .ok()
    }

    pub fn tasks(&self, done: bool) -> Vec<Task> {
        let Ok(mut st) = self.conn.prepare(
            "SELECT path, line, id, section, done, text FROM task WHERE done = 0 OR ?1 ORDER BY path, line",
        ) else {
            return Vec::new();
        };
        st.query_map([done], |r| {
            Ok(Task {
                path: r.get(0)?,
                line: r.get(1)?,
                id: r.get(2)?,
                section: r.get(3)?,
                done: r.get::<_, i64>(4)? != 0,
                text: r.get(5)?,
            })
        })
        .map(|rows| rows.flatten().collect())
        .unwrap_or_default()
    }
}

/// A page's own line: `asks; found`, either alone when the other is missing (ADR-0056).
pub fn own_line(meta: &Value) -> Option<String> {
    let field = |k: &str| {
        meta.get(k)
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
    };
    match (field("asks"), field("found")) {
        (Some(a), Some(f)) => Some(format!("{a}; {f}")),
        (Some(a), None) => Some(a.to_string()),
        (None, Some(f)) => Some(f.to_string()),
        (None, None) => None,
    }
}

#[derive(Debug, Clone)]
pub struct Entity {
    pub id: String,
    pub etype: String,
    pub title: String,
    pub status: Option<String>,
    pub kind: Option<String>,
    pub outcome: Option<String>,
    pub project: Option<String>,
    pub experiment: Option<String>,
    pub created: Option<String>,
    pub author: Option<String>,
    pub tags: Vec<String>,
    pub path: String,
    pub meta: Value,
    pub body: String,
}

impl Entity {
    fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Entity> {
        let tags: String = r.get(10)?;
        let meta: String = r.get(12)?;
        Ok(Entity {
            id: r.get(0)?,
            etype: r.get(1)?,
            title: r.get(2)?,
            status: r.get(3)?,
            kind: r.get(4)?,
            outcome: r.get(5)?,
            project: r.get(6)?,
            experiment: r.get(7)?,
            created: r.get(8)?,
            author: r.get(9)?,
            tags: tags.split_whitespace().map(str::to_string).collect(),
            path: r.get(11)?,
            meta: serde_json::from_str(&meta).unwrap_or(Value::Null),
            body: r.get(13)?,
        })
    }

    /// The first tag is the experiment's theme in the tree.
    pub fn theme(&self) -> String {
        self.tags.first().cloned().unwrap_or_default()
    }

    /// A concluded experiment no human has approved yet: an agent's draft conclusion
    /// (ADR-0042).
    pub fn draft_conclusion(&self) -> bool {
        self.etype == "experiment"
            && self.status.as_deref() == Some("concluded")
            && self.meta.get("review").and_then(|v| v.as_str()) == Some("pending")
    }
}

/// Where a log line sorts: (date, time, path, line).
pub type LogKey = (String, String, String, i64);

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub path: String,
    pub line: i64,
    pub date: String,
    pub author: String,
    pub time: String,
    pub text: String,
}

impl LogEntry {
    pub fn key(&self) -> LogKey {
        (
            self.date.clone(),
            self.time.clone(),
            self.path.clone(),
            self.line,
        )
    }

    fn from_row(r: &rusqlite::Row) -> rusqlite::Result<LogEntry> {
        Ok(LogEntry {
            path: r.get(0)?,
            line: r.get(1)?,
            date: r.get(2)?,
            author: r.get(3)?,
            time: r.get(4)?,
            text: r.get(5)?,
        })
    }
}

#[derive(Debug, Clone)]
pub struct RunRow {
    pub run: String,
    pub finished: String,
    pub metrics: Vec<(String, String, Option<f64>)>,
}

#[derive(Debug, Clone)]
pub struct Task {
    pub path: String,
    pub line: i64,
    pub id: Option<String>,
    pub section: Option<String>,
    pub done: bool,
    pub text: String,
}
