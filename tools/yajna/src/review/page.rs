//! The REV page: its anchors, threads and replies, read from markdown, and finding reviews here
//! and in the other worktrees.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use crate::git::git;
use crate::history::History;
use crate::vault::{rel, Page, Res, Vault, AUTHOR_RE};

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

// --- the page --------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Anchor {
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
    pub(crate) fn parse(s: &str) -> Option<Anchor> {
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

    pub(crate) fn render(&self) -> String {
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

    pub(crate) fn commit(&self) -> Option<&str> {
        match self {
            Anchor::General => None,
            Anchor::Lines { commit, .. } | Anchor::Heading { commit, .. } => Some(commit),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Action {
    Addressed(String),
    Resolved,
    Reopened,
}

#[derive(Debug, Clone)]
pub(crate) struct Reply {
    /// `YYYY-MM-DD HH:MM`
    pub(crate) when: String,
    pub(crate) author: String,
    pub(crate) action: Option<Action>,
    pub(crate) text: String,
    pub(crate) line: usize,
}

#[derive(Debug, Clone)]
pub(crate) struct Thread {
    pub(crate) n: usize,
    pub(crate) state: String,
    pub(crate) anchor: Option<Anchor>,
    pub(crate) raw_anchor: String,
    /// index of the heading line, and one past the thread's last line
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) replies: Vec<Reply>,
}

impl Thread {
    /// The state the replies lead to.
    pub(crate) fn derived(&self) -> &'static str {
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
pub(crate) fn parse(text: &str) -> (Vec<Thread>, Vec<String>) {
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
pub(crate) fn worktree_roots(vault: &Vault) -> Vec<PathBuf> {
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
pub(crate) fn find(vault: &Vault, id: &str) -> Res<(Vault, Page)> {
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

pub(crate) fn all_reviews(vault: &Vault) -> Vec<(PathBuf, Page)> {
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

/// A path relative to this checkout's root, or absolute when it is in another worktree.
pub(crate) fn shown(here: &Vault, home: &Vault, path: &Path) -> String {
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
pub(crate) fn strings(page: &Page, key: &str) -> Vec<String> {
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
pub(crate) fn about_of(page: &Page) -> Vec<String> {
    strings(page, "about")
}

/// The heads a review had before each `review update` (`rounds:`), oldest first.
pub(crate) fn rounds_of(page: &Page) -> Vec<String> {
    strings(page, "rounds")
}

/// Lines in the file before the page body (frontmatter).
pub(crate) fn body_offset(page: &Page) -> Res<usize> {
    let text = crate::vault::read_text(&page.path).map_err(|e| e.to_string())?;
    Ok(text.lines().count() - page.body.lines().count())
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

pub(crate) fn section_lines(body: &str, heading: &str) -> Vec<String> {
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
}
