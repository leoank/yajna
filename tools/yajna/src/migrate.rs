//! `yajna migrate-lines` (ADR-0056): the one line a project page gives each of its
//! experiments, and an experiment page each of its runs, moved into the child's own
//! `asks:` and `found:`, as an ordinary change to commit.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use crate::frontmatter::{edit_frontmatter, line_of, set_field};
use crate::sections::said_under;
use crate::vault::{read_text, rel, Page, Res, Vault};

/// The placeholder `yajna new run` used to list a run with: nothing to move.
const PLACEHOLDER: &str = "run, not yet described";

/// `- [[ID]] line` on a line of its own: (ID, line).
fn listed(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim_start().strip_prefix("- [[")?;
    let (id, after) = rest.split_once("]]")?;
    let id = id.split('|').next()?.trim();
    Some((id, after.trim()))
}

/// A line as the two fields: what it asks before the first `; `, what came of it after.
fn split(line: &str) -> (String, Option<String>) {
    match line.split_once("; ") {
        Some((a, f)) => (
            a.trim().to_string(),
            Some(f.trim().to_string()).filter(|f| !f.is_empty()),
        ),
        None => (line.trim().to_string(), None),
    }
}

fn has_line(page: &Page) -> bool {
    ["asks", "found"]
        .iter()
        .any(|k| page.field(k).is_some_and(|v| !v.trim().is_empty()))
}

pub fn cmd_migrate_lines(vault: &Vault, dry_run: bool) -> Res<i32> {
    let pages = vault.pages()?;
    let by_id: BTreeMap<&str, &Page> = pages.iter().filter_map(|p| Some((p.id()?, p))).collect();
    // child path -> (asks, found); parent path -> its text without the moved lines
    let mut fields: Vec<(PathBuf, Option<String>, Option<String>)> = Vec::new();
    let mut parents: Vec<(PathBuf, String, usize)> = Vec::new();
    // a child listed twice keeps the first line given it
    let mut given: std::collections::BTreeSet<PathBuf> = Default::default();
    for parent in &pages {
        let (section, prefix, key) = match parent.field("type") {
            Some("project") => ("Experiments", "EXP-", "project"),
            Some("experiment") => ("Runs", "RUN-", "experiment"),
            _ => continue,
        };
        let Some(pid) = parent.id() else { continue };
        let text =
            read_text(&parent.path).map_err(|e| format!("{}: {e}", parent.path.display()))?;
        let within = said_under(&text, section).into_iter().map(|(i, _)| i);
        let within: std::collections::BTreeSet<usize> = within.collect();
        let mut kept: Vec<&str> = Vec::new();
        let mut moved = 0;
        for (i, line) in text.lines().enumerate() {
            let here = within.contains(&i);
            let child = listed(line).filter(|(id, _)| here && id.starts_with(prefix));
            let child = child.and_then(|(id, l)| Some((by_id.get(id)?, l)));
            match child {
                // a child of this page without a line of its own: the line moves
                Some((c, l)) if c.field(key) == Some(pid) && !has_line(c) => {
                    if !l.ends_with(PLACEHOLDER) && !l.is_empty() && given.insert(c.path.clone()) {
                        let (asks, found) = split(l);
                        // a concluded experiment's line with no `; ` says what came of it:
                        // its question is its title, and validate asks it for `found:`
                        let concluded = c.field("status") == Some("concluded");
                        let (asks, found) = match found {
                            None if concluded => (None, Some(asks)),
                            found => (Some(asks), found),
                        };
                        fields.push((c.path.clone(), asks, found));
                    }
                    moved += 1;
                }
                _ => kept.push(line),
            }
        }
        if moved > 0 {
            let mut out = kept.join("\n");
            out.push('\n');
            // the old template's instruction says where the list comes from now
            let out = out
                .replace(
                    "One line per experiment after its link, what it asks and what came of it; `yajna validate`\nrejects a bare link here. Newest last.",
                    "Listed from each experiment's `asks:` and `found:` (ADR-0056).",
                )
                .replace(
                    "One line per run after its link, what was tried and what it showed; `yajna validate`\nrejects a bare link here. Metric runs also land in results.tsv.",
                    "Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in\nresults.tsv.",
                );
            parents.push((parent.path.clone(), out, moved));
        }
    }
    if fields.is_empty() && parents.is_empty() {
        eprintln!("no lines to move");
    }
    for (path, asks, found) in &fields {
        let said: Vec<String> = [("asks", asks), ("found", found)]
            .iter()
            .filter_map(|(k, v)| v.as_ref().map(|v| format!("{k} {v:?}")))
            .collect();
        println!("{}: {}", rel(path, &vault.root), said.join(", "));
    }
    for (path, _, n) in &parents {
        println!(
            "{}: {} moved out",
            rel(path, &vault.root),
            crate::vault::plural(*n, "line")
        );
    }
    if dry_run {
        return Ok(0);
    }
    // a page can be both: an experiment that lists runs and is listed on its project
    let mut texts: BTreeMap<PathBuf, String> = parents
        .iter()
        .map(|(p, t, _)| (p.clone(), t.clone()))
        .collect();
    for (path, asks, found) in &fields {
        let text = match texts.get(path) {
            Some(t) => t.clone(),
            None => read_text(path).map_err(|e| format!("{}: {e}", path.display()))?,
        };
        let text = edit_frontmatter(&text, |fm| {
            if let Some(a) = asks {
                set_field(fm, "asks", a);
            }
            match found {
                Some(f) => set_field(fm, "found", f),
                None if line_of(fm, "found").is_none() => fm.push("found: null".to_string()),
                None => {}
            }
        });
        texts.insert(path.clone(), text);
    }
    for (path, text) in &texts {
        fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    println!(
        "{} moved into {}",
        crate::vault::plural(parents.iter().map(|p| p.2).sum::<usize>(), "line"),
        crate::vault::plural(fields.len(), "page")
    );
    Ok(0)
}
