//! A lesson as text and as JSON: a block for the teacher, who sees what they committed to, and for the
//! learner, who does not before it is theirs to see.

use serde_json::{Map, Value};

use super::blocks::Block;
use super::stage::answer_to;

/// The learner's view of the blocks: each as it is, without what would give an answer away. A question's
/// answer and explanation come once it is answered, a probe's with the assessment, and so does whether
/// a probe's pick was right.
pub(crate) fn for_learner(blocks: &[Block], over: bool) -> Vec<Map<String, Value>> {
    let assessed = over || blocks.iter().any(|b| b.kind == "assess");
    let probe = |b: &Block| b.text("role") == "probe";
    let view = |b: &Block| {
        let mut all = b.all.clone();
        // a kind this yajna does not know may hold what gives an answer away, by any name
        if !b.known() && !over {
            const PLAIN: &[&str] = &["n", "at", "by", "kind", "v", "node", "text"];
            all.retain(|key, _| PLAIN.contains(&key.as_str()));
        }
        let hidden: &[&str] = match b.kind.as_str() {
            "quiz" | "recall" => {
                let answered = over || answer_to(blocks, b.n).is_some();
                if answered && (assessed || !probe(b)) {
                    &[]
                } else {
                    &["answer", "explanation"]
                }
            }
            "answer" if !assessed => {
                let to = blocks.iter().find(|q| Some(q.n) == b.num("to"));
                if to.is_some_and(probe) {
                    &["correct"]
                } else {
                    &[]
                }
            }
            _ => &[],
        };
        for key in hidden {
            all.shift_remove(*key);
        }
        all
    };
    blocks.iter().map(view).collect()
}

fn under(text: &str) -> String {
    text.trim().replace('\n', "\n    ")
}

/// What the learner sent, as `wait` and `brief` tell the teacher.
pub(crate) fn sent(b: &Block, blocks: &[Block]) -> String {
    said(b, blocks, true)
}

/// What the learner sent, to the teacher or to the learner themself.
fn said(b: &Block, blocks: &[Block], to_teacher: bool) -> String {
    let whose = if to_teacher { "the learner's" } else { "your" };
    let to = b.num("to").or(b.num("on"));
    let on = blocks.iter().find(|q| Some(q.n) == to);
    let mut out = match (b.kind.as_str(), on) {
        ("answer", Some(q)) => {
            let mut what = vec![q.kind.clone()];
            what.extend(
                [q.text("role")]
                    .iter()
                    .filter(|r| !r.is_empty())
                    .map(|r| r.to_string()),
            );
            if !q.text("node").is_empty() {
                what.push(format!("node {}", q.text("node")));
            }
            format!("B{} {whose} answer to B{} ({})", b.n, q.n, what.join(", "))
        }
        ("side", Some(q)) if to_teacher => format!(
            "B{} a side question about B{} ({}): answer it with a `reply`, `\"to\": {}`",
            b.n, q.n, q.kind, b.n
        ),
        ("side", Some(q)) => format!("B{} your question about B{} ({})", b.n, q.n, q.kind),
        ("abandon", _) if to_teacher => format!("B{} the learner gave the lesson up", b.n),
        ("abandon", _) => format!("B{} you gave the lesson up", b.n),
        (kind, _) => format!("B{} {whose} {kind}", b.n),
    };
    let mut line = |what: &str, text: &str| {
        if !text.trim().is_empty() {
            out.push_str(&format!("\n  {what}: {}", under(text)));
        }
    };
    if b.all.contains_key("agree") {
        line(
            "agrees to the plan",
            if b.is("agree") { "yes" } else { "no" },
        );
    }
    if b.is("dont_know") {
        line("said", "I don't know");
    }
    if let (Some(pick), Some(q)) = (b.num("pick"), on) {
        let option = q
            .list("options")
            .get(pick as usize - 1)
            .copied()
            .unwrap_or("");
        let verdict = match b.all.get("correct").and_then(Value::as_bool) {
            Some(true) => "  -> right".to_string(),
            Some(false) => format!(
                "  -> wrong (the right option is {})",
                q.num("answer").unwrap_or(0)
            ),
            None => String::new(),
        };
        line("picked", &format!("{pick} \"{option}\"{verdict}"));
    }
    line("quotes", b.text("quote"));
    line("wrote", b.text("text"));
    if let Some(c) = b.num("confidence") {
        line("confidence", &c.to_string());
    }
    line("thinking", b.text("thinking"));
    line("while reading", b.text("reading"));
    if let Some(q) = on.filter(|q| to_teacher && q.kind == "recall" && b.kind == "answer") {
        line("you committed", q.text("answer"));
    }
    out
}

/// One block as markdown, to the teacher or to the learner, who is given a walk's lines too. What a
/// teacher committed to is shown when it is in the block.
pub(crate) fn block(b: &Block, blocks: &[Block], to_teacher: bool) -> String {
    if b.kind == "tangent" {
        return linked(b);
    }
    if b.is_learners() {
        return said(b, blocks, to_teacher);
    }
    let quotes = !to_teacher;
    let mut tag = format!("### B{} {}", b.n, b.kind);
    for (open, text, close) in [(" (", b.text("role"), ")"), (" @ ", b.text("node"), "")] {
        if !text.is_empty() {
            tag.push_str(&format!("{open}{text}{close}"));
        }
    }
    match b.kind.as_str() {
        "walk" => {
            let quote = if quotes {
                format!("\n{}", numbered(b))
            } else {
                String::new()
            };
            format!(
                "{tag}: {}:{}{quote}\n{}",
                b.text("path"),
                b.text("lines"),
                b.text("text")
            )
        }
        "plan" => format!(
            "{tag}\n{}\n```mermaid\n{}\n```",
            b.text("approach"),
            b.text("map").trim_end()
        ),
        "claim" if !b.text("also").is_empty() => format!("{tag}: {} also", b.text("also")),
        "claim" => {
            let rests = b.list("rests_on");
            let rests = if rests.is_empty() {
                "nothing".to_string()
            } else {
                rests.join(", ")
            };
            format!(
                "{tag} {}: {} [rests on {rests}]",
                b.text("id"),
                b.text("statement")
            )
        }
        "ask" | "quiz" | "recall" => {
            let mut out = format!("{tag}\n{}", b.text("question"));
            for (i, option) in b.list("options").iter().enumerate() {
                out.push_str(&format!("\n  {}. {option}", i + 1));
            }
            let answer = match b.num("answer") {
                Some(n) => n.to_string(),
                None => b.text("answer").to_string(),
            };
            if !answer.is_empty() {
                let whose = if to_teacher {
                    "committed"
                } else {
                    "the teacher's answer"
                };
                out.push_str(&format!("\n  ({whose}: {})", under(&answer)));
            }
            out
        }
        "reply" => format!("{tag} to B{}\n{}", b.num("to").unwrap_or(0), b.text("text")),
        "done" => format!("{tag}\n{}", b.text("summary")),
        "assess" => format!("{tag}\nGoal: {}\n\n{}", b.text("goal"), b.text("text")),
        _ => format!("{tag}\n{}", b.text("text")),
    }
}

/// A tangent that was put on the plan.
pub(crate) fn linked(b: &Block) -> String {
    let at = match b.text("node") {
        "" => String::new(),
        node => format!(" @ {node}"),
    };
    let text = match b.text("text") {
        "" => String::new(),
        text => format!("\n{text}"),
    };
    format!(
        "### B{} tangent{at}: {} is on the plan as \"{}\"{text}",
        b.n,
        b.text("tangent"),
        b.text("label")
    )
}

/// The lines a walk quotes, in a fence, with their numbers.
fn numbered(b: &Block) -> String {
    let first = b
        .text("lines")
        .split('-')
        .next()
        .and_then(|n| n.parse().ok());
    let first: usize = first.unwrap_or(1);
    let lines = b.text("quote").lines().enumerate();
    let lines: Vec<String> = lines
        .map(|(i, l)| format!("{:>4}  {l}", first + i))
        .collect();
    let fence = if b.text("quote").contains("```") {
        "~~~~"
    } else {
        "```"
    };
    format!("{fence}\n{}\n{fence}", lines.join("\n"))
}
