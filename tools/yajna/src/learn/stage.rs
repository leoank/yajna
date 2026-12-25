//! Where a lesson stands, read from its blocks, and what a teacher may post there. A refusal is one
//! line: what is wrong and what to do.

use std::sync::LazyLock;

use regex::Regex;
use serde_json::{Map, Value};

use super::blocks::{kind_of, names, Block, Side};
use crate::vault::Res;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Stage {
    Waiting,
    Probing,
    Planning,
    Teaching,
    /// a tangent, which has no probe and no plan of its own (ADR-0065)
    Tangent,
    Done,
    Abandoned,
}

impl Stage {
    pub fn name(self) -> &'static str {
        match self {
            Stage::Waiting => "waiting",
            Stage::Probing => "probing",
            Stage::Planning => "planning",
            Stage::Teaching => "teaching",
            Stage::Tangent => "tangent",
            Stage::Done => "done",
            Stage::Abandoned => "abandoned",
        }
    }

    pub fn over(self) -> bool {
        matches!(self, Stage::Done | Stage::Abandoned)
    }
}

/// The stage of a lesson whose page has this `status`: the page says only whether a session has
/// attached and whether it is over, the blocks the rest.
pub(crate) fn stage(status: &str, tangent: bool, blocks: &[Block]) -> Stage {
    let has = |kind: &str| blocks.iter().any(|b| b.kind == kind);
    if status == "abandoned" || has("abandon") {
        Stage::Abandoned
    } else if status == "done" || has("done") {
        Stage::Done
    } else if status == "waiting" {
        Stage::Waiting
    } else if tangent {
        Stage::Tangent
    } else if !has("assess") {
        Stage::Probing
    } else if !agreed(blocks) {
        Stage::Planning
    } else {
        Stage::Teaching
    }
}

fn agreed(blocks: &[Block]) -> bool {
    blocks.iter().any(|b| b.kind == "answer" && b.is("agree"))
}

/// The learner's answer to block `n`.
pub(crate) fn answer_to(blocks: &[Block], n: u64) -> Option<&Block> {
    let mut answers = blocks.iter().filter(|b| b.kind == "answer");
    answers.find(|b| b.num("to") == Some(n))
}

/// Whether the block at `i` asked for an answer when it was posted: a question, or a plan while none
/// had been agreed to.
pub(crate) fn asks(blocks: &[Block], i: usize) -> bool {
    let b = &blocks[i];
    kind_of(&b.kind).is_some_and(|k| k.waits) && (b.kind != "plan" || !agreed(&blocks[..i]))
}

/// The block that waits for the learner's answer.
pub(crate) fn open_question(blocks: &[Block]) -> Option<&Block> {
    let last = (0..blocks.len()).rev().find(|&i| asks(blocks, i))?;
    let b = &blocks[last];
    answer_to(blocks, b.n).is_none().then_some(b)
}

/// Whether the next word is the learner's: a question is open, or, in a tangent, the teacher spoke last.
pub(crate) fn waits(stage: Stage, blocks: &[Block]) -> bool {
    match stage {
        Stage::Tangent => blocks.last().is_some_and(|b| !b.is_learners()),
        _ => !stage.over() && open_question(blocks).is_some(),
    }
}

/// The question that is open. In a tangent anything the learner said after one has answered it.
pub(crate) fn still_open(stage: Stage, blocks: &[Block]) -> Option<&Block> {
    let spoke = |q: &Block| blocks.iter().any(|b| b.n > q.n && b.is_learners());
    open_question(blocks).filter(|q| !stage.over() && !(stage == Stage::Tangent && spoke(q)))
}

/// The plan as it stands: the last one posted.
pub(crate) fn plan(blocks: &[Block]) -> Option<&Block> {
    blocks.iter().rev().find(|b| b.kind == "plan")
}

/// The stations of the plan as it stands.
pub(crate) fn stations(blocks: &[Block]) -> Vec<String> {
    plan(blocks)
        .and_then(|p| nodes_of(p.text("map")).ok())
        .unwrap_or_default()
}

/// The station of each block, in order; a tangent that was put on the plan is on none.
pub(crate) fn taught(blocks: &[Block]) -> Vec<&str> {
    let own = blocks.iter().filter(|b| b.kind != "tangent");
    own.map(|b| b.text("node")).collect()
}

/// The station the lesson is on.
pub(crate) fn on(blocks: &[Block]) -> Option<&str> {
    let mut nodes = taught(blocks).into_iter().rev();
    nodes.find(|n| !n.is_empty())
}

/// The nodes of a mermaid `graph TD`, in the order they are first named: chains of nodes with their
/// labels, `a["A label"] --> b & c`, and the lines that only draw (`style`, `classDef`, …).
pub(crate) fn nodes_of(map: &str) -> Res<Vec<String>> {
    // hyphens inside an ID, not at its end: `a-->b` is a, an arrow and b
    static ID: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"^[a-z0-9](?:[a-z0-9_]|-[a-z0-9])*").unwrap());
    static LINK: LazyLock<Regex> = LazyLock::new(|| {
        let line = r"<?(?:--+[->xo]|==+[=>xo]|-\.+->?)";
        let said = r"<?(?:--\s[^|]*?--+[->xo]|==\s[^|]*?==+[=>xo]|-\.\s[^|]*?\.+->?)";
        Regex::new(&format!(r"^(?:{line}|{said})(?:\s*\|[^|]*\|)?")).unwrap()
    });
    static CLASS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^:::[\w-]+").unwrap());
    const WORDS: &[&str] = &[
        "graph",
        "flowchart",
        "subgraph",
        "end",
        "classDef",
        "class",
        "style",
        "linkStyle",
        "click",
        "direction",
    ];
    let mut out: Vec<String> = Vec::new();
    for line in map.lines().flat_map(statements) {
        let line = line.trim();
        let first = line.split_whitespace().next().unwrap_or("");
        if line.is_empty() || line.starts_with("%%") {
            continue;
        }
        let taken = |word: &str| {
            format!("`{word}` is a word of mermaid's own and cannot be a node's id: name that node another way")
        };
        let rest = line[first.len()..].trim_start();
        // `class a big` draws; `class --> b` was meant for a node
        let on = rest.starts_with(['[', '(', '{', '&']) || LINK.is_match(rest);
        if WORDS.contains(&first) && !on {
            continue;
        }
        let odd = || {
            format!(
                "the map has a line that cannot be read: `{line}`; a line is a[\"A label\"] --> b[\"Another\"], \
                 and a node's id is lowercase letters, digits and hyphens"
            )
        };
        let mut rest = line;
        loop {
            let id = ID.find(rest).ok_or_else(odd)?.as_str();
            if WORDS.contains(&id) {
                return Err(taken(id));
            }
            if !out.iter().any(|n| n == id) {
                out.push(id.to_string());
            }
            rest = label(&rest[id.len()..]).ok_or_else(odd)?;
            rest = &rest[CLASS.find(rest).map_or(0, |m| m.end())..];
            rest = rest.trim_start();
            if rest.is_empty() {
                break;
            }
            let on = match rest.strip_prefix('&') {
                Some(after) => after,
                None => &rest[LINK.find(rest).ok_or_else(odd)?.end()..],
            };
            rest = on.trim_start();
        }
    }
    Ok(out)
}

/// The statements of a line, which a `;` outside quotes and labels parts.
fn statements(line: &str) -> Vec<&str> {
    let (mut out, mut from, mut depth, mut quoted) = (Vec::new(), 0, 0, false);
    for (i, c) in line.char_indices() {
        match c {
            '"' | '|' => quoted = !quoted,
            _ if quoted => {}
            '[' | '(' | '{' => depth += 1,
            ']' | ')' | '}' => depth -= 1,
            ';' if depth <= 0 => {
                out.push(&line[from..i]);
                from = i + 1;
            }
            _ => {}
        }
    }
    out.push(&line[from..]);
    out
}

/// What follows a node's label, `["…"]`, `("…")` or `{…}`; the text itself when it has none, `None` when
/// the label does not end.
fn label(text: &str) -> Option<&str> {
    let t = text.trim_start();
    if !t.starts_with(['[', '(', '{', '>']) {
        return Some(text);
    }
    let (mut depth, mut quoted) = (0, false);
    for (i, c) in t.char_indices() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '[' | '(' | '{' => depth += 1,
            '>' if i == 0 => depth += 1,
            ']' | ')' | '}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(&t[i + 1..]);
                }
            }
            _ => {}
        }
    }
    None
}

/// Why a teacher may not post `body` as a block of `kind` now. `run` is a command of this lesson as the
/// teacher types it.
pub(crate) fn refuse(
    kind: &str,
    body: &Map<String, Value>,
    stage: Stage,
    blocks: &[Block],
    run: &dyn Fn(&str) -> String,
) -> Res<()> {
    let Some(k) = kind_of(kind).filter(|k| k.by == Side::Teacher) else {
        let whose = match kind_of(kind) {
            Some(_) => "the learner's to post, not yours",
            None => "not a kind of block",
        };
        return Err(format!(
            "`{kind}` is {whose}; yours are {}",
            names(Side::Teacher)
        ));
    };
    let has = |f: &str| {
        body.get(f).is_some_and(|v| match v {
            Value::Null => false,
            Value::String(s) => !s.trim().is_empty(),
            Value::Array(a) => !a.is_empty(),
            _ => true,
        })
    };
    let need = |fields: &[&str]| match fields.iter().find(|f| !has(f)) {
        Some(f) => Err(format!("`{f}` is missing")),
        None => Ok(()),
    };
    match stage {
        Stage::Abandoned => return Err("the learner gave this lesson up".to_string()),
        Stage::Done if !k.stages.contains(&stage) => {
            return Err("the lesson is done; only a `claim` can be added to it".to_string())
        }
        Stage::Waiting => {
            return Err(format!(
                "no session teaches this lesson yet: run `{}` first",
                run("teach")
            ))
        }
        Stage::Tangent if !k.stages.contains(&stage) => {
            let has = |k: &&super::blocks::Kind| k.stages.contains(&Stage::Tangent);
            let own: Vec<&str> = super::blocks::KINDS
                .iter()
                .filter(has)
                .map(|k| k.name)
                .collect();
            return Err(format!(
                "a tangent has no `{kind}`; post one of {}",
                own.join(", ")
            ));
        }
        _ => {}
    }
    if kind != "reply" {
        if let Some(q) = still_open(stage, blocks) {
            return Err(format!(
                "B{} waits for the learner's answer: run `{}` before you post anything but a `reply`",
                q.n,
                run("wait")
            ));
        }
    }
    let role = body.get("role").and_then(Value::as_str).unwrap_or("");
    match kind {
        "say" if stage == Stage::Planning => return Err(
            "this stage is the plan: post the plan, and teach when the learner has agreed to it"
                .into(),
        ),
        "say" => need(&["text"])?,
        "ask" => need(&["question"])?,
        "quiz" | "recall" => {
            need(&["question", "answer", "role"])?;
            if !["probe", "predict", "check"].contains(&role) {
                return Err("`role` is probe, predict or check".into());
            }
            match stage {
                Stage::Probing if role != "probe" => return Err("this stage is the probe: a graded question here has role probe".into()),
                Stage::Planning => return Err("this stage is the plan: post the plan, and ask when the learner has agreed to it".into()),
                Stage::Teaching if role == "probe" => return Err("the probe is over: a graded question in teaching is a predict or a check".into()),
                _ => {}
            }
            if kind == "quiz" {
                need(&["options", "explanation"])?;
                let options = body["options"].as_array().map_or(0, Vec::len);
                if !(2..=5).contains(&options) {
                    return Err("`options` is 2 to 5 strings".into());
                }
                if !body["answer"]
                    .as_u64()
                    .is_some_and(|a| (1..=options as u64).contains(&a))
                {
                    return Err("`answer` is the number of the right option, from 1".into());
                }
            }
        }
        "assess" => {
            if stage != Stage::Probing {
                return Err("the assessment was posted already".into());
            }
            if !blocks.iter().any(|b| b.kind == "answer") {
                return Err("nothing has been measured yet: ask before you assess".into());
            }
            need(&["goal", "text"])?;
        }
        "plan" => {
            if stage == Stage::Probing {
                return Err("this stage is the probe: post the assessment before the plan".into());
            }
            need(&["approach", "map"])?;
            if nodes_of(body["map"].as_str().unwrap_or(""))?.len() < 2 {
                return Err("the map names fewer than two nodes; a node's id is lowercase letters, digits and hyphens".into());
            }
        }
        "walk" => {
            if !matches!(stage, Stage::Teaching | Stage::Tangent) {
                return Err(
                    "a walk is part of teaching: the learner has not agreed to a plan yet".into(),
                );
            }
            need(&["path", "lines", "text"])?;
        }
        "claim" => {
            if !matches!(stage, Stage::Teaching | Stage::Tangent | Stage::Done) {
                return Err("a claim records a step that was taught and checked".into());
            }
            need(if has("also") {
                &[]
            } else {
                &["statement", "at"]
            })?;
        }
        "reply" => {
            need(&["to", "text"])?;
            let to = body["to"].as_u64();
            if !blocks.iter().any(|b| Some(b.n) == to && b.is_learners()) {
                return Err("`to` is the number of something the learner sent".into());
            }
        }
        "done" => {
            if !matches!(stage, Stage::Teaching | Stage::Tangent) {
                return Err("there has been no teaching to conclude".into());
            }
            let shown = |b: &Block| b.text("role") == "check" && answer_to(blocks, b.n).is_some();
            if stage != Stage::Tangent && !blocks.iter().any(shown) {
                return Err("nothing was checked yet: a lesson is done when an answered check has shown that its goal is held".into());
            }
            need(&["summary"])?;
        }
        _ => {}
    }
    // what is taught, asked or recorded is on a station of the plan
    let teaching = matches!(stage, Stage::Teaching | Stage::Done);
    let node = body.get("node").and_then(Value::as_str);
    let on_a_station = matches!(kind, "say" | "walk" | "quiz" | "recall" | "claim") && !has("also");
    if teaching && on_a_station && node.is_none() {
        return Err("`node` is missing: name the plan node this block is on".into());
    }
    if let Some(node) = node {
        let nodes = stations(blocks);
        if !nodes.iter().any(|n| n == node) {
            let nodes = if nodes.is_empty() {
                "(no plan yet)".into()
            } else {
                nodes.join(", ")
            };
            return Err(format!(
                "`{node}` is not a node of the plan; its nodes are {nodes}"
            ));
        }
    }
    if role == "check" && !taught_since(blocks, node.unwrap_or("")) {
        return Err(format!(
            "a check follows teaching: nothing was taught on `{}` since the last question; post the step first \
             (`say`, `walk`), then check it",
            node.unwrap_or("")
        ));
    }
    Ok(())
}

pub(crate) fn teaches(b: &Block) -> bool {
    matches!(b.kind.as_str(), "say" | "walk")
}

/// Whether something was taught on `node` since the last question.
fn taught_since(blocks: &[Block], node: &str) -> bool {
    let after = blocks.iter().rev().take_while(|b| !b.is_question());
    after
        .into_iter()
        .any(|b| teaches(b) && b.text("node") == node)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nodes_of_a_map() {
        let map = "graph TD\n  %% a note\n  range[\"What a range -- or two -- holds\"] --> page-rule(The page) & claim\n  claim -->|puts in| review{\"Read, [all]\"}:::big\n  a-->b2;\n  b2 -- so --> review\n  a -.-> range\n  a ==> claim\n  classDef big fill:#fff\n  subgraph Group\n    alone\n  end\n";
        assert_eq!(
            nodes_of(map).unwrap(),
            ["range", "page-rule", "claim", "review", "a", "b2", "alone"]
        );
        for odd in [
            "graph TD\n  Set[\"x\"] --> b",
            "a --> ",
            "a [x",
            "a b",
            "a -> b",
        ] {
            let e = nodes_of(odd).unwrap_err();
            assert!(e.contains("cannot be read"), "{odd}: {e}");
        }
        assert_eq!(
            nodes_of("graph TD; a[\"x; y\"]-->b; b --> end-of-it;").unwrap(),
            ["a", "b", "end-of-it"]
        );
        assert_eq!(nodes_of("a -->|so; then| b").unwrap(), ["a", "b"]);
        for own in [
            "class --> b",
            "a --> b\nend[\"The end\"]",
            "graph --> b",
            "graph TD\n a --> end",
            "style-->b",
        ] {
            let e = nodes_of(own).unwrap_err();
            assert!(e.contains("mermaid's own"), "{own}: {e}");
        }
    }
}
