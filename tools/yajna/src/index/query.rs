//! What the index answers: pages, links, log lines, tasks, runs and search.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::params;
use serde_json::Value;

use crate::index::Index;
use crate::validate::{self};
use crate::vault::{rel, Res, Vault};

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

    pub(crate) fn counts(&self, sql: &str, args: impl rusqlite::Params) -> BTreeMap<String, usize> {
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
    pub(crate) fn check_counts(&self) {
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

    /// The page `ident` names, its ID and path: an ID in any case, the beginning of one that no
    /// other page shares, or the ID a page had before it was migrated. The one place that says
    /// what an ID that names nothing is.
    pub fn resolve(&self, ident: &str) -> Res<(String, String)> {
        let id = ident.trim().to_uppercase();
        let id = match id.split_once('-') {
            // the suffix of a date ID is in lower case
            Some((prefix, rest)) => format!("{prefix}-{}", rest.to_lowercase()),
            None => id,
        };
        if let Some(found) = self.path_of(&id) {
            return Ok(found);
        }
        // `EXP-20261021-0k3`: enough of an ID to be meant as one
        let rows = |sql: &str, arg: &str| -> Vec<(String, String)> {
            let mut st = match self.conn.prepare(sql) {
                Ok(st) => st,
                Err(_) => return Vec::new(),
            };
            st.query_map([arg], |r| Ok((r.get(0)?, r.get(1)?)))
                .map(|rows| rows.flatten().collect())
                .unwrap_or_default()
        };
        let known = |s: &str| crate::vault::prefix_to_type(s).is_some();
        let Some((prefix, rest)) = id.split_once('-').filter(|(p, _)| known(p)) else {
            return Err(format!("no page {ident}"));
        };
        if !rest.is_empty() {
            let like = "SELECT DISTINCT id, path FROM entity WHERE id GLOB ?1 || '*' LIMIT 6";
            let found = rows(like, &id);
            match found.as_slice() {
                [one] => return Ok(one.clone()),
                [] => {}
                many => {
                    let ids: Vec<&str> = many.iter().map(|(id, _)| id.as_str()).collect();
                    return Err(format!("{ident} is the beginning of {}", ids.join(", ")));
                }
            }
        }
        let same = "SELECT DISTINCT id, path FROM entity WHERE id GLOB ?1 || '-*'";
        let near = rows(same, prefix)
            .into_iter()
            .map(|(known, _)| (distance(&known, &id), known))
            .min()
            .filter(|(d, _)| *d <= 2);
        Err(match near {
            Some((_, near)) => format!("no page {ident}; the nearest is {near}"),
            None => format!("no page {ident}"),
        })
    }

    /// The current ID for `ident`: itself, or the ID of the page it names.
    pub fn canonical_id(&self, ident: &str) -> String {
        self.resolve(ident)
            .map(|(id, _)| id)
            .unwrap_or_else(|_| ident.to_string())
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
    /// how many there are; without the pages a project's or an experiment's own page lists
    /// already: its experiments with their runs, and its phases.
    pub fn backlinks_first(&self, id: &str, n: usize) -> (Vec<(String, String)>, usize) {
        const LISTED: &str = "AND src NOT IN (SELECT id FROM entity WHERE \
             (project = ?1 AND (type IN ('experiment', 'phase') OR (type = 'run' AND experiment IS NOT NULL))) \
             OR (experiment = ?1 AND type = 'run'))";
        let total = self
            .conn
            .query_row(
                &format!(
                    "SELECT count(DISTINCT src) FROM link WHERE dst = ?1 AND ns IS NULL {LISTED}"
                ),
                [id],
                |r| r.get::<_, i64>(0),
            )
            .unwrap_or(0) as usize;
        let Ok(mut st) = self.conn.prepare(&format!(
            "SELECT src, min(context) FROM link WHERE dst = ?1 AND ns IS NULL {LISTED} GROUP BY src ORDER BY src LIMIT {n}"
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

/// How many characters to change, add or drop between two IDs.
fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.chars().enumerate() {
        let mut before = row[0];
        row[0] = i + 1;
        for (j, y) in b.iter().enumerate() {
            let kept = before + usize::from(x != *y);
            before = row[j + 1];
            row[j + 1] = kept.min(before + 1).min(row[j] + 1);
        }
    }
    row[b.len()]
}
