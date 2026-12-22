//! Approving, signing the pages a review covers, asking for changes, pre-reviewing and merging.

use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::git::{git, rev, short};
use crate::history::History;
use crate::review::page::{
    about_of, find, parse, section_end, shown, strings, target_of, unsettled, Thread,
};
use crate::review::show::{in_paths, review_set};
use crate::review::update::{author_of, one_line, stamp};
use crate::vault::{date_of, rel, At, Page, Res, Vault};

/// A line of `## Summary` that approves or asks for changes: `- 2026-12-22 18:31 ada approved …`.
static VERDICT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^- \d{4}-\d\d-\d\d \d\d:\d\d \S+ (?:approved|requested changes)").unwrap()
});

fn human(author: &str, what: &str) -> Res<()> {
    if author.starts_with("agent:") {
        return Err(format!("{author}: only a human {what}"));
    }
    Ok(())
}

/// The page's text with `status` set (keeping the line's comment) and `line` appended to
/// `## Summary`.
fn with_verdict(text: &str, status: &str, line: &str, extra: Option<(&str, &str)>) -> Res<String> {
    let text = crate::frontmatter::edit_frontmatter(text, |fm| {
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

pub(crate) fn verdict(vault: &Vault, id: &str, status: &str, words: &[String]) -> Res<String> {
    let author = author_of(vault)?;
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
        // approved already at this head, with nothing it covers left to approve
        let at = format!("approved at {}", short(page.field("head").unwrap_or("")));
        let waits = |id: &String| {
            home.find(id)
                .is_ok_and(|p| p.field("review") == Some("pending"))
        };
        let last = page.body.lines().rfind(|l| VERDICT_RE.is_match(l));
        if page.field("status") == Some("approved")
            && last.is_some_and(|l| l.contains(&at))
            && !covered(&home, &page).iter().any(waits)
        {
            return Ok(format!("{id} is {at} already"));
        }
        format!("- {} {author} {at}{said}", stamp(vault))
    } else {
        if text.is_empty() {
            return Err(crate::out::usage("say what to change"));
        }
        format!("- {} {author} requested changes{said}", stamp(vault))
    };
    let old = crate::vault::read_text(&page.path).at(&page.path)?;
    fs::write(&page.path, with_verdict(&old, status, &line, None)?).at(&page.path)?;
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
pub(crate) fn approve_many(vault: &Vault, ids: &[String], words: &[String]) -> Res<String> {
    if ids.len() > 1 {
        let who = author_of(vault)?;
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
        out.push(verdict(vault, id, "approved", words)?);
    }
    Ok(out.join("\n"))
}

/// `yajna review pre-review`: an agent other than the review's author has read the
/// changes, left its threads, and settled those that were fixed or answered; what it left
/// open is for the human (ADR-0046).
pub(crate) fn pre_review(vault: &Vault, id: &str, words: &[String]) -> Res<String> {
    let author = author_of(vault)?;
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
        "- {} {author} pre-reviewed at {head}: {} raised, {settled} settled, {}",
        stamp(vault),
        crate::vault::plural(mine.len(), "thread"),
        if left.is_empty() {
            "nothing left for the human".to_string()
        } else {
            format!("left for the human: {}", left.join(", "))
        }
    );
    if !text.is_empty() {
        line.push_str(&format!("; {text}"));
    }
    let old = crate::vault::read_text(&page.path).at(&page.path)?;
    let status = page.field("status").unwrap_or("open").to_string();
    fs::write(&page.path, with_verdict(&old, &status, &line, None)?).at(&page.path)?;
    Ok(format!(
        "{id} pre-reviewed {}\n{}",
        shown(vault, &home, &page.path),
        line.trim_start_matches("- ")
    ))
}

/// `review: pending` becomes `review: approved`, with who approved it, when, and in which
/// review (none: on the page itself).
fn sign(vault: &Vault, page: &Page, author: &str, review: Option<&str>) -> Res<()> {
    let text = crate::vault::read_text(&page.path).at(&page.path)?;
    let record = format!(
        "approval: {{by: {author}, on: {}{}}}",
        date_of(&vault.now()),
        review.map(|r| format!(", in: {r}")).unwrap_or_default()
    );
    let text = crate::frontmatter::edit_frontmatter(&text, |fm| {
        if let Some(i) = fm
            .iter()
            .position(|l| l.split('#').next().unwrap_or("").trim() == "review: pending")
        {
            fm[i] = "review: approved".to_string();
            fm.retain(|l| !l.starts_with("approval:"));
            crate::frontmatter::insert_after(fm, "review", &record);
        }
    });
    fs::write(&page.path, text).at(&page.path)
}

/// `yajna approve`: a human signs pages off directly, without a review.
pub fn approve_pages(vault: &Vault, ids: &[String]) -> Res<i32> {
    for id in sign_pages(vault, ids)? {
        println!("{id}: review: approved");
    }
    Ok(0)
}

/// Sign the pages, every one checked before any is signed; their IDs.
pub(crate) fn sign_pages(vault: &Vault, ids: &[String]) -> Res<Vec<String>> {
    let author = author_of(vault)?;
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

pub(crate) fn merge(vault: &Vault, id: &str, force: bool, dry_run: bool) -> Res<i32> {
    let author = author_of(vault)?;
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
    if dry_run {
        println!("{id}: would merge {branch} into {into} at {}", short(&tip));
        return Ok(0);
    }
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
        .at(&here)
        .and_then(|old| with_verdict(&old, "merged", &said, Some(("merge", &tip))))
        .and_then(|new| fs::write(&here, new).at(&here))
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
