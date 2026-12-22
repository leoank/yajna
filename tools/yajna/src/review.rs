//! Code review in the notebook (ADR-0030, `docs/review.md`): `REV` pages over a branch, a
//! commit range, a page, a run, an experiment or a project phase; threads anchored to
//! lines, replies appended, agents address and a human resolves.

use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::cli::ReviewAction;
use crate::history::{Change, History, NO_BLOB};
use crate::parallel::git;
use crate::vault::{date_of, rel, slugify, Page, Res, Vault, AUTHOR_RE, ID_FULL_RE};
use crate::yamlfmt::title_scalar;

static THREAD_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^### T(\d+) \((open|addressed|resolved|outdated)\) (.+?)\s*$").unwrap()
});
static LINES_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+?):(\d+)(?:-(\d+))? @ ([0-9a-f]{7,40}|work)$").unwrap());
static HEADING_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+?)#(.+?) @ ([0-9a-f]{7,40}|work)$").unwrap());
static REPLY_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^- (\d{4}-\d{2}-\d{2}) (\d{2}:\d{2}) (\S+?)(?: (addressed in ([0-9a-f]{7,40})|resolved|reopened))?(?:: (.*))?$",
    )
    .unwrap()
});
pub(crate) static ITEM_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*- \[([ xX])\] (.*)$").unwrap());
static PHS_LINK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[\[((?:[a-z][a-z0-9_-]*/)?PHS-[0-9a-z-]+)(?:\|[^\]]*)?\]\]").unwrap()
});
pub(crate) static SINCE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s*\(since ([0-9a-f]{7,40})\)").unwrap());
/// A review's ID, possibly in another namespace: words like it after `review approve
/// REV-…` approve those reviews too.
static REV_ID_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:[a-z0-9_-]+/)?REV-[0-9A-Za-z-]+$").unwrap());
/// `- <date> <time> agent:x pre-reviewed at <sha>: …` in a review's Summary.
static PRE_REVIEW_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^- (\S+ \S+) (agent:\S+) pre-reviewed at ([0-9a-f]+): (.*)$").unwrap()
});
static THREAD_ID_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[Tt]\d+$").unwrap());

pub fn run(vault: &Vault, action: &ReviewAction) -> Res<i32> {
    match action {
        ReviewAction::Open {
            target,
            base,
            phase,
            paths,
            title,
            project,
            about,
            author,
        } => open(
            vault,
            target,
            phase.as_deref(),
            base,
            paths,
            title.as_deref(),
            project.as_deref(),
            about,
            author.as_deref(),
        )
        .map(|_| 0),
        ReviewAction::About { review, ids } => said(add_about(vault, review, ids)),
        ReviewAction::List { open, target } => list(vault, *open, target.as_deref()),
        ReviewAction::Update { review, to } => update(vault, review, to.as_deref()),
        ReviewAction::Show {
            review,
            diff,
            round,
            fixes,
            files,
        } if *files => show_files(vault, review),
        ReviewAction::Show {
            review,
            diff,
            round,
            fixes,
            ..
        } => show(vault, review, *diff, *round, *fixes),
        ReviewAction::Comment {
            review,
            at,
            commit,
            text,
            author,
        } => said(comment(
            vault,
            review,
            at.as_deref(),
            commit.as_deref(),
            text,
            author.as_deref(),
        )),
        ReviewAction::Reply {
            review,
            thread,
            text,
            author,
        } => said(act(
            vault,
            review,
            thread,
            Act::Reply,
            text,
            author.as_deref(),
        )),
        ReviewAction::Address {
            review,
            thread,
            commit,
            text,
            author,
        } => said(act(
            vault,
            review,
            thread,
            Act::Address(commit.clone()),
            text,
            author.as_deref(),
        )),
        ReviewAction::Resolve {
            review,
            thread,
            text,
            author,
        } => {
            // leading threads after the first are resolved with it, as `approve` takes reviews
            let more = text.iter().take_while(|w| THREAD_ID_RE.is_match(w)).count();
            let mut threads: Vec<&String> = std::iter::once(thread).chain(&text[..more]).collect();
            let mut seen = BTreeSet::new();
            threads.retain(|t| seen.insert(t.to_uppercase()));
            // all of them, or none when one cannot be resolved
            let who = author_of(vault, author.as_deref())?;
            let (_, page) = find(vault, review)?;
            let (all, _) = parse(&page.body);
            for t in &threads {
                resolvable(thread_of(&all, review, t)?, &who)?;
            }
            for t in threads {
                said(act(
                    vault,
                    review,
                    t,
                    Act::Resolve,
                    &text[more..],
                    author.as_deref(),
                ))?;
            }
            Ok(0)
        }
        ReviewAction::Reopen {
            review,
            thread,
            text,
            author,
        } => said(act(
            vault,
            review,
            thread,
            Act::Reopen,
            text,
            author.as_deref(),
        )),
        ReviewAction::Approve {
            review,
            text,
            author,
        } => {
            // leading review IDs after the first approve them together
            let more = text.iter().take_while(|w| REV_ID_RE.is_match(w)).count();
            let mut ids = vec![review.clone()];
            ids.extend(text[..more].iter().cloned());
            said(approve_many(vault, &ids, &text[more..], author.as_deref()))
        }
        ReviewAction::PreReview {
            review,
            text,
            author,
        } => said(pre_review(vault, review, text, author.as_deref())),
        ReviewAction::Inbox { json } => inbox(vault, *json),
        ReviewAction::RequestChanges {
            review,
            text,
            author,
        } => said(verdict(
            vault,
            review,
            "changes_requested",
            text,
            author.as_deref(),
        )),
        ReviewAction::Merge {
            review,
            force,
            author,
        } => merge(vault, review, *force, author.as_deref()),
        ReviewAction::Todo => todo(vault),
    }
}

/// Print what a write did.
fn said(done: Res<String>) -> Res<i32> {
    println!("{}", done?);
    Ok(0)
}

// --- the page --------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
enum Anchor {
    General,
    Lines {
        path: String,
        from: usize,
        to: usize,
        commit: String,
    },
    Heading {
        path: String,
        heading: String,
        commit: String,
    },
}

impl Anchor {
    fn parse(s: &str) -> Option<Anchor> {
        if s == "general" {
            return Some(Anchor::General);
        }
        if let Some(m) = LINES_RE.captures(s) {
            let from: usize = m[2].parse().ok()?;
            let to = m.get(3).map_or(Some(from), |t| t.as_str().parse().ok())?;
            return Some(Anchor::Lines {
                path: m[1].to_string(),
                from,
                to,
                commit: m[4].to_string(),
            });
        }
        HEADING_RE.captures(s).map(|m| Anchor::Heading {
            path: m[1].to_string(),
            heading: m[2].to_string(),
            commit: m[3].to_string(),
        })
    }

    fn render(&self) -> String {
        match self {
            Anchor::General => "general".to_string(),
            Anchor::Lines {
                path,
                from,
                to,
                commit,
            } if from == to => format!("{path}:{from} @ {commit}"),
            Anchor::Lines {
                path,
                from,
                to,
                commit,
            } => format!("{path}:{from}-{to} @ {commit}"),
            Anchor::Heading {
                path,
                heading,
                commit,
            } => format!("{path}#{heading} @ {commit}"),
        }
    }

    fn commit(&self) -> Option<&str> {
        match self {
            Anchor::General => None,
            Anchor::Lines { commit, .. } | Anchor::Heading { commit, .. } => Some(commit),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
enum Action {
    Addressed(String),
    Resolved,
    Reopened,
}

#[derive(Debug, Clone)]
struct Reply {
    /// `YYYY-MM-DD HH:MM`
    when: String,
    author: String,
    action: Option<Action>,
    text: String,
    line: usize,
}

#[derive(Debug, Clone)]
struct Thread {
    n: usize,
    state: String,
    anchor: Option<Anchor>,
    raw_anchor: String,
    /// index of the heading line, and one past the thread's last line
    start: usize,
    end: usize,
    replies: Vec<Reply>,
}

impl Thread {
    /// The state the replies lead to.
    fn derived(&self) -> &'static str {
        let mut state = "open";
        for r in &self.replies {
            match r.action {
                Some(Action::Addressed(_)) => state = "addressed",
                Some(Action::Resolved) => state = "resolved",
                Some(Action::Reopened) => state = "open",
                None => {}
            }
        }
        state
    }
}

/// The threads of a review page's text, with what is wrong with them.
fn parse(text: &str) -> (Vec<Thread>, Vec<String>) {
    let lines: Vec<&str> = text.lines().collect();
    let mut problems = Vec::new();
    let mut threads: Vec<Thread> = Vec::new();
    let Some(start) = lines.iter().position(|l| l.trim_end() == "## Threads") else {
        return (threads, vec!["no ## Threads section".to_string()]);
    };
    let end = section_end(&lines, start);
    let mut i = start + 1;
    let mut fence: Option<&str> = None;
    while i < end {
        let line = lines[i];
        let lineno = i + 1;
        if let Some(f) = fence {
            if line.trim_start().starts_with(f) {
                fence = None;
            }
            i += 1;
            continue;
        }
        if let Some(m) = THREAD_RE.captures(line) {
            if let Some(t) = threads.last_mut() {
                t.end = i;
            }
            let anchor = Anchor::parse(&m[3]);
            if anchor.is_none() {
                problems.push(format!(
                    "line {lineno}: T{} anchor {:?} is not `path:from-to @ commit`, `path#heading @ commit` or `general`",
                    &m[1], &m[3]
                ));
            }
            threads.push(Thread {
                n: m[1].parse().unwrap_or(0),
                state: m[2].to_string(),
                anchor,
                raw_anchor: m[3].to_string(),
                start: i,
                end,
                replies: Vec::new(),
            });
        } else if line.starts_with("### ") {
            problems.push(format!(
                "line {lineno}: a thread heading is `### T<n> (<state>) <anchor>`"
            ));
        } else if line.trim().is_empty() {
            // blank lines separate threads
        } else if threads.is_empty() {
            problems.push(format!("line {lineno}: text before the first thread"));
        } else if let Some(f) = ["```", "~~~"]
            .into_iter()
            .find(|f| line.trim_start().starts_with(f))
        {
            fence = Some(f);
        } else if let Some(m) = REPLY_RE.captures(line) {
            let author = m[3].to_string();
            if !AUTHOR_RE.is_match(&author) {
                problems.push(format!("line {lineno}: {author:?} is not an author handle"));
            }
            let action = match m.get(4).map(|a| a.as_str()) {
                Some("resolved") => Some(Action::Resolved),
                Some("reopened") => Some(Action::Reopened),
                Some(_) => Some(Action::Addressed(m[5].to_string())),
                None => None,
            };
            if action.is_none() && m.get(6).is_none_or(|t| t.as_str().trim().is_empty()) {
                problems.push(format!("line {lineno}: a reply needs text after `:`"));
            }
            threads.last_mut().unwrap().replies.push(Reply {
                when: format!("{} {}", &m[1], &m[2]),
                author,
                action,
                text: m.get(6).map_or("", |t| t.as_str()).trim().to_string(),
                line: i,
            });
        } else if line.starts_with("  ") && threads.last().is_some_and(|t| !t.replies.is_empty()) {
            // a reply continued on the next line
        } else {
            problems.push(format!(
                "line {lineno}: expected a reply `- YYYY-MM-DD HH:MM <author>: <text>`"
            ));
        }
        i += 1;
    }
    if let Some(t) = threads.last_mut() {
        t.end = end;
    }
    if fence.is_some() {
        problems.push("a quote's code fence is not closed".to_string());
    }
    for (k, t) in threads.iter().enumerate() {
        if t.n != k + 1 {
            problems.push(format!(
                "T{} should be T{}: threads are numbered in order",
                t.n,
                k + 1
            ));
        }
        let derived = t.derived();
        let ok = t.state == derived || (t.state == "outdated" && derived != "resolved");
        if !ok {
            problems.push(format!(
                "T{} is marked ({}) but its replies leave it {derived}",
                t.n, t.state
            ));
        }
        // an agent resolves only a thread it started (a pre-reviewer's, ADR-0046)
        let opener = t
            .replies
            .first()
            .map(|r| r.author.clone())
            .unwrap_or_default();
        for r in &t.replies {
            if r.action == Some(Action::Resolved)
                && r.author.starts_with("agent:")
                && r.author != opener
            {
                problems.push(format!(
                    "line {}: T{} resolved by {}; only a human resolves a thread another started",
                    r.line + 1,
                    t.n,
                    r.author
                ));
            }
        }
    }
    (threads, problems)
}

/// One past the last line of the section whose heading is at `start`: the next `#` or `##`
/// heading outside a code fence (a quoted markdown heading is not one).
pub(crate) fn section_end(lines: &[impl AsRef<str>], start: usize) -> usize {
    let mut fence: Option<&str> = None;
    for (i, line) in lines.iter().enumerate().skip(start + 1) {
        let l = line.as_ref();
        let t = l.trim_start();
        match fence {
            Some(f) if t.starts_with(f) => fence = None,
            Some(_) => {}
            None if t.starts_with("```") => fence = Some("```"),
            None if t.starts_with("~~~") => fence = Some("~~~"),
            None if l.starts_with("## ") || l.starts_with("# ") => return i,
            None => {}
        }
    }
    lines.len()
}

/// What a review page's content says is wrong (its threads), and the commits it names,
/// which only the repository can check: a function of the page's text alone, which has
/// `total` lines.
pub fn checks(page: &Page, total: usize) -> (Vec<String>, Vec<(String, String)>) {
    let (threads, out) = parse(&page.body);
    // line numbers in messages count from the top of the file
    let offset = total.saturating_sub(page.body.lines().count());
    let shift = |m: String| match m.strip_prefix("line ").and_then(|r| r.split_once(':')) {
        Some((n, rest)) => match n.parse::<usize>() {
            Ok(n) => format!("line {}:{rest}", n + offset),
            Err(_) => m,
        },
        None => m,
    };
    let out = out.into_iter().map(shift).collect();
    let mut commits: Vec<(String, String)> = ["base", "head"]
        .iter()
        .filter_map(|k| Some((k.to_string(), page.field(k)?.to_string())))
        .collect();
    for (i, c) in rounds_of(page).into_iter().enumerate() {
        commits.push((format!("round {}", i + 1), c));
    }
    for t in &threads {
        // `work` is the working tree, lines not committed yet (ADR-0040), not a commit
        if let Some(c) = t
            .anchor
            .as_ref()
            .and_then(Anchor::commit)
            .filter(|c| *c != "work")
        {
            commits.push((format!("T{} anchor", t.n), c.to_string()));
        }
        for r in &t.replies {
            if let Some(Action::Addressed(c)) = &r.action {
                commits.push((format!("T{} addressed", t.n), c.clone()));
            }
        }
    }
    (out, commits)
}

/// The names among `names` that name no commit here, asked of git in one process (ADR-0051);
/// none when the history is not there to ask (CI's shallow clone).
pub fn unknown_commits<'a>(
    vault: &Vault,
    names: impl Iterator<Item = &'a str>,
) -> BTreeSet<String> {
    let names: Vec<&str> = names.collect();
    if names.is_empty() || !history_available(&vault.root) {
        return BTreeSet::new();
    }
    let found = History::open(&vault.root).resolve(&names);
    names
        .into_iter()
        .zip(found)
        .filter(|(_, id)| id.is_none())
        .map(|(n, _)| n.to_string())
        .collect()
}

/// Whether commits can be checked: a git checkout with its history (not CI's shallow clone).
pub(crate) fn history_available(root: &Path) -> bool {
    git(root, &["rev-parse", "--is-shallow-repository"]).is_ok_and(|s| s == "false")
}

// --- finding reviews -------------------------------------------------------------------

/// The roots of this notebook in every worktree of its repository, this one first.
fn worktree_roots(vault: &Vault) -> Vec<PathBuf> {
    let mut out = vec![vault.root.clone()];
    let (Ok(prefix), Ok(list)) = (
        git(&vault.root, &["rev-parse", "--show-prefix"]),
        git(&vault.root, &["worktree", "list", "--porcelain"]),
    ) else {
        return out;
    };
    let here = vault.root.canonicalize().unwrap_or(vault.root.clone());
    for wt in list.lines().filter_map(|l| l.strip_prefix("worktree ")) {
        let root = Path::new(wt).join(prefix.trim_end_matches('/'));
        let root = root.canonicalize().unwrap_or(root);
        if root != here && root.join(crate::vault::CONFIG_NAME).is_file() {
            out.push(root);
        }
    }
    out
}

/// The review with this ID, in this checkout or another worktree (a branch review lives on
/// its branch).
fn find(vault: &Vault, id: &str) -> Res<(Vault, Page)> {
    for root in worktree_roots(vault) {
        let Ok(v) = Vault::open(root) else { continue };
        if let Ok(page) = v.find(id) {
            if page.field("type") == Some("review") {
                return Ok((v, page));
            }
            return Err(format!("{id} is not a review"));
        }
    }
    Err(format!("{id}: no such review here or in another worktree"))
}

fn all_reviews(vault: &Vault) -> Vec<(PathBuf, Page)> {
    let mut out = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for root in worktree_roots(vault) {
        let Ok(v) = Vault::open(root.clone()) else {
            continue;
        };
        // from each worktree's index (ADR-0052), not by reading every page
        let pages: Vec<Page> = match crate::index::Index::open(&v, false) {
            Ok(ix) => ix
                .entities("WHERE type = 'review'", &[])
                .into_iter()
                .map(|e| Page {
                    path: v.root.join(&e.path),
                    meta: e.meta.as_object().cloned(),
                    body: e.body,
                })
                .collect(),
            Err(_) => v.pages().unwrap_or_default(),
        };
        for page in pages {
            if page.field("type") != Some("review") {
                continue;
            }
            if let Some(id) = page.id() {
                if seen.insert(id.to_string()) {
                    out.push((root.clone(), page));
                }
            }
        }
    }
    out
}

// --- open ------------------------------------------------------------------------------

struct Resolved {
    kind: &'static str,
    reference: String,
    base: String,
    head: String,
    paths: Vec<String>,
    project: Option<String>,
    title: String,
    /// where the page is written: the branch's worktree for a branch review
    home: PathBuf,
    /// the Progress item of a phase review
    phase: Option<String>,
    /// how the base was found, when it is a guess
    note: Option<String>,
}

pub(crate) fn rev(root: &Path, r: &str) -> Res<String> {
    git(
        root,
        &["rev-parse", "--verify", "-q", &format!("{r}^{{commit}}")],
    )
    .map_err(|_| {
        // a short SHA that names several commits
        let candidates = git(root, &["rev-parse", &format!("--disambiguate={r}")])
            .unwrap_or_default()
            .lines()
            .map(short)
            .collect::<Vec<_>>()
            .join(", ");
        if candidates.contains(", ") {
            format!("{r}: names several commits ({candidates}); give more of it")
        } else {
            format!("{r}: not a commit here")
        }
    })
}

pub(crate) fn short(sha: &str) -> &str {
    &sha[..sha.len().min(7)]
}

/// The worktree that has `branch` checked out, at the notebook's root inside it.
fn branch_worktree(vault: &Vault, branch: &str) -> Option<PathBuf> {
    let prefix = git(&vault.root, &["rev-parse", "--show-prefix"]).ok()?;
    let list = git(&vault.root, &["worktree", "list", "--porcelain"]).ok()?;
    list.split("\n\n").find_map(|block| {
        let on = block
            .lines()
            .find_map(|l| l.strip_prefix("branch refs/heads/"));
        if on != Some(branch) {
            return None;
        }
        let wt = block.lines().find_map(|l| l.strip_prefix("worktree "))?;
        Some(Path::new(wt).join(prefix.trim_end_matches('/')))
    })
}

/// A project whose directory slug is `slug`, for a branch `<slug>/<topic>`.
fn project_by_slug(vault: &Vault, slug: &str) -> Option<String> {
    if vault.is_project() {
        return vault.single_project().ok();
    }
    vault.pages().ok()?.into_iter().find_map(|p| {
        let id = p.id()?;
        let dir = p.path.parent()?.file_name()?.to_string_lossy().to_string();
        (p.field("type") == Some("project") && dir == format!("{id}-{slug}"))
            .then(|| id.to_string())
    })
}

fn resolve(vault: &Vault, target: &str, phase: Option<&str>, base_branch: &str) -> Res<Resolved> {
    let root = &vault.root;
    if let Some(item) = phase {
        return resolve_phase(vault, target, item);
    }
    if let Some((a, b)) = target.split_once("..") {
        let (base, head) = (rev(root, a)?, rev(root, b)?);
        // the start is fixed: `HEAD..HEAD` is kept as `<sha>..HEAD`, whose head follows HEAD
        let reference = if a.chars().all(|c| c.is_ascii_hexdigit()) {
            target.to_string()
        } else {
            format!("{}..{b}", short(&base))
        };
        return Ok(Resolved {
            kind: "range",
            reference,
            title: format!("{}..{}", short(&base), short(&head)),
            base,
            head,
            paths: Vec::new(),
            project: None,
            home: vault.root.clone(),
            phase: None,
            note: None,
        });
    }
    if ID_FULL_RE.is_match(target) {
        let page = vault.find(target)?;
        match page.field("type") {
            Some("run") => return resolve_run(vault, &page),
            Some("experiment") => return resolve_experiment(vault, &page),
            Some("phase") => return resolve_phase_page(vault, &page),
            _ => {}
        }
        let id = page.id().unwrap_or(target).to_string();
        let file = rel(&page.path, root).to_string();
        let mut paths = vec![file.clone()];
        // the page's own directory: a project's, or the sidecar named by its ID
        let sidecar = if page.path.file_name().is_some_and(|n| n == "README.md") {
            page.path.parent().map(Path::to_path_buf)
        } else {
            page.path.parent().map(|d| d.join(&id))
        };
        if let Some(d) = sidecar.filter(|d| d.is_dir()) {
            paths = vec![rel(&d, root).to_string()];
        }
        // the last approved review of the page, else the commit that created it
        let approved = all_reviews(vault)
            .into_iter()
            .filter(|(_, p)| {
                p.field("status") == Some("approved")
                    && p.meta
                        .as_ref()
                        .and_then(|m| m.get("target"))
                        .and_then(|t| t.get("ref"))
                        .and_then(|r| r.as_str())
                        == Some(id.as_str())
            })
            // date IDs sort by time: the newest approved review
            .filter_map(|(_, p)| Some((p.id()?.to_string(), p.field("head")?.to_string())))
            .max()
            .map(|(_, head)| head);
        let base = match approved {
            Some(h) => h,
            None => before_creation(root, &file)?,
        };
        let project = page
            .field("project")
            .map(str::to_string)
            .or_else(|| (page.field("type") == Some("project")).then(|| id.clone()));
        return Ok(Resolved {
            kind: "page",
            reference: id.clone(),
            title: format!("{id} {}", page.field("title").unwrap_or(""))
                .trim()
                .to_string(),
            base,
            head: rev(root, "HEAD")?,
            paths,
            project,
            home: vault.root.clone(),
            phase: None,
            note: None,
        });
    }
    if git(
        root,
        &[
            "rev-parse",
            "--verify",
            "-q",
            &format!("refs/heads/{target}"),
        ],
    )
    .is_ok()
    {
        let head = rev(root, target)?;
        let base_tip = rev(root, base_branch)?;
        if target == base_branch {
            return Err(format!("{target} is the base a branch is reviewed against; review a range or a phase of it"));
        }
        // a branch with no commits of its own yet is reviewed too: its work is on disk, and
        // comments on it are anchored `@ work` until it is committed (ADR-0040)
        let base = git(root, &["merge-base", &base_tip, &head])?;
        let home = branch_worktree(vault, target).ok_or_else(|| {
            format!(
                "{target} is not checked out anywhere; a branch review is written on its branch, so check it out (git worktree add) first"
            )
        })?;
        let slug = target.split('/').next().unwrap_or(target);
        return Ok(Resolved {
            kind: "branch",
            reference: target.to_string(),
            title: format!("branch {target}"),
            base,
            head,
            paths: Vec::new(),
            project: project_by_slug(vault, slug),
            home,
            phase: None,
            note: None,
        });
    }
    Err(format!("{target}: not a branch, a range A..B or an ID"))
}

/// The commit before the one that added `file`, so that a diff from it shows the addition.
fn before_creation(root: &Path, file: &str) -> Res<String> {
    let created = git(root, &["log", "--diff-filter=A", "--format=%H", "--", file])?;
    let created = created
        .lines()
        .last()
        .ok_or_else(|| format!("{file}: not committed yet; commit it before reviewing it"))?;
    Ok(git(root, &["rev-parse", &format!("{created}^")]).unwrap_or_else(|_| created.to_string()))
}

/// A page and its sidecar directory (named by its ID, beside it), as paths for a diff.
fn page_paths(vault: &Vault, page: &Page) -> Vec<String> {
    let mut out = vec![rel(&page.path, &vault.root).to_string()];
    if let (Some(dir), Some(id)) = (page.path.parent(), page.id()) {
        if dir.join(id).is_dir() {
            out.push(rel(&dir.join(id), &vault.root).to_string());
        }
    }
    out
}

/// The project's code in this repo, from its page's `code` field: a path, or nothing when
/// the code lives elsewhere (`github:…`) or there is none. `.` (a project repo) is everything,
/// which `paths` says by being empty.
/// A project's code directory and the directory of its notes.
fn project_paths(vault: &Vault, project: &str) -> Vec<String> {
    let notes = vault
        .find(project)
        .ok()
        .and_then(|p| p.path.parent().map(|d| rel(d, &vault.root).to_string()))
        .filter(|d| !d.is_empty() && d != vault.cfg.vault.as_deref().unwrap_or("notes"));
    joined(
        code_paths(vault, Some(project)),
        notes.into_iter().collect(),
    )
}

fn code_paths(vault: &Vault, project: Option<&str>) -> Vec<String> {
    let code = project
        .and_then(|p| vault.find(p).ok())
        .and_then(|p| p.field("code").map(str::to_string));
    match code.as_deref() {
        Some(c) if !c.contains(':') && vault.root.join(c).exists() => vec![c.to_string()],
        _ => Vec::new(),
    }
}

fn joined(mut paths: Vec<String>, more: Vec<String>) -> Vec<String> {
    paths.extend(more);
    if paths.iter().any(|p| p == ".") {
        return Vec::new();
    }
    paths.dedup();
    paths
}

/// An experiment's runs in the order they ran: by `started`, then `created`, then ID.
fn runs_of(vault: &Vault, experiment: &str) -> Vec<Page> {
    let mut runs: Vec<Page> = vault
        .pages()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.field("type") == Some("run") && p.field("experiment") == Some(experiment))
        .collect();
    let key = |p: &Page| {
        (
            p.field("started").unwrap_or("").to_string(),
            p.field("created").unwrap_or("").to_string(),
            p.id().unwrap_or("").to_string(),
        )
    };
    runs.sort_by_key(key);
    runs
}

/// The run before `run` in its experiment that records a commit.
fn previous_run(vault: &Vault, run: &Page) -> Option<Page> {
    let runs = runs_of(vault, run.field("experiment")?);
    let at = runs.iter().position(|p| p.id() == run.id())?;
    runs[..at]
        .iter()
        .rev()
        .find(|p| p.field("commit").is_some())
        .cloned()
}

fn resolve_run(vault: &Vault, run: &Page) -> Res<Resolved> {
    let root = &vault.root;
    let id = run.id().unwrap_or("").to_string();
    let commit = run
        .field("commit")
        .ok_or_else(|| format!("{id} records no commit; a run is reviewed at the commit it ran"))?;
    let head = rev(root, commit)?;
    let experiment = run.field("experiment").unwrap_or("").to_string();
    let (base, note) = match previous_run(vault, run) {
        Some(prev) => (
            rev(root, prev.field("commit").unwrap_or(""))?,
            format!(
                "Base: the commit of the previous run, [[{}]].",
                prev.id().unwrap_or("")
            ),
        ),
        None => {
            let exp = vault.find(&experiment)?;
            (
                before_creation(root, rel(&exp.path, root).as_ref())?,
                format!("Base: before [[{experiment}]] was created; it has no earlier run with a commit."),
            )
        }
    };
    let project = run.field("project").map(str::to_string);
    Ok(Resolved {
        kind: "run",
        reference: id.clone(),
        title: format!("{id} of {experiment}"),
        base,
        head,
        paths: joined(
            code_paths(vault, project.as_deref()),
            page_paths(vault, run),
        ),
        project,
        home: root.clone(),
        phase: None,
        note: Some(note),
    })
}

fn resolve_experiment(vault: &Vault, exp: &Page) -> Res<Resolved> {
    let root = &vault.root;
    let id = exp.id().unwrap_or("").to_string();
    let base = before_creation(root, rel(&exp.path, root).as_ref())?;
    let open = matches!(exp.field("status"), Some("planned" | "active") | None);
    let last = runs_of(vault, &id)
        .into_iter()
        .rev()
        .find_map(|r| Some((r.id()?.to_string(), r.field("commit")?.to_string())));
    let (head, note) = match last {
        Some((run, commit)) if !open => (
            rev(root, &commit)?,
            format!("Head: the commit of its last run, [[{run}]]."),
        ),
        _ if open => (
            rev(root, "HEAD")?,
            "Head: the current commit; the experiment is still open.".to_string(),
        ),
        _ => (
            rev(root, "HEAD")?,
            "Head: the current commit; no run records one.".to_string(),
        ),
    };
    let project = exp.field("project").map(str::to_string);
    Ok(Resolved {
        kind: "experiment",
        reference: id.clone(),
        title: format!("{id} {}", exp.field("title").unwrap_or(""))
            .trim()
            .to_string(),
        base,
        head,
        paths: joined(
            code_paths(vault, project.as_deref()),
            page_paths(vault, exp),
        ),
        project,
        home: root.clone(),
        phase: None,
        note: Some(note),
    })
}

/// A Progress item of a project page: its line index, whether it is ticked, and its text
/// without the checkbox.
#[derive(Debug)]
pub(crate) struct Item {
    pub(crate) line: usize,
    pub(crate) done: bool,
    pub(crate) text: String,
}

/// The items of the project page's `## Progress` section.
pub(crate) fn progress(text: &str) -> Vec<Item> {
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines.iter().position(|l| l.trim_end() == "## Progress") else {
        return Vec::new();
    };
    let end = section_end(&lines, start);
    (start + 1..end)
        .filter_map(|i| {
            let m = ITEM_RE.captures(lines[i])?;
            Some(Item {
                line: i,
                done: &m[1] != " ",
                text: m[2].to_string(),
            })
        })
        .collect()
}

/// The one Progress item whose text contains `words`, ignoring case, code spans and
/// emphasis.
pub(crate) fn find_item<'a>(items: &'a [Item], words: &str) -> Res<(usize, &'a Item)> {
    let plain = |t: &str| t.replace(['`', '*'], "").to_lowercase();
    let want = plain(words);
    let hits: Vec<(usize, &Item)> = items
        .iter()
        .enumerate()
        .filter(|(_, it)| plain(&it.text).contains(&want))
        .collect();
    match hits.as_slice() {
        [one] => Ok(*one),
        [] => Err(format!("no Progress item contains {words:?}")),
        many => Err(format!(
            "{words:?} is in {} Progress items; say more:\n{}",
            many.len(),
            many.iter()
                .map(|(_, it)| format!("  {}", it.text))
                .collect::<Vec<_>>()
                .join("\n")
        )),
    }
}

/// The item's text as a phase name: without `(since …)`.
pub(crate) fn phase_name(item: &Item) -> String {
    SINCE_RE.replace(&item.text, "").trim().to_string()
}

/// The commit that ticked an item: the first that added its line as it is now.
pub(crate) fn tick_commit(root: &Path, file: &str, line: &str) -> Res<String> {
    let found = git(
        root,
        &[
            "log",
            "--reverse",
            "--format=%H",
            "-S",
            line.trim(),
            "--",
            file,
        ],
    )?;
    found.lines().next().map(str::to_string).ok_or_else(|| {
        format!(
            "{file}: no commit added {:?}; commit the page first",
            line.trim()
        )
    })
}

fn resolve_phase(vault: &Vault, target: &str, words: &str) -> Res<Resolved> {
    let root = &vault.root;
    let page = vault.find(target)?;
    if page.field("type") != Some("project") {
        return Err(format!("--phase takes a project ID, not {target}"));
    }
    let id = page.id().unwrap_or(target).to_string();
    let file = rel(&page.path, root).to_string();
    let text = crate::vault::read_text(&page.path).map_err(|e| e.to_string())?;
    let lines: Vec<&str> = text.lines().collect();
    let items = progress(&text);
    let (k, item) = find_item(&items, words)?;
    // a migrated project lists its phases as pages: review the page
    if let Some(m) = PHS_LINK_RE.captures(&item.text) {
        return resolve_phase_page(vault, &vault.find(&m[1])?);
    }
    let (base, note) = match SINCE_RE.captures(&item.text) {
        Some(m) => (rev(root, &m[1])?, None),
        None => match k.checked_sub(1).map(|j| &items[j]).filter(|p| p.done) {
            Some(prev) => (
                tick_commit(root, &file, lines[prev.line])?,
                Some(format!(
                    "Base inferred: the commit that ticked the item before it, \"{}\"; with overlapping phases it is approximate. `yajna phase start` records the start.",
                    phase_name(prev)
                )),
            ),
            None => (
                before_creation(root, &file)?,
                Some("Base inferred: before the project page was created; no ticked item comes before it. `yajna phase start` records the start.".to_string()),
            ),
        },
    };
    let head = if item.done {
        tick_commit(root, &file, lines[item.line])?
    } else {
        rev(root, "HEAD")?
    };
    let notes = page.path.parent().map(|d| rel(d, root).to_string());
    let name = phase_name(item);
    Ok(Resolved {
        kind: "phase",
        reference: id.clone(),
        title: format!("{id} {name}"),
        base,
        head,
        paths: joined(code_paths(vault, Some(&id)), notes.into_iter().collect()),
        project: Some(id),
        home: root.clone(),
        phase: Some(name),
        note,
    })
}

/// A phase page: its commits (ADR-0047) not yet under an approved review of it, from the
/// parent of the oldest to the newest; a page without `commits:` from its `since` to its
/// `until`, or HEAD while it runs (ADR-0034). Over the project's code and notes.
fn resolve_phase_page(vault: &Vault, page: &Page) -> Res<Resolved> {
    let root = &vault.root;
    let id = page.id().unwrap_or("").to_string();
    let (base, head) = if let Some(all) = phase_commits(root, page) {
        let approved = all_reviews(vault)
            .into_iter()
            .filter(|(_, p)| {
                matches!(p.field("status"), Some("approved" | "merged"))
                    && target_of(p) == ("phase".to_string(), id.clone())
            })
            .filter_map(|(_, p)| Some((p.id()?.to_string(), p.field("head")?.to_string())))
            .max()
            .map(|(_, head)| head);
        // what the approved head already holds: one walk from it, bounded by the phase's
        // start, instead of a merge-base per commit (ADR-0051)
        let held: std::collections::HashSet<String> = match approved.as_deref() {
            Some(a) => {
                let h = History::open(root);
                let since = page.field("since").and_then(|s| full_id(&h, s));
                match full_id(&h, a) {
                    Some(a) => {
                        let walked = h.walk(&a, &since.iter().cloned().collect::<Vec<_>>());
                        let mut held: std::collections::HashSet<String> =
                            walked.into_iter().collect();
                        // claims from before the phase started are below the approved head too
                        // when it is past the start, as an approved head always is
                        let older: Vec<String> = all
                            .iter()
                            .filter(|c| !held.contains(*c) && is_ancestor(root, c, &a))
                            .cloned()
                            .collect();
                        held.extend(older);
                        held
                    }
                    None => Default::default(),
                }
            }
            None => Default::default(),
        };
        let fresh: Vec<&String> = all.iter().filter(|c| !held.contains(*c)).collect();
        match (fresh.first(), fresh.last()) {
            // a repository's first commit has no parent to start from: it is the base
            (Some(newest), Some(oldest)) => match parent_of(root, oldest) {
                p if p == EMPTY_TREE => (oldest.to_string(), newest.to_string()),
                p => (p, newest.to_string()),
            },
            _ => {
                let at = match approved {
                    Some(h) => h,
                    None => rev(root, "HEAD")?,
                };
                (at.clone(), at)
            }
        }
    } else {
        let base = match page.field("since") {
            Some(s) => rev(root, s)?,
            None => {
                return Err(format!(
                    "{id} has no `since`: start it with yajna phase start {id} (--at <commit> for one that began earlier), or name its work with yajna phase claim {id} <sha>…"
                ))
            }
        };
        let head = match page.field("until") {
            Some(u) => rev(root, u)?,
            None => rev(root, "HEAD")?,
        };
        (base, head)
    };
    let project = page.field("project").map(str::to_string);
    let notes = match &project {
        Some(p) => vault
            .find(p)?
            .path
            .parent()
            .map(|d| rel(d, root).to_string()),
        None => None,
    };
    Ok(Resolved {
        kind: "phase",
        reference: id.clone(),
        title: format!("{id} {}", page.field("title").unwrap_or(""))
            .trim()
            .to_string(),
        base,
        head,
        paths: joined(
            code_paths(vault, project.as_deref()),
            notes.into_iter().collect(),
        ),
        project,
        home: root.clone(),
        phase: None,
        note: None,
    })
}

/// `yajna phase start PRJ-… "<item>"` on a project not yet migrated to phase pages: append
/// `(since <HEAD>)` to the item's line.
pub(crate) fn start_item(vault: &Vault, project: &str, item: &[String]) -> Res<i32> {
    let words = one_line(item);
    let page = vault.find(project)?;
    if page.field("type") != Some("project") {
        return Err(format!("{project} is not a project"));
    }
    let text = crate::vault::read_text(&page.path).map_err(|e| e.to_string())?;
    let items = progress(&text);
    let (_, it) = find_item(&items, &words)?;
    if it.done {
        return Err(format!("{:?} is done already", it.text));
    }
    if let Some(m) = SINCE_RE.captures(&it.text) {
        return Err(format!(
            "{:?} started already, at {}",
            phase_name(it),
            &m[1]
        ));
    }
    let head = rev(&vault.root, "HEAD")?;
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    lines[it.line] = format!("{} (since {})", lines[it.line].trim_end(), short(&head));
    fs::write(&page.path, lines.join("\n") + "\n").map_err(|e| e.to_string())?;
    println!("{}", lines[it.line].trim());
    Ok(0)
}

/// Open a review: its ID, and the lines that say where it is and what it covers. The server
/// calls this, whose stdout nobody reads.
#[allow(clippy::too_many_arguments)]
fn open_said(
    vault: &Vault,
    target: &str,
    phase: Option<&str>,
    base_branch: &str,
    paths: &[String],
    title: Option<&str>,
    project: Option<&str>,
    about: &[String],
    author: Option<&str>,
) -> Res<(String, String)> {
    let mut r = resolve(vault, target, phase, base_branch)?;
    let about = known(vault, about)?;
    if !paths.is_empty() {
        r.paths = paths.to_vec();
    }
    if let Some(p) = project {
        r.project = Some(vault.canonical_id(p));
        // a range of a project's work is its code and notes, not everyone's commits
        if r.kind == "range" && r.paths.is_empty() {
            r.paths = project_paths(vault, r.project.as_deref().unwrap_or(""));
        }
    }
    let home = Vault::open(r.home.clone())?;
    let author = author
        .map(str::to_string)
        .unwrap_or_else(|| vault.default_author());
    let id = home.allocate("REV")?;
    let title = title.map(str::to_string).unwrap_or(r.title.clone());
    let paths_field = format!(
        "[{}]",
        r.paths
            .iter()
            .map(|p| serde_json::to_string(p).unwrap_or_default())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let mut text = home.render(
        "review",
        &[
            ("id", &id),
            ("title", &title_scalar(&title)),
            ("project", r.project.as_deref().unwrap_or("null")),
            ("kind", r.kind),
            ("ref", &title_scalar(&r.reference)),
            ("base", &r.base),
            ("head", &r.head),
            ("paths", &paths_field),
            ("about", &flow_list(&about)),
            ("created", &date_of(&vault.now())),
            ("author", &author),
        ],
    )?;
    let at_ref = format!("\n  ref: {}\n", title_scalar(&r.reference));
    if let Some(name) = &r.phase {
        let with = format!("{}  phase: {}\n", at_ref, title_scalar(name));
        text = text.replacen(&at_ref, &with, 1);
    }
    if let Some(note) = &r.note {
        text = text.replacen("## Summary\n", &format!("## Summary\n{note}\n"), 1);
    }
    let dir = match &r.project {
        Some(p) => home.project_dir(p)?.join("reviews"),
        None => home.notes.join("reviews"),
    };
    let slug = slugify(&title);
    let path = dir.join(format!("{id}-{slug}.md"));
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut said = shown(vault, &home, &path);
    let mut stat = vec!["diff", "--stat", "--format=", &r.base, &r.head, "--"];
    stat.extend(r.paths.iter().map(String::as_str));
    let files = git(&vault.root, &stat)
        .map(|s| s.lines().last().unwrap_or("").trim().to_string())
        .unwrap_or_default();
    said.push_str(&format!(
        "\n{} {}: {}..{}{}",
        r.kind,
        r.reference,
        short(&r.base),
        short(&r.head),
        if files.is_empty() {
            ", no changes in its paths".to_string()
        } else {
            format!(", {files}")
        }
    ));
    Ok((id, said))
}

/// `open`, saying what it opened.
#[allow(clippy::too_many_arguments)]
fn open(
    vault: &Vault,
    target: &str,
    phase: Option<&str>,
    base_branch: &str,
    paths: &[String],
    title: Option<&str>,
    project: Option<&str>,
    about: &[String],
    author: Option<&str>,
) -> Res<String> {
    let (id, said) = open_said(
        vault,
        target,
        phase,
        base_branch,
        paths,
        title,
        project,
        about,
        author,
    )?;
    println!("{said}");
    Ok(id)
}

/// After `phase start` or `phase done`: the phase's open review moves to where the phase
/// is now; an agent with none opens it, so work in a phase goes under one review
/// (ADR-0046). A human opens one with `review open PHS-…` when they want it.
pub(crate) fn follow_phase(vault: &Vault, phase: &str) -> Res<()> {
    let existing = all_reviews(vault).into_iter().find(|(_, p)| {
        target_of(p) == ("phase".to_string(), phase.to_string())
            && matches!(p.field("status"), Some("open" | "changes_requested"))
    });
    match existing {
        Some((_, p)) => update(vault, p.id().unwrap_or(""), None).map(|_| ()),
        None if vault.default_author().starts_with("agent:") => {
            open(vault, phase, None, "main", &[], None, None, &[], None).map(|_| ())
        }
        None => Ok(()),
    }
}

/// A path relative to this checkout's root, or absolute when it is in another worktree.
fn shown(here: &Vault, home: &Vault, path: &Path) -> String {
    let same = here.root.canonicalize().ok() == home.root.canonicalize().ok();
    if same {
        rel(path, &home.root).to_string()
    } else {
        path.display().to_string()
    }
}

// --- reading ---------------------------------------------------------------------------

pub(crate) fn target_of(page: &Page) -> (String, String) {
    let t = page.meta.as_ref().and_then(|m| m.get("target"));
    let get = |k: &str| {
        t.and_then(|t| t.get(k))
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    };
    (get("kind"), get("ref"))
}

/// A frontmatter list of strings.
fn strings(page: &Page, key: &str) -> Vec<String> {
    page.meta
        .as_ref()
        .and_then(|m| m.get(key))
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The pages a review is about (`about:`), besides its target.
fn about_of(page: &Page) -> Vec<String> {
    strings(page, "about")
}

/// The heads a review had before each `review update` (`rounds:`), oldest first.
fn rounds_of(page: &Page) -> Vec<String> {
    strings(page, "rounds")
}

// --- a phase's commits (ADR-0047) ------------------------------------------------------

fn is_ancestor(root: &Path, a: &str, b: &str) -> bool {
    git(root, &["merge-base", "--is-ancestor", a, b]).is_ok()
}

/// The work of a phase whose page has `commits:` (ADR-0047): the commits that changed its
/// page since it started (`since`, when it has one) and those it claims, reachable from
/// HEAD, newest first. `None` for a page without
/// the field, whose work is still its `since..until`. Every walk stops at `since`, or for a
/// claim older than that at the claim (ADR-0051).
pub(crate) fn phase_commits(root: &Path, page: &Page) -> Option<Vec<String>> {
    page.meta.as_ref()?.get("commits")?;
    let h = History::open(root);
    let file = rel(&page.path, root).to_string();
    let Some(head) = h.head() else {
        return Some(Vec::new());
    };
    let claims = strings(page, "commits");
    let since = page.field("since").and_then(|s| full_id(&h, s));
    // changes to the page before the phase started are its planning, not its work
    let window = h.walk(&head, &since.iter().cloned().collect::<Vec<_>>());
    let inwin: std::collections::HashSet<&str> = window.iter().map(String::as_str).collect();
    let parents = h.parents(&window);
    // the page's own commits: not --follow, since a new phase page looks like a copy of
    // its siblings, made from the same template, and would take in their commits
    let changes = h.changes(&window);
    let mut set: std::collections::HashSet<String> = window
        .iter()
        .filter(|c| parents.get(*c).is_none_or(|p| p.len() < 2))
        .filter(|c| {
            changes
                .get(*c)
                .is_some_and(|ch| ch.iter().any(|x| x.path == file))
        })
        .cloned()
        .collect();
    let mut older = Vec::new();
    for c in claims.iter().filter_map(|c| full_id(&h, c)) {
        if inwin.contains(c.as_str()) {
            set.insert(c);
        } else {
            older.push(c);
        }
    }
    // newest first in the history's order, not by date: commits made in the same second
    // keep their order
    let mut out: Vec<String> = window
        .iter()
        .filter(|c| set.contains(*c))
        .cloned()
        .collect();
    if let (Some(since), false) = (&since, older.is_empty()) {
        // claims from before the phase started: a walk from its start down to the oldest
        // of them orders them and proves they are reachable
        let below: Vec<String> = h.parents(&older).into_values().flatten().collect();
        let before: std::collections::HashSet<&String> = older.iter().collect();
        out.extend(
            h.walk(since, &below)
                .into_iter()
                .filter(|c| before.contains(c)),
        );
    }
    Some(out)
}

/// A commit's full ID from a name, without asking git when it already is one.
fn full_id(h: &History, name: &str) -> Option<String> {
    if name.len() == 40 && name.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(name.to_ascii_lowercase());
    }
    h.resolve(&[name]).pop().flatten()
}

/// The phase page a review reviews by its commits, when it is one.
fn set_phase(home: &Vault, page: &Page) -> Option<Page> {
    let (kind, reference) = target_of(page);
    if kind != "phase" {
        return None;
    }
    let phase = home.find(&reference).ok()?;
    // a page with `commits:` is reviewed by its commits (`phase_commits`), without asking git
    let by_commits = phase
        .meta
        .as_ref()
        .is_some_and(|m| m.contains_key("commits"));
    (phase.field("type") == Some("phase") && by_commits).then_some(phase)
}

/// The commits a review of a phase by its commits reads: the phase's, after `from`, up to
/// and with `to`, oldest first. `None` for every other review, which reads `from..to`.
fn review_set(home: &Vault, page: &Page, from: &str, to: &str) -> Option<Vec<String>> {
    let phase = set_phase(home, page)?;
    let all = phase_commits(&home.root, &phase)?;
    let window: std::collections::HashSet<String> = if from == to {
        Default::default()
    } else {
        let h = History::open(&home.root);
        match (full_id(&h, from), full_id(&h, to)) {
            (Some(f), Some(t)) => h.walk(&t, &[f]).into_iter().collect(),
            _ => Default::default(),
        }
    };
    Some(
        all.into_iter()
            .rev()
            .filter(|c| window.contains(c))
            .collect(),
    )
}

/// One file of a review by commits, between two commits: the file's own first and last
/// commit when no other commit changed it in between, else one commit (`commit`).
struct Segment {
    path: String,
    status: String,
    from: String,
    to: String,
    commit: Option<String>,
}

fn parent_of(root: &Path, c: &str) -> String {
    let h = History::open(root);
    match full_id(&h, c) {
        Some(c) => h
            .parents(std::slice::from_ref(&c))
            .remove(&c)
            .and_then(|p| p.into_iter().next()),
        None => None,
    }
    .unwrap_or_else(|| EMPTY_TREE.to_string())
}

/// Whether `path` is under one of a review's `paths` (directories or files; all when none).
fn in_paths(path: &str, paths: &[String]) -> bool {
    paths.is_empty()
        || paths.iter().any(|p| {
            let p = p.trim_end_matches('/');
            p.is_empty() || p == "." || path == p || path.starts_with(&format!("{p}/"))
        })
}

/// The files `commits` (oldest first) change in `paths`, each as one diff where that is
/// the phase's work alone, else one diff per commit (ADR-0047). From the changes kept by
/// object ID (ADR-0051): a file is the phase's work alone when no other commit between its
/// first parent and its last commit changed it.
fn segments(root: &Path, commits: &[String], paths: &[String], own: Option<&Path>) -> Vec<Segment> {
    let h = History::open(root);
    let changes = h.changes(commits);
    let parents = h.parents(commits);
    let parent = |c: &String| {
        parents
            .get(c)
            .and_then(|p| p.first().cloned())
            .unwrap_or_else(|| EMPTY_TREE.to_string())
    };
    let mut by_file: std::collections::BTreeMap<String, Vec<(String, Change)>> = Default::default();
    for c in commits {
        for x in changes.get(c).into_iter().flatten() {
            if in_paths(&x.path, paths) && own != Some(Path::new(&x.path)) {
                by_file
                    .entry(x.path.clone())
                    .or_default()
                    .push((c.clone(), x.clone()));
            }
        }
    }
    let letter = |old: &str, new: &str| match (old == NO_BLOB, new == NO_BLOB) {
        (true, _) => "A",
        (_, true) => "D",
        _ => "M",
    };
    // one walk over the whole span; without merges in it, a file's range is a slice of it
    let span = match (commits.first(), commits.last()) {
        (Some(oldest), Some(newest)) => {
            let below = parent(oldest);
            h.walk(
                newest,
                &if below == EMPTY_TREE {
                    vec![]
                } else {
                    vec![below]
                },
            )
        }
        _ => Vec::new(),
    };
    let span_parents = h.parents(&span);
    let linear = span_parents.values().all(|p| p.len() < 2);
    let at: HashMap<&str, usize> = span
        .iter()
        .enumerate()
        .map(|(i, c)| (c.as_str(), i))
        .collect();
    let mut out = Vec::new();
    for (f, mine) in by_file {
        let (first, last) = (&mine[0], &mine[mine.len() - 1]);
        let from = parent(&first.0);
        let between: Vec<String> = match (linear, at.get(last.0.as_str()), at.get(first.0.as_str()))
        {
            (true, Some(&i), Some(&j)) if i <= j => span[i..=j].to_vec(),
            _ if from == EMPTY_TREE => h.walk(&last.0, &[]),
            _ => h.walk(&last.0, std::slice::from_ref(&from)),
        };
        let between_parents = h.parents(&between);
        let between_changes = h.changes(&between);
        let others = between.iter().any(|c| {
            !mine.iter().any(|(m, _)| m == c)
                && between_parents.get(c).is_none_or(|p| p.len() < 2)
                && between_changes
                    .get(c)
                    .is_some_and(|ch| ch.iter().any(|x| x.path == f))
        });
        let chained = mine.windows(2).all(|w| w[0].1.new == w[1].1.old);
        if !others && chained {
            // one diff from before the first to the last: nothing to show when it ends
            // where it began
            if first.1.old != last.1.new {
                let commit = (mine.len() == 1).then(|| last.0.clone());
                let status = letter(&first.1.old, &last.1.new).to_string();
                out.push(Segment {
                    path: f,
                    status,
                    from,
                    to: last.0.clone(),
                    commit,
                });
            }
            continue;
        }
        for (c, x) in &mine {
            out.push(Segment {
                path: f.clone(),
                status: x.status.clone(),
                from: parent(c),
                to: c.clone(),
                commit: Some(c.clone()),
            });
        }
    }
    out
}

/// The review page itself, relative to its checkout: a phase's notes commits carry it, and
/// it is not part of the work it reviews.
fn own_path(home: &Vault, page: &Page) -> Option<std::path::PathBuf> {
    page.path
        .strip_prefix(&home.root)
        .ok()
        .map(Path::to_path_buf)
}

fn subject_of(root: &Path, c: &str) -> String {
    git(root, &["log", "-1", "--format=%s", c])
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// `show --diff` and `--round` of a review by commits: its commits, then each segment.
fn print_set(root: &Path, commits: &[String], paths: &[String], own: Option<&Path>) -> Res<bool> {
    for c in commits {
        println!("# {} {}", short(c), subject_of(root, c));
    }
    for s in segments(root, commits, paths, own) {
        if let Some(c) = &s.commit {
            println!("\n# {} at {} {}", s.path, short(c), subject_of(root, c));
        }
        if !print_diff(root, &s.from, &s.to, std::slice::from_ref(&s.path))? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A commit that addressed threads of a review, to be read on its own.
struct Fix {
    commit: String,
    /// its first parent, or the empty tree for a first commit
    parent: String,
    subject: String,
    /// the threads it addressed
    threads: Vec<usize>,
}

/// The commits named in `addressed in <sha>` replies, oldest first; those not in the
/// repository are left out (validate reports them).
fn fixes(root: &Path, threads: &[Thread]) -> Vec<Fix> {
    let mut out: Vec<(i64, Fix)> = Vec::new();
    for t in threads {
        for r in &t.replies {
            let Some(Action::Addressed(c)) = &r.action else {
                continue;
            };
            let Ok(commit) = git(root, &["rev-parse", "--verify", &format!("{c}^{{commit}}")])
            else {
                continue;
            };
            if let Some((_, f)) = out.iter_mut().find(|(_, f)| f.commit == commit) {
                if !f.threads.contains(&t.n) {
                    f.threads.push(t.n);
                }
                continue;
            }
            let parent = git(
                root,
                &["rev-parse", "--verify", "-q", &format!("{commit}^")],
            )
            .unwrap_or_else(|_| EMPTY_TREE.to_string());
            let (when, subject) = git(root, &["log", "-1", "--format=%ct%x09%s", &commit])
                .ok()
                .and_then(|l| {
                    let (a, b) = l.split_once('\t')?;
                    Some((a.parse().unwrap_or(0), b.to_string()))
                })
                .unwrap_or_default();
            out.push((
                when,
                Fix {
                    commit,
                    parent,
                    subject,
                    threads: vec![t.n],
                },
            ));
        }
    }
    out.sort_by_key(|(when, _)| *when);
    out.into_iter().map(|(_, f)| f).collect()
}

/// git's empty tree, the "parent" of a first commit.
const EMPTY_TREE: &str = "4b825dc642cb6eb9a060e54bf8d69288fbee4904";

/// `[A, B]`, as a frontmatter list of IDs.
fn flow_list(ids: &[String]) -> String {
    format!("[{}]", ids.join(", "))
}

/// These IDs as the pages that have them now, refused when one is unknown.
fn known(vault: &Vault, ids: &[String]) -> Res<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        let page = vault.find(&vault.canonical_id(id))?;
        let id = page.id().unwrap_or(id).to_string();
        if !out.contains(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

/// `yajna review about`: add pages to what a review is about.
fn add_about(vault: &Vault, id: &str, ids: &[String]) -> Res<String> {
    let (home, page) = find(vault, id)?;
    let mut about = about_of(&page);
    let before = about.len();
    for new in known(&home, ids)? {
        if !about.contains(&new) {
            about.push(new);
        }
    }
    if about.len() == before {
        return Ok(format!("{id} is about {} already", about.join(", ")));
    }
    let text = crate::vault::read_text(&page.path).map_err(|e| e.to_string())?;
    let line = format!("about: {}", flow_list(&about));
    let text = crate::init::edit_frontmatter(&text, |fm| {
        match fm.iter().position(|l| l.starts_with("about:")) {
            Some(i) => fm[i] = line,
            None => crate::init::insert_after(fm, "paths", &line),
        }
    });
    fs::write(&page.path, text).map_err(|e| e.to_string())?;
    Ok(format!("{id} is about {}", about.join(", ")))
}

fn list(vault: &Vault, only_open: bool, target: Option<&str>) -> Res<i32> {
    let mut n = 0;
    for (root, page) in all_reviews(vault) {
        let status = page.field("status").unwrap_or("");
        if only_open && !["open", "changes_requested"].contains(&status) {
            continue;
        }
        let (kind, reference) = target_of(&page);
        // a review of the page, or one that is about it
        if target.is_some_and(|t| t != reference && !about_of(&page).iter().any(|a| a == t)) {
            continue;
        }
        let (threads, _) = parse(&page.body);
        let open = threads
            .iter()
            .filter(|t| t.state == "open" || t.state == "addressed")
            .count();
        let elsewhere = if root.canonicalize().ok() == vault.root.canonicalize().ok() {
            String::new()
        } else {
            format!("  (in {})", root.display())
        };
        println!(
            "{:<22} {:<18} {} {}  {open}/{} open  {}{elsewhere}",
            page.id().unwrap_or(""),
            status,
            kind,
            reference,
            threads.len(),
            page.field("title").unwrap_or("")
        );
        n += 1;
    }
    if n == 0 {
        println!(
            "{}",
            if only_open {
                "no open reviews"
            } else {
                "no reviews"
            }
        );
    }
    Ok(0)
}

/// `git diff from to -- paths`, printed as git prints it.
fn print_diff(root: &Path, from: &str, to: &str, paths: &[String]) -> Res<bool> {
    let mut args = vec!["diff", from, to, "--"];
    args.extend(paths.iter().map(String::as_str));
    let status = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(&args)
        .status()
        .map_err(|e| format!("git: {e}"))?;
    Ok(status.success())
}

/// `review show --files`: what the viewers list, for Neovim.
fn show_files(vault: &Vault, id: &str) -> Res<i32> {
    let (home, page) = find(vault, id)?;
    let base = page.field("base").unwrap_or("");
    let head = page.field("head").unwrap_or("");
    let paths = strings(&page, "paths");
    match review_set(&home, &page, base, head) {
        Some(commits) => {
            for s in segments(
                &home.root,
                &commits,
                &paths,
                own_path(&home, &page).as_deref(),
            ) {
                println!("{}\t{}\t{}\t{}", s.status, s.path, s.from, s.to);
            }
        }
        None => {
            for f in changed(&home.root, base, head, &paths, None) {
                let path = f["path"].as_str().unwrap_or("");
                let status = f["status"].as_str().unwrap_or("");
                match f["old"].as_str() {
                    Some(old) => println!("{status}\t{path}\t{base}\t{head}\t{old}"),
                    None => println!("{status}\t{path}\t{base}\t{head}"),
                }
            }
        }
    }
    Ok(0)
}

fn show(vault: &Vault, id: &str, diff: bool, round: bool, fixed: bool) -> Res<i32> {
    let (home, page) = find(vault, id)?;
    let (kind, reference) = target_of(&page);
    let base = page.field("base").unwrap_or("");
    let head = page.field("head").unwrap_or("");
    let paths = strings(&page, "paths");
    let rounds = rounds_of(&page);
    if round {
        let Some(last) = rounds.last() else {
            return Err(format!(
                "{id} has had one round: review update starts the next; --diff shows it all"
            ));
        };
        println!(
            "# since round {}: {}..{}",
            rounds.len(),
            short(last),
            short(head)
        );
        if let Some(commits) = review_set(&home, &page, last, head) {
            return Ok(
                if print_set(
                    &home.root,
                    &commits,
                    &paths,
                    own_path(&home, &page).as_deref(),
                )? {
                    0
                } else {
                    1
                },
            );
        }
        return Ok(if print_diff(&home.root, last, head, &paths)? {
            0
        } else {
            1
        });
    }
    if fixed {
        let all = fixes(&home.root, &parse(&page.body).0);
        if all.is_empty() {
            println!("{id}: no thread is addressed in a commit yet");
        }
        for f in &all {
            let threads: Vec<String> = f.threads.iter().map(|n| format!("T{n}")).collect();
            println!(
                "# {} {} (addresses {})",
                short(&f.commit),
                f.subject,
                threads.join(", ")
            );
            if !print_diff(&home.root, &f.parent, &f.commit, &paths)? {
                return Ok(1);
            }
        }
        return Ok(0);
    }
    if diff {
        if let Some(commits) = review_set(&home, &page, base, head) {
            return Ok(
                if print_set(
                    &home.root,
                    &commits,
                    &paths,
                    own_path(&home, &page).as_deref(),
                )? {
                    0
                } else {
                    1
                },
            );
        }
        if !print_diff(&home.root, base, head, &paths)? {
            return Ok(1);
        }
        // a run's script is usually committed after the code it ran, so the two runs'
        // directories are compared as they are now
        if kind == "run" {
            let run = home.find(&reference)?;
            if let Some(prev) = previous_run(&home, &run) {
                let dir = |p: &Page| p.path.parent().map(|d| d.join(p.id().unwrap_or("")));
                if let (Some(a), Some(b)) = (dir(&prev), dir(&run)) {
                    if a.is_dir() && b.is_dir() {
                        println!(
                            "\n# {} and {} as they are now",
                            prev.id().unwrap_or(""),
                            reference
                        );
                        std::process::Command::new("git")
                            .arg("-C")
                            .arg(&home.root)
                            .args(["diff", "--no-index", "--"])
                            .arg(rel(&a, &home.root).as_ref() as &str)
                            .arg(rel(&b, &home.root).as_ref() as &str)
                            .status()
                            .map_err(|e| format!("git: {e}"))?;
                    }
                }
            }
        }
        return Ok(0);
    }
    println!(
        "{id}  {}\n{kind} {reference}: {}..{}  status {}\n{}",
        page.field("title").unwrap_or(""),
        short(base),
        short(head),
        page.field("status").unwrap_or(""),
        shown(vault, &home, &page.path)
    );
    if let Some(commits) = review_set(&home, &page, base, head) {
        println!(
            "the phase's {} commit(s) in it, by its page (ADR-0047)",
            commits.len()
        );
    }
    if !rounds.is_empty() {
        let heads: Vec<&str> = rounds.iter().map(|r| short(r)).collect();
        println!(
            "round {}, after heads {}",
            rounds.len() + 1,
            heads.join(", ")
        );
    }
    let lines: Vec<&str> = page.body.lines().collect();
    let (threads, problems) = parse(&page.body);
    for t in &threads {
        println!();
        for line in &lines[t.start..t.end] {
            if !line.trim().is_empty() {
                println!("{line}");
            }
        }
    }
    for p in problems {
        eprintln!("note: {p}");
    }
    Ok(0)
}

// --- update ----------------------------------------------------------------------------

/// Where `path` went between two commits: itself, its new name, or nowhere.
fn followed(root: &Path, from: &str, to: &str, path: &str) -> Option<String> {
    let changes = git(
        root,
        &["diff", "-M", "--relative", "--name-status", from, to],
    )
    .ok()?;
    for line in changes.lines() {
        let f: Vec<&str> = line.split('\t').collect();
        match f.as_slice() {
            [s, old, new] if s.starts_with('R') && *old == path => return Some(new.to_string()),
            [s, old, _] if s.starts_with('R') && *old == path => return None,
            ["D", old] if *old == path => return None,
            _ => {}
        }
    }
    Some(path.to_string())
}

/// Where `quoted` sits in `file`: exactly, else ignoring whitespace; the start nearest to
/// `near` (1-based) wins.
fn relocate(file: &[&str], quoted: &[&str], near: usize) -> Option<usize> {
    if quoted.is_empty() || quoted.len() > file.len() {
        return None;
    }
    let squash = |l: &str| l.split_whitespace().collect::<String>();
    let starts = |same: &dyn Fn(&str, &str) -> bool| -> Vec<usize> {
        (0..=file.len() - quoted.len())
            .filter(|&i| quoted.iter().enumerate().all(|(k, q)| same(file[i + k], q)))
            .map(|i| i + 1)
            .collect()
    };
    let mut found = starts(&|a, b| a == b);
    if found.is_empty() {
        found = starts(&|a, b| squash(a) == squash(b));
    }
    found.into_iter().min_by_key(|&s| s.abs_diff(near))
}

/// The lines a thread quotes, from the fenced block under its heading.
fn quoted_of(body: &str, t: &Thread) -> Vec<String> {
    let mut out = Vec::new();
    let mut fence: Option<&str> = None;
    for l in body.lines().take(t.end).skip(t.start + 1) {
        match fence {
            None if l.starts_with("```") || l.starts_with("~~~") => fence = Some(&l[..3]),
            None if l.starts_with("- ") => break,
            None => {}
            Some(f) if l.trim_end() == f => break,
            Some(_) => out.push(l.to_string()),
        }
    }
    out
}

/// A thread anchored in the working tree (`@ work`, ADR-0040): at `head` when its quoted
/// lines or heading are there now that they are committed, still `@ work` while they are
/// only on disk, `None` when they are in neither.
fn reanchor_work(root: &Path, anchor: &Anchor, head: &str, quoted: &[String]) -> Option<Anchor> {
    let committed = git(
        root,
        &["show", &format!("{head}:./{}", anchor_path(anchor)?)],
    )
    .ok();
    let on_disk = std::fs::read_to_string(root.join(anchor_path(anchor)?)).ok();
    match anchor {
        Anchor::Lines { path, from, .. } => {
            let quoted: Vec<&str> = quoted.iter().map(String::as_str).collect();
            let find = |text: &str| relocate(&text.lines().collect::<Vec<_>>(), &quoted, *from);
            if let Some(at) = committed.as_deref().and_then(find) {
                return Some(Anchor::Lines {
                    path: path.clone(),
                    from: at,
                    to: at + quoted.len() - 1,
                    commit: short(head).to_string(),
                });
            }
            on_disk.as_deref().and_then(find).map(|at| Anchor::Lines {
                path: path.clone(),
                from: at,
                to: at + quoted.len() - 1,
                commit: "work".into(),
            })
        }
        Anchor::Heading { path, heading, .. } => {
            let has = |text: &str| {
                text.lines()
                    .any(|l| l.starts_with('#') && l.trim_start_matches('#').trim() == heading)
            };
            if committed.as_deref().is_some_and(has) {
                return Some(Anchor::Heading {
                    path: path.clone(),
                    heading: heading.clone(),
                    commit: short(head).to_string(),
                });
            }
            on_disk
                .as_deref()
                .filter(|t| has(t))
                .map(|_| anchor.clone())
        }
        Anchor::General => None,
    }
}

fn anchor_path(anchor: &Anchor) -> Option<&str> {
    match anchor {
        Anchor::Lines { path, .. } | Anchor::Heading { path, .. } => Some(path),
        Anchor::General => None,
    }
}

/// The anchor of a thread at `head`, or `None` when what it pointed at is gone; `quoted` is
/// what the thread quotes, which a working-tree anchor is found again by.
fn reanchor(root: &Path, anchor: &Anchor, head: &str, quoted: &[String]) -> Option<Anchor> {
    let commit = anchor.commit()?;
    if commit == "work" {
        return reanchor_work(root, anchor, head, quoted);
    }
    let show = |c: &str, p: &str| git(root, &["show", &format!("{c}:./{p}")]).ok();
    match anchor {
        Anchor::General => None,
        Anchor::Lines { path, from, to, .. } => {
            let old = show(commit, path)?;
            let old: Vec<&str> = old.lines().collect();
            let quoted = old.get(from - 1..*to)?;
            let path = followed(root, commit, head, path)?;
            let new = show(head, &path)?;
            let new: Vec<&str> = new.lines().collect();
            let at = relocate(&new, quoted, *from)?;
            Some(Anchor::Lines {
                path,
                from: at,
                to: at + quoted.len() - 1,
                commit: short(head).to_string(),
            })
        }
        Anchor::Heading { path, heading, .. } => {
            let path = followed(root, commit, head, path)?;
            let new = show(head, &path)?;
            new.lines()
                .any(|l| l.starts_with('#') && l.trim_start_matches('#').trim() == heading)
                .then(|| Anchor::Heading {
                    path,
                    heading: heading.clone(),
                    commit: short(head).to_string(),
                })
        }
    }
}

fn update(vault: &Vault, id: &str, to: Option<&str>) -> Res<i32> {
    let (home, page) = find(vault, id)?;
    let (kind, reference) = target_of(&page);
    let old = page.field("head").unwrap_or("").to_string();
    // a range moved on by hand keeps its new end in `ref`, so a later update stays there
    let mut moved_ref = None;
    // a review of a phase by its commits moves its base too, to the parent of its oldest
    let mut new_base: Option<String> = None;
    let head = match kind.as_str() {
        "range" if to.is_some() => {
            let head = rev(&home.root, to.unwrap_or_default())?;
            let after = std::process::Command::new("git")
                .arg("-C")
                .arg(&home.root)
                .args(["merge-base", "--is-ancestor", &old, &head])
                .status()
                .map_err(|e| e.to_string())?;
            if !after.success() {
                return Err(format!(
                    "{} does not come after {id}'s head {}; --to moves a range forward",
                    short(&head),
                    short(&old)
                ));
            }
            let (a, _) = reference.split_once("..").unwrap_or(("", &reference));
            moved_ref = Some(format!("{a}..{head}"));
            head
        }
        _ if to.is_some() => {
            return Err(format!(
                "{id} reviews a {kind}, whose head follows its target; --to moves a commit range"
            ))
        }
        "branch" => rev(&home.root, &reference)?,
        "range" => {
            let (_, b) = reference.split_once("..").unwrap_or(("", &reference));
            rev(&home.root, b)?
        }
        _ => {
            let phase = page
                .meta
                .as_ref()
                .and_then(|m| m.get("target"))
                .and_then(|t| t.get("phase"))
                .and_then(|p| p.as_str());
            let r = resolve(&home, &reference, phase, "main")?;
            if set_phase(&home, &page).is_some() && page.field("base") != Some(r.base.as_str()) {
                new_base = Some(r.base);
            }
            r.head
        }
    };
    if head == old && new_base.is_none() {
        println!("{id}: head is {} already", short(&head));
        return Ok(0);
    }
    let (threads, _) = parse(&page.body);
    let mut headings = Vec::new();
    for t in &threads {
        let Some(anchor) = &t.anchor else { continue };
        if !matches!(t.state.as_str(), "open" | "addressed") || *anchor == Anchor::General {
            continue;
        }
        // lines that are gone are expected of an addressed thread: the fix changed them. It
        // stays addressed at its old anchor until a human resolves or reopens it; only an
        // open thread becomes outdated
        let quoted = quoted_of(&page.body, t);
        let (state, now, gone) = match reanchor(&home.root, anchor, &head, &quoted) {
            Some(a) => (t.state.clone(), a.render(), false),
            None if t.state == "addressed" => (t.state.clone(), t.raw_anchor.clone(), true),
            None => ("outdated".to_string(), t.raw_anchor.clone(), true),
        };
        println!(
            "T{} {}",
            t.n,
            match (gone, state.as_str()) {
                (true, "addressed") => format!(
                    "addressed: {} changed, as a fix does; resolve or reopen it",
                    t.raw_anchor
                ),
                (true, _) => format!("outdated: {} is gone", t.raw_anchor),
                _ => now.clone(),
            }
        );
        headings.push((t.start, format!("### T{} ({state}) {now}", t.n)));
    }
    let offset = body_offset(&page)?;
    rewrite(&page, |lines| {
        let at = lines[..offset]
            .iter()
            .position(|l| l.starts_with("head:"))
            .ok_or("no head: in the frontmatter")?;
        lines[at] = format!("head: {head}");
        if let Some(b) = &new_base {
            if let Some(i) = lines[..offset].iter().position(|l| l.starts_with("base:")) {
                lines[i] = format!("base: {b}");
            }
        }
        if head == old {
            return Ok(());
        }
        // the head moved from starts the next round, to read what came since
        let mut rounds = rounds_of(&page);
        rounds.push(old.clone());
        let line = format!("rounds: {}", flow_list(&rounds));
        let offset = match lines[..offset]
            .iter()
            .position(|l| l.starts_with("rounds:"))
        {
            Some(i) => {
                lines[i] = line;
                offset
            }
            None => {
                lines.insert(at + 1, line);
                offset + 1
            }
        };
        if let Some(r) = &moved_ref {
            if let Some(i) = lines[..offset].iter().position(|l| l.starts_with("  ref:")) {
                lines[i] = format!("  ref: {}", title_scalar(r));
            }
        }
        for (start, heading) in headings {
            lines[offset + start] = heading;
        }
        Ok(())
    })?;
    match &new_base {
        Some(b) if head == old => println!(
            "{id}: base -> {}, head {} as it was",
            short(b),
            short(&head)
        ),
        _ => println!("{id}: head {} -> {}", short(&old), short(&head)),
    }
    Ok(0)
}

// --- writing ---------------------------------------------------------------------------

fn author_of(vault: &Vault, author: Option<&str>) -> Res<String> {
    let a = author
        .map(str::to_string)
        .unwrap_or_else(|| vault.default_author());
    if !AUTHOR_RE.is_match(&a) {
        return Err(format!("{a}: not an author handle"));
    }
    Ok(a)
}

fn stamp(vault: &Vault) -> String {
    vault.now().strftime("%Y-%m-%d %H:%M").to_string()
}

fn one_line(words: &[String]) -> String {
    words
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Rewrite the body of a review page with `edit` and write it back, keeping the
/// frontmatter as it is.
fn rewrite(page: &Page, edit: impl FnOnce(&mut Vec<String>) -> Res<()>) -> Res<()> {
    let text = crate::vault::read_text(&page.path).map_err(|e| e.to_string())?;
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    edit(&mut lines)?;
    fs::write(&page.path, lines.join("\n") + "\n").map_err(|e| e.to_string())
}

/// The fenced quote of `lines` with a fence they do not contain.
fn quote(lines: &[&str], path: &str) -> Res<Vec<String>> {
    let fence = ["```", "~~~"]
        .into_iter()
        .find(|f| !lines.iter().any(|l| l.trim_start().starts_with(f)))
        .ok_or("these lines contain both ``` and ~~~ fences; comment on a narrower range")?;
    let lang = Path::new(path)
        .extension()
        .map(|e| e.to_string_lossy().to_string())
        .unwrap_or_default();
    let mut out = vec![format!("{fence}{lang}")];
    out.extend(lines.iter().map(|l| l.to_string()));
    out.push(fence.to_string());
    Ok(out)
}

fn comment(
    vault: &Vault,
    id: &str,
    at: Option<&str>,
    commit: Option<&str>,
    words: &[String],
    author: Option<&str>,
) -> Res<String> {
    let text = one_line(words);
    if text.is_empty() {
        return Err("nothing to say".to_string());
    }
    let author = author_of(vault, author)?;
    let (home, page) = find(vault, id)?;
    // lines are quoted at the review's head, at a commit read on its own (a fix's), or as
    // they are on disk, not committed yet (`work`, ADR-0040)
    let work = commit == Some("work");
    let head = match commit {
        Some("work") if at.is_some() => "work".to_string(),
        Some(c) if at.is_some() => rev(&home.root, c)?,
        Some(_) => return Err("--commit places --at lines; a general thread has none".into()),
        None => page.field("head").unwrap_or("").to_string(),
    };
    let at_head = if work {
        head.clone()
    } else {
        short(&head).to_string()
    };
    let (anchor, quoted) = match at {
        None => (Anchor::General, Vec::new()),
        Some(at) => {
            let (path, which) = match at.split_once('#') {
                Some((p, h)) => (p, Err(h)),
                None => match at.rsplit_once(':') {
                    Some((p, l)) => (p, Ok(l)),
                    None => {
                        return Err(format!(
                            "--at {at}: <path>:<from>[-<to>] or <path>#<heading>"
                        ))
                    }
                },
            };
            let content = if work {
                std::fs::read_to_string(home.root.join(path))
                    .map_err(|_| format!("{path} is not in the working tree"))?
            } else {
                git(&home.root, &["show", &format!("{head}:./{path}")])
                    .map_err(|_| format!("{path} is not in {at_head}"))?
            };
            let file: Vec<&str> = content.lines().collect();
            match which {
                Ok(range) => {
                    let (from, to) = match range.split_once('-') {
                        Some((a, b)) => (a.parse::<usize>(), b.parse::<usize>()),
                        None => (range.parse::<usize>(), range.parse::<usize>()),
                    };
                    let (Ok(from), Ok(to)) = (from, to) else {
                        return Err(format!("--at {at}: lines are <from> or <from>-<to>"));
                    };
                    if from == 0 || to < from || to > file.len() {
                        return Err(format!(
                            "--at {at}: {path} has {} lines at {at_head}",
                            file.len()
                        ));
                    }
                    (
                        Anchor::Lines {
                            path: path.to_string(),
                            from,
                            to,
                            commit: at_head.clone(),
                        },
                        quote(&file[from - 1..to], path)?,
                    )
                }
                Err(heading) => {
                    let line = file
                        .iter()
                        .find(|l| l.starts_with('#') && l.trim_start_matches('#').trim() == heading)
                        .ok_or_else(|| format!("{path} has no heading {heading:?} at {at_head}"))?;
                    (
                        Anchor::Heading {
                            path: path.to_string(),
                            heading: heading.to_string(),
                            commit: at_head.clone(),
                        },
                        quote(&[line], path)?,
                    )
                }
            }
        }
    };
    let (threads, _) = parse(&page.body);
    let n = threads.len() + 1;
    let offset = body_offset(&page)?;
    rewrite(&page, |lines| {
        let start = (offset..lines.len())
            .find(|&i| lines[i].trim_end() == "## Threads")
            .ok_or("no ## Threads section")?;
        let end = section_end(lines, start);
        let at = (start..end)
            .rev()
            .find(|&i| !lines[i].trim().is_empty())
            .map_or(start + 1, |i| i + 1);
        let mut new = vec![
            String::new(),
            format!("### T{n} (open) {}", anchor.render()),
        ];
        new.extend(quoted);
        new.push(format!("- {} {author}: {text}", stamp(vault)));
        if at < lines.len() {
            new.push(String::new());
        }
        lines.splice(at..at, new);
        Ok(())
    })?;
    Ok(format!(
        "{id} T{n} ({}) {}",
        anchor.render(),
        shown(vault, &home, &page.path)
    ))
}

/// Lines in the file before the page body (frontmatter).
fn body_offset(page: &Page) -> Res<usize> {
    let text = crate::vault::read_text(&page.path).map_err(|e| e.to_string())?;
    Ok(text.lines().count() - page.body.lines().count())
}

/// The thread `T<n>` names, of a review's `threads`.
fn thread_of<'a>(threads: &'a [Thread], id: &str, thread: &str) -> Res<&'a Thread> {
    let n: usize = thread
        .trim_start_matches(['T', 't'])
        .parse()
        .map_err(|_| format!("{thread}: a thread is T<n>"))?;
    threads
        .iter()
        .find(|t| t.n == n)
        .ok_or_else(|| format!("{id} has no thread T{n}"))
}

/// Whether `author` may resolve `t`: an agent settles only a thread it started itself, as a
/// pre-reviewer (ADR-0046); a human's thread is the human's to resolve.
fn resolvable(t: &Thread, author: &str) -> Res<()> {
    let opener = t.replies.first().map(|r| r.author.as_str()).unwrap_or("");
    if author.starts_with("agent:") && opener != author {
        return Err(format!(
            "{author}: only a human resolves a thread {opener} started; reply, or mark it addressed"
        ));
    }
    if t.state == "resolved" {
        return Err(format!("T{} is resolved already", t.n));
    }
    Ok(())
}

enum Act {
    Reply,
    Address(Option<String>),
    Resolve,
    Reopen,
}

fn act(
    vault: &Vault,
    id: &str,
    thread: &str,
    what: Act,
    words: &[String],
    author: Option<&str>,
) -> Res<String> {
    let author = author_of(vault, author)?;
    let (home, page) = find(vault, id)?;
    let (threads, _) = parse(&page.body);
    let t = thread_of(&threads, id, thread)?.clone();
    let n = t.n;
    let text = one_line(words);
    let (state, line) = match &what {
        Act::Reply => {
            if text.is_empty() {
                return Err("nothing to say".to_string());
            }
            (t.state.clone(), format!("{author}: {text}"))
        }
        Act::Address(commit) => {
            if t.state == "resolved" {
                return Err(format!("T{n} is resolved; reopen it first"));
            }
            if text.is_empty() {
                return Err("say what changed".to_string());
            }
            let (kind, reference) = target_of(&page);
            // a branch's fix is on the branch, whichever checkout this runs in
            let default = if kind == "branch" { &reference } else { "HEAD" };
            let sha = rev(&vault.root, commit.as_deref().unwrap_or(default))?;
            if kind == "branch"
                && git(
                    &home.root,
                    &["merge-base", "--is-ancestor", &sha, &reference],
                )
                .is_err()
            {
                return Err(format!(
                    "{} is not on {reference}; address a thread with a commit on the branch under review",
                    short(&sha)
                ));
            }
            (
                "addressed".to_string(),
                format!("{author} addressed in {}: {text}", short(&sha)),
            )
        }
        Act::Resolve => {
            resolvable(&t, &author)?;
            let tail = if text.is_empty() {
                String::new()
            } else {
                format!(": {text}")
            };
            ("resolved".to_string(), format!("{author} resolved{tail}"))
        }
        Act::Reopen => {
            if t.state != "resolved" && t.state != "addressed" {
                return Err(format!("T{n} is {} already", t.state));
            }
            let tail = if text.is_empty() {
                String::new()
            } else {
                format!(": {text}")
            };
            ("open".to_string(), format!("{author} reopened{tail}"))
        }
    };
    let offset = body_offset(&page)?;
    rewrite(&page, |lines| {
        let heading = offset + t.start;
        lines[heading] = format!("### T{n} ({state}) {}", t.raw_anchor);
        let at = (offset + t.start..offset + t.end)
            .rev()
            .find(|&i| !lines[i].trim().is_empty())
            .map_or(offset + t.end, |i| i + 1);
        lines.insert(at, format!("- {} {line}", stamp(vault)));
        Ok(())
    })?;
    Ok(format!(
        "{id} T{n} ({state}) {}",
        shown(vault, &home, &page.path)
    ))
}

// --- verdicts and merging --------------------------------------------------------------

/// Threads that still need an answer or a human: `open` and `addressed`.
pub(crate) fn unsettled(page: &Page) -> Vec<String> {
    parse(&page.body)
        .0
        .iter()
        .filter(|t| matches!(t.state.as_str(), "open" | "addressed"))
        .map(|t| format!("T{} ({})", t.n, t.state))
        .collect()
}

fn human(author: &str, what: &str) -> Res<()> {
    if author.starts_with("agent:") {
        return Err(format!("{author}: only a human {what}"));
    }
    Ok(())
}

/// The page's text with `status` set (keeping the line's comment) and `line` appended to
/// `## Summary`.
fn with_verdict(text: &str, status: &str, line: &str, extra: Option<(&str, &str)>) -> Res<String> {
    let text = crate::init::edit_frontmatter(text, |fm| {
        if let Some(i) = fm.iter().position(|l| l.starts_with("status:")) {
            let value = format!("status: {status}");
            fm[i] = match fm[i].find(" #") {
                Some(c) => format!("{value:<26}{}", fm[i][c..].trim_start()),
                None => value,
            };
            if let Some((k, v)) = extra {
                fm.retain(|l| !l.starts_with(&format!("{k}:")));
                let at = fm
                    .iter()
                    .position(|l| l.starts_with("status:"))
                    .unwrap_or(fm.len());
                fm.insert(at + 1, format!("{k}: {v}"));
            }
        }
    });
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let start = lines
        .iter()
        .position(|l| l.trim_end() == "## Summary")
        .ok_or("no ## Summary section")?;
    let end = section_end(&lines, start);
    let at = (start + 1..end)
        .rev()
        .find(|&i| !lines[i].trim().is_empty())
        .map_or(start + 1, |i| i + 1);
    lines.insert(at, line.to_string());
    Ok(lines.join("\n") + "\n")
}

fn verdict(
    vault: &Vault,
    id: &str,
    status: &str,
    words: &[String],
    author: Option<&str>,
) -> Res<String> {
    let author = author_of(vault, author)?;
    let (home, page) = find(vault, id)?;
    if matches!(page.field("status"), Some("merged" | "closed")) {
        return Err(format!(
            "{id} is {} already",
            page.field("status").unwrap_or("")
        ));
    }
    let text = one_line(words);
    let said = if text.is_empty() {
        String::new()
    } else {
        format!(": {text}")
    };
    let line = if status == "approved" {
        human(&author, "approves a review")?;
        let unsettled = unsettled(&page);
        if !unsettled.is_empty() {
            return Err(format!(
                "{id} has threads to settle first: {}; resolve or reopen them",
                unsettled.join(", ")
            ));
        }
        format!("- {} {author} approved{said}", stamp(vault))
    } else {
        if text.is_empty() {
            return Err("say what to change".to_string());
        }
        format!("- {} {author} requested changes{said}", stamp(vault))
    };
    let old = crate::vault::read_text(&page.path).map_err(|e| e.to_string())?;
    fs::write(&page.path, with_verdict(&old, status, &line, None)?).map_err(|e| e.to_string())?;
    let mut out = format!("{id} {status} {}", shown(vault, &home, &page.path));
    // approving signs the pages the review covers that wait for a human: its target when
    // that is a page, run or experiment, and the pages it is about
    if status == "approved" {
        for pid in covered(&home, &page) {
            if let Ok(target) = home.find(&pid) {
                if target.field("review") == Some("pending") {
                    sign(vault, &target, &author, Some(id))?;
                    out.push_str(&format!("\n{pid}: review: approved in {id}"));
                }
            }
        }
    }
    Ok(out)
}

/// The pages a review covers, which approving it signs: its target when that is a page,
/// run or experiment, the pages it is about, and for a phase or a branch the pages whose
/// files its diff changes (ADR-0046: approving a phase's review signs the conclusions
/// written in the phase). A commit range's diff may hold anyone's work, so it covers
/// only what it names.
pub(crate) fn covered(home: &Vault, page: &Page) -> Vec<String> {
    let (kind, reference) = target_of(page);
    let mut out = Vec::new();
    if matches!(kind.as_str(), "page" | "run" | "experiment") {
        out.push(reference);
    }
    out.extend(about_of(page));
    if !matches!(kind.as_str(), "phase" | "branch") {
        return out;
    }
    for id in changed_pages(home, page) {
        if !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

/// The files a review by commits shows (`segments`), from one `git diff-tree --stdin` over
/// `commits` (oldest first), each against its first parent: every file they change, less
/// one whose changes chain from commit to commit and end where they began, which
/// `segments` shows as one empty diff and so leaves out.
fn set_names(root: &Path, commits: &[String], paths: &[String]) -> String {
    if commits.is_empty() {
        return String::new();
    }
    let changes = History::open(root).changes(commits);
    let mut blobs: std::collections::BTreeMap<String, Vec<(String, String)>> = Default::default();
    for c in commits {
        for x in changes
            .get(c)
            .into_iter()
            .flatten()
            .filter(|x| in_paths(&x.path, paths))
        {
            blobs
                .entry(x.path.clone())
                .or_default()
                .push((x.old.clone(), x.new.clone()));
        }
    }
    blobs
        .into_iter()
        .filter(|(_, b)| {
            let chained = b.windows(2).all(|w| w[0].1 == w[1].0);
            !(chained && b[0].0 == b[b.len() - 1].1)
        })
        .map(|(path, _)| path + "\n")
        .collect()
}

/// The IDs of the pages whose files a review's diff (`base..head` in its paths) changes.
pub(crate) fn changed_pages(home: &Vault, page: &Page) -> Vec<String> {
    let (Some(base), Some(head)) = (page.field("base"), page.field("head")) else {
        return Vec::new();
    };
    let paths = strings(page, "paths");
    // a phase's review by its commits: the files its commits change, not other work between
    let names: String = match review_set(home, page, base, head) {
        Some(commits) => set_names(&home.root, &commits, &paths),
        None => {
            let mut args = vec![
                "diff",
                "--name-only",
                "--no-renames",
                "--relative",
                base,
                head,
                "--",
            ];
            args.extend(paths.iter().map(String::as_str));
            let Ok(names) = git(&home.root, &args) else {
                return Vec::new();
            };
            names
        }
    };
    let names: std::collections::BTreeSet<&str> = names.lines().collect();
    if names.is_empty() {
        return Vec::new();
    }
    home.pages()
        .unwrap_or_default()
        .iter()
        .filter(|p| names.contains(rel(&p.path, &home.root).as_ref()))
        .filter(|p| p.field("type") != Some("review"))
        .filter_map(|p| p.id().map(str::to_string))
        .collect()
}

/// `yajna review approve REV-a REV-b …`: every review is checked before any is approved.
fn approve_many(
    vault: &Vault,
    ids: &[String],
    words: &[String],
    author: Option<&str>,
) -> Res<String> {
    if ids.len() > 1 {
        let who = author_of(vault, author)?;
        human(&who, "approves a review")?;
        for id in ids {
            let (_, page) = find(vault, id)?;
            if matches!(page.field("status"), Some("merged" | "closed")) {
                return Err(format!(
                    "{id} is {} already; nothing approved",
                    page.field("status").unwrap_or("")
                ));
            }
            let unsettled = unsettled(&page);
            if !unsettled.is_empty() {
                return Err(format!(
                    "{id} has threads to settle first: {}; nothing approved",
                    unsettled.join(", ")
                ));
            }
        }
    }
    let mut out = Vec::new();
    for id in ids {
        out.push(verdict(vault, id, "approved", words, author)?);
    }
    Ok(out.join("\n"))
}

/// `yajna review pre-review`: an agent other than the review's author has read the
/// changes, left its threads, and settled those that were fixed or answered; what it left
/// open is for the human (ADR-0046).
fn pre_review(vault: &Vault, id: &str, words: &[String], author: Option<&str>) -> Res<String> {
    let author = author_of(vault, author)?;
    if !author.starts_with("agent:") {
        return Err(format!(
            "{author}: a pre-review is an agent's pass before the human's; approve or comment instead"
        ));
    }
    let (home, page) = find(vault, id)?;
    if page.field("author") == Some(author.as_str()) {
        return Err(format!(
            "{author} wrote {id}; a pre-review is by another agent, with --author agent:<name>-reviewer"
        ));
    }
    if !matches!(page.field("status"), Some("open" | "changes_requested")) {
        return Err(format!(
            "{id} is {}; only an open review is pre-reviewed",
            page.field("status").unwrap_or("")
        ));
    }
    let threads = parse(&page.body).0;
    let mine: Vec<&Thread> = threads
        .iter()
        .filter(|t| t.replies.first().is_some_and(|r| r.author == author))
        .collect();
    let left: Vec<String> = threads
        .iter()
        .filter(|t| t.state != "resolved")
        .map(|t| format!("T{}", t.n))
        .collect();
    let settled = mine.iter().filter(|t| t.state == "resolved").count();
    let head = short(page.field("head").unwrap_or("")).to_string();
    let text = one_line(words);
    let mut line = format!(
        "- {} {author} pre-reviewed at {head}: {} thread(s) raised, {settled} settled, {}",
        stamp(vault),
        mine.len(),
        if left.is_empty() {
            "nothing left for the human".to_string()
        } else {
            format!("left for the human: {}", left.join(", "))
        }
    );
    if !text.is_empty() {
        line.push_str(&format!("; {text}"));
    }
    let old = crate::vault::read_text(&page.path).map_err(|e| e.to_string())?;
    let status = page.field("status").unwrap_or("open").to_string();
    fs::write(&page.path, with_verdict(&old, &status, &line, None)?).map_err(|e| e.to_string())?;
    Ok(format!(
        "{id} pre-reviewed {}\n{}",
        shown(vault, &home, &page.path),
        line.trim_start_matches("- ")
    ))
}

/// The last pre-review in a review's Summary: (when, who, at head, what it said).
fn last_pre_review(page: &Page) -> Option<(String, String, String, String)> {
    section_lines(&page.body, "## Summary")
        .iter()
        .rev()
        .find_map(|l| PRE_REVIEW_RE.captures(l))
        .map(|m| {
            (
                m[1].to_string(),
                m[2].to_string(),
                m[3].to_string(),
                m[4].to_string(),
            )
        })
}

/// Whole days from one `YYYY-MM-DD…` to another.
fn days_between(from: &str, to: &str) -> Option<i32> {
    let a: jiff::civil::Date = from.get(..10)?.parse().ok()?;
    let b: jiff::civil::Date = to.get(..10)?.parse().ok()?;
    Some(a.until(b).ok()?.get_days())
}

fn section_lines(body: &str, heading: &str) -> Vec<String> {
    let lines: Vec<&str> = body.lines().collect();
    let Some(start) = lines.iter().position(|l| l.trim_end() == heading) else {
        return Vec::new();
    };
    let end = section_end(&lines, start);
    lines[start + 1..end]
        .iter()
        .map(|l| l.to_string())
        .collect()
}

/// `yajna review inbox`: what waits for the human, what each item unblocks first: branches
/// to merge, then reviews that sign pages, then reviews only to read; and the pages waiting
/// for a signature that no open review covers.
fn inbox(vault: &Vault, json: bool) -> Res<i32> {
    let data = inbox_data(vault)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?
        );
        return Ok(0);
    }
    let items = data["reviews"].as_array().cloned().unwrap_or_default();
    let loose = data["pages"].as_array().cloned().unwrap_or_default();
    print_inbox(vault, &items, &loose);
    let decisions = data["decisions"].as_array().cloned().unwrap_or_default();
    if !decisions.is_empty() {
        println!("\nDecisions proposed, waiting for you to accept them");
        for d in &decisions {
            println!(
                "  {}  {}{}",
                d["path"].as_str().unwrap_or(""),
                d["title"].as_str().unwrap_or(""),
                d["project"]
                    .as_str()
                    .map(|p| format!(" ({p})"))
                    .unwrap_or_default()
            );
        }
        let paths: Vec<&str> = decisions
            .iter()
            .filter_map(|d| d["path"].as_str())
            .collect();
        println!("  yajna adr accept {}", paths.join(" "));
    }
    Ok(0)
}

/// What `review inbox` shows, as JSON: `{reviews: [...], pages: [...]}`, for the CLI and
/// `GET /api/inbox`.
/// A page as the index holds it.
fn page_of(vault: &Vault, e: crate::index::Entity) -> Page {
    Page {
        path: vault.root.join(&e.path),
        meta: e.meta.as_object().cloned(),
        body: e.body,
    }
}

pub(crate) fn inbox_data(vault: &Vault) -> Res<serde_json::Value> {
    let mut items = Vec::new();
    let mut covered_ids = std::collections::BTreeSet::new();
    // each checkout's index, opened once for all its reviews (ADR-0052)
    let mut index_of: std::collections::HashMap<PathBuf, Option<crate::index::Index>> =
        Default::default();
    for (root, page) in all_reviews(vault) {
        let status = page.field("status").unwrap_or("");
        if !matches!(status, "open" | "changes_requested") {
            continue;
        }
        let Ok(home) = Vault::open(root.clone()) else {
            continue;
        };
        let (kind, reference) = target_of(&page);
        // what its diff covers: for a phase or a branch, git's answer, so asked once
        let cov = covered(&home, &page);
        // the pending pages approving it signs that [review] sign asks a human for
        let ix = index_of
            .entry(root.clone())
            .or_insert_with(|| crate::index::Index::open(&home, false).ok());
        // as `Vault::find`: by ID, else by the ID a page had before `migrate-ids`
        let find = |id: &str| -> Option<Page> {
            let ix = ix.as_ref()?;
            let (now, _) = ix.path_of(id)?;
            ix.entity(&now).map(|e| page_of(&home, e))
        };
        let signs: Vec<String> = cov
            .iter()
            .filter(|pid| {
                find(pid).is_some_and(|p| {
                    p.field("review") == Some("pending")
                        && crate::conventions::needs_signature(&home.cfg.review, &p)
                })
            })
            .cloned()
            .collect();
        covered_ids.extend(cov);
        let threads = parse(&page.body).0;
        let count = |s: &str| threads.iter().filter(|t| t.state == s).count();
        let head = page.field("head").unwrap_or("").to_string();
        let pre = last_pre_review(&page).map(|(when, who, at, said)| {
            serde_json::json!({
                "when": when, "by": who, "at": at, "said": said,
                "current": head.starts_with(&at),
            })
        });
        let group = if kind == "branch" {
            "merge"
        } else if !signs.is_empty() {
            "sign"
        } else {
            "read"
        };
        let elsewhere = (root.canonicalize().ok() != vault.root.canonicalize().ok())
            .then(|| root.display().to_string());
        let text = crate::vault::read_text(&page.path).unwrap_or_default();
        items.push(serde_json::json!({
            "version": version(&text),
            "id": page.id().unwrap_or(""),
            "title": page.field("title").unwrap_or(""),
            "status": status,
            "group": group,
            "kind": kind,
            "ref": reference,
            "base": short(page.field("base").unwrap_or("")),
            "head": short(&head),
            "created": page.field("created").unwrap_or(""),
            "author": page.field("author").unwrap_or(""),
            "project": page.field("project"),
            "about": about_of(&page),
            "signs": signs,
            "threads": {
                "open": count("open"), "addressed": count("addressed"),
                "outdated": count("outdated"), "resolved": count("resolved"),
                "all": threads.len(),
            },
            "pre_review": pre,
            "approvable": unsettled(&page).is_empty(),
            "in": elsewhere,
        }));
    }
    let rank = |g: &str| ["merge", "sign", "read"].iter().position(|x| *x == g);
    items.sort_by(|a, b| {
        let key = |v: &serde_json::Value| {
            (
                rank(v["group"].as_str().unwrap_or("")),
                v["created"].as_str().unwrap_or("").to_string(),
            )
        };
        key(a).cmp(&key(b))
    });
    // pending pages no open review signs, from the index
    let loose: Vec<serde_json::Value> = crate::index::Index::open(vault, false)?
        .pending()
        .into_iter()
        .map(|e| page_of(vault, e))
        .collect::<Vec<Page>>()
        .iter()
        .filter(|p| p.field("review") == Some("pending"))
        .filter_map(|p| {
            let id = p.id()?;
            (!covered_ids.contains(id)).then(|| {
                serde_json::json!({
                    "id": id,
                    "type": p.field("type").unwrap_or(""),
                    "title": p.field("title").unwrap_or(""),
                    "needed": crate::conventions::needs_signature(&vault.cfg.review, p),
                })
            })
        })
        .collect();
    // decision records an agent proposed: accepted by hand, not by a review
    let decisions: Vec<serde_json::Value> = crate::adr::proposed(vault)
        .into_iter()
        .map(|a| serde_json::json!({ "path": a.path, "number": a.number, "title": a.title, "project": a.project, "date": a.date }))
        .collect();
    Ok(serde_json::json!({ "reviews": items, "pages": loose, "decisions": decisions }))
}

fn print_inbox(vault: &Vault, items: &[serde_json::Value], loose: &[serde_json::Value]) {
    let today = date_of(&vault.now());
    let heading = |g: &str| match g {
        "merge" => "To merge: branches waiting for your approval",
        "sign" => "To sign: approving signs the pages listed",
        _ => "To read when you like: nothing waits on these",
    };
    let mut last = "";
    for it in items {
        let g = it["group"].as_str().unwrap_or("");
        if g != last {
            println!("{}{}", if last.is_empty() { "" } else { "\n" }, heading(g));
            last = g;
        }
        let created = it["created"].as_str().unwrap_or("");
        let age = days_between(created, &today)
            .map(|d| format!(", {d}d old"))
            .unwrap_or_default();
        println!(
            "  {}  {}{}{age}",
            it["id"].as_str().unwrap_or(""),
            it["title"].as_str().unwrap_or(""),
            if it["status"] == "changes_requested" {
                " (changes requested)"
            } else {
                ""
            },
        );
        let kind = it["kind"].as_str().unwrap_or("");
        let mut what = if kind == "range" {
            format!(
                "range {}..{}",
                it["base"].as_str().unwrap_or(""),
                it["head"].as_str().unwrap_or("")
            )
        } else {
            format!(
                "{kind} {} {}..{}",
                it["ref"].as_str().unwrap_or(""),
                it["base"].as_str().unwrap_or(""),
                it["head"].as_str().unwrap_or("")
            )
        };
        let about: Vec<&str> = it["about"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .collect();
        if !about.is_empty() {
            what.push_str(&format!("; about {}", about.join(", ")));
        }
        if let Some(r) = it["in"].as_str() {
            what.push_str(&format!("; in {r}"));
        }
        println!("      {what}");
        let signs: Vec<&str> = it["signs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .collect();
        if !signs.is_empty() {
            println!("      signs {}", signs.join(", "));
        }
        let t = &it["threads"];
        let unsettled = t["open"].as_u64().unwrap_or(0) + t["addressed"].as_u64().unwrap_or(0);
        println!(
            "      threads: {} open, {} addressed, {} outdated, {} resolved",
            t["open"], t["addressed"], t["outdated"], t["resolved"]
        );
        match it["pre_review"].as_object() {
            Some(p) => println!(
                "      pre-reviewed by {} at {}{}: {}",
                p["by"].as_str().unwrap_or(""),
                p["at"].as_str().unwrap_or(""),
                if p["current"] == true {
                    ""
                } else {
                    " (the head has moved since)"
                },
                p["said"].as_str().unwrap_or("")
            ),
            None => println!("      not pre-reviewed"),
        }
        if unsettled == 0 {
            println!(
                "      ready: yajna review approve {}",
                it["id"].as_str().unwrap_or("")
            );
        }
    }
    if items.is_empty() {
        println!("no open reviews");
    }
    let ready: Vec<&str> = items
        .iter()
        .filter(|i| i["approvable"] == true && i["group"] != "read")
        .filter_map(|i| i["id"].as_str())
        .collect();
    if ready.len() > 1 {
        println!(
            "\nAll that are ready to sign or merge: yajna review approve {}",
            ready.join(" ")
        );
    }
    let needed: Vec<&serde_json::Value> = loose.iter().filter(|p| p["needed"] == true).collect();
    if !needed.is_empty() {
        println!("\nPages waiting for a signature that no open review covers");
        for p in &needed {
            println!(
                "  {}  {} {}",
                p["id"].as_str().unwrap_or(""),
                p["type"].as_str().unwrap_or(""),
                p["title"].as_str().unwrap_or("")
            );
        }
        let ids: Vec<&str> = needed.iter().filter_map(|p| p["id"].as_str()).collect();
        println!("  yajna approve {}", ids.join(" "));
    }
    let other = loose.len() - needed.len();
    if other > 0 {
        println!(
            "\n{other} more page(s) carry `review: pending` that [review] sign no longer asks for; yajna review inbox --json lists them"
        );
    }
}

/// `review: pending` becomes `review: approved`, with who approved it, when, and in which
/// review (none: on the page itself).
fn sign(vault: &Vault, page: &Page, author: &str, review: Option<&str>) -> Res<()> {
    let text = crate::vault::read_text(&page.path).map_err(|e| e.to_string())?;
    let record = format!(
        "approval: {{by: {author}, on: {}{}}}",
        date_of(&vault.now()),
        review.map(|r| format!(", in: {r}")).unwrap_or_default()
    );
    let text = crate::init::edit_frontmatter(&text, |fm| {
        if let Some(i) = fm
            .iter()
            .position(|l| l.split('#').next().unwrap_or("").trim() == "review: pending")
        {
            fm[i] = "review: approved".to_string();
            fm.retain(|l| !l.starts_with("approval:"));
            crate::init::insert_after(fm, "review", &record);
        }
    });
    fs::write(&page.path, text).map_err(|e| e.to_string())
}

/// `yajna approve`: a human signs pages off directly, without a review.
pub fn approve_pages(vault: &Vault, ids: &[String], author: Option<&str>) -> Res<i32> {
    for id in sign_pages(vault, ids, author)? {
        println!("{id}: review: approved");
    }
    Ok(0)
}

/// Sign the pages, every one checked before any is signed; their IDs.
fn sign_pages(vault: &Vault, ids: &[String], author: Option<&str>) -> Res<Vec<String>> {
    let author = author_of(vault, author)?;
    human(&author, "approves a page")?;
    let pages: Vec<Page> = ids
        .iter()
        .map(|id| vault.find(&vault.canonical_id(id)))
        .collect::<Res<_>>()?;
    for page in &pages {
        let id = page.id().unwrap_or("");
        if page.field("review") != Some("pending") {
            return Err(format!(
                "{id} does not wait for review (no `review: pending`)"
            ));
        }
    }
    let mut out = Vec::new();
    for page in &pages {
        sign(vault, page, &author, None)?;
        out.push(page.id().unwrap_or("").to_string());
    }
    Ok(out)
}

fn merge(vault: &Vault, id: &str, force: bool, author: Option<&str>) -> Res<i32> {
    let author = author_of(vault, author)?;
    human(&author, "merges a review")?;
    let (home, page) = find(vault, id)?;
    let (kind, branch) = target_of(&page);
    if kind != "branch" {
        return Err(format!(
            "{id} reviews a {kind}; only a branch review is merged"
        ));
    }
    let status = page.field("status").unwrap_or("").to_string();
    if matches!(status.as_str(), "merged" | "closed") {
        return Err(format!("{id} is {status} already"));
    }
    let into = git(&vault.root, &["symbolic-ref", "--short", "HEAD"]).map_err(|_| {
        "this checkout is on no branch; merge from the branch to merge into".to_string()
    })?;
    if into == branch {
        return Err(format!(
            "{branch} is checked out here; merge from the branch it goes into"
        ));
    }
    let unsettled = unsettled(&page);
    let mut held = Vec::new();
    if status != "approved" {
        held.push(format!("the review is {status}, not approved"));
    }
    if !unsettled.is_empty() {
        held.push(format!("threads {} are not resolved", unsettled.join(", ")));
    }
    if !held.is_empty() && !force {
        return Err(format!(
            "{id}: {}; --force merges anyway and says so in the page",
            held.join(" and ")
        ));
    }
    // what is merged is what is committed on the branch, review included
    let dirty = git(
        &home.root,
        &["status", "--porcelain", "--untracked-files=no", "--", "."],
    )?;
    let page_rel = rel(&page.path, &home.root).to_string();
    let untracked = git(&home.root, &["ls-files", "--error-unmatch", &page_rel]).is_err();
    if !dirty.is_empty() || untracked {
        return Err(format!(
            "{} has uncommitted changes{}; commit them on {branch} first",
            home.root.display(),
            if untracked {
                format!(" ({page_rel} is not committed)")
            } else {
                String::new()
            }
        ));
    }
    let (mut problems, _) = crate::validate::validate(&home)?;
    let (collisions, _) = crate::parallel::against(&home, &into)?;
    problems.extend(collisions);
    if !problems.is_empty() {
        return Err(format!(
            "{branch} does not validate against {into}:\n{}",
            problems.join("\n")
        ));
    }
    let tip = rev(&home.root, &branch)?;
    if let Err(e) = git(
        &vault.root,
        &["merge", "--no-ff", "--no-commit", "-q", &branch],
    ) {
        let _ = git(&vault.root, &["merge", "--abort"]);
        return Err(format!(
            "{e}\nthe merge was aborted; merge {into} into {branch} and resolve it there"
        ));
    }
    let here = vault.root.join(&page_rel);
    let said = if held.is_empty() {
        format!("- {} {author} merged into {into}", stamp(vault))
    } else {
        format!(
            "- {} {author} merged into {into} with --force: {}",
            stamp(vault),
            held.join(" and ")
        )
    };
    let written = crate::vault::read_text(&here)
        .map_err(|e| e.to_string())
        .and_then(|old| with_verdict(&old, "merged", &said, Some(("merge", &tip))))
        .and_then(|new| fs::write(&here, new).map_err(|e| e.to_string()))
        .and_then(|_| git(&vault.root, &["add", "--", &page_rel]))
        .and_then(|_| {
            git(
                &vault.root,
                &[
                    "commit",
                    "-q",
                    "-m",
                    &format!("Merge branch '{branch}' ({id})"),
                ],
            )
        });
    if let Err(e) = written {
        let _ = git(&vault.root, &["merge", "--abort"]);
        return Err(format!("{e}\nthe merge was aborted"));
    }
    let merged = git(&vault.root, &["rev-parse", "--short", "HEAD"])?;
    println!("{id}: {branch} merged into {into} as {merged}");
    Ok(0)
}

/// The branch this checkout is on, if any.
fn current_branch(vault: &Vault) -> Option<String> {
    git(&vault.root, &["symbolic-ref", "--short", "HEAD"]).ok()
}

/// Notes for `validate --against`: reviews of this branch that are not approved yet.
pub fn unfinished(vault: &Vault) -> Vec<String> {
    let Some(branch) = current_branch(vault) else {
        return Vec::new();
    };
    all_reviews(vault)
        .into_iter()
        .filter(|(_, p)| target_of(p) == ("branch".to_string(), branch.clone()))
        .filter(|(_, p)| matches!(p.field("status"), Some("open" | "changes_requested")))
        .map(|(_, p)| {
            format!(
                "{} reviews {branch} and is {} with {} thread(s) unsettled",
                p.id().unwrap_or(""),
                p.field("status").unwrap_or(""),
                unsettled(&p).len()
            )
        })
        .collect()
}

fn todo(vault: &Vault) -> Res<i32> {
    let branch = current_branch(vault);
    let here = vault.root.canonicalize().ok();
    let mut owed = Vec::new();
    for (root, page) in all_reviews(vault) {
        if matches!(page.field("status"), Some("merged" | "closed" | "approved")) {
            continue;
        }
        let (kind, reference) = target_of(&page);
        let mine = if kind == "branch" {
            branch.as_deref() == Some(reference.as_str())
        } else {
            root.canonicalize().ok() == here
        };
        if !mine {
            continue;
        }
        for t in parse(&page.body).0 {
            if !matches!(t.state.as_str(), "open" | "outdated") {
                continue;
            }
            let since = t
                .replies
                .first()
                .map(|r| r.when.clone())
                .unwrap_or_default();
            let last = t
                .replies
                .last()
                .map(|r| format!("{} {}: {}", r.when, r.author, r.text))
                .unwrap_or_default();
            owed.push((
                since,
                page.id().unwrap_or("").to_string(),
                t.n,
                t.state,
                t.raw_anchor,
                last,
            ));
        }
    }
    owed.sort();
    for (_, id, n, state, anchor, last) in &owed {
        println!("{id} T{n} ({state}) {anchor}\n    {last}");
    }
    if owed.is_empty() {
        println!("no open threads");
    }
    Ok(0)
}

// --- the viewer (serve --review) -------------------------------------------------------

/// Reviews for `yajna serve` (`docs/review.md` 7.2): the same reading and writing as the CLI,
/// as JSON, for the `yajna-serve` routes.
pub struct Served {
    root: PathBuf,
    /// one write at a time from the viewer
    lock: std::sync::Mutex<()>,
}

impl Served {
    pub fn new(root: PathBuf) -> Served {
        Served {
            root,
            lock: std::sync::Mutex::new(()),
        }
    }
}

/// The files changed between two commits in `paths`, as the viewer lists them, without
/// `own` (the review page).
fn changed(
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
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            match f.as_slice() {
                [s, old, new] => {
                    Some(serde_json::json!({ "status": &s[..1], "path": new, "old": old }))
                }
                [_, path] if own == Some(Path::new(path)) => None,
                [s, path] => Some(serde_json::json!({ "status": &s[..1], "path": path })),
                _ => None,
            }
        })
        .collect()
}

/// What a page's text is now, to refuse a write over a change the viewer has not seen.
fn version(text: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    format!("{:016x}", h.finish())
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

/// Who writes from the files viewer: a person at a browser, so the checkout's author unless
/// that is an agent's (`YAJNA_AUTHOR` or `.yajna/author` in an agent's worktree), then the
/// notebook's own.
fn viewer(vault: &Vault) -> String {
    let a = vault.default_author();
    if a.starts_with("agent:") {
        vault.author.clone()
    } else {
        a
    }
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

    fn list(&self, w: &yajna_serve::pages::Window) -> Result<serde_json::Value, String> {
        let vault = Vault::open(self.root.clone())?;
        let here = vault.root.canonicalize().ok();
        let mut out: Vec<serde_json::Value> = all_reviews(&vault)
            .into_iter()
            .map(|(root, page)| {
                let (kind, reference) = target_of(&page);
                let threads = parse(&page.body).0;
                serde_json::json!({
                    "id": page.id(),
                    "title": page.field("title"),
                    "status": page.field("status"),
                    "kind": kind,
                    "ref": reference,
                    "open": threads.iter().filter(|t| matches!(t.state.as_str(), "open" | "addressed")).count(),
                    "threads": threads.len(),
                    "elsewhere": (root.canonicalize().ok() != here).then(|| root.display().to_string()),
                })
            })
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
        Ok(serde_json::json!({ "items": items, "next": next, "total": total }))
    }

    fn get(&self, id: &str) -> Result<serde_json::Value, String> {
        let vault = Vault::open(self.root.clone())?;
        let (home, page) = find(&vault, id)?;
        let text = crate::vault::read_text(&page.path).map_err(|e| e.to_string())?;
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
        let seg_json = |segs: Vec<Segment>| -> Vec<serde_json::Value> {
            segs.into_iter()
                .map(|s| {
                    let subject = s.commit.as_deref().map(|c| subject_of(&home.root, c));
                    serde_json::json!({ "status": s.status, "path": s.path, "from": s.from, "to": s.to, "commit": s.commit, "subject": subject })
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
        let commits: Option<Vec<serde_json::Value>> = set.as_ref().map(|cs| {
            cs.iter()
                .map(|c| serde_json::json!({ "commit": c, "subject": subject_of(&home.root, c) }))
                .collect()
        });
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
        let fixed: Vec<serde_json::Value> = fixes(&home.root, &threads)
            .into_iter()
            .map(|f| {
                serde_json::json!({
                    "commit": f.commit,
                    "parent": f.parent,
                    "subject": f.subject,
                    "threads": f.threads,
                    "files": changed(&home.root, &f.parent, &f.commit, &paths, own.as_deref()),
                })
            })
            .collect();
        let summary = lines
            .iter()
            .position(|l| l.trim_end() == "## Summary")
            .map(|s| {
                lines[s + 1..section_end(&lines, s)]
                    .join("\n")
                    .trim()
                    .to_string()
            })
            .unwrap_or_default();
        Ok(serde_json::json!({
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
            "summary": summary,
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
        }))
    }

    fn file(
        &self,
        id: &str,
        path: &str,
        old: Option<&str>,
        work: bool,
        between: Option<(&str, &str)>,
    ) -> Result<serde_json::Value, String> {
        const MAX: usize = 4 << 20;
        let vault = Vault::open(self.root.clone())?;
        let (home, page) = find(&vault, id)?;
        let readable = |t: String| Some(t).filter(|t| t.len() <= MAX && !t.contains('\0'));
        // as stored, with its last newline: what is on disk is compared with it
        let at = |commit: &str, p: &str| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(&home.root)
                .args(["show", &format!("{commit}:./{p}")])
                .output()
                .ok()
                .filter(|o| o.status.success())
                .and_then(|o| String::from_utf8(o.stdout).ok())
                .and_then(readable)
        };
        let base = page.field("base").unwrap_or("");
        let head = page.field("head").unwrap_or("");
        if work {
            // only paths inside the checkout
            let inside = Path::new(path)
                .components()
                .all(|c| matches!(c, std::path::Component::Normal(_)));
            if !inside {
                return Err(format!("{path}: not a path in the checkout"));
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
            return Ok(serde_json::json!({ "path": path, "base": at(side, path), "head": disk }));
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
                    for c in &commits {
                        named.push(parent_of(&home.root, c));
                        named.push(c.clone());
                    }
                    for s in segments(&home.root, &commits, &[], None) {
                        named.extend([s.from, s.to]);
                    }
                }
                if !named.iter().any(|c| c == from) || !named.iter().any(|c| c == to) {
                    return Err(format!("{from}..{to}: not a round or a fix of {id}"));
                }
                (from, to)
            }
            None => (base, head),
        };
        Ok(serde_json::json!({
            "path": path,
            "base": at(from, old.unwrap_or(path)),
            "head": at(to, path),
        }))
    }

    fn write(
        &self,
        id: &str,
        action: &str,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value, yajna_serve::reviews::WriteError> {
        use yajna_serve::reviews::WriteError::{Conflict, Refused};
        let _one = self.lock.lock().map_err(|e| Refused(e.to_string()))?;
        let vault = Vault::open(self.root.clone()).map_err(Refused)?;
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
        let by = viewer(&vault);
        let by = Some(by.as_str());
        let done = match action {
            "comment" => comment(&vault, id, field("at"), field("commit"), &words, by),
            "reply" => act(&vault, id, thread, Act::Reply, &words, by),
            "address" => act(
                &vault,
                id,
                thread,
                Act::Address(field("commit").map(str::to_string)),
                &words,
                by,
            ),
            "resolve" => act(&vault, id, thread, Act::Resolve, &words, by),
            "reopen" => act(&vault, id, thread, Act::Reopen, &words, by),
            "approve" => verdict(&vault, id, "approved", &words, by),
            "request-changes" => verdict(&vault, id, "changes_requested", &words, by),
            other => Err(format!("{other}: not something a review does")),
        };
        done.map_err(Refused)?;
        self.get(id).map_err(Refused)
    }

    fn open(
        &self,
        target: &str,
        title: Option<&str>,
    ) -> Result<serde_json::Value, yajna_serve::reviews::WriteError> {
        use yajna_serve::reviews::WriteError::Refused;
        let _one = self.lock.lock().map_err(|e| Refused(e.to_string()))?;
        let vault = Vault::open(self.root.clone()).map_err(Refused)?;
        let by = viewer(&vault);
        let (id, _) = open_said(
            &vault,
            target,
            None,
            "main",
            &[],
            title,
            None,
            &[],
            Some(&by),
        )
        .map_err(Refused)?;
        self.get(&id).map_err(Refused)
    }

    fn approve_pages(
        &self,
        ids: &[String],
    ) -> Result<serde_json::Value, yajna_serve::reviews::WriteError> {
        use yajna_serve::reviews::WriteError::Refused;
        let _one = self.lock.lock().map_err(|e| Refused(e.to_string()))?;
        let vault = Vault::open(self.root.clone()).map_err(Refused)?;
        let by = viewer(&vault);
        sign_pages(&vault, ids, Some(&by)).map_err(Refused)?;
        inbox_data(&vault).map_err(Refused)
    }

    fn accept_decisions(
        &self,
        paths: &[String],
    ) -> Result<serde_json::Value, yajna_serve::reviews::WriteError> {
        use yajna_serve::reviews::WriteError::Refused;
        let _one = self.lock.lock().map_err(|e| Refused(e.to_string()))?;
        let vault = Vault::open(self.root.clone()).map_err(Refused)?;
        let by = viewer(&vault);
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
            crate::adr::accept(&vault, p, &by).map_err(Refused)?;
        }
        inbox_data(&vault).map_err(Refused)
    }

    fn open_branch(
        &self,
        branch: &str,
    ) -> Result<serde_json::Value, yajna_serve::reviews::WriteError> {
        use yajna_serve::reviews::WriteError::Refused;
        let _one = self.lock.lock().map_err(|e| Refused(e.to_string()))?;
        let vault = Vault::open(self.root.clone()).map_err(Refused)?;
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
                let by = viewer(&vault);
                open_said(
                    &vault,
                    branch,
                    None,
                    "main",
                    &[],
                    None,
                    None,
                    &[],
                    Some(&by),
                )
                .map_err(Refused)?;
                let vault = Vault::open(self.root.clone()).map_err(Refused)?;
                unfinished(&vault)
                    .ok_or_else(|| Refused(format!("{branch}: opened, but not found after")))?
            }
        };
        self.get(&id).map_err(Refused)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE: &str = "\n## Summary\n\n## Threads\n\n### T1 (addressed) code/x.py:3-4 @ a1da1b4\n```py\nx = 1\ny = 2\n```\n- 2026-10-26 14:02 ank: why a fixed 32?\n- 2026-10-26 14:31 agent:claude-vpi addressed in 5e6f7a8: reads the job's cores\n\n### T2 (resolved) general\n- 2026-10-26 14:05 ank: note the reuse\n  on the run page\n- 2026-10-26 15:10 ank resolved\n\n### T3 (open) notes/a.md#Plan @ a1da1b4\n~~~md\n## Plan\n~~~\n- 2026-10-26 15:12 agent:claude: the plan skips step 2\n";

    #[test]
    fn threads_parse() {
        let (threads, problems) = parse(PAGE);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(threads.len(), 3);
        assert_eq!(
            threads[0].anchor,
            Some(Anchor::Lines {
                path: "code/x.py".into(),
                from: 3,
                to: 4,
                commit: "a1da1b4".into()
            })
        );
        assert_eq!(threads[0].derived(), "addressed");
        assert_eq!(threads[1].anchor, Some(Anchor::General));
        assert_eq!(threads[1].derived(), "resolved");
        assert_eq!(
            threads[2].anchor.as_ref().map(Anchor::render).as_deref(),
            Some("notes/a.md#Plan @ a1da1b4")
        );
        assert_eq!(threads[2].replies[0].author, "agent:claude");
    }

    #[test]
    fn bad_threads_are_reported() {
        let bad = PAGE
            .replace("### T2 (resolved)", "### T2 (open)")
            .replace("15:10 ank resolved", "15:10 agent:claude resolved")
            .replace("### T3", "### T4");
        let (_, problems) = parse(&bad);
        let all = problems.join("\n");
        assert!(
            all.contains("T2 is marked (open) but its replies leave it resolved"),
            "{all}"
        );
        assert!(
            all.contains("resolved by agent:claude; only a human"),
            "{all}"
        );
        // the agent that started T3 may settle it
        let own = PAGE.replace("### T3 (open)", "### T3 (resolved)").replace(
            "the plan skips step 2\n",
            "the plan skips step 2\n- 2026-10-26 15:30 agent:claude resolved: step 2 is back\n",
        );
        let (_, problems) = parse(&own);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(all.contains("T4 should be T3"), "{all}");
        let (_, problems) = parse(&PAGE.replace("- 2026-10-26 14:05 ank: note", "note"));
        assert!(
            problems.iter().any(|p| p.contains("expected a reply")),
            "{problems:?}"
        );
    }

    #[test]
    fn quoted_lines_are_found_again() {
        let file = ["a", "b", "x", "  c  ", "b", "x"];
        // the nearest of two exact matches
        assert_eq!(relocate(&file, &["b", "x"], 1), Some(2));
        assert_eq!(relocate(&file, &["b", "x"], 6), Some(5));
        // whitespace only when nothing matches exactly
        assert_eq!(relocate(&file, &["x", "c"], 1), Some(3));
        assert_eq!(relocate(&file, &["gone"], 1), None);
    }

    #[test]
    fn progress_items_are_matched_by_words() {
        let page = "## Progress\n- [x] `Setup` it\n- [ ] Speed it up (since abc1234)\n- [ ] Write it up\n\n## Lessons\n- [ ] not an item\n";
        let items = progress(page);
        assert_eq!(items.len(), 3);
        assert!(items[0].done && !items[1].done);
        assert_eq!(phase_name(&items[1]), "Speed it up");
        assert_eq!(find_item(&items, "SPEED").unwrap().0, 1);
        assert_eq!(find_item(&items, "setup it").unwrap().0, 0);
        assert!(find_item(&items, "it up")
            .unwrap_err()
            .contains("2 Progress items"));
        assert!(find_item(&items, "nope").is_err());
    }
}
