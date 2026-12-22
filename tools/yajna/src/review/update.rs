//! `yajna review update` moves the head and the threads with it; `comment`, `reply`, `address`,
//! `resolve` and `reopen` write to a thread.

use std::fs;
use std::path::Path;

use crate::git::{git, rev, short};
use crate::phase::set_phase;
use crate::review::page::{
    body_offset, find, parse, rounds_of, section_end, shown, target_of, Anchor, Thread,
};
use crate::review::resolve::{flow_list, resolve};
use crate::vault::{At, Page, Res, Vault, AUTHOR_RE};
use crate::yamlfmt::title_scalar;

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

pub(crate) fn update(vault: &Vault, id: &str, to: Option<&str>) -> Res<i32> {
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
                .at("git")?;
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
        crate::out::note(format!("{id}: head is {} already", short(&head)));
        return Ok(0);
    }
    if page.field("status") == Some("approved") {
        crate::out::warn(format!(
            "{id} was approved before this: that approval does not cover what it now takes in"
        ));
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

pub(crate) fn author_of(vault: &Vault) -> Res<String> {
    let a = vault.default_author();
    if !AUTHOR_RE.is_match(&a) {
        return Err(format!("{a}: not an author handle"));
    }
    Ok(a)
}

pub(crate) fn stamp(vault: &Vault) -> String {
    vault.now().strftime("%Y-%m-%d %H:%M").to_string()
}

pub(crate) fn one_line(words: &[String]) -> String {
    words
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Rewrite the body of a review page with `edit` and write it back, keeping the
/// frontmatter as it is.
fn rewrite(page: &Page, edit: impl FnOnce(&mut Vec<String>) -> Res<()>) -> Res<()> {
    let text = crate::vault::read_text(&page.path).at(&page.path)?;
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    edit(&mut lines)?;
    fs::write(&page.path, lines.join("\n") + "\n").at(&page.path)
}

/// The fenced quote of `lines` with a fence they do not contain.
pub(crate) fn quote(lines: &[&str], path: &str) -> Res<Vec<String>> {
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

pub(crate) fn comment(
    vault: &Vault,
    id: &str,
    at: Option<&str>,
    commit: Option<&str>,
    words: &[String],
) -> Res<String> {
    let text = one_line(words);
    if text.is_empty() {
        return Err(crate::out::usage("nothing to say"));
    }
    let author = author_of(vault)?;
    let (home, page) = find(vault, id)?;
    if page.field("status") == Some("approved") {
        crate::out::warn(format!(
            "{id} is approved; a thread opened now does not change that"
        ));
    }
    // lines are quoted at the review's head, at a commit read on its own (a fix's), or as
    // they are on disk, not committed yet (`work`, ADR-0040)
    let work = commit == Some("work");
    let head = match commit {
        Some("work") if at.is_some() => "work".to_string(),
        Some(c) if at.is_some() => rev(&home.root, c)?,
        Some(_) => {
            return Err(crate::out::usage(
                "--commit places --at lines; a general thread has none",
            ))
        }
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
                        return Err(crate::out::usage(format!(
                            "--at {at}: <path>:<from>[-<to>] or <path>#<heading>"
                        )))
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
                        return Err(crate::out::usage(format!(
                            "--at {at}: lines are <from> or <from>-<to>"
                        )));
                    };
                    if from == 0 || to < from || to > file.len() {
                        return Err(format!(
                            "--at {at}: {path} has {} at {at_head}",
                            crate::vault::plural(file.len(), "line")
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

/// The thread `T<n>` names, of a review's `threads`.
pub(crate) fn thread_of<'a>(threads: &'a [Thread], id: &str, thread: &str) -> Res<&'a Thread> {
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
pub(crate) fn resolvable(t: &Thread, author: &str) -> Res<()> {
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

pub(crate) enum Act {
    Reply,
    Address(Option<String>),
    Resolve,
    Reopen,
}

pub(crate) fn act(
    vault: &Vault,
    id: &str,
    thread: &str,
    what: Act,
    words: &[String],
) -> Res<String> {
    let author = author_of(vault)?;
    let (home, page) = find(vault, id)?;
    let (threads, _) = parse(&page.body);
    let t = thread_of(&threads, id, thread)?.clone();
    let n = t.n;
    let text = one_line(words);
    let (state, line) = match &what {
        Act::Reply => {
            if text.is_empty() {
                return Err(crate::out::usage("nothing to say"));
            }
            (t.state.clone(), format!("{author}: {text}"))
        }
        Act::Address(commit) => {
            if t.state == "resolved" {
                return Err(format!("T{n} is resolved; reopen it first"));
            }
            if text.is_empty() {
                return Err(crate::out::usage("say what changed"));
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

#[cfg(test)]
mod tests {
    use super::*;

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
}
