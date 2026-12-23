//! What `yajna validate` asks of lessons beyond a page's schema: the blocks in order and each of its
//! kind, answers to what was asked, who wrote which side, and the claims.

use std::collections::BTreeMap;

use serde_json::Value;

use super::blocks::{against, kind_of, read, Block, Side};
use super::page::{claims, pages, Anchor, Claim, Lesson};
use super::stage::{asks, teaches};
use crate::git::git;
use crate::review::page::history_available;
use crate::vault::{rel, Page, Vault, ID_FULL_RE};

/// (problems, as `path: message`; what is worth a note and fails nothing).
pub(crate) fn problems(vault: &Vault) -> (Vec<String>, Vec<String>) {
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    let pages = pages(vault);
    let claimed: BTreeMap<&str, Vec<Claim>> = pages
        .iter()
        .filter_map(|p| Some((p.id()?, claims(&p.body).0)))
        .collect();
    for page in &pages {
        let lesson = Lesson::of(page);
        let file = lesson.blocks_file();
        let at =
            |path: &std::path::Path, said: String| format!("{}: {said}", rel(path, &vault.root));
        let blocks = match read(&file) {
            Ok((blocks, wrong)) => {
                out.extend(wrong.into_iter().map(|w| at(&file, w)));
                blocks
            }
            Err(e) => {
                out.push(e);
                continue;
            }
        };
        let (wrong, odd) = of_blocks(&blocks);
        out.extend(wrong.into_iter().map(|w| at(&file, w)));
        notes.extend(odd.into_iter().map(|w| at(&file, w)));
        let wrong = of_page(vault, page, &blocks, &claimed);
        out.extend(wrong.into_iter().map(|w| at(&page.path, w)));
    }
    (out, notes)
}

fn of_blocks(blocks: &[Block]) -> (Vec<String>, Vec<String>) {
    let (mut out, mut notes) = (Vec::new(), Vec::new());
    for (i, b) in blocks.iter().enumerate() {
        let n = b.n;
        if n != i as u64 + 1 {
            out.push(format!(
                "B{n} should be B{}: blocks are numbered in order",
                i + 1
            ));
        }
        if !b.known() {
            let v = b.num("v").unwrap_or(0);
            notes.push(format!(
                "B{n} is a `{}` of version {v}, which this yajna does not know",
                b.kind
            ));
            continue;
        }
        if let Some(wrong) = against(&b.kind, &Value::Object(b.all.clone())) {
            out.push(format!("B{n}, a `{}`: {wrong}", b.kind));
        }
        match kind_of(&b.kind).map(|k| k.by) {
            Some(Side::Learner) if !b.is_learners() => out.push(format!(
                "B{n}: `{}` is the learner's, and {} wrote it",
                b.kind, b.by
            )),
            Some(Side::Teacher) if b.is_learners() => out.push(format!(
                "B{n}: `{}` is a teacher's, and {} wrote it",
                b.kind, b.by
            )),
            _ => {}
        }
        if b.kind == "answer" {
            let to = b.num("to").unwrap_or(0);
            let asked =
                (0..i).any(|j| blocks[j].n == to && (asks(blocks, j) || !blocks[j].known()));
            if !asked {
                out.push(format!("B{n} answers B{to}, which asked nothing"));
            }
            let before = &blocks[..i];
            if before
                .iter()
                .any(|a| a.kind == "answer" && a.num("to") == Some(to))
            {
                out.push(format!("B{n} answers B{to}, which was answered already"));
            }
            let quiz = before.iter().find(|q| q.n == to && q.kind == "quiz");
            if let (Some(q), Some(pick)) = (quiz, b.num("pick")) {
                if b.is("correct") != (q.num("answer") == Some(pick)) {
                    out.push(format!(
                        "B{n} says of its pick what B{to} does not: `correct`"
                    ));
                }
            }
        }
        let options = b.list("options").len() as u64;
        if b.kind == "quiz" && b.num("answer").is_some_and(|a| a > options) {
            out.push(format!(
                "B{n} has {options} options, and its answer is none of them"
            ));
        }
        if b.kind == "side" && !blocks[..i].iter().any(|s| Some(s.n) == b.num("on")) {
            out.push(format!("B{n} asks about a block that is not there"));
        }
        let to = b.num("to");
        let sent = |l: &Block| Some(l.n) == to && l.is_learners();
        if b.kind == "reply" && !blocks[..i].iter().any(sent) {
            out.push(format!(
                "B{n} replies to something the learner did not send"
            ));
        }
    }
    (out, notes)
}

fn of_page(
    vault: &Vault,
    page: &Page,
    blocks: &[Block],
    claimed: &BTreeMap<&str, Vec<Claim>>,
) -> Vec<String> {
    let (found, mut out) = claims(&page.body);
    if page.field("status") == Some("done")
        && page.field("found").is_none_or(|f| f.trim().is_empty())
    {
        out.push("done without `found:`, what is held now in one line".to_string());
    }
    // a page can be put back to an older one by hand; the blocks say how the lesson ended
    let status = page.field("status").unwrap_or("");
    for (kind, ended) in [("done", "done"), ("abandon", "abandoned")] {
        match blocks.iter().find(|b| b.kind == kind) {
            Some(b) if status != ended => {
                let found = if kind == "done" {
                    ", with `found:`, what it says is held"
                } else {
                    ""
                };
                out.push(format!(
                    "B{} ended the lesson and the page says {status}: set `status: {ended}` and `finished:`{found}",
                    b.n
                ));
            }
            None if status == ended => out.push(format!("{ended}, and no block says so")),
            _ => {}
        }
    }
    let has = |claims: &[Claim], id: &str| claims.iter().any(|c| c.id == id && !c.also);
    for c in &found {
        for r in c.rests_on.iter().chain(&c.same_as) {
            let there = match r.split_once('#') {
                None => has(&found, r) && *r != c.id,
                Some((lesson, id)) => claimed.get(lesson).is_some_and(|cs| has(cs, id)),
            };
            if !there {
                out.push(format!("{}: there is no claim {r}", c.id));
            }
        }
        if let Some(n) = c.from {
            if !blocks.iter().any(|b| b.n == n && teaches(b)) {
                out.push(format!("{}: B{n} taught nothing", c.id));
            }
        }
        // where its block quotes a file, the file was there
        let quoted = |path: &str| {
            let its = blocks.iter().filter(|b| b.text("id") == c.id);
            let mut places = its
                .filter_map(|b| b.all.get("anchors")?.as_array())
                .flatten();
            places.any(|p| p["path"] == path)
        };
        for a in &c.at {
            if matches!(a, Anchor::File { path, .. } if quoted(path)) {
                continue;
            }
            if let Some(wrong) = lost(vault, a) {
                out.push(format!("{}: {wrong}", c.id));
            }
        }
    }
    out
}

/// Why an anchor leads nowhere. A file that is gone since is not wrong, only old: it is looked for at
/// the commit the claim read it at. A page's link is checked with every other link.
fn lost(vault: &Vault, a: &Anchor) -> Option<String> {
    let (path, commit) = match a {
        Anchor::Page(id) if !ID_FULL_RE.is_match(id.rsplit('/').next().unwrap_or(id)) => {
            return Some(format!("[[{id}]] is no page's ID"))
        }
        Anchor::Page(_) => return None,
        Anchor::File { path, commit, .. } => (path, commit),
    };
    if vault.root.join(path).exists() {
        return None;
    }
    let then = format!("{commit}:./{path}");
    let there = commit != "work"
        && (!history_available(&vault.root)
            || git(&vault.root, &["cat-file", "-e", &then]).is_ok());
    (!there).then(|| format!("{path} is not here, nor at {commit}"))
}
