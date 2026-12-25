//! Approving, signing the pages a review covers, asking for changes, pre-reviewing and merging.

use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::frontmatter::{edit_frontmatter, edit_page, insert_after, line_of, remove_key, split};
use crate::git::{git, rev, short, show_prefix};
use crate::history::History;
use crate::learn::page::nested;
use crate::review::page::{about_of, find, parse, shown, strings, target_of, unsettled, Thread};
use crate::review::show::{in_paths, review_set};
use crate::review::update::{author_of, one_line, stamp};
use crate::sections::{last_in, said_under, section};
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
    let text = edit_frontmatter(text, |fm| {
        if let Some(i) = line_of(fm, "status") {
            let value = format!("status: {status}");
            fm[i] = match fm[i].find(" #") {
                Some(c) => format!("{value:<26}{}", fm[i][c..].trim_start()),
                None => value,
            };
            if let Some((k, v)) = extra {
                remove_key(fm, k);
                insert_after(fm, "status", &format!("{k}: {v}"));
            }
        }
    });
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let summary = section(&lines, "Summary").ok_or("no ## Summary section")?;
    let at = last_in(&lines, &summary);
    lines.insert(at, line.to_string());
    Ok(lines.join("\n") + "\n")
}

/// What somebody did to a review, a line of `## Summary` with its day and time.
static DATED_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^- \d{4}-\d\d-\d\d \d\d:\d\d ").unwrap());

/// What `yajna review open` says of the ends it chose, for a run or an experiment.
fn is_range_note(line: &str) -> bool {
    line.starts_with("Base: ") || line.starts_with("Head: ")
}

/// What its author says a review is: what stands in its Summary before the first dated line.
pub(crate) fn overview_of(page: &Page) -> String {
    let said = said_under(&page.body, "Summary")
        .into_iter()
        .map(|(_, l)| l);
    let said = said.take_while(|l| !DATED_RE.is_match(l));
    let said: Vec<&str> = said.filter(|l| !is_range_note(l)).collect();
    said.join("\n").trim().to_string()
}

/// Whether the review has something to read and does not say what it is.
pub(crate) fn lacks_overview(page: &Page) -> bool {
    page.field("base") != page.field("head") && overview_of(page).is_empty()
}

/// What to do about it.
pub(crate) fn say_overview(id: &str) -> String {
    format!("say what it is, for whoever reads it: yajna review overview {id} \"<what changed and why, what to look at first, what was checked, what is left>\"")
}

/// `yajna review overview`: `text` at the top of the Summary, for the overview that was there.
pub(crate) fn overview(vault: &Vault, id: &str, text: &str) -> Res<String> {
    let text = nested(text);
    if text.trim().is_empty() {
        return Err(crate::out::usage("say what the review is"));
    }
    if let Some(l) = text.lines().find(|l| DATED_RE.is_match(l)) {
        return Err(format!(
            "`{l}` reads as a line yajna writes: an overview has none with a day and time in front"
        ));
    }
    let (home, page) = find(vault, id)?;
    let status = page.field("status").unwrap_or("");
    if !matches!(status, "open" | "changes_requested") {
        return Err(format!(
            "{id} is {status}, and what was read then is not written over"
        ));
    }
    let (by, author) = (author_of(vault)?, page.field("author").unwrap_or(""));
    if by.starts_with("agent:") && by != author {
        return Err(format!(
            "{by}: {author} opened {id} and says what it is; comment on it instead"
        ));
    }
    let old = crate::vault::read_text(&page.path).at(&page.path)?;
    let mut lines: Vec<String> = old.lines().map(str::to_string).collect();
    let summary = section(&lines, "Summary").ok_or("no ## Summary section")?;
    let dated = (summary.start + 1..summary.end).find(|&i| DATED_RE.is_match(&lines[i]));
    let mut new: Vec<String> = text.trim().lines().map(str::to_string).collect();
    new.push(String::new());
    let before = summary.start + 1..dated.unwrap_or(summary.end);
    let kept: Vec<String> = lines[before.clone()]
        .iter()
        .filter(|l| is_range_note(l))
        .cloned()
        .collect();
    if !kept.is_empty() {
        new.extend(kept);
        new.push(String::new());
    }
    lines.splice(before, new);
    fs::write(&page.path, lines.join("\n") + "\n").at(&page.path)?;
    Ok(shown(vault, &home, &page.path))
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
    if overview_of(&page).is_empty() {
        return Err(format!(
            "{id} does not say what it is, and its reader starts there; have its author do that first, and read what they say\nnext: {}",
            say_overview(id)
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
    let record = format!(
        "approval: {{by: {author}, on: {}{}}}",
        date_of(&vault.now()),
        review.map(|r| format!(", in: {r}")).unwrap_or_default()
    );
    edit_page(&page.path, |fm| {
        if let Some(i) = fm
            .iter()
            .position(|l| l.split('#').next().unwrap_or("").trim() == "review: pending")
        {
            fm[i] = "review: approved".to_string();
            remove_key(fm, "approval");
            insert_after(fm, "review", &record);
        }
    })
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

/// The commit the last approval of a review was given at, as its line in the Summary names it; None
/// for one written before approvals named theirs.
fn approved_at(page: &Page) -> Option<&str> {
    static AT_RE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"^- \S+ \S+ \S+ approved at ([0-9a-f]{7,40})(?::|$)").unwrap()
    });
    let last = page.body.lines().rfind(|l| VERDICT_RE.is_match(l))?;
    Some(AT_RE.captures(last)?.get(1)?.as_str())
}

/// The files `branch` changed after `at`, the commit its review was approved at, anywhere in the
/// repository, and that nobody has approved: not the review's own page, nor a page the approval
/// signed and nothing else changed. What came with a merge of `into` is not the branch's.
fn since_approval(
    home: &Vault,
    page: &Page,
    (at, branch, into): (&str, &str, &str),
) -> Res<Vec<String>> {
    let range = format!("{at}..{branch}");
    let not_into = format!("^{into}");
    let args = [
        "log",
        "--cc",
        "--format=",
        "--name-only",
        "-z",
        &range,
        &not_into,
    ];
    let files = git(&home.root, &args)?;
    // as git names files here: from the top of the checkout
    let own = format!(
        "{}{}",
        show_prefix(&home.root)?,
        rel(&page.path, &home.root)
    );
    let signed = format!("in: {}", page.id().unwrap_or(""));
    // a page's frontmatter without its approval, its body, and whether this review signed it
    let read = |commit: &str, file: &str| {
        let text = git(&home.root, &["show", &format!("{commit}:{file}")]).unwrap_or_default();
        let (front, body) = split(&text);
        let mark = |l: &&str| l.starts_with("review:") || l.starts_with("approval:");
        let ours = front.lines().filter(mark).any(|l| l.contains(&signed));
        let rest: Vec<String> = front
            .lines()
            .filter(|l| !mark(l))
            .map(str::to_string)
            .collect();
        (ours, (rest, body.to_string()))
    };
    let only_signed = |file: &str| {
        let ((_, before), (ours, after)) = (read(at, file), read(branch, file));
        ours && before == after
    };
    let files: std::collections::BTreeSet<&str> = files
        .split(['\0', '\n'])
        .filter(|f| !f.is_empty())
        .collect();
    let unseen = files.into_iter().filter(|f| *f != own && !only_signed(f));
    Ok(unseen.map(str::to_string).collect())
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
    let mut again = ";".to_string();
    if status != "approved" {
        held.push(format!("the review is {status}, not approved"));
    }
    if !unsettled.is_empty() {
        held.push(format!("threads {} are not resolved", unsettled.join(", ")));
    }
    if status == "approved" {
        match approved_at(&page) {
            Some(at) if rev(&home.root, at).is_err() => {
                held.push(format!("{at}, where it was approved, is not a commit here"));
                again = format!("; `yajna review update {id}` and approve it as it is, or");
            }
            Some(at) => {
                let new = since_approval(&home, &page, (at, &branch, &into))?;
                if let Some(first) = new.first() {
                    let more = match new.len() {
                        1 => String::new(),
                        n => format!(" and {} more", crate::vault::plural(n - 1, "file")),
                    };
                    held.push(format!(
                        "{first}{more} changed after it was approved at {at}"
                    ));
                    again = format!("; `yajna review update {id}` and approve what came since, or");
                }
            }
            None => crate::out::note(format!(
                "{id}'s approval does not name the commit it was given at, so what came after it is not known"
            )),
        }
    }
    if !held.is_empty() && !force {
        return Err(format!(
            "{id}: {}{again} --force merges anyway and says so in the page",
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
