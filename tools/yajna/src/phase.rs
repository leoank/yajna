//! A project's phases as pages (ADR-0034). A `PHS` page holds the phase's goal, its own
//! *Progress* checklist and notes, `status`, and the commits it ran between (`since`,
//! `until`), which bound a review of it; the project page's *Progress* lists each phase on
//! one line, ticked when it is done. `phase migrate` turns the checklist a project kept
//! before into phase pages.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::cli::PhaseAction;
use crate::frontmatter::{edit_frontmatter, set_field};
use crate::git::{git, is_ancestor, rev, short};
use crate::history::History;
use crate::review::page::{all_reviews, section_end, strings, target_of};
use crate::review::resolve::open;
use crate::review::update::{one_line, update};
use crate::tui::Prompter;
use crate::vault::{rel, Page, Res, Vault};

/// `Phase 1e designed: …` -> `Phase 1e designed`: a short label before the first colon.
static LABEL_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^([^:`\[\]()]{1,40}?):\s").unwrap());

/// What a label says about the phase rather than naming it: `Phase 1c step 2` is `Phase 1c`.
static QUALIFIER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\s+(designed|verified|later|step \d+)$").unwrap());

pub fn run(vault: &Vault, action: &PhaseAction, p: &mut dyn Prompter) -> Res<i32> {
    match action {
        PhaseAction::Start { target, item, at } => {
            let page = vault.find(&vault.canonical_id(target))?;
            match page.field("type") {
                Some("phase") if item.is_empty() => start(vault, &page, at.as_deref()),
                Some("phase") => Err("a phase page takes no item words".to_string()),
                Some("project") if at.is_some() => {
                    Err("--at applies to a phase page; migrate the project first".to_string())
                }
                Some("project") => crate::phase::start_item(vault, target, item),
                _ => Err(format!("{target} is not a phase or a project")),
            }
        }
        PhaseAction::Done { phase, at } => {
            let id =
                crate::complete::given_or_picked(vault, phase.as_deref(), &["phase"], "phase", p)?;
            done(vault, &id, at.as_deref())
        }
        PhaseAction::Claim { phase, commits } => claim(vault, phase, commits),
        PhaseAction::Log { phase, json } => log(vault, phase, *json),
        PhaseAction::Migrate { project, dry_run } => {
            let project = match project {
                Some(p) => vault.canonical_id(p),
                None if vault.is_project() => vault.single_project()?,
                None => return Err("which project? yajna phase migrate PRJ-xxxx".to_string()),
            };
            migrate(vault, &project, *dry_run)
        }
    }
}

fn phase_page(page: &Page) -> Res<String> {
    let id = page.id().unwrap_or("").to_string();
    if page.field("type") != Some("phase") {
        return Err(format!("{id} is not a phase"));
    }
    Ok(id)
}

fn write_fields(page: &Page, fields: &[(&str, &str)]) -> Res<()> {
    let text = crate::vault::read_text(&page.path).map_err(|e| e.to_string())?;
    let text = edit_frontmatter(&text, |fm| {
        for (k, v) in fields {
            set_field(fm, k, v);
        }
    });
    fs::write(&page.path, text).map_err(|e| e.to_string())
}

fn start(vault: &Vault, page: &Page, at: Option<&str>) -> Res<i32> {
    let id = phase_page(page)?;
    let status = page.field("status").unwrap_or("");
    let finished = matches!(status, "done" | "abandoned");
    // an explicit --at corrects the commit of a phase started late, or never started
    // before it was closed; without it, starting again is a mistake
    if at.is_none() {
        if let Some(s) = page.field("since") {
            return Err(format!(
                "{id} started already, at {}; --at <commit> sets another start",
                short(s)
            ));
        }
        if finished {
            return Err(format!(
                "{id} is {status} already; --at <commit> records where it started, the commit before its work"
            ));
        }
    }
    let since = rev(&vault.root, at.unwrap_or("HEAD"))?;
    if finished {
        write_fields(page, &[("since", &since)])?;
        println!("{id} ({status}) started at {}", short(&since));
    } else {
        write_fields(page, &[("status", "active"), ("since", &since)])?;
        crate::out::note(format!("{id} active since {}", short(&since)));
        // the review it opens is the page it makes; without one, the page it changed
        if !follow_review(vault, &id) {
            println!("{}", rel(&page.path, &vault.root));
        }
    }
    Ok(0)
}

fn done(vault: &Vault, id: &str, at: Option<&str>) -> Res<i32> {
    let page = vault.find(&vault.canonical_id(id))?;
    let id = phase_page(&page)?;
    // an explicit --at moves the end of a phase closed before its last commit
    if page.field("status") == Some("done") && at.is_none() {
        return Err(format!(
            "{id} is done already, at {}; --at <commit> moves its end to its last commit",
            short(page.field("until").unwrap_or("?"))
        ));
    }
    let until = rev(&vault.root, at.unwrap_or("HEAD"))?;
    write_fields(&page, &[("status", "done"), ("until", &until)])?;
    println!("{id} done at {}", short(&until));
    let open = crate::phase::progress(&page.body)
        .iter()
        .filter(|i| !i.done)
        .count();
    if open > 0 {
        crate::out::note(format!(
            "{} on its Progress still open",
            crate::vault::plural(open, "item")
        ));
    }
    // tick its line on the project's Progress
    if let Some(project) = page.field("project") {
        let prj = vault.find(project)?;
        let text = crate::vault::read_text(&prj.path).map_err(|e| e.to_string())?;
        let link = format!("[[{id}");
        let mut ticked = false;
        let out: Vec<String> = text
            .lines()
            .map(|l| {
                if !ticked && l.contains(&link) {
                    if let Some(rest) = l.trim_start().strip_prefix("- [ ] ") {
                        ticked = true;
                        let indent = &l[..l.len() - l.trim_start().len()];
                        return format!("{indent}- [x] {rest}");
                    }
                }
                l.to_string()
            })
            .collect();
        if ticked {
            fs::write(&prj.path, out.join("\n") + "\n").map_err(|e| e.to_string())?;
            crate::out::note(format!("ticked on {}", rel(&prj.path, &vault.root)));
        } else if !text.contains(&link) {
            crate::out::note(format!(
                "{project}'s Progress does not list {id}; add `- [x] [[{id}]] <what it was>`"
            ));
        }
    }
    follow_review(vault, &id);
    Ok(0)
}

/// `phase claim PHS-… [<sha>…]`: the commits go into the page's `commits:` (ADR-0047), which
/// also makes a page without the field a phase whose work is its commits.
fn claim(vault: &Vault, id: &str, commits: &[String]) -> Res<i32> {
    let page = vault.find(&vault.canonical_id(id))?;
    let id = phase_page(&page)?;
    let root = &vault.root;
    let missing = page.meta.as_ref().and_then(|m| m.get("commits")).is_none();
    let mut listed: Vec<String> = page
        .meta
        .as_ref()
        .and_then(|m| m.get("commits"))
        .and_then(|a| a.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let file = rel(&page.path, root).to_string();
    let wanted = if commits.is_empty() {
        vec!["HEAD".to_string()]
    } else {
        commits.to_vec()
    };
    let mut added = Vec::new();
    for c in &wanted {
        let full = rev(root, c)?;
        let subject =
            crate::git::git(root, &["log", "-1", "--format=%s", &full]).unwrap_or_default();
        if listed
            .iter()
            .any(|l| full.starts_with(l.as_str()) || l.starts_with(&full))
        {
            crate::out::note(format!(
                "{} is {id}'s already: {}",
                short(&full),
                subject.trim()
            ));
            continue;
        }
        let changes_page = crate::git::git(
            root,
            &[
                "diff-tree",
                "--no-commit-id",
                "--name-only",
                "-r",
                &full,
                "--",
                &file,
            ],
        )
        .is_ok_and(|s| !s.trim().is_empty());
        if changes_page {
            crate::out::note(format!(
                "{} changes {id}'s page, so it is the phase's work already: {}",
                short(&full),
                subject.trim()
            ));
            continue;
        }
        println!("{} {}", short(&full), subject.trim());
        listed.push(full.clone());
        added.push(full);
    }
    if !added.is_empty() || missing {
        let text = crate::vault::read_text(&page.path).map_err(|e| e.to_string())?;
        let line = format!("commits: [{}]", listed.join(", "));
        let text = edit_frontmatter(&text, |fm| {
            match fm.iter().position(|l| l.starts_with("commits:")) {
                Some(i) => fm[i] = line,
                None => {
                    let at = fm
                        .iter()
                        .position(|l| l.starts_with("until:"))
                        .map_or(fm.len(), |i| i + 1);
                    fm.insert(at, line);
                }
            }
        });
        fs::write(&page.path, text).map_err(|e| e.to_string())?;
        crate::out::note(format!(
            "{id}: {} claimed",
            crate::vault::plural(added.len(), "commit")
        ));
        crate::out::next("commit the page, with the notes on them");
    }
    follow_review(vault, &id);
    Ok(0)
}

/// `phase log PHS-…`: the phase's commits, newest first, and why each is its.
fn log(vault: &Vault, id: &str, json: bool) -> Res<i32> {
    let page = vault.find(&vault.canonical_id(id))?;
    let id = phase_page(&page)?;
    let root = &vault.root;
    // `<sha>\t<short>\t<date>\t<subject>` of each commit git names for these arguments
    let commits = |args: &[&str]| -> Res<Vec<Vec<String>>> {
        let form = ["log", "--format=%H%x09%h%x09%ad%x09%s", "--date=short"];
        let said = git(root, &[&form[..], args].concat())?;
        let fields = |l: &str| l.splitn(4, '\t').map(str::to_string).collect();
        Ok(said.lines().map(fields).collect())
    };
    let row = |c: &[String], why: &str| {
        let line = format!("{} {} {}  ({why})", c[1], c[2], c[3]);
        let v = serde_json::json!({ "sha": c[0], "short": c[1], "date": c[2], "subject": c[3], "why": why });
        (v, line)
    };
    let mut rows = Vec::new();
    let Some(all) = phase_commits(root, &page) else {
        let since = page.field("since").ok_or_else(|| {
            format!("{id} has neither `commits:` nor `since`; yajna phase claim {id} <sha>… names its work")
        })?;
        let until = page.field("until").unwrap_or("HEAD");
        crate::out::note(format!(
            "{id} has no `commits:`: its work is {}..{} (yajna phase claim names commits instead)",
            short(since),
            short(until)
        ));
        for c in commits(&["--no-merges", &format!("{since}..{until}")])? {
            rows.push(row(&c, "range"));
        }
        crate::out::list(json, rows, "no commits");
        return Ok(0);
    };
    let claimed = crate::review::page::strings(&page, "commits");
    for sha in &all {
        let claimed = claimed.iter().any(|l| sha.starts_with(l.as_str()));
        for c in commits(&["-1", sha])? {
            rows.push(row(&c, if claimed { "claimed" } else { "page" }));
        }
    }
    let none = format!(
        "{id}: no commits yet; one that changes its page, or yajna phase claim {id} <sha>, is its work"
    );
    crate::out::list(json, rows, &none);
    Ok(0)
}

/// The phase's review follows it; whether one was opened for it. A failure is a warning: the
/// phase is recorded either way.
fn follow_review(vault: &Vault, id: &str) -> bool {
    follow_phase(vault, id).unwrap_or_else(|e| {
        crate::out::warn(format!("the phase's review: {e}"));
        false
    })
}

/// A top-level Progress item: its line, the wrapped lines that continue its text, and the
/// items nested under it with what continues them.
struct Entry {
    first: usize,
    last: usize,
    done: bool,
    /// the item's text, its continuation lines joined
    text: String,
    /// the nested lines, dedented to the first nested item
    nested: Vec<String>,
}

impl Entry {
    fn started(&self) -> bool {
        self.done
            || SINCE_RE.is_match(&self.text)
            || self
                .nested
                .iter()
                .any(|l| ITEM_RE.captures(l).is_some_and(|m| &m[1] != " "))
    }
}

/// The phase an item belongs to: its label without qualifiers, or None for an item without
/// one, which is a phase of its own.
fn label(text: &str) -> Option<String> {
    let mut l = LABEL_RE.captures(text)?[1].trim().to_string();
    while let Some(m) = QUALIFIER_RE.find(&l) {
        l = l[..m.start()].to_string();
    }
    Some(l)
}

/// A phase's title from an item's text: without `(since …)`, links and code marks, cut at a
/// word near 60 characters.
fn title_of(text: &str) -> String {
    let t = SINCE_RE.replace_all(text, "");
    let t = Regex::new(r"\[\[(?:[^\]|]*\|)?([^\]]*)\]\]")
        .unwrap()
        .replace_all(&t, "$1")
        .replace('`', "");
    let t = t.trim();
    if t.chars().count() <= 60 {
        return t.to_string();
    }
    let cut: String = t.chars().take(60).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a);
    format!("{}…", cut.trim_end_matches([',', ';', ':']))
}

fn entries_of(lines: &[&str], start: usize, end: usize) -> Vec<Entry> {
    let mut entries: Vec<Entry> = Vec::new();
    let mut indent: Option<usize> = None;
    for (i, line) in lines.iter().enumerate().take(end).skip(start + 1) {
        let top = !line.starts_with(char::is_whitespace);
        if top {
            indent = None;
            if let Some(m) = ITEM_RE.captures(line) {
                entries.push(Entry {
                    first: i,
                    last: i,
                    done: &m[1] != " ",
                    text: m[2].trim().to_string(),
                    nested: Vec::new(),
                });
            }
            continue;
        }
        let Some(e) = entries.last_mut().filter(|e| e.last + 1 == i) else {
            continue;
        };
        if line.trim().is_empty() {
            continue;
        }
        e.last = i;
        let lead = line.len() - line.trim_start().len();
        if indent.is_none() && ITEM_RE.is_match(line) {
            indent = Some(lead);
        }
        match indent {
            Some(n) => e.nested.push(line[n.min(lead)..].to_string()),
            None => {
                e.text.push(' ');
                e.text.push_str(line.trim());
            }
        }
    }
    entries
}

struct Group {
    title: String,
    entries: Vec<usize>,
}

fn migrate(vault: &Vault, project: &str, dry_run: bool) -> Res<i32> {
    let prj = vault.find(project)?;
    if prj.field("type") != Some("project") {
        return Err(format!("{project} is not a project"));
    }
    let text = crate::vault::read_text(&prj.path).map_err(|e| e.to_string())?;
    let lines: Vec<&str> = text.lines().collect();
    let Some(start) = lines.iter().position(|l| l.trim_end() == "## Progress") else {
        return Err(format!("{project} has no ## Progress section"));
    };
    let end = section_end(&lines, start);
    let entries = entries_of(&lines, start, end);
    // items already pointing at a phase page stay as they are
    let phs = Regex::new(r"\[\[(?:[a-z][a-z0-9_-]*/)?PHS-").unwrap();
    let todo: Vec<usize> = (0..entries.len())
        .filter(|&k| !phs.is_match(&entries[k].text))
        .collect();
    if todo.is_empty() {
        eprintln!("{project}: nothing to migrate");
        return Ok(0);
    }

    // items with the same label make one phase, named by the label; an item alone keeps
    // its text as the phase's title
    let mut groups: Vec<Group> = Vec::new();
    let mut by_label: HashMap<String, usize> = HashMap::new();
    for &k in &todo {
        let key = label(&entries[k].text).map(|l| l.to_lowercase());
        match key.as_ref().and_then(|l| by_label.get(l)) {
            Some(&g) => {
                groups[g].entries.push(k);
                groups[g].title = label(&entries[k].text).unwrap();
            }
            None => {
                if let Some(l) = key {
                    by_label.insert(l, groups.len());
                }
                groups.push(Group {
                    title: title_of(&entries[k].text),
                    entries: vec![k],
                });
            }
        }
    }

    let root = &vault.root;
    let file = rel(&prj.path, root).to_string();
    let mut made: Vec<(usize, String, bool, String)> = Vec::new(); // (first line, id, done, title)
    for g in &groups {
        let items: Vec<&Entry> = g.entries.iter().map(|&k| &entries[k]).collect();
        let all_done = items.iter().all(|e| e.done);
        let status = if all_done {
            "done"
        } else if items.iter().any(|e| e.started()) {
            "active"
        } else {
            "planned"
        };
        // `since`: the earliest `(since …)` among its items
        let mut since: Option<String> = None;
        for e in &items {
            if let Some(m) = SINCE_RE.captures(&e.text) {
                if let Ok(c) = rev(root, &m[1]) {
                    since = Some(match since {
                        Some(s) if is_ancestor(root, &s, &c) => s,
                        _ => c,
                    });
                }
            }
        }
        // its checklist: an item's nested items, else the item itself; the text of an item
        // with nested ones says what the phase is for
        let mut goal: Vec<String> = Vec::new();
        let mut checklist: Vec<String> = Vec::new();
        for e in &items {
            if e.nested.is_empty() {
                checklist.push(format!("- [{}] {}", if e.done { "x" } else { " " }, e.text));
            } else {
                goal.push(e.text.clone());
                checklist.extend(e.nested.iter().cloned());
            }
        }
        if dry_run {
            let since = since
                .as_deref()
                .map(|s| format!(", since {}", short(s)))
                .unwrap_or_default();
            println!("{} [{status}{since}]", g.title);
            for l in &goal {
                println!("  goal: {l}");
            }
            for l in &checklist {
                println!("  {l}");
            }
            continue;
        }
        // `until` of a done phase: the latest commit that ticked one of its items
        let mut until: Option<String> = None;
        if all_done {
            for e in &items {
                if let Ok(c) = tick_commit(root, &file, lines[e.first]) {
                    until = Some(match until {
                        Some(u) if is_ancestor(root, &c, &u) => u,
                        _ => c,
                    });
                }
            }
        }
        let path = crate::new::create(
            vault,
            "phase",
            Some(&g.title),
            Some(project),
            None,
            None,
            false,
            None,
            None,
        )?;
        let page = vault.read(&path)?;
        let id = page.id().unwrap_or("").to_string();
        let mut fields: Vec<(&str, &str)> = vec![("status", status)];
        if let Some(s) = &since {
            fields.push(("since", s));
        }
        if let Some(u) = &until {
            fields.push(("until", u));
        }
        write_fields(&page, &fields)?;
        // its past work never changed its page: a migrated phase is its since..until until
        // `phase claim` names its commits (ADR-0047)
        let body = crate::vault::read_text(&path).map_err(|e| e.to_string())?;
        let body = edit_frontmatter(&body, |fm| fm.retain(|l| !l.starts_with("commits:")));
        let mut body = body.replacen(
            "\n## Notes\n",
            &format!(
                "{}\n\n## Notes\nMigrated from {project}'s Progress by `yajna phase migrate`.\n",
                checklist.join("\n")
            ),
            1,
        );
        if !goal.is_empty() {
            body = body.replacen("## Goal\n", &format!("## Goal\n{}\n", goal.join("\n\n")), 1);
        }
        fs::write(&path, body).map_err(|e| e.to_string())?;
        made.push((items[0].first, id, all_done, g.title.clone()));
        println!("{} {} [{status}]", rel(&path, root), g.title);
    }
    if dry_run {
        crate::out::note(format!(
            "{} from {}; run again without --dry-run to write them",
            crate::vault::plural(groups.len(), "phase"),
            crate::vault::plural(todo.len(), "item")
        ));
        return Ok(0);
    }

    // Progress as it was, each phase's line where its first item was and the items gone
    // (this also drops the lines `create` appended for them)
    let migrated: Vec<(usize, usize)> = todo
        .iter()
        .map(|&k| (entries[k].first, entries[k].last))
        .collect();
    let mut out: Vec<String> = lines[..=start].iter().map(|l| l.to_string()).collect();
    for (i, line) in lines.iter().enumerate().take(end).skip(start + 1) {
        if let Some((_, id, done, title)) = made.iter().find(|m| m.0 == i) {
            out.push(format!(
                "- [{}] [[{id}]] {title}",
                if *done { "x" } else { " " }
            ));
        } else if !migrated.iter().any(|&(a, b)| a <= i && i <= b) {
            out.push(line.to_string());
        }
    }
    out.extend(lines[end..].iter().map(|l| l.to_string()));
    fs::write(&prj.path, out.join("\n") + "\n").map_err(|e| e.to_string())?;
    println!(
        "{}: Progress lists {}",
        rel(&prj.path, root),
        crate::vault::plural(made.len(), "phase")
    );
    Ok(0)
}

pub(crate) static ITEM_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^\s*- \[([ xX])\] (.*)$").unwrap());

pub(crate) static PHS_LINK_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\[\[((?:[a-z][a-z0-9_-]*/)?PHS-[0-9a-z-]+)(?:\|[^\]]*)?\]\]").unwrap()
});

pub(crate) static SINCE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s*\(since ([0-9a-f]{7,40})\)").unwrap());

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

/// After `phase start` or `phase done`: the phase's open review moves to where the phase
/// is now; an agent with none opens it, so work in a phase goes under one review
/// (ADR-0046). A human opens one with `review open PHS-…` when they want it. Whether one was
/// opened.
pub(crate) fn follow_phase(vault: &Vault, phase: &str) -> Res<bool> {
    let existing = all_reviews(vault).into_iter().find(|(_, p)| {
        target_of(p) == ("phase".to_string(), phase.to_string())
            && matches!(p.field("status"), Some("open" | "changes_requested"))
    });
    match existing {
        Some((_, p)) => update(vault, p.id().unwrap_or(""), None).map(|_| false),
        None if vault.default_author().starts_with("agent:") => {
            open(vault, phase, None, "main", &[], None, None, &[]).map(|_| true)
        }
        None => Ok(false),
    }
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
pub(crate) fn full_id(h: &History, name: &str) -> Option<String> {
    if name.len() == 40 && name.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Some(name.to_ascii_lowercase());
    }
    h.resolve(&[name]).pop().flatten()
}

/// The phase page a review reviews by its commits, when it is one.
pub(crate) fn set_phase(home: &Vault, page: &Page) -> Option<Page> {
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

#[cfg(test)]
mod tests {
    use super::*;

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
