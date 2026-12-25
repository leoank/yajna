//! Lessons in the app: `yajna_serve::lessons::Lessons` over the same functions the CLI uses. What the
//! app is given is the learner's view: a commitment of the teacher's is left out until it gives
//! nothing away (`show::for_learner`). What it sends is written as the notebook's person.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{json, Map, Value};
use yajna_serve::lessons::Lessons;
use yajna_serve::pages::{Listed as Items, Window};
use yajna_serve::reviews::WriteError;

use super::blocks::Block;
use super::page::{pages, parent, stage_of, tangents, Lesson};
use super::show::for_learner;
use super::stage::{on, plan, stations, still_open, taught};
use super::teacher::Teachers;
use super::{all, listed, post, start, summary, tangent, Listed};
use crate::hash::name_of;
use crate::index::Index;
use crate::review::page::strings;
use crate::review::served::{version, viewer};
use crate::sections::said_under;
use crate::site::{markdown_with_files, url_escape, Folders};
use crate::user::state_dir;
use crate::vault::{read_text, Page, Vault};

pub(crate) struct Served {
    root: PathBuf,
    links: Arc<Folders>,
    /// the project a scope of the app is for (ADR-0043)
    project: Option<String>,
    teachers: Arc<Teachers>,
}

impl Served {
    pub fn new(root: PathBuf, links: Arc<Folders>, project: Option<String>) -> Served {
        if let Ok(vault) = Vault::open(root.clone()) {
            Teachers::of_worktrees(vault);
        }
        Served {
            teachers: Teachers::of(&root),
            root,
            links,
            project,
        }
    }

    /// The notebook, to write in as the person at the browser.
    fn written(&self) -> Result<Vault, WriteError> {
        let mut vault = Vault::open(self.root.clone()).map_err(WriteError::Refused)?;
        vault.given_author = Some(viewer(&vault));
        Ok(vault)
    }

    fn listed(&self, vault: &Vault, l: &Listed) -> Value {
        let mut v = summary(vault, l);
        v["teacher"] = self.teachers.state(vault, &l.page);
        v
    }

    fn in_scope(&self, page: &Page) -> bool {
        self.project.is_none() || page.field("project") == self.project.as_deref()
    }

    /// What the files view calls `<root>/<path>`, from the notebook's root; none outside it.
    fn path_of(&self, vault: &Vault, shown: &str) -> Option<String> {
        let (name, rest) = shown.split_once('/').unwrap_or((shown, ""));
        let (_, root) = self.links.roots.iter().find(|(n, _)| n == name)?;
        let full = root.join(rest).canonicalize().ok()?;
        let inside = full.strip_prefix(vault.root.canonicalize().ok()?).ok()?;
        let path = inside.to_string_lossy().replace('\\', "/");
        (!path.is_empty()).then_some(path)
    }

    fn page_of(&self, vault: &Vault, id: &str) -> Option<Page> {
        pages(vault).into_iter().find(|p| p.id() == Some(id))
    }
}

/// Refuse what is a person's to do when an agent started this server, by its session or its name: the agent
/// could send it as well as the person, an answer for the learner or a yes to its own request. Not by
/// `.yajna/author`, which a person's server in an agent's worktree has too.
fn a_persons() -> Result<(), WriteError> {
    let named = std::env::var("YAJNA_AUTHOR").is_ok_and(|a| a.trim().starts_with("agent:"));
    if named || super::in_a_session() {
        return Err(WriteError::Refused(
            "an agent started this server, and this is a person's to send: start yajna serve from a \
             terminal of your own"
                .into(),
        ));
    }
    Ok(())
}

/// The fields of each block that are markdown.
const MARKDOWN: &[&str] = &[
    "text",
    "question",
    "answer",
    "explanation",
    "goal",
    "approach",
    "statement",
    "summary",
];

/// Renders what a teacher wrote: pages, files and decision records as links into the app.
struct Render<'a> {
    vault: &'a Vault,
    ix: Index,
    links: &'a Folders,
    records: BTreeMap<String, String>,
}

impl Render<'_> {
    /// Where the files view has a file or a directory of the repository, `path` or `path:line`.
    fn file(&self, said: &str) -> Option<String> {
        let lines = |l: &str| l.starts_with(|c: char| c.is_ascii_digit());
        let (path, at) = match said.rsplit_once(':') {
            Some((path, at)) if lines(at) => (path, format!("#L{at}")),
            _ => (said, String::new()),
        };
        let odd = path.is_empty() || path.starts_with(['/', '.', '~']) || path.contains("..");
        // a word that happens to be a directory's name is a word
        if odd || !path.contains(['/', '.']) || !self.vault.root.join(path).exists() {
            return None;
        }
        Some(format!("files/{}{at}", url_escape(&self.links.at(path)?)))
    }

    fn html(&self, md: &str) -> String {
        let record = |number: &str| self.file(self.records.get(number)?);
        markdown_with_files(&self.ix, md, &|said| self.file(said), &record)
    }

    /// Markdown of one line, without the paragraph around it.
    fn line(&self, md: &str) -> String {
        let html = self.html(md);
        let html = html.trim();
        match html
            .strip_prefix("<p>")
            .and_then(|h| h.strip_suffix("</p>"))
        {
            Some(one) if !one.contains("<p>") => one.to_string(),
            _ => html.to_string(),
        }
    }

    /// A block as the app gets it: what it holds, and under `html` its markdown rendered.
    fn block(&self, mut all: Map<String, Value>, learners: bool) -> Value {
        let mut html = Map::new();
        for key in MARKDOWN.iter().filter(|_| !learners) {
            if let Some(text) = all.get(*key).and_then(Value::as_str) {
                html.insert(key.to_string(), self.html(text).into());
            }
        }
        for key in ["options", "open"] {
            if let Some(items) = all.get(key).and_then(Value::as_array) {
                let items = items.iter().filter_map(Value::as_str);
                let items: Vec<String> = items.map(|i| self.line(i)).collect();
                html.insert(key.to_string(), items.into());
            }
        }
        if all.get("kind").is_some_and(|k| k == "walk") {
            let text = |k: &str| all.get(k).and_then(Value::as_str).unwrap_or("").to_string();
            let (path, quote) = (text("path"), text("quote"));
            all.insert("file".into(), json!(self.links.at(&path)));
            all.insert("changed".into(), (!self.reads(&path, &quote)).into());
        }
        all.insert("html".into(), html.into());
        Value::Object(all)
    }

    /// Whether a file still has these lines, wherever in it.
    fn reads(&self, path: &str, quote: &str) -> bool {
        let Ok(now) = read_text(self.vault.root.join(path)) else {
            return false;
        };
        let (now, quote): (Vec<&str>, Vec<&str>) = (now.lines().collect(), quote.lines().collect());
        quote.is_empty() || now.windows(quote.len()).any(|w| w == quote)
    }
}

impl Lessons for Served {
    fn list(&self, w: &Window, open: bool, project: Option<&str>) -> Result<Value, String> {
        let vault = Vault::open(self.root.clone())?;
        let project = project.map(|p| vault.canonical_id(p));
        let of = |l: &Listed| project.is_none() || l.page.field("project") == project.as_deref();
        let lessons: Vec<Listed> = all(&vault)
            .into_iter()
            .filter(|l| {
                // a tangent is listed in its lesson
                parent(&l.page).is_none()
                    && (!open || !l.stage.over())
                    && of(l)
                    && self.in_scope(&l.page)
            })
            .collect();
        let id = |l: &Listed| l.page.id().unwrap_or("").to_string();
        // the cursor is the last lesson shown
        let from = match &w.cursor {
            Some(c) => lessons
                .iter()
                .position(|l| id(l) == *c)
                .map_or(0, |i| i + 1),
            None => 0,
        };
        let shown = &lessons[from..lessons.len().min(from + w.limit)];
        let more = from + shown.len() < lessons.len();
        Ok(json!(Items {
            items: shown
                .iter()
                .map(|l| self.listed(&vault, l))
                .collect::<Vec<Value>>(),
            next: shown.last().filter(|_| more).map(id),
            total: Some(lessons.len()),
        }))
    }

    fn get(&self, id: &str, after: u64) -> Result<Option<Value>, String> {
        let vault = Vault::open(self.root.clone())?;
        let Some(page) = self.page_of(&vault, id) else {
            return Ok(None);
        };
        let lesson = Lesson::of(&page);
        let blocks = lesson.readable()?;
        let stage = stage_of(&page, &blocks);
        let over = stage.over();
        let render = Render {
            vault: &vault,
            ix: Index::open(&vault, false)?,
            links: &self.links,
            records: crate::adr::files(&vault),
        };
        let l = listed(&vault, page)?;
        let mut v = self.listed(&vault, &l);
        let goal: Vec<&str> = said_under(&l.page.body, "Goal")
            .into_iter()
            .map(|(_, l)| l)
            .collect();
        v["goal"] = render.html(&goal.join("\n")).into();
        v["about"] = strings(&l.page, "about").into();
        let sources = strings(&l.page, "sources");
        let sources = sources
            .iter()
            .map(|s| json!({ "path": s, "file": self.links.at(s) }));
        v["sources"] = sources.collect::<Vec<Value>>().into();
        v["learner"] = json!(l.page.field("learner"));
        v["open"] = json!(still_open(stage, &blocks).map(|q| q.n));
        v["plan"] = match plan(&blocks) {
            Some(p) => {
                let mut been: Vec<&str> = Vec::new();
                for node in taught(&blocks).into_iter().filter(|n| !n.is_empty()) {
                    if !been.contains(&node) {
                        been.push(node);
                    }
                }
                json!({
                    "n": p.n, "approach": render.html(p.text("approach")), "map": p.text("map"),
                    "nodes": stations(&blocks), "on": on(&blocks), "been": been,
                })
            }
            None => Value::Null,
        };
        let put = |t: &str| {
            let its = |b: &&Block| b.kind == "tangent" && b.text("tangent") == t;
            blocks.iter().find(its).map(|b| b.text("label"))
        };
        v["tangents"] = tangents(&vault, id)
            .into_iter()
            .filter_map(|p| listed(&vault, p).ok())
            .map(|t| {
                let mut v = self.listed(&vault, &t);
                v["label"] = json!(put(t.page.id().unwrap_or_default()));
                v
            })
            .collect();
        v["blocks"] = seen(&blocks, after, over)
            .into_iter()
            .map(|(b, all)| render.block(all, b.is_learners()))
            .collect();
        let text =
            read_text(&lesson.path).map_err(|e| format!("{}: {e}", lesson.path.display()))?;
        v["version"] = version(&text).into();
        Ok(Some(v))
    }

    fn start(&self, body: &Value) -> Result<Value, WriteError> {
        let vault = self.written()?;
        let goal = body["goal"].as_str().unwrap_or("");
        let about = body["about"].as_array().into_iter().flatten();
        let mut about: Vec<String> = about
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect();
        // a file or a directory by its path in the files view
        let files = body["files"].as_array().into_iter().flatten();
        for shown in files.filter_map(Value::as_str) {
            let at = self.path_of(&vault, shown);
            about.push(at.ok_or_else(|| {
                WriteError::Refused(format!("{shown}: it is not inside the notebook"))
            })?);
        }
        let by = vault.default_author();
        let lesson = start(&vault, goal, &about, &by)
            .map_err(|e| WriteError::Refused(e.replace(crate::out::USAGE, "")))?;
        let id = lesson.id.clone();
        self.teachers.starting(lesson);
        self.now(&id, 0)
    }

    fn write(&self, id: &str, action: &str, body: &Value) -> Result<Value, WriteError> {
        let refused = WriteError::Refused;
        a_persons()?;
        let vault = self.written()?;
        let lesson = Lesson::find(&vault, id).map_err(refused)?;
        let mut fields = body.as_object().cloned().unwrap_or_default();
        match action {
            "answer" | "side" | "note" | "tangent" | "link" => {}
            "abandon" => {
                let read = fields.remove("version");
                let text = read_text(&lesson.path).map_err(|e| refused(e.to_string()))?;
                if read != Some(version(&text).into()) {
                    return Err(WriteError::Conflict(format!(
                        "{id} changed since it was read"
                    )));
                }
            }

            other => return Err(refused(format!("{other}: not something a lesson takes"))),
        }
        let before = lesson.blocks().map_err(refused)?.last().map_or(0, |b| b.n);
        let by = vault.default_author();
        if action == "tangent" {
            let on = body["on"].as_u64().unwrap_or(0);
            let quote = body["quote"]
                .as_str()
                .map(str::trim)
                .filter(|q| !q.is_empty());
            let text = body["text"].as_str().unwrap_or("");
            let made = tangent(&vault, &lesson, on, quote, text, &by)
                .map_err(|e| refused(e.replace(crate::out::USAGE, "")))?;
            let id_made = made.id.clone();
            self.teachers.starting(made);
            let mut v = self.now(id, before)?;
            v["made"] = id_made.into();
            return Ok(v);
        }
        if action == "link" {
            let own = ["label", "text"];
            fields.retain(|k, _| own.contains(&k.as_str()));
            post::link(&vault, &lesson, fields, &by).map_err(refused)?;
            return self.now(id, before);
        }
        post::learners(&vault, &lesson, action, fields, &by).map_err(refused)?;
        self.teachers.wrote();
        self.now(id, before)
    }

    fn teacher(&self, id: &str, body: &Value) -> Result<Value, WriteError> {
        let refused = WriteError::Refused;
        let vault = self.written()?;
        let lesson = Lesson::find(&vault, id).map_err(refused)?;
        let page = lesson.page(&vault).map_err(refused)?;
        let done = match (&body["request"], &body["allow"]) {
            (Value::Null, Value::Null) => self.teachers.call(&vault, &page),
            (Value::String(held), Value::Bool(allow)) => {
                a_persons()?;
                self.teachers.allow(&page, held, *allow)
            }
            _ => {
                return Err(refused(
                    "an answer to what a teacher asks has `request`, its ID, and `allow`, true or false".into(),
                ))
            }
        };
        done.map_err(|why| refused(why.why().to_string()))?;
        self.now(id, u64::MAX)
    }

    fn states(&self, id: Option<&str>) -> Result<Value, String> {
        let vault = Vault::open(self.root.clone())?;
        let pages = pages(&vault).into_iter();
        let states = pages
            // a lesson that is followed brings its tangents, so that a browser follows them all on one stream
            .filter(|p| id.is_none() || p.id() == id || parent(p) == id)
            .filter_map(|p| listed(&vault, p).ok())
            .map(|l| {
                let project = l.page.field("project");
                // what is said in its tangents changes the lesson on the screen too
                let its = id.filter(|id| l.page.id() == Some(*id));
                let its = its.map_or(Vec::new(), |id| tangents(&vault, id));
                let beside = its.into_iter().filter_map(|t| listed(&vault, t).ok());
                let beside: u64 = beside.map(|t| t.n + 1).sum();
                json!({
                    "beside": beside, "parent": parent(&l.page),
                    "id": l.page.id(), "title": l.page.field("title"), "project": project, "n": l.n,
                    "stage": l.stage.name(), "waits": l.waits, "teacher": self.teachers.state(&vault, &l.page),
                })
            });
        Ok(states.collect::<Vec<Value>>().into())
    }

    fn ledger(&self) -> PathBuf {
        let name = format!("{:016x}-lessons.jsonl", name_of(&self.root));
        state_dir().join("writes").join(name)
    }
}

impl Served {
    /// The lesson after a write to it, with the blocks after `n`.
    fn now(&self, id: &str, n: u64) -> Result<Value, WriteError> {
        let lesson = self.get(id, n).map_err(WriteError::Refused)?;
        lesson.ok_or_else(|| WriteError::Refused(format!("no lesson {id}")))
    }
}

/// The blocks after `after` as the learner sees them, and those before it that show more than they did
/// when it was the last.
fn seen(blocks: &[Block], after: u64, over: bool) -> Vec<(&Block, Map<String, Value>)> {
    let before = blocks.partition_point(|b| b.n <= after);
    let then = for_learner(&blocks[..before], false);
    let now = for_learner(blocks, over);
    let each = blocks.iter().zip(now).enumerate();
    each.filter(|(i, (_, now))| then.get(*i) != Some(now))
        .map(|(_, shown)| shown)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_client_that_has_some_blocks_is_given_the_rest_and_what_was_held_back() {
        let line = |n: u64, by: &str, kind: &str, more: Value| {
            let mut b =
                json!({ "n": n, "at": "2026-10-21T00:00:00Z", "by": by, "kind": kind, "v": 1 });
            let all = b.as_object_mut().unwrap();
            all.extend(more.as_object().cloned().unwrap());
            Block::parse(&b.to_string()).unwrap()
        };
        let quiz = |n: u64, role: &str| {
            let q = json!({ "question": "?", "options": ["a", "b"], "answer": 1, "explanation": "x", "role": role });
            line(n, "agent:x", "quiz", q)
        };
        let answer = |n: u64, to: u64| {
            line(
                n,
                "ada",
                "answer",
                json!({ "to": to, "pick": 1, "correct": true }),
            )
        };
        let mut blocks = vec![quiz(1, "probe"), answer(2, 1), quiz(3, "predict")];
        let given = |blocks: &[Block], after: u64| -> Vec<(u64, bool, bool)> {
            let seen = seen(blocks, after, false);
            let has = |all: &Map<String, Value>, k: &str| all.contains_key(k);
            seen.iter()
                .map(|(b, all)| (b.n, has(all, "answer"), has(all, "correct")))
                .collect()
        };
        // a probe says nothing of how it was answered
        assert_eq!(
            given(&blocks, 0),
            [(1, false, false), (2, false, false), (3, false, false)]
        );
        assert_eq!(given(&blocks, 3), []);
        // an answered question is given again, with what was committed to
        blocks.push(answer(4, 3));
        assert_eq!(given(&blocks, 3), [(3, true, false), (4, false, true)]);
        // and the probe's with the assessment
        blocks.push(line(
            5,
            "agent:x",
            "assess",
            json!({ "goal": "g", "text": "t" }),
        ));
        assert_eq!(
            given(&blocks, 4),
            [(1, true, false), (2, false, true), (5, false, false)]
        );
    }
}
