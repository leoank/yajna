//! Keeping the index current: what each file is, what changed since it was read, and a page's
//! bytes parsed into rows (ADR-0052).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use regex::Regex;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::Value;
use sha1::{Digest, Sha1};

use crate::refs;
use crate::validate::{self, ids_in, parse_steps};
use crate::vault::{is_path_field, rel, split_frontmatter, Res, Vault, LINK_RE, NS_ID_RE};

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

/// A docs directory's file is kept as `doc` or `ignored` by what it says; the walk sees `doc`.
fn same_role(kept: &str, walked: &str) -> bool {
    kept == walked || walked == "doc" && kept == "ignored"
}

/// Worktrees whose root is gone, with their manifests and what only they pointed at.
pub(crate) fn forget_lost_worktrees(conn: &Connection) {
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

pub(crate) fn update(conn: &Connection, vault: &Vault, wt: i64, scope: Scope) -> Res<Vec<String>> {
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
