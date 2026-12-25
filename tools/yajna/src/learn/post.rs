//! Taking a block from either side: what it must hold, what the command adds to it (the lines it
//! quotes, a claim's number, whether a pick is right), and what it changes on the page.

use std::path::{Component, Path};
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{json, Map, Value};

use super::blocks::{against, fields, kind_of, names, Block, Kind, Side};
use super::page::{
    add_claim, add_paragraph, claims, parent, set_section, stage_of, went_off, Anchor, Claim,
    Lesson,
};
use super::stage::{answer_to, open_question, plan, refuse, teaches, Stage};
use crate::frontmatter::set_fields;
use crate::git::{git_bytes, head, short};
use crate::review::update::one_line;
use crate::vault::{iso_minutes, plural, read_text, Res, Vault, ID_FULL_RE};

/// The most lines a walk shows.
const WALK: usize = 80;

/// A teacher's block, refused with what to do about it, or appended; whether the page changed too.
pub(crate) fn teachers(
    vault: &Vault,
    lesson: &Lesson,
    kind: &str,
    mut body: Map<String, Value>,
    by: &str,
    run: &dyn Fn(&str) -> String,
) -> Res<(Block, bool)> {
    let mut held = lesson.hold()?;
    let page = lesson.page(vault)?;
    let stage = stage_of(&page, &held.blocks);
    body.retain(|_, v| !v.is_null());
    refuse(kind, &body, stage, &held.blocks, run)?;
    let k = kind_of(kind).ok_or("not a kind of block")?;
    takes(k, &body)?;
    let mut claim = None;
    match kind {
        "walk" => walk(vault, &mut body)?,
        "claim" => claim = Some(new_claim(vault, &page.body, &held.blocks, &mut body, by)?),
        _ => {}
    }
    fits(k, &body)?;
    let block = held.append(k, by, body)?;
    let (path, now) = (&lesson.path, iso_minutes(&vault.now()));
    match kind {
        "assess" => {
            add_paragraph(
                path,
                "Goal",
                &format!("*Concretely:* {}", block.text("goal")),
            )?;
            set_section(path, "Assessment", block.text("text"))?;
        }
        "plan" => set_section(path, "Plan", &plan_section(&held.blocks))?,
        "claim" => add_claim(path, &claim.unwrap_or_default())?,
        "done" => {
            let open = block.list("open").into_iter();
            let open: Vec<String> = open.map(|o| format!("- {}", one(o))).collect();
            if !open.is_empty() {
                set_section(path, "Open", &open.join("\n"))?;
            }
            let found = one(block.text("summary"));
            set_fields(
                path,
                &[("found", &found), ("status", "done"), ("finished", &now)],
            )?;
        }
        _ => return Ok((block, false)),
    }
    Ok((block, true))
}

/// The page's *Plan*: the last one posted, and the tangents that were put on it.
fn plan_section(blocks: &[Block]) -> String {
    let mut out = plan(blocks).map_or(String::new(), |p| {
        let map = p.text("map").trim_end();
        format!("{}\n\n```mermaid\n{map}\n```", p.text("approach").trim())
    });
    let linked = blocks.iter().filter(|b| b.kind == "tangent");
    let linked: Vec<String> = linked
        .map(|b| {
            let from = match b.text("node") {
                "" => format!("B{}", b.num("on").unwrap_or(0)),
                node => format!("`{node}`"),
            };
            format!(
                "- {} ([[{}]], from {from})",
                one(b.text("label")),
                b.text("tangent")
            )
        })
        .collect();
    if !linked.is_empty() {
        out.push_str(&format!("\n\nTangents:\n\n{}", linked.join("\n")));
    }
    out
}

/// Put a tangent on the plan of the lesson it went off from: a block there, which its teacher is told of
/// with the next thing it is told, and a line of its page.
pub(crate) fn link(
    vault: &Vault,
    tangent: &Lesson,
    mut body: Map<String, Value>,
    by: &str,
) -> Res<(Lesson, Block)> {
    let page = tangent.page(vault)?;
    let Some(from) = parent(&page) else {
        return Err(format!("{} is no tangent of another lesson", tangent.id));
    };
    let lesson = Lesson::find(vault, from)?;
    let k = kind_of("tangent").ok_or("not a kind of block")?;
    body.retain(|_, v| v.as_str().is_none_or(|s| !s.trim().is_empty()));
    takes(k, &body)?;
    if !body.contains_key("label") {
        let asks = page.field("asks").unwrap_or(&tangent.id);
        body.insert("label".into(), asks.into());
    }
    let mut held = lesson.hold()?;
    let there = |b: &&Block| b.kind == "tangent" && b.text("tangent") == tangent.id;
    if let Some(b) = held.blocks.iter().find(there) {
        return Err(format!(
            "it is on the plan already, as B{} of {}",
            b.n, lesson.id
        ));
    }
    body.insert("tangent".into(), tangent.id.as_str().into());
    if let Some(on) = went_off(&page) {
        body.insert("on".into(), on.into());
        let node = held
            .blocks
            .iter()
            .find(|b| b.n == on)
            .map(|b| b.text("node"));
        if let Some(node) = node.filter(|n| !n.is_empty()).map(str::to_string) {
            body.insert("node".into(), node.into());
        }
    }
    fits(k, &body)?;
    let block = held.append(k, by, body)?;
    set_section(&lesson.path, "Plan", &plan_section(&held.blocks))?;
    Ok((lesson, block))
}

/// A learner's block; whether the page changed too, which only giving the lesson up does.
pub(crate) fn learners(
    vault: &Vault,
    lesson: &Lesson,
    kind: &str,
    mut body: Map<String, Value>,
    by: &str,
) -> Res<(Block, bool)> {
    let Some(k) = kind_of(kind).filter(|k| k.by == Side::Learner) else {
        return Err(format!(
            "`{kind}` is not something a learner sends; that is {}",
            names(Side::Learner)
        ));
    };
    let mut held = lesson.hold()?;
    let page = lesson.page(vault)?;
    match stage_of(&page, &held.blocks) {
        Stage::Done => return Err(format!("{} is done", lesson.id)),
        Stage::Abandoned => return Err(format!("{} was given up", lesson.id)),
        Stage::Tangent if kind == "side" => {
            return Err("in a tangent what you say is a `note`".into());
        }
        _ => {}
    }
    // a form sends what was left empty too
    body.retain(|k, v| match v {
        Value::Null => false,
        Value::Bool(said) => *said || k == "agree",
        Value::String(s) => !s.trim().is_empty(),
        _ => true,
    });
    takes(k, &body)?;
    match kind {
        "answer" => answer(&held.blocks, &mut body)?,
        "side" if !held.blocks.iter().any(|b| Some(b.n) == num(&body, "on")) => {
            return Err("`on` is the number of the block the question is about".into())
        }
        _ => {}
    }
    fits(k, &body)?;
    let block = held.append(k, by, body)?;
    if kind == "abandon" {
        let now = iso_minutes(&vault.now());
        set_fields(&lesson.path, &[("status", "abandoned"), ("finished", &now)])?;
        return Ok((block, true));
    }
    Ok((block, false))
}

fn one(text: &str) -> String {
    one_line(&[text.to_string()])
}

fn num(body: &Map<String, Value>, key: &str) -> Option<u64> {
    body.get(key).and_then(Value::as_u64)
}

/// The body holds only fields the kind has and the sender may give.
fn takes(k: &Kind, body: &Map<String, Value>) -> Res<()> {
    let (given, made) = fields(k.name);
    for key in body.keys() {
        if made.contains(&key.as_str()) {
            return Err(format!("`{key}` is written by yajna: leave it out"));
        }
        if !given.contains(&key.as_str()) {
            return Err(format!(
                "`{}` has no field `{key}`; its fields are {}",
                k.name,
                given.join(", ")
            ));
        }
    }
    Ok(())
}

fn fits(k: &Kind, body: &Map<String, Value>) -> Res<()> {
    match against(k.name, &Value::Object(body.clone())) {
        Some(wrong) => Err(format!("this `{}` cannot be taken: {wrong}", k.name)),
        None => Ok(()),
    }
}

/// An answer to the question that is open, its pick marked.
fn answer(blocks: &[Block], body: &mut Map<String, Value>) -> Res<()> {
    let q = open_question(blocks).ok_or("no question is open")?;
    if num(body, "to").is_some_and(|to| to != q.n) {
        return Err(format!("the question that is open is B{}", q.n));
    }
    body.insert("to".into(), q.n.into());
    let has = |k: &str| body.contains_key(k);
    let unsure = body.get("dont_know") == Some(&Value::Bool(true));
    if q.kind == "plan" {
        match body.get("agree").and_then(Value::as_bool) {
            None => return Err("say whether the plan fits: `agree`, true or false".into()),
            Some(false) if !has("text") => {
                return Err("say in `text` what the plan should change".into())
            }
            _ => return Ok(()),
        }
    }
    if has("agree") {
        return Err(format!("B{} is not a plan to agree to", q.n));
    }
    if let Some(pick) = body.get("pick") {
        let options = q.list("options").len() as u64;
        let pick = pick.as_u64().filter(|p| (1..=options).contains(p));
        let pick = pick.ok_or("`pick` is the number of an option, from 1")?;
        if q.kind == "quiz" {
            body.insert("correct".into(), (Some(pick) == q.num("answer")).into());
        }
    } else if q.kind == "quiz" && !unsure {
        return Err("pick an option, or say `dont_know`".into());
    } else if !has("text") && !unsure {
        return Err("an answer has `text`, or says `dont_know`".into());
    }
    Ok(())
}

// --- what a teacher shows and names ------------------------------------------------------

/// A file of the notebook's repository as it is now, by its path from the root.
fn file(vault: &Vault, path: &str) -> Res<String> {
    let inside = Path::new(path)
        .components()
        .all(|c| matches!(c, Component::Normal(_)));
    if !inside {
        return Err(format!("{path}: a path is from the repository's root"));
    }
    let full = vault.root.join(path);
    if !full.is_file() {
        let hint = if path.starts_with("ADR-") {
            "; a decision record is named by its file, docs/decisions/ADR-….md"
        } else {
            ""
        };
        return Err(format!("{path}: no such file{hint}"));
    }
    read_text(&full).map_err(|e| format!("{path}: {e}"))
}

/// The commit whose `path` reads as the file does now, `work` when the last one's does not.
fn commit_of(vault: &Vault, path: &str) -> String {
    let root = &vault.root;
    let committed = git_bytes(root, &["show", &format!("HEAD:./{path}")]).ok();
    let now = std::fs::read(root.join(path)).ok();
    match (committed, head(root)) {
        (Some(then), Ok(head)) if Some(&then) == now.as_ref() => short(&head).to_string(),
        _ => "work".to_string(),
    }
}

/// The lines `from-to` of a file, as they are now.
fn quoted(path: &str, text: &str, lines: &str) -> Res<Vec<String>> {
    let ends = lines.split_once('-').unwrap_or((lines, lines));
    let (Ok(from), Ok(to)) = (ends.0.parse::<usize>(), ends.1.parse::<usize>()) else {
        return Err(format!("{lines}: lines are `from-to`, such as 120-148"));
    };
    let all: Vec<&str> = text.lines().collect();
    if from == 0 || to < from || to > all.len() {
        return Err(format!(
            "{path}:{lines}: the file has {}; read it and name lines that are there",
            plural(all.len(), "line")
        ));
    }
    Ok(all[from - 1..to].iter().map(|l| l.to_string()).collect())
}

fn walk(vault: &Vault, body: &mut Map<String, Value>) -> Res<()> {
    let text = |k: &str| body[k].as_str().unwrap_or("").trim().to_string();
    let (path, lines) = (text("path"), text("lines"));
    let quote = quoted(&path, &file(vault, &path)?, &lines)?;
    if quote.len() > WALK {
        return Err(format!(
            "{path}:{lines}: {} lines is more than a step needs; show {WALK} at most",
            quote.len()
        ));
    }
    body.insert("path".into(), path.as_str().into());
    body.insert("lines".into(), lines.into());
    body.insert("commit".into(), commit_of(vault, &path).into());
    body.insert("quote".into(), quote.join("\n").into());
    Ok(())
}

/// Where a claim is said, as the teacher names it: a page's ID, a file, or `path:from-to`; for the
/// block with what is there now, and for the page.
fn anchor(vault: &Vault, at: &str) -> Res<(Value, Anchor)> {
    static AT_RE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^(.+?)(?::(\d+(?:-\d+)?))?$").unwrap());
    let at = at.trim().trim_start_matches("[[").trim_end_matches("]]");
    if ID_FULL_RE.is_match(at) {
        let page = vault
            .find(at)
            .map_err(|_| format!("{at}: no page has that ID"))?;
        let id = page.id().unwrap_or(at).to_string();
        return Ok((json!({ "page": id }), Anchor::Page(id)));
    }
    let m = AT_RE.captures(at).ok_or("`at` names an empty place")?;
    let (path, lines) = (m[1].to_string(), m.get(2).map(|l| l.as_str().to_string()));
    let text = file(vault, &path)?;
    let commit = commit_of(vault, &path);
    let mut v = json!({ "path": path, "commit": commit });
    match &lines {
        Some(lines) => {
            v["lines"] = lines.as_str().into();
            v["quote"] = quoted(&path, &text, lines)?.join("\n").into();
        }
        None => {
            let bytes =
                std::fs::read(vault.root.join(&path)).map_err(|e| format!("{path}: {e}"))?;
            v["blob"] = crate::index::update::blob_id(&bytes).into();
        }
    }
    let anchor = Anchor::File {
        path,
        lines,
        commit,
    };
    Ok((v, anchor))
}

/// A claim to record: `body` completed for its block, and its lines for the page.
fn new_claim(
    vault: &Vault,
    page: &str,
    blocks: &[Block],
    body: &mut Map<String, Value>,
    by: &str,
) -> Res<Claim> {
    let here = claims(page).0;
    let known: Vec<&str> = here.iter().map(|c| c.id.as_str()).collect();
    let strings = |k: &str| -> Vec<String> {
        let given = body.get(k).cloned().unwrap_or_default();
        let items = match given {
            Value::Array(items) => items,
            one => vec![one],
        };
        let items = items.iter().filter_map(Value::as_str);
        items.map(|s| s.trim().to_string()).collect()
    };
    let (rests_on, same_as) = (strings("rests_on"), strings("same_as"));
    for r in rests_on.iter().chain(&same_as) {
        let there = match r.split_once('#') {
            None => known.contains(&r.as_str()),
            Some((lesson, claim)) => Lesson::find(vault, lesson)
                .and_then(|l| l.page(vault))
                .is_ok_and(|p| claims(&p.body).0.iter().any(|c| c.id == claim)),
        };
        if !there {
            let known = if known.is_empty() {
                "(none yet)".to_string()
            } else {
                known.join(", ")
            };
            return Err(format!(
                "`{r}` is not a claim anybody recorded; this lesson's are {known}"
            ));
        }
    }
    let mut claim = Claim {
        rests_on: rests_on.clone(),
        same_as: same_as.clone(),
        by: by.to_string(),
        ..Default::default()
    };
    if let Some(also) = body.get("also").and_then(Value::as_str) {
        if !known.contains(&also) {
            return Err(format!("`{also}` is not a claim of this lesson"));
        }
        if rests_on.is_empty() && same_as.is_empty() {
            return Err(format!(
                "say what `{also}` also rests on, or is the same as"
            ));
        }
        if rests_on.iter().any(|r| r == also) {
            return Err(format!("`{also}` cannot rest on itself"));
        }
        let more = body
            .keys()
            .find(|k| !["also", "rests_on", "same_as"].contains(&k.as_str()));
        if let Some(more) = more {
            return Err(format!(
                "`also` adds `rests_on` and `same_as` to a claim and nothing else: leave `{more}` out"
            ));
        }
        claim.id = also.to_string();
        claim.also = true;
        return Ok(claim);
    }
    let at = strings("at");
    let at: Vec<(Value, Anchor)> = at.iter().map(|a| anchor(vault, a)).collect::<Res<_>>()?;
    if at.is_empty() {
        return Err("`at` is a place or a list of them, each a string: `path:from-to`, a path, or a page's ID".into());
    }
    let node = body.get("node").and_then(Value::as_str).unwrap_or("");
    let on = |b: &&Block| b.text("node") == node;
    let from = match num(body, "from") {
        Some(n) => blocks.iter().find(|b| b.n == n && teaches(b)),
        None => blocks.iter().rev().filter(on).find(|b| teaches(b)),
    };
    let from = from
        .ok_or("`from` is the `say` or the `walk` that taught it, and there is none")?
        .n;
    let answered = |b: &&Block| b.is_question() && answer_to(blocks, b.n).is_some();
    // a check answered wrong, or without an answer, shows the opposite
    let missed = |b: &&Block| {
        let a = answer_to(blocks, b.n);
        a.is_some_and(|a| a.is("dont_know") || a.all.get("correct") == Some(&Value::Bool(false)))
    };
    let shown = match num(body, "shown") {
        Some(n) => {
            let check = |b: &&Block| b.text("role") == "check" && b.n > from;
            let check = blocks
                .iter()
                .find(|b| b.n == n)
                .filter(answered)
                .filter(check);
            let check = check.ok_or_else(|| {
                format!("`shown` is the number of a check that was answered after B{from}, which taught it")
            })?;
            if missed(&check) {
                return Err(format!(
                    "B{n} was missed, so it shows nothing held: repair the step and check it again"
                ));
            }
            Some(n)
        }
        None => {
            // of the teaching it is from, not of what was taught before a repair
            let since = blocks.iter().rev().filter(|b| b.n > from).filter(on);
            let mut checks = since.filter(|b| b.text("role") == "check").filter(answered);
            checks.find(|b| !missed(b)).map(|b| b.n)
        }
    };
    // a number is never given twice, though somebody took its line out
    let number = |id: &str| id.strip_prefix('C').and_then(|n| n.parse::<u64>().ok());
    let used = blocks.iter().filter_map(|b| number(b.text("id")));
    let used = used.chain(known.iter().filter_map(|id| number(id)));
    claim.id = format!("C{}", used.max().unwrap_or(0) + 1);
    claim.statement = one(body["statement"].as_str().unwrap_or(""));
    if claim.statement == "also" {
        return Err("`statement` is one statement, true without the lesson around it".into());
    }
    claim.from = Some(from);
    let places: Vec<Value> = at.iter().map(|(v, _)| v.clone()).collect();
    claim.at = at.into_iter().map(|(_, a)| a).collect();
    body.insert("id".into(), claim.id.as_str().into());
    body.insert("statement".into(), claim.statement.as_str().into());
    // `at` is every block's time
    body.remove("at");
    body.insert("anchors".into(), places.into());
    body.insert("from".into(), from.into());
    if let Some(n) = shown {
        body.insert("shown".into(), n.into());
    }
    Ok(claim)
}
