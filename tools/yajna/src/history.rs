//! What a review asks of git, each question one batch, every walk bounded by what the caller
//! holds, and every answer that is a function of object IDs kept on disk per repository
//! and never invalidated (ADR-0051). Deleting the file changes no answer, only the time.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rusqlite::{params, Connection};

use crate::git::{git, git_with_input};
use crate::hash::name_of;

const DDL: &str = "
PRAGMA journal_mode=WAL;
CREATE TABLE IF NOT EXISTS commit_info(id TEXT PRIMARY KEY, parents TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS changed(id TEXT PRIMARY KEY);
CREATE TABLE IF NOT EXISTS change(id TEXT NOT NULL, path TEXT NOT NULL, old TEXT NOT NULL,
  new TEXT NOT NULL, status TEXT NOT NULL);
CREATE INDEX IF NOT EXISTS change_id ON change(id);
CREATE TABLE IF NOT EXISTS walk(key TEXT PRIMARY KEY, ids TEXT NOT NULL);
";

/// The blob ID git writes for a side of a change that has no file.
pub(crate) const NO_BLOB: &str = "0000000000000000000000000000000000000000";

/// One file a commit changed against its first parent, with both blob IDs; paths are
/// relative to the history's root, as `--relative` gives them.
#[derive(Clone, Debug)]
pub(crate) struct Change {
    pub path: String,
    pub old: String,
    pub new: String,
    pub status: String,
}

pub(crate) struct History {
    root: PathBuf,
    db: Connection,
    /// held while the file is open (`index::used`)
    _used: Option<std::fs::File>,
}

/// Where the history of the repository `root` is in is kept; none outside git.
pub(crate) fn path_of(root: &Path) -> Option<PathBuf> {
    // paths are relative to root; a root deeper in its checkout names other paths. The number is
    // for a change of what is kept: before 0.76.1 a merge's changes were those against every parent
    repo_key(root).map(|key| crate::index::cache_dir().join(format!("git-2-{key:016x}.sqlite")))
}

/// The repository's git common directory and the top of the checkout `root` is in, from the
/// files alone: `.git` is the common directory, or a file naming a worktree's directory
/// whose `commondir` names it.
fn checkout(root: &Path) -> Option<(PathBuf, PathBuf)> {
    let mut dir = root.canonicalize().ok()?;
    loop {
        let dot = dir.join(".git");
        if dot.is_dir() {
            return Some((dot, dir));
        }
        if let Ok(text) = std::fs::read_to_string(&dot) {
            let gitdir = PathBuf::from(text.strip_prefix("gitdir:")?.trim());
            let gitdir = if gitdir.is_absolute() {
                gitdir
            } else {
                dir.join(gitdir)
            };
            let common = match std::fs::read_to_string(gitdir.join("commondir")) {
                Ok(c) => gitdir.join(c.trim()).canonicalize().unwrap_or(gitdir),
                Err(_) => gitdir,
            };
            return Some((common, dir));
        }
        if !dir.pop() {
            return None;
        }
    }
}

/// Git's own directory of the repository `root` is in, the same for every worktree of it.
pub(crate) fn common_dir(root: &Path) -> Option<PathBuf> {
    checkout(root).map(|(common, _)| common)
}

/// A key for `root` within its repository, the same in every worktree of it: the common
/// directory and `root`'s path inside its checkout. `None` outside git.
pub(crate) fn repo_key(root: &Path) -> Option<u64> {
    let (common, top) = checkout(root)?;
    let root = root.canonicalize().ok()?;
    let within = root.strip_prefix(&top).ok().map(Path::to_path_buf);
    Some(name_of((common, within)))
}

impl History {
    /// The history of the repository `root` is in, its answers kept in the cache directory
    /// under the repository's common directory and `root` within it, so every worktree of
    /// one repository shares them; in memory when that file cannot be opened.
    pub(crate) fn open(root: &Path) -> History {
        let path = path_of(root);
        let used = path.as_deref().and_then(crate::index::used);
        let db = path
            .and_then(|path| Connection::open(path).ok())
            .filter(|c| {
                c.busy_timeout(std::time::Duration::from_secs(5)).is_ok()
                    && c.execute_batch(DDL).is_ok()
            })
            .unwrap_or_else(|| {
                let c = Connection::open_in_memory().expect("in-memory sqlite");
                c.execute_batch(DDL).expect("schema");
                c
            });
        History {
            root: root.to_path_buf(),
            db,
            _used: used,
        }
    }

    /// HEAD's commit.
    pub(crate) fn head(&self) -> Option<String> {
        git(
            &self.root,
            &["rev-parse", "--verify", "-q", "HEAD^{commit}"],
        )
        .ok()
    }

    /// Each name as the commit it names, in one process; `None` for a name that names none
    /// (or several).
    pub(crate) fn resolve(&self, names: &[&str]) -> Vec<Option<String>> {
        if names.is_empty() {
            return Vec::new();
        }
        let input: String = names.iter().map(|n| format!("{n}^{{commit}}\n")).collect();
        let out = git_with_input(
            &self.root,
            &["cat-file", "--batch-check=%(objectname) %(objecttype)"],
            &input,
        )
        .unwrap_or_default();
        let mut lines = out.lines();
        names
            .iter()
            .map(|_| {
                let l = lines.next()?;
                let (id, kind) = l.split_once(' ')?;
                (kind == "commit" && id.len() == 40).then(|| id.to_string())
            })
            .collect()
    }

    /// The commits reachable from `tip` and from none of `not`, newest first in topological
    /// order, as `rev-list --topo-order` gives them; their parents are kept as well.
    /// `tip` and `not` are full commit IDs, so the answer never changes.
    pub(crate) fn walk(&self, tip: &str, not: &[String]) -> Vec<String> {
        let mut bounds: Vec<&str> = not.iter().map(String::as_str).collect();
        bounds.sort();
        bounds.dedup();
        let key = format!("{tip} ^{}", bounds.join(" ^"));
        if let Ok(ids) = self
            .db
            .query_row("SELECT ids FROM walk WHERE key=?1", [&key], |r| {
                r.get::<_, String>(0)
            })
        {
            return ids.split_whitespace().map(str::to_string).collect();
        }
        let args = ["rev-list", "--topo-order", "--parents", "--stdin", "--"];
        let input: String = std::iter::once(tip.to_string())
            .chain(bounds.iter().map(|b| format!("^{b}")))
            .map(|l| l + "\n")
            .collect();
        let Ok(out) = git_with_input(&self.root, &args, &input) else {
            return Vec::new();
        };
        let mut ids = Vec::new();
        let _ = self.db.execute_batch("BEGIN");
        for line in out.lines() {
            let mut it = line.split_whitespace();
            let Some(id) = it.next() else { continue };
            let parents: Vec<&str> = it.collect();
            let _ = self.db.execute(
                "INSERT OR IGNORE INTO commit_info VALUES(?1, ?2)",
                params![id, parents.join(" ")],
            );
            ids.push(id.to_string());
        }
        let _ = self.db.execute(
            "INSERT OR IGNORE INTO walk VALUES(?1, ?2)",
            params![key, ids.join(" ")],
        );
        let _ = self.db.execute_batch("COMMIT");
        ids
    }

    /// The parents of each commit, asking git in one process for those not yet known.
    pub(crate) fn parents(&self, commits: &[String]) -> HashMap<String, Vec<String>> {
        let mut out = HashMap::new();
        let mut missing = Vec::new();
        for c in commits {
            match self
                .db
                .query_row("SELECT parents FROM commit_info WHERE id=?1", [c], |r| {
                    r.get::<_, String>(0)
                }) {
                Ok(p) => {
                    out.insert(
                        c.clone(),
                        p.split_whitespace().map(str::to_string).collect(),
                    );
                }
                Err(_) => missing.push(c.clone()),
            }
        }
        if !missing.is_empty() {
            let input: String = missing.iter().map(|c| format!("{c}\n")).collect();
            let got = git_with_input(
                &self.root,
                &["rev-list", "--no-walk=unsorted", "--parents", "--stdin"],
                &input,
            )
            .unwrap_or_default();
            let _ = self.db.execute_batch("BEGIN");
            for line in got.lines() {
                let mut it = line.split_whitespace();
                let Some(id) = it.next() else { continue };
                let parents: Vec<String> = it.map(str::to_string).collect();
                let _ = self.db.execute(
                    "INSERT OR IGNORE INTO commit_info VALUES(?1, ?2)",
                    params![id, parents.join(" ")],
                );
                out.insert(id.to_string(), parents);
            }
            let _ = self.db.execute_batch("COMMIT");
        }
        out
    }

    /// What each commit changed against its first parent, file by file, asking git in one
    /// process for the commits not yet known.
    pub(crate) fn changes(&self, commits: &[String]) -> HashMap<String, Vec<Change>> {
        let mut out: HashMap<String, Vec<Change>> = HashMap::new();
        let mut missing = Vec::new();
        for c in commits {
            if out.contains_key(c) {
                continue;
            }
            let known = self
                .db
                .query_row("SELECT 1 FROM changed WHERE id=?1", [c], |_| Ok(()))
                .is_ok();
            if !known {
                missing.push(c.clone());
                continue;
            }
            let mut st = match self
                .db
                .prepare_cached("SELECT path, old, new, status FROM change WHERE id=?1")
            {
                Ok(s) => s,
                Err(_) => {
                    missing.push(c.clone());
                    continue;
                }
            };
            let rows: Vec<Change> = st
                .query_map([c], |r| {
                    Ok(Change {
                        path: r.get(0)?,
                        old: r.get(1)?,
                        new: r.get(2)?,
                        status: r.get(3)?,
                    })
                })
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default();
            out.insert(c.clone(), rows);
        }
        if missing.is_empty() {
            return out;
        }
        let input: String = missing.iter().map(|c| format!("{c}\n")).collect();
        let got = git_with_input(
            &self.root,
            &[
                "diff-tree",
                "--stdin",
                "-z",
                "-r",
                "--root",
                "--raw",
                "--no-abbrev",
                "--no-renames",
                // not `-m --first-parent`, which says a merge once against every parent
                "--diff-merges=first-parent",
                "--relative",
            ],
            &input,
        )
        .unwrap_or_default();
        let mut cur: Option<String> = None;
        let mut pending: Option<(String, String, String)> = None;
        for tok in got.split('\0') {
            if let Some((old, new, status)) = pending.take() {
                if let Some(c) = &cur {
                    out.entry(c.clone()).or_default().push(Change {
                        path: tok.to_string(),
                        old,
                        new,
                        status,
                    });
                }
                continue;
            }
            let tok = tok.trim_start_matches('\n');
            if let Some(raw) = tok.strip_prefix(':') {
                let f: Vec<&str> = raw.split(' ').collect();
                if f.len() >= 5 {
                    pending = Some((f[2].to_string(), f[3].to_string(), f[4][..1].to_string()));
                }
            } else if tok.len() == 40 && tok.bytes().all(|b| b.is_ascii_hexdigit()) {
                out.entry(tok.to_string()).or_default();
                cur = Some(tok.to_string());
            }
        }
        let _ = self.db.execute_batch("BEGIN IMMEDIATE");
        for c in &missing {
            let rows = out.entry(c.clone()).or_default();
            // another process may have kept this commit meanwhile: its rows are the same
            if self
                .db
                .execute("INSERT OR IGNORE INTO changed VALUES(?1)", [c])
                .unwrap_or(0)
                == 0
            {
                continue;
            }
            for ch in rows.iter() {
                let _ = self.db.execute(
                    "INSERT INTO change VALUES(?1, ?2, ?3, ?4, ?5)",
                    params![c, ch.path, ch.old, ch.new, ch.status],
                );
            }
        }
        let _ = self.db.execute_batch("COMMIT");
        out
    }
}
