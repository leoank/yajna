//! The JSON API of the notebook's pages that the web app reads (ADR-0041): its overview, pages,
//! lists, log, tasks and search, as `yajna_serve::pages::Pages` asks for them.

use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::index::query::{Entity, LogEntry, LogKey};
use crate::index::Index;
use crate::scope::Membership;
use crate::site::{markdown_for_viewer, shown_outcome, tree_svg, FileLinks};
use crate::vault::{Vault, NS_ID_RE};
use yajna_serve::pages::Elsewhere;
use yajna_serve::pages::Window;

// --- the JSON API of pages for the web app (ADR-0041) ---------------------------------

/// What the web app is told about a page wherever it is listed.
fn summary(e: &Entity) -> Value {
    serde_json::json!({
        "id": e.id,
        "type": e.etype,
        "title": e.title,
        "status": e.status,
        "outcome": shown_outcome(e),
        "draft": e.draft_conclusion(),
        "kind": e.kind,
        "project": e.project,
        "experiment": e.experiment,
        "created": e.created,
        "author": e.author,
        "tags": e.tags,
    })
}

/// A line of markdown rendered for the app, the outer paragraph dropped.
fn inline(ix: &Index, text: &str) -> String {
    markdown_for_viewer(Some(ix), text)
        .trim()
        .trim_start_matches("<p>")
        .trim_end_matches("</p>")
        .to_string()
}

fn log_json(ix: &Index, entries: &[LogEntry]) -> Value {
    entries
        .iter()
        .map(|m| serde_json::json!({ "date": m.date, "time": m.time, "author": m.author, "html": inline(ix, &m.text), "path": m.path, "line": m.line }))
        .collect()
}

/// How far a search's `total` is counted (ADR-0053): beyond it the answer says "at least".
const SEARCH_CAP: usize = 1000;

/// `q` as an FTS5 query: every word, each as the start of a word; None when it has none.
fn fts_query(q: &str) -> Option<String> {
    let words: Vec<String> = q
        .split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .map(|w| format!("\"{}\"*", w.replace('"', "\"\"")))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

/// Search (ADR-0041, ADR-0053): the pages with every word of `q` in their ID, title, tags or
/// text, from the index's FTS5 table; newest first, or the best first with `rank`; a page
/// whose ID is the whole query first. With `log`, the log lines with every word, newest
/// first. In a project's scope (ADR-0043), its pages and the lab-wide ones, and its lines;
/// `outside` says how many matches were left out, counted up to the cap.
fn search(ix: &Index, q: &str, log: bool, rank: bool, w: &Window, scope: Option<&str>) -> Value {
    let Some(query) = fts_query(q) else {
        return serde_json::json!({ "items": [], "next": null, "total": 0, "exact": true });
    };
    let exact_of = |n: usize| n < SEARCH_CAP;
    if log {
        let after: Option<LogKey> = key_of(w.cursor.as_deref()).and_then(|k| {
            Some((
                k[0].as_str()?.to_string(),
                k[1].as_str()?.to_string(),
                k[2].as_str()?.to_string(),
                k[3].as_i64()?,
            ))
        });
        let (lines, next) = windowed(
            w.limit,
            after,
            |a, n| ix.search_log(&query, a, n, 0).0,
            LogEntry::key,
            |l| scope.is_none_or(|p| crate::scope::line_projects(ix, &l.text).contains(p)),
        );
        let (_, total) = ix.search_log(&query, None, 0, SEARCH_CAP);
        let mut v = window_json(
            log_json(ix, &lines).as_array().cloned().unwrap_or_default(),
            next.map(|(d, t, p, l)| cursor_of(&serde_json::json!([d, t, p, l]))),
            Some(total),
        );
        v["exact"] = exact_of(total).into();
        return v;
    }
    let words = q
        .split_whitespace()
        .map(regex::escape)
        .collect::<Vec<_>>()
        .join("|");
    let any = regex::RegexBuilder::new(&words)
        .case_insensitive(true)
        .build()
        .expect("escaped words");
    let keep = |e: &Entity| {
        scope.is_none_or(|p| {
            crate::scope::owner_of(ix, e).as_deref() == Some(p) || crate::scope::lab_wide(e)
        })
    };
    let cursor = key_of(w.cursor.as_deref());
    // the page the query names, first and once
    let named = ix.entity(q.trim()).filter(|e| cursor.is_none() && keep(e));
    let (found, next): (Vec<Entity>, Option<String>) = if rank {
        let from = cursor.as_ref().and_then(|k| k[0].as_u64()).unwrap_or(0) as usize;
        let (rows, more) = windowed(
            w.limit,
            Some(from),
            |a, n| {
                let at = a.copied().unwrap_or(0);
                ix.search_pages(&query, Some(at), None, n)
                    .into_iter()
                    .enumerate()
                    .map(|(i, e)| (at + i + 1, e))
                    .collect()
            },
            |(i, _)| *i,
            |(_, e)| keep(e),
        );
        (
            rows.into_iter().map(|(_, e)| e).collect(),
            more.map(|i| cursor_of(&serde_json::json!([i]))),
        )
    } else {
        let after =
            cursor.and_then(|k| Some((k[0].as_str()?.to_string(), k[1].as_str()?.to_string())));
        let (rows, more) = windowed(
            w.limit,
            after,
            |a, n| ix.search_pages(&query, None, a.map(|(c, i)| (c.as_str(), i.as_str())), n),
            |e| (e.created.clone().unwrap_or_default(), e.id.clone()),
            keep,
        );
        (
            rows,
            more.map(|(c, i)| cursor_of(&serde_json::json!([c, i]))),
        )
    };
    let mut pages: Vec<&Entity> = named.iter().collect();
    pages.extend(
        found
            .iter()
            .filter(|e| named.as_ref().is_none_or(|n| n.id != e.id)),
    );
    let items: Vec<Value> = pages
        .iter()
        .map(|e| {
            let mut v = summary(e);
            let parent = e.experiment.as_ref().or(e.project.as_ref());
            if let Some(note) = parent.and_then(|p| ix.note(p, &e.id)) {
                v["note"] = note.into();
            }
            v["snippet"] = passage(&e.body, &any).into();
            v
        })
        .collect();
    let total = ix.search_count(&query, SEARCH_CAP);
    let mut v = window_json(items, next, Some(total));
    v["exact"] = exact_of(total).into();
    if let Some(p) = scope {
        // of the matches counted, those in the scope
        let inside = ix
            .search_pages(&query, None, None, SEARCH_CAP)
            .iter()
            .filter(|e| {
                crate::scope::owner_of(ix, e).as_deref() == Some(p) || crate::scope::lab_wide(e)
            })
            .count();
        v["total"] = inside.into();
        v["outside"] = (total - inside.min(total)).into();
    }
    v
}

/// The passage of `text` around the first match of `re`, on one line, about 200
/// characters, cut at spaces, as plain text: `[[ID|label]]` as its label, headings,
/// emphasis and code marks dropped; None when nothing in it matches.
fn passage(text: &str, re: &regex::Regex) -> Option<String> {
    static MARKS: std::sync::LazyLock<[regex::Regex; 2]> = std::sync::LazyLock::new(|| {
        [
            regex::Regex::new(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]").unwrap(),
            regex::Regex::new(r"(?m)^#{1,6}\s+|\*\*|__|`").unwrap(),
        ]
    });
    let plain = MARKS[0].replace_all(text, "$1");
    let plain = MARKS[1].replace_all(&plain, "");
    let flat = plain.split_whitespace().collect::<Vec<_>>().join(" ");
    let m = re.find(&flat)?;
    let mut from = m.start().saturating_sub(60);
    while !flat.is_char_boundary(from) {
        from -= 1;
    }
    if from > 0 {
        from = flat[from..m.start()]
            .find(' ')
            .map(|i| from + i + 1)
            .unwrap_or(m.start());
    }
    let mut to = (m.end() + 160).min(flat.len());
    while !flat.is_char_boundary(to) {
        to -= 1;
    }
    if to < flat.len() {
        to = flat[m.end()..to]
            .rfind(' ')
            .map(|i| m.end() + i)
            .unwrap_or(to);
    }
    Some(format!(
        "{}{}{}",
        if from > 0 { "…" } else { "" },
        &flat[from..to],
        if to < flat.len() { "…" } else { "" }
    ))
}

/// Ticked and all checkboxes of a page's body: a phase's progress.
fn checkboxes(body: &str) -> (usize, usize) {
    let mut done = 0;
    let mut all = 0;
    for l in body.lines() {
        let t = l.trim_start();
        if t.starts_with("- [x]") || t.starts_with("- [X]") {
            done += 1;
            all += 1;
        } else if t.starts_with("- [ ]") {
            all += 1;
        }
    }
    (done, all)
}

/// The notebook's pages as `yajna serve` gives them to the web app, all of them or, in a
/// project's scope, the project's (ADR-0043).
pub(crate) struct ServedPages {
    root: PathBuf,
    links: std::sync::Arc<FileLinks>,
    project: Option<String>,
}

impl ServedPages {
    pub(crate) fn new(
        root: PathBuf,
        links: std::sync::Arc<FileLinks>,
        project: Option<String>,
    ) -> Self {
        ServedPages {
            root,
            links,
            project,
        }
    }

    fn index(&self) -> Result<(Vault, Index), String> {
        let vault = Vault::open(self.root.clone())?;
        let ix = Index::open(&vault, false)?;
        Ok((vault, ix))
    }

    /// A project's home (ADR-0043): the project, what of it waits for a human, its pages by
    /// type (lab-wide ones apart), its latest lines, its open tasks and its folders.
    fn scoped_overview(&self, vault: &Vault, ix: &Index, p: &str) -> Result<Value, String> {
        let prj = ix
            .entity(p)
            .ok_or_else(|| format!("{p}: no such project in this worktree"))?;
        let m = Membership::of(ix);
        let all = ix.entities("", &[]);
        let collections: Vec<Value> = COLLECTIONS
            .iter()
            .filter(|(t, _)| *t != "project")
            .map(|(t, label)| {
                let of_type = all.iter().filter(|e| e.etype == *t);
                let shared = all
                    .iter()
                    .any(|e| e.etype == *t && crate::scope::lab_wide(e));
                let count = of_type
                    .filter(|e| m.belongs(&e.id, p) || crate::scope::lab_wide(e))
                    .count();
                serde_json::json!({ "type": t, "label": label, "count": count, "lab_wide": shared })
            })
            .filter(|c| c["count"].as_u64().unwrap_or(0) > 0)
            .collect();
        let (recent, _) = log_merged(
            ix,
            |ix, l| crate::scope::line_projects(ix, &l.text).contains(p),
            &[],
            None,
            12,
        );
        let tasks_open = ix
            .tasks(false)
            .iter()
            .filter(|t| t.id.as_deref().is_some_and(|id| m.belongs(id, p)))
            .count();
        Ok(serde_json::json!({
            "namespace": vault.namespace().ok(),
            "shape": vault.shape(),
            "scope": {
                "id": prj.id,
                "slug": project_slug(vault, p),
                "title": prj.title,
                "folders": project_folders(vault, &self.links, &prj),
            },
            "projects": [project_card(ix, &prj)],
            "needs": needs(ix, p),
            "collections": collections,
            "recent": recent,
            "tasks_open": tasks_open,
        }))
    }
}

/// A project's directory name less its ID: `g2a` for `PRJ-0004-g2a`, the prefix of its
/// branches (`yajna worktree`).
fn project_slug(vault: &Vault, id: &str) -> Option<String> {
    let dir = vault.project_dir(id).ok()?;
    let name = dir.file_name()?.to_string_lossy().to_string();
    Some(
        name.strip_prefix(&format!("{id}-"))
            .unwrap_or(&name)
            .to_string(),
    )
}

/// A project's folders in the files view: its code (`code`, when it is a path here), its
/// notes, and the roots that lie inside them; each `{label, path}`.
fn project_folders(vault: &Vault, links: &FileLinks, p: &Entity) -> Vec<Value> {
    let mut dirs: Vec<(&str, PathBuf)> = Vec::new();
    if let Some(code) = p.meta.get("code").and_then(Value::as_str) {
        if !code.contains(':') {
            dirs.push(("Code", vault.root.join(code)));
        }
    }
    if let Ok(d) = vault.project_dir(&p.id) {
        dirs.push(("Notes", d));
    }
    let mut out = Vec::new();
    for (label, d) in &dirs {
        if let Some(h) = d
            .is_dir()
            .then(|| links.href(&d.to_string_lossy()))
            .flatten()
        {
            out.push(
                serde_json::json!({ "label": label, "path": h.trim_start_matches("files/#") }),
            );
        }
    }
    for (name, root) in &links.roots {
        let root: PathBuf = root.components().collect();
        if dirs.iter().any(|(_, d)| {
            let d: PathBuf = d.components().collect();
            root != d && root.starts_with(&d)
        }) {
            out.push(serde_json::json!({ "label": name, "path": name }));
        }
    }
    out
}

/// A project's card on the overview: its counts, its phases, and how many of its pages
/// wait for a human (drafts and `review: pending`).
fn project_card(ix: &Index, p: &Entity) -> Value {
    // from the counts kept per worktree (ADR-0053)
    let phases = ix.status_counts("phase", &p.id);
    let active = ix
        .entities_window(
            "WHERE type = 'phase' AND project = ?1 AND status = 'active'",
            &[&p.id],
            None,
            1,
        )
        .first()
        .map(summary);
    let mut v = summary(p);
    v["experiments"] = ix.kept_count("experiment", Some(&p.id)).into();
    v["runs"] = ix.kept_count("run", Some(&p.id)).into();
    v["phases"] = serde_json::json!({
        "done": phases.get("done").copied().unwrap_or(0),
        "total": phases.values().sum::<usize>(),
        "active": active,
    });
    v["needs"] = needs(ix, &p.id).len().into();
    v
}

/// The project's pages waiting for a human: draft conclusions (ADR-0042) and other pages
/// under `review: pending`, each with `why`.
fn needs(ix: &Index, project: &str) -> Vec<Value> {
    ix.pending()
        .iter()
        .filter(|e| crate::scope::owner_of(ix, e).as_deref() == Some(project))
        .filter_map(|e| {
            let why = if e.draft_conclusion() {
                "draft conclusion"
            } else if e.meta.get("review").and_then(Value::as_str) == Some("pending") {
                "review pending"
            } else {
                return None;
            };
            let mut v = summary(e);
            v["why"] = why.into();
            Some(v)
        })
        .collect()
}

/// A log line as the app gets it, from another worktree when `from` names it.
fn line_json(ix: &Index, m: &LogEntry, from: Option<&Elsewhere>) -> Value {
    let mut v = serde_json::json!({ "date": m.date, "time": m.time, "author": m.author, "html": inline(ix, &m.text), "path": m.path, "line": m.line });
    if let Some(e) = from {
        v["scope"] = e.slug.clone().into();
        v["worktree"] = e.worktree.clone().into();
    }
    v
}

/// A project worked on in a worktree of its own: its card, counted there, since pages made
/// on its branch are known only there.
fn cards_elsewhere(elsewhere: &[Elsewhere]) -> Vec<Option<Value>> {
    std::thread::scope(|s| {
        let handles: Vec<_> = elsewhere
            .iter()
            .map(|e| {
                s.spawn(move || -> Option<Value> {
                    let vault = Vault::open(e.root.clone()).ok()?;
                    let ix = Index::open(&vault, false).ok()?;
                    ix.entity(&e.project).map(|p| {
                        let mut v = project_card(&ix, &p);
                        v["worktree"] = e.worktree.clone().into();
                        v
                    })
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().ok().flatten())
            .collect()
    })
}

/// A list's window as the API answers it (ADR-0053).
fn window_json(items: Vec<Value>, next: Option<String>, total: Option<usize>) -> Value {
    let mut v = serde_json::json!({ "items": items, "next": next });
    if let Some(n) = total {
        v["total"] = n.into();
    }
    v
}

/// A cursor: the last item's sort key, opaque to the client.
fn cursor_of(key: &Value) -> String {
    key.to_string()
        .bytes()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn key_of(cursor: Option<&str>) -> Option<Value> {
    let c = cursor?;
    let bytes: Option<Vec<u8>> = (0..c.len())
        .step_by(2)
        .map(|i| c.get(i..i + 2).and_then(|h| u8::from_str_radix(h, 16).ok()))
        .collect();
    serde_json::from_slice(&bytes?).ok()
}

/// Up to `limit` of the rows `fetch` gives after a key that `keep` accepts, and the key of
/// the last one when more follow. `fetch` is asked in batches, so a filter that keeps few
/// rows reads on until the window is full or the rows end.
fn windowed<T, K>(
    limit: usize,
    mut after: Option<K>,
    fetch: impl Fn(Option<&K>, usize) -> Vec<T>,
    key: impl Fn(&T) -> K,
    keep: impl Fn(&T) -> bool,
) -> (Vec<T>, Option<K>) {
    let batch = (limit + 1).max(64);
    let mut out: Vec<T> = Vec::new();
    loop {
        let rows = fetch(after.as_ref(), batch);
        let n = rows.len();
        for r in rows {
            after = Some(key(&r));
            if !keep(&r) {
                continue;
            }
            if out.len() == limit {
                let last = out.last().map(&key);
                return (out, last);
            }
            out.push(r);
        }
        if n < batch {
            return (out, None);
        }
    }
}

/// The log newest first: the served checkout's lines that `keep` accepts, with those of
/// each project worked on elsewhere that name its pages and that it has not got; `limit`
/// of them after `after`, and the key of the last when more follow.
fn log_merged(
    ix: &Index,
    keep: impl Fn(&Index, &LogEntry) -> bool,
    elsewhere: &[Elsewhere],
    after: Option<LogKey>,
    limit: usize,
) -> (Vec<Value>, Option<LogKey>) {
    let (own, mut more) = windowed(
        limit,
        after.clone(),
        |a, n| ix.log_window(a, n),
        LogEntry::key,
        |l| keep(ix, l),
    );
    let mut lines: Vec<(LogEntry, Value)> = own
        .into_iter()
        .map(|l| {
            let v = line_json(ix, &l, None);
            (l, v)
        })
        .collect();
    let their: Vec<(Vec<(LogEntry, Value)>, bool)> = std::thread::scope(|s| {
        let handles: Vec<_> = elsewhere
            .iter()
            .map(|e| {
                let after = after.clone();
                s.spawn(move || -> Option<(Vec<(LogEntry, Value)>, bool)> {
                    let vault = Vault::open(e.root.clone()).ok()?;
                    let theirs = Index::open(&vault, false).ok()?;
                    let (rows, more) = windowed(
                        limit,
                        after,
                        |a, n| theirs.log_window(a, n),
                        LogEntry::key,
                        |l| crate::scope::line_projects(&theirs, &l.text).contains(&e.project),
                    );
                    Some((
                        rows.into_iter()
                            .map(|l| {
                                let v = line_json(&theirs, &l, Some(e));
                                (l, v)
                            })
                            .collect(),
                        more.is_some(),
                    ))
                })
            })
            .collect();
        handles
            .into_iter()
            .filter_map(|h| h.join().ok().flatten())
            .collect()
    });
    let same = |l: &LogEntry| {
        (
            l.date.clone(),
            l.time.clone(),
            l.author.clone(),
            l.text.clone(),
        )
    };
    let seen: std::collections::HashSet<_> = lines.iter().map(|(l, _)| same(l)).collect();
    let mut any_more = more.is_some();
    for (rows, m) in their {
        any_more |= m;
        lines.extend(rows.into_iter().filter(|(l, _)| !seen.contains(&same(l))));
    }
    lines.sort_by(|(a, _), (b, _)| {
        (&b.date, &b.time)
            .cmp(&(&a.date, &a.time))
            .then_with(|| (&a.path, a.line).cmp(&(&b.path, b.line)))
    });
    if lines.len() > limit {
        lines.truncate(limit);
        any_more = true;
    }
    more = (any_more)
        .then(|| lines.last().map(|(l, _)| l.key()))
        .flatten();
    (lines.into_iter().map(|(_, v)| v).collect(), more)
}

/// How many of each list a page shows in it: its experiments, phases and runs (the newest),
/// the pages linking to it and the log lines naming it (the latest); the rest through the
/// lists (ADR-0053).
const IN_PAGE: usize = 50;

/// The page types the overview counts, in the order the app lists them.
const COLLECTIONS: [(&str, &str); 12] = [
    ("project", "Projects"),
    ("experiment", "Experiments"),
    ("run", "Runs"),
    ("protocol", "Protocols"),
    ("material", "Materials"),
    ("equipment", "Equipment"),
    ("build", "Builds"),
    ("analysis", "Analyses"),
    ("artifact", "Artifacts"),
    ("doc", "Docs"),
    ("review", "Reviews"),
    ("agent_session", "Agent sessions"),
];

impl yajna_serve::pages::Pages for ServedPages {
    fn overview(&self, elsewhere: &[Elsewhere]) -> Result<Value, String> {
        let (vault, ix) = self.index()?;
        if let Some(p) = &self.project {
            return self.scoped_overview(&vault, &ix, p);
        }
        let theirs = cards_elsewhere(elsewhere);
        let projects: Vec<Value> = ix
            .entities("WHERE type = 'project'", &[])
            .iter()
            .map(|p| {
                // a project worked on in a worktree of its own is counted there
                let there = elsewhere
                    .iter()
                    .zip(&theirs)
                    .find(|(e, _)| e.project == p.id);
                there
                    .and_then(|(_, t)| t.clone())
                    .unwrap_or_else(|| project_card(&ix, p))
            })
            .collect();
        let counts = ix.type_counts();
        let collections: Vec<Value> = COLLECTIONS
            .iter()
            .map(|(t, label)| serde_json::json!({ "type": t, "label": label, "count": counts.get(*t).copied().unwrap_or(0) }))
            .filter(|c| c["count"].as_u64().unwrap_or(0) > 0)
            .collect();
        let (recent, _) = log_merged(&ix, |_, _| true, elsewhere, None, 12);
        Ok(serde_json::json!({
            "namespace": vault.namespace().ok(),
            "shape": vault.shape(),
            "projects": projects,
            "collections": collections,
            "recent": recent,
            "tasks_open": ix.task_counts().0,
        }))
    }

    fn list(
        &self,
        kind: Option<&str>,
        project: Option<&str>,
        experiment: Option<&str>,
        w: &Window,
    ) -> Result<Value, String> {
        let (_, ix) = self.index()?;
        let mut conds: Vec<String> = Vec::new();
        let mut args: Vec<String> = Vec::new();
        for (col, v) in [
            ("type", kind),
            ("project", project),
            ("experiment", experiment),
        ] {
            if let Some(v) = v {
                args.push(v.to_string());
                conds.push(format!("{col} = ?{}", args.len()));
            }
        }
        let clause = if conds.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", conds.join(" AND "))
        };
        let params: Vec<&dyn rusqlite::ToSql> =
            args.iter().map(|a| a as &dyn rusqlite::ToSql).collect();
        let after = key_of(w.cursor.as_deref())
            .and_then(|k| Some((k[0].as_str()?.to_string(), k[1].as_str()?.to_string())));
        let scope = self.project.as_deref();
        let (found, next) = windowed(
            w.limit,
            after,
            |a, n| {
                ix.entities_window(
                    &clause,
                    &params,
                    a.map(|(c, i)| (c.as_str(), i.as_str())),
                    n,
                )
            },
            |e| (e.created.clone().unwrap_or_default(), e.id.clone()),
            // in a project's scope, its pages and the lab-wide ones (ADR-0043)
            |e| {
                scope.is_none_or(|p| {
                    crate::scope::owner_of(&ix, e).as_deref() == Some(p)
                        || crate::scope::lab_wide(e)
                })
            },
        );
        let items = found
            .iter()
            .map(|e| {
                let mut v = summary(e);
                // the one line the parent gives it: a project for an experiment, an
                // experiment for a run
                let parent = e.experiment.as_ref().or(e.project.as_ref());
                if let Some(note) = parent.and_then(|p| ix.note(p, &e.id)) {
                    v["note"] = note.into();
                }
                v
            })
            .collect();
        let total = scope.is_none().then(|| match (kind, experiment) {
            (Some(k), None) => ix.kept_count(k, project),
            _ => ix.count_where(&clause, &params),
        });
        Ok(window_json(
            items,
            next.map(|(c, i)| cursor_of(&serde_json::json!([c, i]))),
            total,
        ))
    }

    fn page(&self, id: &str) -> Result<Option<Value>, String> {
        let (vault, ix) = self.index()?;
        let Some(e) = ix.entity(id) else {
            return Ok(None);
        };
        let mut v = summary(&e);
        v["path"] = e.path.clone().into();
        // what `validate` says is wrong with it, shown on the page (ADR-0052)
        v["problems"] = crate::validate::page_problems(&vault, &ix, id).into();
        v["html"] = markdown_for_viewer(Some(&ix), &e.body).into();
        // where the files view has the page's directory, which its relative images and
        // links are relative to
        if let Some(dir) = Path::new(&e.path)
            .parent()
            .and_then(|d| self.links.href(&d.to_string_lossy()))
        {
            v["dir"] = dir.trim_start_matches("files/#").into();
        }
        // the frontmatter beyond the summary, each value with the IDs in it that are pages
        // and, for a path, where the files view shows it
        let mut fields = Vec::new();
        if let Some(obj) = e.meta.as_object() {
            for (k, val) in obj {
                if ["id", "type", "title", "schema_version"].contains(&k.as_str()) {
                    continue;
                }
                let shown = match val {
                    Value::Null => continue,
                    Value::Array(a) if a.is_empty() => continue,
                    Value::String(s) => s.clone(),
                    Value::Array(a) => a
                        .iter()
                        .map(|x| {
                            x.as_str()
                                .map(str::to_string)
                                .unwrap_or_else(|| x.to_string())
                        })
                        .collect::<Vec<_>>()
                        .join(", "),
                    other => other.to_string(),
                };
                let ids: Vec<String> = NS_ID_RE
                    .captures_iter(&shown)
                    .filter(|c| c.get(1).is_none() && ix.entity(&c[2]).is_some())
                    .map(|c| c[2].to_string())
                    .collect();
                let file = match val {
                    Value::String(s)
                        if ["script", "code", "path", "source"].contains(&k.as_str()) =>
                    {
                        self.links
                            .href(s)
                            .map(|h| h.trim_start_matches("files/#").to_string())
                    }
                    _ => None,
                };
                fields.push(
                    serde_json::json!({ "key": k, "value": shown, "ids": ids, "file": file }),
                );
            }
        }
        v["fields"] = fields.into();
        let note = |parent: &str, e: &Entity| {
            let mut s = summary(e);
            if let Some(n) = ix.note(parent, &e.id) {
                s["note"] = n.into();
            }
            s
        };
        match e.etype.as_str() {
            "project" => {
                let phases: Vec<Value> = ix
                    .entities_window(
                        "WHERE type = 'phase' AND project = ?1",
                        &[&e.id],
                        None,
                        IN_PAGE,
                    )
                    .iter()
                    .rev()
                    .map(|ph| {
                        let (done, all) = checkboxes(&ph.body);
                        let mut s = summary(ph);
                        s["items"] = serde_json::json!({ "done": done, "total": all });
                        s
                    })
                    .collect();
                // the newest, in the order they were made; the rest through the list (ADR-0053)
                let exps: Vec<Value> = ix
                    .entities_window(
                        "WHERE type = 'experiment' AND project = ?1",
                        &[&e.id],
                        None,
                        IN_PAGE,
                    )
                    .iter()
                    .rev()
                    .map(|x| note(&e.id, x))
                    .collect();
                v["phases"] = phases.into();
                v["phases_total"] = ix
                    .count_where("WHERE type = 'phase' AND project = ?1", &[&e.id])
                    .into();
                v["experiments"] = exps.into();
                v["experiments_total"] = ix
                    .count_where("WHERE type = 'experiment' AND project = ?1", &[&e.id])
                    .into();
                let svg = tree_svg(&ix, &e.id);
                if !svg.is_empty() {
                    v["tree"] = svg.into();
                }
            }
            "phase" => {
                let (done, all) = checkboxes(&e.body);
                v["items"] = serde_json::json!({ "done": done, "total": all });
            }
            "experiment" => {
                let results = ix.results(&e.id);
                let mut columns: Vec<String> = Vec::new();
                for r in &results {
                    for (k, _, _) in &r.metrics {
                        if !columns.contains(k) {
                            columns.push(k.clone());
                        }
                    }
                }
                let runs: Vec<Value> = ix
                    .entities_window(
                        "WHERE type = 'run' AND experiment = ?1",
                        &[&e.id],
                        None,
                        IN_PAGE,
                    )
                    .iter()
                    .rev()
                    .map(|r| {
                        let mut s = note(&e.id, r);
                        s["finished"] = r.meta.get("finished").cloned().unwrap_or(Value::Null);
                        let metrics: serde_json::Map<String, Value> = results
                            .iter()
                            .find(|x| x.run == r.id)
                            .map(|x| {
                                x.metrics
                                    .iter()
                                    .map(|(k, v, _)| (k.clone(), Value::String(v.clone())))
                                    .collect()
                            })
                            .unwrap_or_default();
                        s["metrics"] = metrics.into();
                        s
                    })
                    .collect();
                v["runs"] = serde_json::json!({ "columns": columns, "rows": runs });
                v["runs_total"] = ix
                    .count_where("WHERE type = 'run' AND experiment = ?1", &[&e.id])
                    .into();
            }
            _ => {}
        }
        let (back, back_total) = ix.backlinks_first(&e.id, IN_PAGE);
        let back: Vec<Value> = back
            .into_iter()
            .filter_map(|(src, ctx)| {
                ix.entity(&src).map(|s| {
                    let mut v = summary(&s);
                    v["context"] = ctx.into();
                    v
                })
            })
            .collect();
        v["backlinks"] = back.into();
        v["backlinks_total"] = back_total.into();
        let (mentions, mentions_total) = ix.mentions_latest(&e.id, IN_PAGE);
        v["log"] = log_json(&ix, &mentions);
        v["log_total"] = mentions_total.into();
        Ok(Some(v))
    }

    fn log(&self, w: &Window, elsewhere: &[Elsewhere]) -> Result<Value, String> {
        let (_, ix) = self.index()?;
        let after: Option<LogKey> = key_of(w.cursor.as_deref()).and_then(|k| {
            Some((
                k[0].as_str()?.to_string(),
                k[1].as_str()?.to_string(),
                k[2].as_str()?.to_string(),
                k[3].as_i64()?,
            ))
        });
        let (items, next) = match &self.project {
            Some(p) => log_merged(
                &ix,
                |ix, l| crate::scope::line_projects(ix, &l.text).contains(p),
                &[],
                after,
                w.limit,
            ),
            None => log_merged(&ix, |_, _| true, elsewhere, after, w.limit),
        };
        let total = (self.project.is_none() && elsewhere.is_empty()).then(|| ix.log_count());
        let next = next.map(|(d, t, p, l)| cursor_of(&serde_json::json!([d, t, p, l])));
        Ok(window_json(items, next, total))
    }

    fn search(&self, q: &str, log: bool, rank: bool, w: &Window) -> Result<Value, String> {
        let (_, ix) = self.index()?;
        Ok(search(&ix, q, log, rank, w, self.project.as_deref()))
    }

    fn projects(&self) -> Result<Value, String> {
        let (vault, ix) = self.index()?;
        if vault.is_project() {
            return Ok(Value::Array(Vec::new()));
        }
        Ok(ix
            .entities("WHERE type = 'project'", &[])
            .iter()
            .filter_map(|p| {
                Some(serde_json::json!({
                    "id": p.id,
                    "slug": project_slug(&vault, &p.id)?,
                    "title": p.title,
                    "status": p.status,
                    "folders": project_folders(&vault, &self.links, p),
                }))
            })
            .collect())
    }

    fn tasks(&self, done: bool, w: &Window) -> Result<Value, String> {
        let (_, ix) = self.index()?;
        let after = key_of(w.cursor.as_deref())
            .and_then(|k| Some((k[0].as_str()?.to_string(), k[1].as_i64()?)));
        let scope = self.project.as_deref();
        let (found, next) = windowed(
            w.limit,
            after,
            |a, n| ix.tasks_window(done, a.map(|(p, l)| (p.as_str(), *l)), n),
            |t| (t.path.clone(), t.line),
            |t| {
                scope.is_none_or(|p| {
                    t.id.as_deref()
                        .is_some_and(|id| crate::scope::belongs(&ix, id, p))
                })
            },
        );
        let items = found
            .iter()
            .map(|t| {
                let page = t.id.as_ref().and_then(|id| ix.entity(id)).map(|e| summary(&e));
                serde_json::json!({ "done": t.done, "page": page, "path": t.path, "line": t.line, "section": t.section, "html": inline(&ix, &t.text) })
            })
            .collect();
        let total = scope.is_none().then(|| {
            let (open, all) = ix.task_counts();
            if done {
                all
            } else {
                open
            }
        });
        Ok(window_json(
            items,
            next.map(|(p, l)| cursor_of(&serde_json::json!([p, l]))),
            total,
        ))
    }
}
