//! Reviews in the app: `yajna_serve::reviews::Reviews` over the same functions the CLI uses.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use crate::git::{commit_json, git, git_bytes, git_with_input, logged};
use crate::hash::name_of;
use crate::history::History;
use crate::phase::set_phase;
use crate::review::inbox::inbox_data;
use crate::review::page::{
    about_of, all_reviews, find, parse, rounds_of, target_of, worktree_roots, Action, Anchor,
    Thread,
};
use crate::review::resolve::open_said;
use crate::review::show::{fixes, listed, own_path, review_set, segments, Fix, Segment};
use crate::review::update::{act, comment, Act};
use crate::review::verdict::{sign_pages, verdict};
use crate::sections::said_under;
use crate::vault::{collect_md, rel, At, Page, Vault};

/// Reviews for `yajna serve` (`docs/review.md` 7.2): the same reading and writing as the CLI,
/// as JSON, for the `yajna-serve` routes.
pub struct Served {
    root: PathBuf,
    /// one write at a time from the app
    lock: std::sync::Mutex<()>,
}

impl Served {
    /// The notebook, to write in as the person at the browser.
    fn written(&self) -> Result<Vault, yajna_serve::reviews::WriteError> {
        let mut vault =
            Vault::open(self.root.clone()).map_err(yajna_serve::reviews::WriteError::Refused)?;
        vault.given_author = Some(viewer(&vault));
        Ok(vault)
    }

    /// The review as it is after a write to it.
    fn now(&self, id: &str) -> Result<serde_json::Value, yajna_serve::reviews::WriteError> {
        use yajna_serve::reviews::{Reviews, WriteError::Refused};
        let review = self.get(id).map_err(Refused)?;
        review.ok_or_else(|| Refused(format!("no review {id}")))
    }

    pub fn new(root: PathBuf) -> Served {
        Served {
            root,
            lock: std::sync::Mutex::new(()),
        }
    }
}

/// The review `id` and the notebook it is in; None when none has that ID. One that is there and cannot
/// be read is an error: the reader is told so, not that it does not exist.
fn found(vault: &Vault, id: &str) -> Result<Option<(Vault, Page)>, String> {
    if let Ok(review) = find(vault, id) {
        return Ok(Some(review));
    }
    let named = |p: &PathBuf| {
        let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
        name.strip_prefix(id)
            .is_some_and(|rest| rest.starts_with(['-', '.']))
    };
    let page = worktree_roots(vault).iter().find_map(|root| {
        let mut files = Vec::new();
        collect_md(&root.join("notes"), &mut files).ok()?;
        files.into_iter().find(named)
    });
    match page {
        Some(page) if id.starts_with("REV-") => Err(match vault.read(&page) {
            Err(why) => why,
            Ok(_) => format!(
                "{}: its frontmatter cannot be read",
                rel(&page, &vault.root)
            ),
        }),
        _ => Ok(None),
    }
}

/// The files changed between two commits in `paths`, as the app lists them, without
/// `own` (the review page).
pub(crate) fn changed(
    root: &Path,
    from: &str,
    to: &str,
    paths: &[String],
    own: Option<&Path>,
) -> Vec<serde_json::Value> {
    let mut args = vec!["diff", "--name-status", "-M", "--relative", from, to, "--"];
    args.extend(paths.iter().map(String::as_str));
    git(root, &args)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| changed_file(l, own))
        .collect()
}

/// A line of `--name-status` as the app lists the file; none for `own`.
fn changed_file(line: &str, own: Option<&Path>) -> Option<serde_json::Value> {
    let f: Vec<&str> = line.split('\t').collect();
    match f.as_slice() {
        [s, old, new] => Some(serde_json::json!({ "status": &s[..1], "path": new, "old": old })),
        [_, path] if own == Some(Path::new(path)) => None,
        [s, path] => Some(serde_json::json!({ "status": &s[..1], "path": path })),
        _ => None,
    }
}

/// `changed` of each fix against its parent, by the fix's commit and in one process.
fn changed_by(
    root: &Path,
    fixes: &[Fix],
    paths: &[String],
    own: Option<&Path>,
) -> HashMap<String, Vec<serde_json::Value>> {
    let mut out: HashMap<String, Vec<serde_json::Value>> = HashMap::new();
    if fixes.is_empty() {
        return out;
    }
    let input: String = fixes.iter().map(|f| format!("{}\n", f.commit)).collect();
    let mut args = vec![
        "diff-tree",
        "--stdin",
        "-r",
        "--root",
        "-m",
        "--first-parent",
    ];
    args.extend(["--name-status", "-M", "--relative", "--"]);
    args.extend(paths.iter().map(String::as_str));
    let said = git_with_input(root, &args, &input).unwrap_or_default();
    let mut files = None;
    for line in said.lines() {
        if !line.contains('\t') {
            // the commit the lines after it are of
            files = Some(out.entry(line.to_string()).or_default());
        } else if let (Some(files), Some(file)) = (files.as_mut(), changed_file(line, own)) {
            files.push(file);
        }
    }
    out
}

/// What a page's text is now, to refuse a write over a change its writer has not seen.
pub(crate) fn version(text: &str) -> String {
    format!("{:016x}", name_of(text))
}

fn thread_json(lines: &[&str], t: &Thread) -> serde_json::Value {
    let first_reply = t.replies.first().map_or(t.end, |r| r.line);
    // the quoted lines, between their fences
    let block = &lines[t.start + 1..first_reply];
    let quote: Vec<&str> = block
        .iter()
        .position(|l| l.starts_with("```") || l.starts_with("~~~"))
        .and_then(|open| {
            let fence = &block[open][..3];
            let close = block[open + 1..]
                .iter()
                .position(|l| l.starts_with(fence))?;
            Some(block[open + 1..open + 1 + close].to_vec())
        })
        .unwrap_or_default();
    let mut anchor = serde_json::json!({ "raw": t.raw_anchor });
    match &t.anchor {
        Some(Anchor::Lines {
            path,
            from,
            to,
            commit,
        }) => {
            anchor = serde_json::json!({ "raw": t.raw_anchor, "path": path, "from": from, "to": to, "commit": commit })
        }
        Some(Anchor::Heading {
            path,
            heading,
            commit,
        }) => {
            anchor = serde_json::json!({ "raw": t.raw_anchor, "path": path, "heading": heading, "commit": commit })
        }
        _ => {}
    }
    let replies: Vec<serde_json::Value> = t
        .replies
        .iter()
        .map(|r| {
            let (action, commit) = match &r.action {
                Some(Action::Addressed(c)) => (Some("addressed"), Some(c.as_str())),
                Some(Action::Resolved) => (Some("resolved"), None),
                Some(Action::Reopened) => (Some("reopened"), None),
                None => (None, None),
            };
            serde_json::json!({ "when": r.when, "author": r.author, "action": action, "commit": commit, "text": r.text })
        })
        .collect();
    serde_json::json!({ "n": t.n, "state": t.state, "anchor": anchor, "quote": quote, "replies": replies })
}

/// The REV files of one checkout: `reviews/` under the notes and under each project's
/// directory, without reading any other page.
fn review_files(vault: &Vault) -> Vec<PathBuf> {
    let mut dirs = vec![vault.notes.join("reviews")];
    if !vault.is_project() {
        if let Ok(rd) = std::fs::read_dir(vault.notes.join("projects")) {
            dirs.extend(rd.flatten().map(|e| e.path().join("reviews")));
        }
    }
    let mut out: Vec<PathBuf> = dirs
        .iter()
        .filter_map(|d| std::fs::read_dir(d).ok())
        .flat_map(|rd| rd.flatten().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    out.sort();
    out
}

/// Who is at the browser: the checkout's author unless that is an agent's (`YAJNA_AUTHOR`, or
/// `.yajna/author` in an agent's worktree), then the notebook's own.
pub(crate) fn viewer(vault: &Vault) -> String {
    let a = vault.default_author();
    if a.starts_with("agent:") {
        vault.author.clone()
    } else {
        a
    }
}

impl yajna_serve::reviews::Reviews for Served {
    fn inbox(&self) -> Result<serde_json::Value, String> {
        inbox_data(&Vault::open(self.root.clone())?)
    }

    fn threads(&self) -> Result<serde_json::Value, String> {
        let vault = Vault::open(self.root.clone())?;
        let mut seen = std::collections::BTreeSet::new();
        let mut out = Vec::new();
        for root in worktree_roots(&vault) {
            let Ok(v) = Vault::open(root) else { continue };
            for path in review_files(&v) {
                let Ok(page) = v.read(&path) else { continue };
                let Some(id) = page.id().filter(|_| page.field("type") == Some("review")) else {
                    continue;
                };
                // a review on several branches is followed where `list` finds it first
                if !seen.insert(id.to_string()) {
                    continue;
                }
                for t in parse(&page.body).0 {
                    let last = t.replies.last().map(|r| {
                        let action = match &r.action {
                            Some(Action::Addressed(_)) => Some("addressed"),
                            Some(Action::Resolved) => Some("resolved"),
                            Some(Action::Reopened) => Some("reopened"),
                            None => None,
                        };
                        serde_json::json!({ "when": r.when, "author": r.author, "action": action, "text": r.text })
                    });
                    let file = match &t.anchor {
                        Some(Anchor::Lines { path, .. }) | Some(Anchor::Heading { path, .. }) => {
                            Some(path.clone())
                        }
                        _ => None,
                    };
                    out.push(serde_json::json!({
                        "review": id,
                        "title": page.field("title"),
                        "n": t.n,
                        "state": t.state,
                        "replies": t.replies.len(),
                        "path": file,
                        "last": last,
                    }));
                }
            }
        }
        Ok(serde_json::Value::Array(out))
    }

    fn list(
        &self,
        w: &yajna_serve::pages::Window,
        project: Option<&str>,
    ) -> Result<serde_json::Value, String> {
        let vault = Vault::open(self.root.clone())?;
        // a project's reviews are those on its page and those of its branches, `<slug>/…`
        let slug = project
            .and_then(|p| crate::pages_api::project_slug(&vault, p))
            .map(|slug| format!("{slug}/"));
        let of = |page: &Page| match (project, &slug) {
            (Some(p), Some(slug)) => {
                page.field("project") == Some(p) || target_of(page).1.starts_with(slug)
            }
            _ => project.is_none(),
        };
        let mut out: Vec<serde_json::Value> = all_reviews(&vault)
            .iter()
            .filter(|(_, page)| of(page))
            .map(|(root, page)| listed(&vault, root, page))
            .collect();
        // unfinished first, then the newest; a window of them (ADR-0053)
        let key = |r: &serde_json::Value| {
            let done = !matches!(r["status"].as_str(), Some("open" | "changes_requested"));
            (
                done,
                std::cmp::Reverse(r["id"].as_str().unwrap_or("").to_string()),
            )
        };
        out.sort_by_key(key);
        let total = out.len();
        let after: Option<(bool, String)> = w
            .cursor
            .as_deref()
            .and_then(|c| c.split_once(':'))
            .map(|(d, id)| (d == "1", id.to_string()));
        let start = after
            .map(|(d, id)| {
                out.iter()
                    .position(|r| key(r) > (d, std::cmp::Reverse(id.clone())))
                    .unwrap_or(total)
            })
            .unwrap_or(0);
        let items: Vec<serde_json::Value> = out.into_iter().skip(start).take(w.limit).collect();
        let next = (start + items.len() < total)
            .then(|| {
                items.last().map(|r| {
                    let (d, std::cmp::Reverse(id)) = key(r);
                    format!("{}:{id}", d as u8)
                })
            })
            .flatten();
        Ok(crate::pages_api::window_json(items, next, Some(total)))
    }

    fn get(&self, id: &str) -> Result<Option<serde_json::Value>, String> {
        let vault = Vault::open(self.root.clone())?;
        let Some((home, page)) = found(&vault, id)? else {
            return Ok(None);
        };
        let text = crate::vault::read_text(&page.path).at(&page.path)?;
        let (kind, reference) = target_of(&page);
        let base = page.field("base").unwrap_or("").to_string();
        let head = page.field("head").unwrap_or("").to_string();
        let paths: Vec<String> = page
            .meta
            .as_ref()
            .and_then(|m| m.get("paths"))
            .and_then(|p| p.as_array())
            .map(|a| {
                a.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        // a phase's review by its commits (ADR-0047): each file between its own commits
        let set = review_set(&home, &page, &base, &head);
        // of the whole phase, so of every segment and round of it too
        let said = logged(&home.root, set.iter().flatten().map(String::as_str));
        let commit_of = |c: &str| said.get(c).map(|l| commit_json(c, &l.authored, &l.subject));
        let seg_json = |segs: Vec<Segment>| -> Vec<serde_json::Value> {
            segs.into_iter()
                .map(|s| {
                    let commit = s.commit.as_deref().and_then(commit_of);
                    serde_json::json!({ "status": s.status, "path": s.path, "from": s.from, "to": s.to, "commit": commit })
                })
                .collect()
        };
        let files = match &set {
            Some(commits) => seg_json(segments(
                &home.root,
                commits,
                &paths,
                own_path(&home, &page).as_deref(),
            )),
            None => changed(&home.root, &base, &head, &paths, None),
        };
        let commits: Option<Vec<serde_json::Value>> = set
            .as_ref()
            .map(|cs| cs.iter().filter_map(|c| commit_of(c)).collect());
        // what is not in the review yet: commits after its head and the working tree, in
        // the same paths, but not the review page itself
        let own = page
            .path
            .strip_prefix(&home.root)
            .ok()
            .map(Path::to_path_buf);
        // the last round, and each fix on its own; a fix commit often carries the page too
        let rounds = rounds_of(&page);
        let since = rounds.last().map(|from| {
            let files = match review_set(&home, &page, from, &head) {
                Some(commits) => seg_json(segments(&home.root, &commits, &paths, own.as_deref())),
                None => changed(&home.root, from, &head, &paths, own.as_deref()),
            };
            serde_json::json!({ "from": from, "files": files })
        });
        let mut unreviewed: Vec<serde_json::Value> = Vec::new();
        // after a phase's newest commit come other phases' commits: only what is not
        // committed yet is its work not in the review
        let after = if set.is_some() {
            "HEAD".to_string()
        } else {
            head.clone()
        };
        if !head.is_empty() {
            let mut args = vec![
                "diff",
                "--name-status",
                "--no-renames",
                "--relative",
                &after,
                "--",
            ];
            args.extend(paths.iter().map(String::as_str));
            let mut untracked = vec!["ls-files", "--others", "--exclude-standard", "--"];
            untracked.extend(paths.iter().map(String::as_str));
            let changed = git(&home.root, &args).unwrap_or_default();
            let new = git(&home.root, &untracked).unwrap_or_default();
            let all = changed
                .lines()
                .filter_map(|l| l.split_once('\t'))
                .map(|(s, p)| (&s[..1], p))
                .chain(new.lines().map(|p| ("?", p)));
            for (status, path) in all {
                if own.as_deref() != Some(Path::new(path)) {
                    unreviewed.push(serde_json::json!({ "status": status, "path": path }));
                }
            }
        }
        // the agent sessions whose pages the work touches: where a review can be sent back
        let mut sessions: Vec<serde_json::Value> = Vec::new();
        for f in files.iter().chain(unreviewed.iter()) {
            let Some(path) = f["path"].as_str() else {
                continue;
            };
            let p = Path::new(path);
            let is_session = p
                .file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("AGS-"))
                && f["status"] != "D";
            if !is_session || sessions.iter().any(|s| s["path"] == path) {
                continue;
            }
            if let Ok(ags) = vault.read(&home.root.join(p)) {
                if ags.field("type") == Some("agent_session") {
                    sessions.push(serde_json::json!({
                        "id": ags.id(),
                        "title": ags.field("title"),
                        "author": ags.field("author"),
                        "harness": ags.field("harness").filter(|v| !v.is_empty()),
                        "session_id": ags.field("session_id").filter(|v| !v.is_empty()),
                        "host": ags.field("host").filter(|v| !v.is_empty()),
                        "path": path,
                    }));
                }
            }
        }
        let lines: Vec<&str> = page.body.lines().collect();
        let (threads, problems) = parse(&page.body);
        let fixes = fixes(&home.root, &threads);
        let mut fixed_files = changed_by(&home.root, &fixes, &paths, own.as_deref());
        let fixed: Vec<serde_json::Value> = fixes
            .into_iter()
            .map(|f| {
                let mut v = commit_json(&f.commit, &f.authored, &f.subject);
                v["parent"] = f.parent.clone().into();
                v["threads"] = f.threads.into();
                v["files"] = fixed_files.remove(&f.commit).unwrap_or_default().into();
                v
            })
            .collect();
        let summary = said_under(&page.body, "Summary");
        let summary: Vec<&str> = summary.into_iter().map(|(_, l)| l).collect();
        let summary = summary.join("\n");
        Ok(Some(serde_json::json!({
            "id": id,
            "title": page.field("title"),
            "status": page.field("status"),
            "kind": kind,
            "ref": reference,
            "base": base,
            "head": head,
            "paths": paths,
            "about": about_of(&page),
            "page": page.path.display().to_string(),
            "author": viewer(&vault),
            "summary": summary.trim(),
            "files": files,
            "commits": commits,
            "rounds": rounds,
            "since": since,
            "fixes": fixed,
            "unreviewed": unreviewed,
            "sessions": sessions,
            "threads": threads.iter().map(|t| thread_json(&lines, t)).collect::<Vec<_>>(),
            "problems": problems,
            "version": version(&text),
        })))
    }

    fn file(
        &self,
        id: &str,
        path: &str,
        old: Option<&str>,
        work: bool,
        between: Option<(&str, &str)>,
    ) -> Result<Option<serde_json::Value>, String> {
        const MAX: usize = 4 << 20;
        let vault = Vault::open(self.root.clone())?;
        let Some((home, page)) = found(&vault, id)? else {
            return Ok(None);
        };
        let readable = |t: String| Some(t).filter(|t| t.len() <= MAX && !t.contains('\0'));
        // as stored, with its last newline: what is on disk is compared with it
        let at = |commit: &str, p: &str| {
            let bytes = git_bytes(&home.root, &["show", &format!("{commit}:./{p}")]).ok()?;
            readable(String::from_utf8(bytes).ok()?)
        };
        let base = page.field("base").unwrap_or("");
        let head = page.field("head").unwrap_or("");
        if work {
            // only paths inside the checkout
            let inside = Path::new(path)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)));
            if !inside {
                return Ok(None);
            }
            let disk = fs::read(home.root.join(path))
                .ok()
                .and_then(|b| String::from_utf8(b).ok())
                .and_then(readable);
            // a phase's review by its commits: what is on disk against HEAD, as `unreviewed`
            let side = if set_phase(&home, &page).is_some() {
                "HEAD"
            } else {
                head
            };
            return Ok(Some(
                serde_json::json!({ "path": path, "base": at(side, path), "head": disk }),
            ));
        }
        let (from, to) = match between {
            // a round or a fix: only commits the review names, not any in the repository
            Some((from, to)) => {
                let threads = parse(&page.body).0;
                let mut named = vec![base.to_string(), head.to_string()];
                named.extend(rounds_of(&page));
                for f in fixes(&home.root, &threads) {
                    named.extend([f.parent, f.commit]);
                }
                if let Some(commits) = review_set(&home, &page, base, head) {
                    let parents = History::open(&home.root).parents(&commits);
                    named.extend(parents.into_values().filter_map(|p| p.into_iter().next()));
                    named.extend(commits.iter().cloned());
                    for s in segments(&home.root, &commits, &[], None) {
                        named.extend([s.from, s.to]);
                    }
                }
                if !named.iter().any(|c| c == from) || !named.iter().any(|c| c == to) {
                    return Ok(None);
                }
                (from, to)
            }
            None => (base, head),
        };
        Ok(Some(serde_json::json!({
            "path": path,
            "base": at(from, old.unwrap_or(path)),
            "head": at(to, path),
        })))
    }

    fn write(
        &self,
        id: &str,
        action: &str,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value, yajna_serve::reviews::WriteError> {
        use yajna_serve::reviews::WriteError::{Conflict, Refused};
        let _one = self.lock.lock().map_err(|e| Refused(e.to_string()))?;
        let vault = self.written()?;
        let (_, page) = find(&vault, id).map_err(Refused)?;
        let text = crate::vault::read_text(&page.path).map_err(|e| Refused(e.to_string()))?;
        if body["version"].as_str() != Some(version(&text).as_str()) {
            return Err(Conflict(format!(
                "{id} changed since you read it; it has been reloaded"
            )));
        }
        let field = |k: &str| body[k].as_str().filter(|s| !s.is_empty());
        let words: Vec<String> = field("text").map(str::to_string).into_iter().collect();
        let thread = field("thread").unwrap_or("");
        let done = match action {
            "comment" => comment(&vault, id, field("at"), field("commit"), &words),
            "reply" => act(&vault, id, thread, Act::Reply, &words),
            "address" => act(
                &vault,
                id,
                thread,
                Act::Address(field("commit").map(str::to_string)),
                &words,
            ),
            "resolve" => act(&vault, id, thread, Act::Resolve, &words),
            "reopen" => act(&vault, id, thread, Act::Reopen, &words),
            "approve" => verdict(&vault, id, "approved", &words),
            "request-changes" => verdict(&vault, id, "changes_requested", &words),
            other => Err(format!("{other}: not something a review does")),
        };
        done.map_err(Refused)?;
        self.now(id)
    }

    fn open(
        &self,
        target: &str,
        title: Option<&str>,
    ) -> Result<serde_json::Value, yajna_serve::reviews::WriteError> {
        use yajna_serve::reviews::WriteError::Refused;
        let _one = self.lock.lock().map_err(|e| Refused(e.to_string()))?;
        let vault = self.written()?;
        let (id, _) =
            open_said(&vault, target, None, "main", &[], title, None, &[]).map_err(Refused)?;
        self.now(&id)
    }

    fn approve_pages(
        &self,
        ids: &[String],
    ) -> Result<serde_json::Value, yajna_serve::reviews::WriteError> {
        use yajna_serve::reviews::WriteError::Refused;
        let _one = self.lock.lock().map_err(|e| Refused(e.to_string()))?;
        let vault = self.written()?;
        sign_pages(&vault, ids).map_err(Refused)?;
        inbox_data(&vault).map_err(Refused)
    }

    fn accept_decisions(
        &self,
        paths: &[String],
    ) -> Result<serde_json::Value, yajna_serve::reviews::WriteError> {
        use yajna_serve::reviews::WriteError::Refused;
        let _one = self.lock.lock().map_err(|e| Refused(e.to_string()))?;
        let vault = self.written()?;
        // every one checked before any is accepted
        let proposed: Vec<String> = crate::adr::proposed(&vault)
            .into_iter()
            .map(|a| a.path)
            .collect();
        if let Some(p) = paths.iter().find(|p| !proposed.contains(p)) {
            return Err(Refused(format!(
                "{p}: not a proposed decision of this notebook"
            )));
        }
        for p in paths {
            let by = vault.default_author();
            crate::adr::settle(&vault, p, &by, crate::adr::Answer::Accept).map_err(Refused)?;
        }
        inbox_data(&vault).map_err(Refused)
    }

    fn reject_decision(
        &self,
        path: &str,
        why: &str,
    ) -> Result<serde_json::Value, yajna_serve::reviews::WriteError> {
        use yajna_serve::reviews::WriteError::Refused;
        let _one = self.lock.lock().map_err(|e| Refused(e.to_string()))?;
        let vault = self.written()?;
        let answer = crate::adr::Answer::Reject(why);
        crate::adr::settle(&vault, path, &vault.default_author(), answer)
            .map_err(|e| Refused(e.replace(crate::out::USAGE, "")))?;
        inbox_data(&vault).map_err(Refused)
    }

    fn open_branch(
        &self,
        branch: &str,
    ) -> Result<serde_json::Value, yajna_serve::reviews::WriteError> {
        use yajna_serve::reviews::WriteError::Refused;
        let _one = self.lock.lock().map_err(|e| Refused(e.to_string()))?;
        let vault = self.written()?;
        let unfinished = |vault: &Vault| {
            all_reviews(vault).into_iter().find_map(|(_, page)| {
                let (kind, reference) = target_of(&page);
                let live = matches!(page.field("status"), Some("open" | "changes_requested"));
                (kind == "branch" && reference == branch && live)
                    .then(|| page.id().unwrap_or_default().to_string())
            })
        };
        // one already open is the one, as `review list --open` would show it
        let id = match unfinished(&vault) {
            Some(id) => id,
            None => {
                open_said(&vault, branch, None, "main", &[], None, None, &[]).map_err(Refused)?;
                let vault = self.written()?;
                unfinished(&vault)
                    .ok_or_else(|| Refused(format!("{branch}: opened, but not found after")))?
            }
        };
        self.now(&id)
    }
}
