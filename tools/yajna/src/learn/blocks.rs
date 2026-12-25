//! What was said in a lesson: `blocks.jsonl`, one JSON object a line, appended under a lock and never
//! rewritten. The kinds of block are one table; each has a schema in `schema/learn/`.

use std::collections::BTreeMap;
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::LazyLock;

use jsonschema::Validator;
use serde_json::{json, Map, Value};

use super::stage::Stage;
use crate::vault::{clock, At, Res, Schemas};

/// Whose block a kind is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Side {
    Teacher,
    Learner,
    /// written by a command for either
    Either,
}

pub(crate) struct Kind {
    pub name: &'static str,
    pub by: Side,
    /// the stages it may be posted in; empty for the learner's, which are taken while the lesson lasts
    pub stages: &'static [Stage],
    /// whether it waits for an answer; a plan does until one was agreed to
    pub waits: bool,
    pub v: u64,
}

const fn kind(name: &'static str, stages: &'static [Stage], waits: bool) -> Kind {
    let by = Side::Teacher;
    Kind {
        name,
        by,
        stages,
        waits,
        v: 1,
    }
}

const fn learners(name: &'static str) -> Kind {
    Kind {
        by: Side::Learner,
        ..kind(name, &[], false)
    }
}

use Stage::{Done, Planning, Probing, Tangent, Teaching};

/// Every kind of block: who posts it, when, and whether it waits.
pub(crate) const KINDS: &[Kind] = &[
    kind("say", &[Probing, Teaching, Tangent], false),
    kind("walk", &[Teaching, Tangent], false),
    kind("ask", &[Probing, Planning, Teaching, Tangent], true),
    kind("quiz", &[Probing, Teaching], true),
    kind("recall", &[Probing, Teaching], true),
    kind("assess", &[Probing], false),
    kind("plan", &[Planning, Teaching], true),
    // after `done` too: what the lesson established can be read out of it later
    kind("claim", &[Teaching, Tangent, Done], false),
    kind("reply", &[Probing, Planning, Teaching], false),
    kind("done", &[Teaching, Tangent], false),
    learners("answer"),
    learners("side"),
    learners("note"),
    learners("abandon"),
    // a tangent that was put on the lesson's plan: `yajna learn link`
    Kind {
        by: Side::Either,
        ..kind("tangent", &[], false)
    },
];

pub(crate) fn kind_of(name: &str) -> Option<&'static Kind> {
    KINDS.iter().find(|k| k.name == name)
}

/// The names of one side's kinds, for a message.
pub(crate) fn names(by: Side) -> String {
    let names: Vec<&str> = KINDS
        .iter()
        .filter(|k| k.by == by)
        .map(|k| k.name)
        .collect();
    names.join(", ")
}

static SCHEMAS: LazyLock<BTreeMap<String, Value>> = LazyLock::new(|| {
    Schemas::iter()
        .filter_map(|path| {
            let name = path.strip_prefix("learn/")?.strip_suffix(".json")?;
            let schema = serde_json::from_slice(&Schemas::get(&path)?.data).ok()?;
            Some((name.to_string(), schema))
        })
        .collect()
});

static VALIDATORS: LazyLock<BTreeMap<String, Validator>> = LazyLock::new(|| {
    let built = SCHEMAS.iter().filter_map(|(name, schema)| {
        let v = jsonschema::validator_for(schema).ok()?;
        Some((name.clone(), v))
    });
    built.collect()
});

/// The first thing wrong with `value` by the schema `learn/<name>.json`, as `field: what`.
pub(crate) fn against(name: &str, value: &Value) -> Option<String> {
    let e = VALIDATORS.get(name)?.iter_errors(value).next()?;
    let at = e.instance_path().to_string();
    let at = at.trim_start_matches('/').replace('/', ".");
    Some(if at.is_empty() {
        e.to_string()
    } else {
        format!("`{at}`: {e}")
    })
}

/// The fields a block of this kind may be given, and those the command writes itself.
pub(crate) fn fields(kind: &str) -> (Vec<&'static str>, Vec<&'static str>) {
    let props = SCHEMAS.get(kind).and_then(|s| s["properties"].as_object());
    let (made, given) = props
        .into_iter()
        .flatten()
        .partition::<Vec<_>, _>(|(_, p)| p["readOnly"] == true);
    let names =
        |of: Vec<(&'static String, &Value)>| of.into_iter().map(|(k, _)| k.as_str()).collect();
    (names(given), names(made))
}

/// One line of the file.
#[derive(Debug, Clone)]
pub(crate) struct Block {
    pub n: u64,
    pub kind: String,
    pub by: String,
    /// the whole object, in the order it was written
    pub all: Map<String, Value>,
}

impl Block {
    pub fn parse(line: &str) -> Res<Block> {
        let all: Map<String, Value> = serde_json::from_str(line).map_err(|e| e.to_string())?;
        if let Some(e) = against("block", &Value::Object(all.clone())) {
            return Err(e);
        }
        Ok(Block {
            n: all["n"].as_u64().unwrap_or(0),
            kind: all["kind"].as_str().unwrap_or("").to_string(),
            by: all["by"].as_str().unwrap_or("").to_string(),
            all,
        })
    }

    pub fn text(&self, key: &str) -> &str {
        self.all.get(key).and_then(Value::as_str).unwrap_or("")
    }

    pub fn num(&self, key: &str) -> Option<u64> {
        self.all.get(key).and_then(Value::as_u64)
    }

    pub fn is(&self, key: &str) -> bool {
        self.all.get(key).and_then(Value::as_bool).unwrap_or(false)
    }

    /// The strings of a list.
    pub fn list(&self, key: &str) -> Vec<&str> {
        let items = self.all.get(key).and_then(Value::as_array);
        items
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect()
    }

    pub fn is_learners(&self) -> bool {
        !self.by.starts_with("agent:")
    }

    /// Whether this yajna has the schema it was written by; one that has not keeps the line and
    /// shows its text.
    pub fn known(&self) -> bool {
        kind_of(&self.kind).is_some_and(|k| self.num("v").is_some_and(|v| v <= k.v))
    }

    /// Whether the teacher has to be told of it: what the learner sent.
    pub fn is_sent(&self) -> bool {
        self.is_learners() && self.kind != "tangent"
    }

    pub fn is_question(&self) -> bool {
        matches!(self.kind.as_str(), "ask" | "quiz" | "recall")
    }
}

/// The blocks of a file, and what is wrong with the lines that are none. Half a line at the end is one
/// being written, and is left out.
pub(crate) fn read(path: &Path) -> Res<(Vec<Block>, Vec<String>)> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(parse(&text)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// The blocks, when every line is one. A lesson with a line nobody can read is not gone on with: what the
/// line held, an answer or the plan, would be missed without a word.
pub(crate) fn sound(path: &Path, read: (Vec<Block>, Vec<String>)) -> Res<Vec<Block>> {
    match read.1.first() {
        None => Ok(read.0),
        Some(wrong) => Err(format!(
            "{}: {wrong}; mend that line by hand, or take the file back from git, before the lesson goes on",
            path.display()
        )),
    }
}

fn parse(text: &str) -> (Vec<Block>, Vec<String>) {
    let (mut blocks, mut wrong) = (Vec::new(), Vec::new());
    let end = text.rfind('\n').map_or(0, |end| end + 1);
    let last = Some(&text[end..]).filter(|last| Block::parse(last).is_ok());
    for (i, line) in text[..end].lines().chain(last).enumerate() {
        match Block::parse(line) {
            Ok(b) => blocks.push(b),
            Err(e) => wrong.push(format!("line {}: {e}", i + 1)),
        }
    }
    (blocks, wrong)
}

/// A lesson's file, held under its lock: what is appended follows from what was read, whoever else
/// writes, the CLI or the server.
pub(crate) struct Held {
    file: File,
    path: std::path::PathBuf,
    pub blocks: Vec<Block>,
}

/// Take the lock on the blocks at `path`, making the file when there is none.
pub(crate) fn hold(path: &Path) -> Res<Held> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).at(dir)?;
    }
    let mut file = OpenOptions::new()
        .read(true)
        .append(true)
        .create(true)
        .open(path)
        .at(path)?;
    file.lock().at(path)?;
    let mut text = String::new();
    file.read_to_string(&mut text).at(path)?;
    // whoever writes holds the lock, so a last line without its end is a block an editor left so, or
    // half of one a crash did
    let whole = text.rfind('\n').map_or(0, |end| end + 1);
    if whole < text.len() {
        if Block::parse(&text[whole..]).is_ok() {
            file.write_all(b"\n").at(path)?;
        } else {
            file.set_len(whole as u64).at(path)?;
        }
    }
    let blocks = sound(path, parse(&text))?;
    Ok(Held {
        file,
        path: path.to_path_buf(),
        blocks,
    })
}

impl Held {
    /// Append one block: its number is the next, its time now.
    pub fn append(&mut self, kind: &Kind, by: &str, body: Map<String, Value>) -> Res<Block> {
        let n = self.blocks.iter().map(|b| b.n).max().unwrap_or(0) + 1;
        let now = clock().to_zoned(jiff::tz::TimeZone::UTC);
        let at = now.strftime("%Y-%m-%dT%H:%M:%SZ").to_string();
        let envelope = json!({ "n": n, "at": at, "by": by, "kind": kind.name, "v": kind.v });
        let mut all = envelope.as_object().cloned().unwrap_or_default();
        all.extend(body);
        let line = Value::Object(all).to_string();
        let block = Block::parse(&line)?;
        self.file
            .write_all(format!("{line}\n").as_bytes())
            .at(&self.path)?;
        self.blocks.push(block.clone());
        Ok(block)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_schema_and_every_schema_a_kind() {
        let mut kinds: Vec<&str> = KINDS.iter().map(|k| k.name).collect();
        kinds.push("block");
        kinds.sort_unstable();
        let schemas: Vec<&str> = SCHEMAS.keys().map(String::as_str).collect();
        assert_eq!(kinds, schemas);
        assert_eq!(VALIDATORS.len(), SCHEMAS.len());
        for k in KINDS {
            assert_eq!(SCHEMAS[k.name]["title"], k.name);
        }
    }

    #[test]
    fn a_kind_nobody_knows_is_kept_and_a_line_being_written_is_not_read() {
        let one = r#"{"n":1,"at":"2026-10-21T00:00:00Z","by":"agent:x","kind":"drawing","v":1,"text":"a cat"}"#;
        let newer =
            r#"{"n":2,"at":"2026-10-21T00:00:00Z","by":"agent:x","kind":"say","v":2,"text":"b"}"#;
        let (blocks, wrong) = parse(&format!("{one}\n{newer}\n{{\"n\":3"));
        assert!(wrong.is_empty(), "{wrong:?}");
        assert_eq!(blocks.len(), 2);
        assert!(!blocks[0].known() && !blocks[1].known());
        assert_eq!(blocks[0].text("text"), "a cat");
        let (blocks, wrong) = parse("{\"n\":1}\nnot json\n");
        assert!(blocks.is_empty());
        assert!(wrong[0].starts_with("line 1: ") && wrong[1].starts_with("line 2: "));
    }

    #[test]
    fn a_line_cut_short_is_no_block_and_one_that_cannot_be_read_stops_the_lesson() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("LSN/blocks.jsonl");
        let say = kind_of("say").unwrap();
        let body = |t: &str| json!({ "text": t }).as_object().cloned().unwrap();
        hold(&path)
            .unwrap()
            .append(say, "agent:x", body("a"))
            .unwrap();
        let mut f = OpenOptions::new().append(true).open(&path).unwrap();
        f.write_all(b"{\"n\":2,").unwrap();
        drop(f);
        let b = hold(&path)
            .unwrap()
            .append(say, "agent:x", body("b"))
            .unwrap();
        assert_eq!(b.n, 2);
        let (blocks, wrong) = read(&path).unwrap();
        assert_eq!((blocks.len(), wrong.len()), (2, 0));
        // a file saved without its last newline loses nothing
        let text = fs::read_to_string(&path).unwrap();
        fs::write(&path, text.trim_end()).unwrap();
        assert_eq!(read(&path).unwrap().0.len(), 2);
        drop(hold(&path).unwrap());
        assert_eq!(fs::read_to_string(&path).unwrap(), text);
        fs::write(&path, text.replacen("{\"n\":1", "\"n\":1", 1)).unwrap();
        let why = hold(&path).err().unwrap();
        assert!(
            why.contains("line 1: ") && why.contains("mend that line"),
            "{why}"
        );
    }
}
