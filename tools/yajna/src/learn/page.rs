//! A lesson's page: where it is, its sections and its claims, read from the markdown and changed as text.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use regex::Regex;

use super::blocks::{hold, read, sound, Block, Held};
use super::stage::{stage, Stage};
use crate::frontmatter::split;
use crate::sections::{in_code, last_in, section};
use crate::vault::{read_text, At, Page, Res, Vault, AUTHOR_RE};

/// A lesson of this checkout: its page, and the directory of its ID beside it.
pub(crate) struct Lesson {
    pub id: String,
    pub path: PathBuf,
}

impl Lesson {
    pub fn find(vault: &Vault, id: &str) -> Res<Lesson> {
        Ok(Lesson::of(&vault.find_a("lesson", id)?))
    }

    pub fn of(page: &Page) -> Lesson {
        Lesson {
            id: page.id().unwrap_or_default().to_string(),
            path: page.path.clone(),
        }
    }

    pub fn blocks_file(&self) -> PathBuf {
        self.path.with_file_name(&self.id).join("blocks.jsonl")
    }

    pub fn blocks(&self) -> Res<Vec<Block>> {
        let path = self.blocks_file();
        sound(&path, read(&path)?)
    }

    /// The blocks that can be read, for showing where a lesson stands.
    pub fn readable(&self) -> Res<Vec<Block>> {
        Ok(read(&self.blocks_file())?.0)
    }

    /// The lesson's lock: whoever writes a block or the page holds it.
    pub fn hold(&self) -> Res<Held> {
        hold(&self.blocks_file())
    }

    pub fn page(&self, vault: &Vault) -> Res<Page> {
        vault.read(&self.path)
    }
}

pub(crate) fn stage_of(page: &Page, blocks: &[Block]) -> Stage {
    let status = page.field("status").unwrap_or("waiting");
    stage(status, parent(page).is_some(), blocks)
}

/// The lesson a tangent went off from; none for a lesson (ADR-0065).
pub(crate) fn parent(page: &Page) -> Option<&str> {
    page.field("parent")
        .filter(|_| page.field("kind") == Some("tangent"))
}

/// The number of the block a tangent went off from.
pub(crate) fn went_off(page: &Page) -> Option<u64> {
    page.field("from")?.strip_prefix('B')?.parse().ok()
}

/// The tangents of a lesson, the oldest first.
pub(crate) fn tangents(vault: &Vault, id: &str) -> Vec<Page> {
    let mut out = pages(vault);
    out.retain(|p| parent(p) == Some(id));
    out
}

/// The directories lessons are in: the notebook's, and in a lab each project's.
fn dirs(vault: &Vault) -> Vec<PathBuf> {
    let mut out = vec![vault.notes.join("lessons")];
    if !vault.is_project() {
        let projects = fs::read_dir(vault.notes.join("projects"));
        let projects = projects.into_iter().flatten().flatten();
        out.extend(projects.map(|e| e.path().join("lessons")));
    }
    out
}

/// Every lesson's page in this checkout, read from the lessons' directories alone.
pub(crate) fn pages(vault: &Vault) -> Vec<Page> {
    let files = dirs(vault).into_iter().filter_map(|d| fs::read_dir(d).ok());
    let mut paths: Vec<PathBuf> = files.flatten().flatten().map(|e| e.path()).collect();
    paths.retain(|p| p.extension().is_some_and(|x| x == "md"));
    paths.sort();
    let pages = paths.iter().filter_map(|p| vault.read(p).ok());
    pages
        .filter(|p| p.field("type") == Some("lesson") && p.id().is_some())
        .collect()
}

/// `text` as it may stand under a `##` heading of the page: its own first two levels one below, and a
/// code block it leaves open closed, which would else take the next sections in.
pub(crate) fn nested(text: &str) -> String {
    let mut lines: Vec<&str> = text.trim().lines().collect();
    let mut open: Option<&str> = None;
    for line in &lines {
        let line = line.trim();
        let mark = &line[..line.len() - line.trim_start_matches(['`', '~']).len()];
        match open {
            None if mark.len() >= 3 && !line[mark.len()..].contains('`') => open = Some(mark),
            Some(fence) if line == mark && mark.starts_with(fence) => open = None,
            _ => {}
        }
    }
    lines.extend(open);
    let code = in_code(&lines);
    let line = |(l, code): (&&str, bool)| match l.trim_start_matches('#') {
        rest if !code
            && rest.starts_with(' ')
            && l.len() - rest.len() < 3
            && l.starts_with('#') =>
        {
            format!("###{rest}")
        }
        _ => l.to_string(),
    };
    let lines: Vec<String> = lines.iter().zip(code).map(line).collect();
    lines.join("\n")
}

/// Change the lines of the page's body, its frontmatter as it is.
fn edit_body(path: &Path, edit: impl FnOnce(&mut Vec<String>)) -> Res<()> {
    let text = read_text(path).at(path)?;
    let (head, body) = split(&text);
    let mut lines: Vec<String> = body.lines().map(str::to_string).collect();
    edit(&mut lines);
    fs::write(path, format!("{head}{}\n", lines.join("\n"))).at(path)
}

/// The range of lines of `## <name>`, the section added at the page's end when somebody took it out.
fn section_or_new(lines: &mut Vec<String>, name: &str) -> std::ops::Range<usize> {
    if section(lines, name).is_none() {
        lines.extend([String::new(), format!("## {name}")]);
    }
    section(lines, name).unwrap_or(lines.len()..lines.len())
}

/// Put `text` under `## <name>`, for what was there.
pub(crate) fn set_section(path: &Path, name: &str, text: &str) -> Res<()> {
    edit_body(path, |lines| {
        let at = section_or_new(lines, name);
        let last = at.end == lines.len();
        let mut new: Vec<String> = nested(text).lines().map(str::to_string).collect();
        if !last {
            new.push(String::new());
        }
        lines.splice(at.start + 1..at.end, new);
    })
}

/// Add `text` as the last paragraph under `## <name>`.
pub(crate) fn add_paragraph(path: &Path, name: &str, text: &str) -> Res<()> {
    edit_body(path, |lines| {
        let at = section_or_new(lines, name);
        let end = last_in(lines, &at);
        let new = nested(text);
        let blank = (end > at.start + 1).then(String::new);
        lines.splice(
            end..end,
            blank.into_iter().chain(new.lines().map(str::to_string)),
        );
    })
}

// --- claims ----------------------------------------------------------------------------

/// Where the repository says a claim: lines of a file or a whole file, at a commit, or a page.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Anchor {
    File {
        path: String,
        lines: Option<String>,
        commit: String,
    },
    Page(String),
}

static FILE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+?)(?::(\d+(?:-\d+)?))? @ ([0-9a-f]{7,40}|work)$").unwrap());
static PAGE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\[\[([^\]|]+)\]\]$").unwrap());

impl Anchor {
    pub fn parse(s: &str) -> Option<Anchor> {
        if let Some(m) = PAGE_RE.captures(s) {
            return Some(Anchor::Page(m[1].to_string()));
        }
        FILE_RE.captures(s).map(|m| Anchor::File {
            path: m[1].to_string(),
            lines: m.get(2).map(|l| l.as_str().to_string()),
            commit: m[3].to_string(),
        })
    }
}

impl std::fmt::Display for Anchor {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Anchor::Page(id) => write!(f, "[[{id}]]"),
            Anchor::File {
                path,
                lines: Some(l),
                commit,
            } => write!(f, "{path}:{l} @ {commit}"),
            Anchor::File { path, commit, .. } => write!(f, "{path} @ {commit}"),
        }
    }
}

/// A claim as the page has it: `- C1 <statement>`, or `- C1 also`, with its lines under it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Claim {
    /// `C1`
    pub id: String,
    /// more about a claim somebody else recorded; it has no statement
    pub also: bool,
    pub statement: String,
    pub rests_on: Vec<String>,
    pub same_as: Vec<String>,
    pub at: Vec<Anchor>,
    /// the block that taught it
    pub from: Option<u64>,
    pub by: String,
}

impl Claim {
    /// The claim as lines of the page.
    pub fn lines(&self) -> Vec<String> {
        let said = if self.also { "also" } else { &self.statement };
        let mut out = vec![format!("- {} {said}", self.id)];
        let at: Vec<String> = self.at.iter().map(Anchor::to_string).collect();
        let from = self.from.map(|n| format!("B{n}")).unwrap_or_default();
        for (key, value) in [
            ("rests on", self.rests_on.join(", ")),
            ("same as", self.same_as.join(", ")),
            ("at", at.join(", ")),
            ("from", from),
            ("by", self.by.clone()),
        ] {
            if !value.is_empty() {
                out.push(format!("  - {key}: {value}"));
            }
        }
        out
    }
}

/// The places of an `at:` line, each ended by its commit or a link's brackets: a path may hold a comma.
fn places(said: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut begun = String::new();
    for part in said.split(", ") {
        if !begun.is_empty() {
            begun.push_str(", ");
        }
        begun.push_str(part);
        if Anchor::parse(begun.trim()).is_some() {
            out.push(std::mem::take(&mut begun).trim().to_string());
        }
    }
    if !begun.trim().is_empty() {
        out.push(begun.trim().to_string());
    }
    out
}

/// The claims under *Claims* of a page's body, and what is wrong with the lines there.
pub(crate) fn claims(body: &str) -> (Vec<Claim>, Vec<String>) {
    static CLAIM_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^- (C\d+) (.+)$").unwrap());
    static LINE_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^\s+- (rests on|same as|at|from|by): (.+)$").unwrap());
    static REF_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(LSN-\d{8}-[0-9a-z]{4}(?:[0-9a-z]{2})?#)?C\d+$").unwrap());
    let (mut out, mut wrong): (Vec<Claim>, Vec<String>) = Default::default();
    for (_, line) in crate::sections::said_under(body, "Claims") {
        let line = line.trim_end();
        if line.is_empty() {
            continue;
        }
        if let Some(m) = CLAIM_RE.captures(line) {
            let (id, said) = (m[1].to_string(), m[2].trim().to_string());
            let also = said == "also";
            let first = out.iter().any(|c| c.id == id && !c.also);
            if first && !also {
                wrong.push(format!("{id} is the number of two claims"));
            } else if also && !first {
                wrong.push(format!("`{id} also` adds to a claim that is not above it"));
            }
            out.push(Claim {
                id,
                also,
                statement: if also { String::new() } else { said },
                ..Default::default()
            });
            continue;
        }
        let (Some(m), Some(c)) = (LINE_RE.captures(line), out.last_mut()) else {
            wrong.push(format!(
                "under Claims, `{line}` is neither `- C<n> <statement>` nor a line of one, `  - at: …`"
            ));
            continue;
        };
        let id = c.id.clone();
        let items: Vec<String> = if &m[1] == "at" {
            places(&m[2])
        } else {
            let items = m[2].split(", ").map(str::trim).filter(|i| !i.is_empty());
            items.map(str::to_string).collect()
        };
        let bad = |i: &str, form: &str| format!("{id}: `{i}` is not {form}");
        match &m[1] {
            key @ ("rests on" | "same as") => {
                let refs = items.iter().filter(|i| !REF_RE.is_match(i));
                wrong.extend(refs.map(|i| bad(i, "a claim, C1 or LSN-…#C1")));
                let near = items
                    .iter()
                    .filter(|i| key == "same as" && !i.contains('#'));
                wrong.extend(near.map(|i| bad(i, "a claim of another lesson, LSN-…#C1")));
                let to = if key == "rests on" {
                    &mut c.rests_on
                } else {
                    &mut c.same_as
                };
                to.extend(items);
            }
            "at" => {
                for i in items {
                    match Anchor::parse(&i) {
                        Some(a) => c.at.push(a),
                        None => wrong.push(bad(
                            &i,
                            "`path:from-to @ commit`, `path @ commit` or a page's link",
                        )),
                    }
                }
            }
            "from" => match m[2].trim().strip_prefix('B').and_then(|n| n.parse().ok()) {
                Some(n) => c.from = Some(n),
                None => wrong.push(bad(&m[2], "a block, B12")),
            },
            _ => {
                if !AUTHOR_RE.is_match(&m[2]) {
                    wrong.push(bad(&m[2], "an author handle"));
                }
                c.by = m[2].to_string();
            }
        }
    }
    (out, wrong)
}

/// Put a claim's lines last under *Claims*.
pub(crate) fn add_claim(path: &Path, claim: &Claim) -> Res<()> {
    edit_body(path, |lines| {
        let at = section_or_new(lines, "Claims");
        let end = last_in(lines, &at);
        lines.splice(end..end, claim.lines());
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn claims_are_read_as_they_are_written() {
        let text = "\n## Claims\n- C1 A phase's work is its commits.\n  - at: tools/a, b.rs:7-9 @ 7234d32, docs/x.md @ work, [[EXP-20261214-cqe8pw]]\n  - from: B17\n  - by: agent:claude\n- C2 A range cannot.\n  - rests on: C1, LSN-20261201-ab12cd#C4\n  - same as: LSN-20261130-zz91aa#C2\n  - by: agent:claude\n- C1 also\n  - rests on: LSN-20261201-ab12cd#C2\n  - by: agent:claude-extractor\n\n## Open\n";
        let (found, wrong) = claims(text);
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].at.len(), 3);
        assert!(found[2].also);
        let lines: Vec<String> = found.iter().flat_map(Claim::lines).collect();
        assert!(text.contains(&lines.join("\n")), "{lines:#?}");
    }

    #[test]
    fn a_claim_that_is_not_one_is_said() {
        for (lines, said) in [
            ("- C1 a\n- C1 b", "two claims"),
            ("- C1 also", "not above it"),
            ("a claim", "neither"),
            ("  - at: x.rs @ work", "neither"),
            ("- C1 a\n  - at: x.rs:3", "path:from-to"),
            ("- C1 a\n  - rests on: B2", "a claim, C1"),
            ("- C1 a\n  - same as: C2", "another lesson"),
            ("- C1 a\n  - from: 12", "a block"),
            ("- C1 a\n  - by: Ada L", "an author handle"),
        ] {
            let (_, wrong) = claims(&format!("## Claims\n{lines}\n"));
            assert!(
                wrong.len() == 1 && wrong[0].contains(said),
                "{lines}: {wrong:?}"
            );
        }
    }

    #[test]
    fn a_section_is_replaced_and_keeps_the_page_whole() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("p.md");
        fs::write(
            &p,
            "---\nid: x\n---\n\n## Goal\nWhy?\n\n## Plan\nold\n\n## Claims\n",
        )
        .unwrap();
        set_section(&p, "Plan", "# Mine\n## Two\n```\n# code\n```\n#tag").unwrap();
        assert_eq!(nested("a\n~~~~\n~~~\n## B"), "a\n~~~~\n~~~\n## B\n~~~~");
        assert_eq!(nested("```x``` is code\n# A"), "```x``` is code\n### A");
        add_paragraph(&p, "Goal", "So.").unwrap();
        set_section(&p, "Open", "- x").unwrap();
        assert_eq!(
            fs::read_to_string(&p).unwrap(),
            "---\nid: x\n---\n\n## Goal\nWhy?\n\nSo.\n\n## Plan\n### Mine\n### Two\n```\n# code\n```\n#tag\n\n## Claims\n\n## Open\n- x\n"
        );
    }
}
