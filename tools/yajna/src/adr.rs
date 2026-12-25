//! Decision records an agent proposed, waiting for a human to accept or reject them: `docs/decisions/`
//! at the root of a project repo, and each code project's `<code>/docs/decisions/` in a lab.
//! An ADR is not a page; its `Status:` line and its row in the directory's README say where
//! it stands, and accepting or rejecting it rewrites both.

use std::fs;
use std::path::{Path, PathBuf};

use crate::vault::{date_of, rel, At, Res, Vault};

/// A proposed decision record.
pub struct Adr {
    /// relative to the notebook's root
    pub path: String,
    /// `ADR-0007`
    pub number: String,
    pub title: String,
    pub project: Option<String>,
    pub date: Option<String>,
}

/// Every decisions directory of the notebook, with the project it belongs to.
fn decision_dirs(vault: &Vault) -> Vec<(Option<String>, PathBuf)> {
    let mut out = Vec::new();
    let root_dir = vault.root.join("docs/decisions");
    let single = vault
        .is_project()
        .then(|| vault.single_project().ok())
        .flatten();
    if root_dir.is_dir() {
        out.push((single.clone(), root_dir.clone()));
    }
    // the projects with code of their own, from the index (ADR-0052), not every page
    let projects: Vec<(Option<String>, Option<String>)> =
        match crate::index::Index::open(vault, false) {
            Ok(ix) => ix
                .entities("WHERE type = 'project'", &[])
                .into_iter()
                .map(|e| {
                    (
                        Some(e.id),
                        e.meta
                            .get("code")
                            .and_then(|c| c.as_str())
                            .map(str::to_string),
                    )
                })
                .collect(),
            Err(_) => vault
                .pages()
                .unwrap_or_default()
                .iter()
                .filter(|p| p.field("type") == Some("project"))
                .map(|p| {
                    (
                        p.id().map(str::to_string),
                        p.field("code").map(str::to_string),
                    )
                })
                .collect(),
        };
    for (id, code) in projects {
        let Some(code) = code.filter(|c| !c.contains(':')) else {
            continue;
        };
        let dir = vault.root.join(code).join("docs/decisions");
        if dir.is_dir() && !out.iter().any(|(_, d)| d == &dir) {
            out.push((id, dir));
        }
    }
    out
}

/// Each record by its number, `ADR-0007`, and its file from the notebook's root; the first of a number
/// that several projects have.
pub(crate) fn files(vault: &Vault) -> std::collections::BTreeMap<String, String> {
    let mut out = std::collections::BTreeMap::new();
    for (_, dir) in decision_dirs(vault) {
        let entries = fs::read_dir(&dir).into_iter().flatten().flatten();
        for path in entries.map(|e| e.path()).filter(|p| is_adr(p)) {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if let Some(number) = name.get(..8) {
                let file = rel(&path, &vault.root).to_string();
                out.entry(number.to_string()).or_insert(file);
            }
        }
    }
    out
}

/// The value of an ADR's first `Status:` line.
fn status_of(text: &str) -> Option<&str> {
    text.lines()
        .find_map(|l| l.strip_prefix("Status:"))
        .map(str::trim)
}

fn is_adr(path: &Path) -> bool {
    path.file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.starts_with("ADR-") && n.ends_with(".md"))
}

/// The rows of a decision index that link a record: its file, and what its *Status* column
/// says (the last column where none is called that).
fn rows(index: &str) -> Vec<(String, String)> {
    let cells = |l: &str| -> Vec<String> {
        // a `\|` in a cell is text
        let l = l.trim().replace("\\|", "\u{0}");
        let l = l.trim_start_matches('|').trim_end_matches('|');
        l.split('|')
            .map(|c| c.trim().replace('\u{0}', "|"))
            .collect()
    };
    let mut status = None;
    let mut out = Vec::new();
    for line in index.lines().filter(|l| l.trim_start().starts_with('|')) {
        let row = cells(line);
        if let Some(i) = row.iter().position(|c| plain(c) == "status") {
            status = Some(i);
            continue;
        }
        let file = line.split("](").skip(1).find_map(|l| {
            let to = l.split([')', '#']).next()?;
            let name = to.rsplit('/').next()?;
            is_adr(Path::new(name)).then(|| name.to_string())
        });
        let said = status.and_then(|i| row.get(i)).or(row.last());
        if let (Some(file), Some(said)) = (file, said) {
            out.push((file, said.clone()));
        }
    }
    out
}

/// A cell or a status as it reads, without emphasis, in lower case.
fn plain(s: &str) -> String {
    s.replace(['*', '`', '_'], "").trim().to_lowercase()
}

/// The first word of a status: `accepted` of `accepted (ank, 2026-12-22)`.
fn standing(status: &str) -> String {
    plain(status)
        .chars()
        .take_while(|c| c.is_alphanumeric())
        .collect()
}

/// Where the records and their index disagree: a record with no row, or whose row starts
/// with another status, and a row whose record is gone. What a row says after its first
/// word (what amended the record, since an accepted record is not edited) is free, and a
/// record that states no status is only asked for its row.
pub fn problems(vault: &Vault) -> Vec<String> {
    let mut out = Vec::new();
    for (_, dir) in decision_dirs(vault) {
        let at = rel(&dir, &vault.root).to_string();
        let mut files: Vec<PathBuf> = fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.path())
                    .filter(|p| is_adr(p))
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        let rows = rows(&fs::read_to_string(dir.join("README.md")).unwrap_or_default());
        for f in &files {
            let name = f.file_name().unwrap_or_default().to_string_lossy();
            let Some((_, row)) = rows.iter().find(|(n, _)| *n == name) else {
                out.push(format!("{at}/{name}: no row in {at}/README.md"));
                continue;
            };
            let text = fs::read_to_string(f).unwrap_or_default();
            let status = text.lines().find_map(|l| {
                let (key, status) = l.trim_start_matches(['-', ' ', '*', '_']).split_once(':')?;
                (key == "Status").then(|| status.trim_start_matches('*').trim())
            });
            if status.is_some_and(|s| standing(s) != standing(row)) {
                let status = status.unwrap_or_default();
                out.push(format!(
                    "{at}/{name}: its status is {status:?}, its row in README.md says {row:?}"
                ));
            }
        }
        for (name, _) in &rows {
            if !dir.join(name).is_file() {
                out.push(format!(
                    "{at}/README.md: a row for {name}, which does not exist"
                ));
            }
        }
    }
    out
}

/// The decision records whose status is `proposed`, oldest directory first.
pub fn proposed(vault: &Vault) -> Vec<Adr> {
    let mut out = Vec::new();
    for (project, dir) in decision_dirs(vault) {
        let mut files: Vec<PathBuf> = fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .map(|e| e.path())
                    .filter(|p| is_adr(p))
                    .collect()
            })
            .unwrap_or_default();
        files.sort();
        for f in files {
            let Ok(text) = fs::read_to_string(&f) else {
                continue;
            };
            if status_of(&text) != Some("proposed") {
                continue;
            }
            let name = f
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let number = name.get(..8).unwrap_or(&name).to_string();
            let title = text
                .lines()
                .find_map(|l| l.strip_prefix("# "))
                .map(|t| {
                    t.split_once(": ")
                        .map_or(t, |(_, rest)| rest)
                        .trim()
                        .to_string()
                })
                .unwrap_or_default();
            let date = text
                .lines()
                .find_map(|l| l.strip_prefix("Date:"))
                .map(|d| d.trim().to_string());
            out.push(Adr {
                path: rel(&f, &vault.root).to_string(),
                number,
                title,
                project: project.clone(),
                date,
            });
        }
    }
    out
}

/// A person's answer to a proposed decision.
pub enum Answer<'a> {
    Accept,
    /// and why not, which the record keeps
    Reject(&'a str),
}

/// Accept or reject a proposed decision: its `Status:` line becomes `accepted (<author>, <date>)` or
/// `rejected (…)` with a `Rejected because:` line under it, and its row in the directory's README the same
/// word. A human only.
pub fn settle(vault: &Vault, path: &str, author: &str, answer: Answer) -> Res<String> {
    let (word, does, why) = match answer {
        Answer::Accept => ("accepted", "accepts", None),
        Answer::Reject(why) => ("rejected", "rejects", Some(why)),
    };
    if author.starts_with("agent:") {
        return Err(format!("{author}: only a human {does} a decision"));
    }
    let why = why.map(|w| w.split_whitespace().collect::<Vec<_>>().join(" "));
    if why.as_deref() == Some("") {
        return Err(crate::out::usage(
            "say why it is rejected: the record keeps the reason, so that it is not proposed again",
        ));
    }
    let file = vault.root.join(path);
    let known = decision_dirs(vault)
        .into_iter()
        .any(|(_, d)| file.parent().is_some_and(|p| p == d));
    if !known || !is_adr(&file) {
        return Err(format!(
            "{path}: not a decision record (docs/decisions/ADR-*.md of this notebook or one of its code projects)"
        ));
    }
    let text = fs::read_to_string(&file).map_err(|e| format!("{path}: {e}"))?;
    match status_of(&text) {
        Some("proposed") => {}
        Some(s) => return Err(format!("{path} is not proposed: Status: {s}")),
        None => return Err(format!("{path} has no Status: line")),
    }
    let date = date_of(&vault.now());
    let mut status = format!("Status: {word} ({author}, {date})");
    if let Some(why) = &why {
        status.push_str(&format!("\nRejected because: {why}"));
    }
    let mut done = false;
    let new: Vec<String> = text
        .lines()
        .map(|l| {
            if !done && l.starts_with("Status:") {
                done = true;
                status.clone()
            } else {
                l.to_string()
            }
        })
        .collect();
    fs::write(&file, new.join("\n") + "\n").at(&file)?;
    // its row in the index, `| … | proposed |`; what the row says after that word stays
    let name = file
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let readme = file.with_file_name("README.md");
    let mut indexed = false;
    if let Ok(index) = fs::read_to_string(&readme) {
        let rows: Vec<String> = index
            .lines()
            .map(|l| {
                let row = l.trim_end();
                match row
                    .rfind("| proposed")
                    .filter(|_| l.contains(&format!("({name})")))
                {
                    Some(at) if row[at + 1..].matches('|').count() == 1 => {
                        indexed = true;
                        format!("{}| {word}{}", &row[..at], &row[at + "| proposed".len()..])
                    }
                    _ => l.to_string(),
                }
            })
            .collect();
        if indexed {
            fs::write(&readme, rows.join("\n") + "\n").at(&readme)?;
        }
    }
    Ok(format!(
        "{path}: {word}{}",
        if indexed { ", and in its README" } else { "" }
    ))
}
