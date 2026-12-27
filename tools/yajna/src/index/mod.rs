//! The derived SQLite index (ADR-0052, `docs/index-by-content.md`):
//! markdown in, tables out. It is a cache, never the truth: it lives outside the repo, one
//! file per notebook in a repository, shared by its worktrees. What a file's bytes say is
//! parsed once and kept under the file's git blob ID; each worktree has a manifest of its
//! paths, and readers see the old tables as views of one worktree's manifest joined with
//! the parsed rows. Whoever opens it brings it up to date with a `stat` walk and reads only
//! the files that changed.

pub(crate) mod query;
pub(crate) mod update;

use std::collections::BTreeSet;
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use rusqlite::Connection;

use crate::hash::name_of;
use crate::index::update::{forget_lost_worktrees, update, Scope};
use crate::vault::{Res, Vault};

/// The binary's version names the file: tables and parser change together, and a parse
/// is never read by another version than the one that wrote it.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// Bumped with the tables or the parser between releases, so a build of the same version
/// does not read another build's rows.
const SCHEMA: u32 = 9;

/// How long a database that another process writes to is waited for.
const BUSY: Duration = Duration::from_secs(5);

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
    pub(crate) wt: i64,
    /// held while the file is open, so that nobody starts it again under us
    _used: Option<File>,
}

/// A hold on the cache file at `path`: shared by those that use it, alone for whoever starts it again.
/// Files of a database that is open are not to be unlinked: that is one way to damage it.
fn hold(path: &Path) -> Option<File> {
    let lock = path.with_extension("lock");
    let mut open = OpenOptions::new();
    let file = open
        .create(true)
        .truncate(false)
        .write(true)
        .open(lock)
        .ok()?;
    Some(file)
}
pub(crate) fn used(path: &Path) -> Option<File> {
    if let Ok(mut opened) = OPENED.lock() {
        opened.insert(path.to_path_buf());
    }
    hold(path).filter(|f| f.lock_shared().is_ok())
}

/// The cache files this process has opened, and whether SQLite met damage in one since they were last
/// looked over. A query's error is an empty answer to most who ask, so SQLite is asked to say it here.
static OPENED: Mutex<BTreeSet<PathBuf>> = Mutex::new(BTreeSet::new());
static MET_DAMAGE: AtomicBool = AtomicBool::new(false);
/// Whether anything this process asked may have been answered with less than there is.
static LACKED: AtomicBool = AtomicBool::new(false);

/// Hear of damage from SQLite itself, whichever query meets it. To be called before any database is opened.
pub(crate) fn listen_for_damage() {
    fn said(code: std::os::raw::c_int, _: &str) {
        // SQLITE_CORRUPT and SQLITE_NOTADB, in the low byte of what they are made more exact by
        if matches!(code & 0xff, 11 | 26) {
            MET_DAMAGE.store(true, Relaxed);
        }
    }
    // SAFETY: no connection is open, and the callback calls nothing of SQLite's
    let _ = unsafe { rusqlite::trace::config_log(Some(said)) };
}

/// Take away what was damaged of the files opened, if damage was met; whether an answer may lack something for it.
pub(crate) fn mend_opened() -> bool {
    if !MET_DAMAGE.swap(false, Relaxed) {
        return LACKED.load(Relaxed);
    }
    let opened = OPENED.lock().map(|o| o.clone()).unwrap_or_default();
    for path in opened.iter().filter(|p| damaged(p)) {
        // a history that cannot be read is asked of git again, so no answer lacked anything for it
        if path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("index-"))
        {
            LACKED.store(true, Relaxed);
        }
        if let Err(why) = take_away(path) {
            crate::out::warn(why);
        }
    }
    LACKED.load(Relaxed)
}

/// Whether the database at `path` is damaged, as SQLite finds when it reads all of it. One that is locked, or
/// cannot be opened for another reason, is not.
pub(crate) fn damaged(path: &Path) -> bool {
    // held as by any other that opens it
    let _held = used(path);
    reads_damaged(path)
}

fn reads_damaged(path: &Path) -> bool {
    use rusqlite::{
        Error::SqliteFailure,
        ErrorCode::{DatabaseCorrupt, NotADatabase},
    };
    if !path.exists() {
        return false;
    }
    let found = Connection::open(path).and_then(|conn| {
        conn.busy_timeout(BUSY)?;
        conn.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0))
    });
    match found {
        Ok(said) => said != "ok",
        Err(SqliteFailure(e, _)) => matches!(e.code, DatabaseCorrupt | NotADatabase),
        Err(_) => false,
    }
}

/// Take a damaged cache away, once nobody uses it; whoever opens it next starts it again. Another process
/// may have done so meanwhile, and then its new one stays.
pub(crate) fn take_away(path: &Path) -> Res<()> {
    let held = hold(path);
    if let Some(f) = &held {
        let until = Instant::now() + BUSY;
        while f.try_lock().is_err() {
            if Instant::now() > until {
                return Err(format!(
                    "{}: it is damaged, and another yajna uses it",
                    path.display()
                ));
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    if reads_damaged(path) {
        for x in ["", "-wal", "-shm"] {
            let _ = fs::remove_file(format!("{}{x}", path.display()));
        }
        crate::out::note(format!(
            "{} was damaged and is started again; it is a cache, and nothing is lost",
            path.display()
        ));
    }
    Ok(())
}

/// Look the caches of a notebook over and take away those that are damaged: what a query of an index does
/// not touch it does not notice.
pub(crate) fn mend(vault: &Vault) -> Res<()> {
    let history = crate::history::path_of(&vault.root);
    for path in std::iter::once(index_path(vault)).chain(history) {
        if damaged(&path) {
            take_away(&path)?;
        }
    }
    Ok(())
}

/// Where the index for this repo lives: `$YAJNA_CACHE`, else `$XDG_CACHE_HOME/yajna`, else
/// `~/.cache/yajna`, else the temp dir.
pub fn cache_dir() -> PathBuf {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Ok(p) = std::env::var("YAJNA_CACHE") {
        candidates.push(PathBuf::from(p));
    }
    candidates.push(crate::user::xdg("XDG_CACHE_HOME", ".cache").join("yajna"));
    candidates.push(crate::user::home().join(".cache").join("yajna"));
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
    cache_dir().join(format!("{:016x}.sqlite", name_of(&vault.root)))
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
        let root = vault.root.canonicalize();
        name_of(root.unwrap_or_else(|_| vault.root.clone()))
    })
}

/// Index files and git histories of this notebook written by other versions and unused for a day.
fn remove_old_versions(vault: &Vault) {
    let suffix = format!("-{:016x}.sqlite", notebook_key(vault));
    let mine = [
        Some(index_path(vault)),
        crate::history::path_of(&vault.root),
    ];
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
        let ours = name.starts_with("index-") || name.starts_with("git-");
        if mine.iter().flatten().any(|m| *m == p) || !ours || !name.ends_with(&suffix) {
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
            if hold(&p).is_some_and(|f| f.try_lock().is_err()) {
                continue;
            }
            for x in ["", "-wal", "-shm"] {
                let _ = fs::remove_file(format!("{}{x}", p.display()));
            }
            let _ = fs::remove_file(p.with_extension("lock"));
        }
    }
}

impl Index {
    /// The index for `vault`, brought up to date with the files: one `stat` walk, the files
    /// that differ from this worktree's manifest read and written in one short
    /// transaction. `force` reads every file again, as `yajna index` does. A page with
    /// problems is indexed like any other (ADR-0052); `validate` reports them.
    ///
    /// An index that turns out to be damaged is started again, once; any other failure, a lock above all, leaves it.
    pub fn open(vault: &Vault, force: bool) -> Res<Index> {
        let path = index_path(vault);
        // what a query before this one met
        mend_opened();
        match Self::opened(vault, &path, force) {
            Err(_) if damaged(&path) => {
                take_away(&path)?;
                Self::opened(vault, &path, force)
            }
            done => done,
        }
    }

    fn opened(vault: &Vault, path: &Path, force: bool) -> Res<Index> {
        let held = used(path);
        let conn = Self::connect(path)?;
        remove_old_versions(vault);
        let root = vault
            .root
            .canonicalize()
            .unwrap_or_else(|_| vault.root.clone());
        let root = root.to_string_lossy().to_string();
        let made = conn
            .execute("INSERT OR IGNORE INTO worktree(root) VALUES (?1)", [&root])
            .map_err(|e| e.to_string())?;
        if made > 0 {
            // new to this file, so what changed since is not all it lacks
            crate::keeper::walk_next(&vault.root);
        }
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
        let ix = Index {
            conn,
            path: path.to_path_buf(),
            wt,
            _used: held,
        };
        #[cfg(debug_assertions)]
        ix.check_counts();
        Ok(ix)
    }

    pub(crate) fn connect(path: &Path) -> Res<Connection> {
        let conn = Connection::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
        conn.busy_timeout(BUSY).map_err(|e| e.to_string())?;
        // while another makes a new file a WAL one, SQLite says at once that it is locked and waits for nothing
        let until = Instant::now() + BUSY;
        loop {
            match conn.execute_batch(DDL) {
                Err(e)
                    if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy)
                        && Instant::now() < until =>
                {
                    std::thread::sleep(Duration::from_millis(20));
                }
                done => {
                    done.map_err(|e| format!("{}: {e}", path.display()))?;
                    return Ok(conn);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Barrier;

    use super::*;

    /// SQLite answers at once that a new database is locked while another makes it a WAL one, however long it is
    /// told to wait.
    #[test]
    fn many_who_make_the_index_at_once_all_open_it() {
        let dir = tempfile::tempdir().unwrap();
        for round in 0..100 {
            let path = dir.path().join(format!("index-{round}.sqlite"));
            let all = Barrier::new(8);
            std::thread::scope(|s| {
                let open = || {
                    all.wait();
                    Index::connect(&path).map(|_| ())
                };
                let opened: Vec<_> = (0..8).map(|_| s.spawn(open)).collect();
                for o in opened {
                    assert_eq!(o.join().unwrap(), Ok(()), "round {round}");
                }
            });
        }
    }
}
