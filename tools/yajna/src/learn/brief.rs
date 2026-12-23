//! What a teacher runs to know where the lesson stands: `brief`, the method of the stage and the
//! lesson so far; `wait`, what the learner sent.

use std::time::{Duration, Instant};

use super::blocks::Block;
use super::desk::Desk;
use super::method::{method, named};
use super::page::{claims, stage_of, Lesson};
use super::show::{block, sent};
use super::stage::{on, open_question, plan, stations, Stage};
use super::Typed;
use crate::out;
use crate::review::page::strings;
use crate::sections::said_under;
use crate::vault::{Res, Vault};

/// How many of the last blocks a brief shows while the lesson is taught; all of them before.
const LAST: usize = 8;

/// The learner's blocks after the last one the teacher was shown.
fn unseen<'a>(blocks: &'a [Block], desk: &Desk) -> Vec<&'a Block> {
    let shown = desk.shown();
    let new = blocks.iter().filter(|b| b.is_learners() && b.n > shown);
    new.collect()
}

pub(crate) fn brief(vault: &Vault, lesson: &Lesson, typed: &Typed, wait: u64) -> Res<i32> {
    let blocks = lesson.blocks()?;
    let page = lesson.page(vault)?;
    let stage = stage_of(&page, &blocks);
    let desk = Desk::of(vault, &lesson.id);
    desk.called(desk.shown())?;
    let mut said: Vec<String> = Vec::new();
    for f in method(vault, Some(stage.name()))? {
        said.push(named(f.text.trim(), &typed.exe, &lesson.id));
    }
    let goal: Vec<&str> = said_under(&page.body, "Goal")
        .into_iter()
        .map(|(_, l)| l)
        .collect();
    let mut here = format!(
        "---\n\n# Where this lesson stands\n\n- Lesson {}, stage **{}**.\n- `{}` waits up to {wait} s before it \
         says the learner is away: give the call {} s.",
        lesson.id,
        stage.name(),
        typed.run("wait"),
        wait + 30
    );
    for (what, list) in [
        ("It is about", strings(&page, "about")),
        ("Start reading at", strings(&page, "sources")),
    ] {
        if !list.is_empty() {
            here.push_str(&format!("\n- {what}: {}", list.join(", ")));
        }
    }
    here.push_str(&format!("\n\n## The goal\n{}", goal.join("\n").trim()));
    said.push(here);
    if let Some(a) = blocks.iter().find(|b| b.kind == "assess") {
        said.push(format!("## The assessment\n{}", a.text("text").trim()));
    }
    if let Some(p) = plan(&blocks) {
        said.push(format!(
            "## The plan\n{}\n```mermaid\n{}\n```\nIts nodes: {}. Now on: {}.",
            p.text("approach").trim(),
            p.text("map").trim_end(),
            stations(&blocks).join(", "),
            on(&blocks).unwrap_or("(none yet)")
        ));
    }
    let recorded = claims(&page.body).0;
    let recorded: Vec<String> = recorded
        .iter()
        .filter(|c| !c.also)
        .map(|c| format!("- {} {}", c.id, c.statement))
        .collect();
    if !recorded.is_empty() {
        said.push(format!("## The claims recorded\n{}", recorded.join("\n")));
    }
    let from = match stage {
        Stage::Teaching => blocks.len().saturating_sub(LAST),
        _ => 0,
    };
    if !blocks.is_empty() {
        let last: Vec<String> = blocks[from..]
            .iter()
            .map(|b| block(b, &blocks, true))
            .collect();
        said.push(format!(
            "## The last {} of {} blocks\n{}",
            last.len(),
            blocks.len(),
            last.join("\n\n")
        ));
    }
    println!("{}", said.join("\n\n"));
    let wait = format!("run `{}`", typed.run("wait"));
    out::next(match (stage, open_question(&blocks)) {
        (Stage::Done, _) => "the lesson is done; there is nothing to do".to_string(),
        (Stage::Abandoned, _) => {
            "the learner gave the lesson up; there is nothing to do".to_string()
        }
        _ if !unseen(&blocks, &desk).is_empty() => {
            format!("the learner sent something you have not been shown: {wait}")
        }
        (_, Some(q)) => format!("B{} waits for the learner's answer: {wait}", q.n),
        _ if blocks.is_empty() => {
            "read what the goal rests on, then ask your first question".to_string()
        }
        (Stage::Planning, _) if plan(&blocks).is_none() => {
            "the assessment is posted: work out the plan and post it".to_string()
        }
        _ => "post the next block".to_string(),
    });
    Ok(0)
}

/// Print what the learner sent since the teacher last looked, waiting for it up to `timeout` while the
/// lesson waits for the learner.
pub(crate) fn wait(vault: &Vault, lesson: &Lesson, typed: &Typed, timeout: u64) -> Res<i32> {
    if lesson.page(vault)?.field("status") == Some("waiting") {
        return Err(format!(
            "no session teaches this lesson yet: run `{}` first",
            typed.run("teach")
        ));
    }
    let desk = Desk::of(vault, &lesson.id);
    let until = Instant::now() + Duration::from_secs(timeout);
    let lock = desk.waiting_file()?;
    let mut waiting = false;
    desk.called(desk.shown())?;
    loop {
        let blocks = lesson.blocks()?;
        let new = unseen(&blocks, &desk);
        if let Some(last) = new.last() {
            desk.called(last.n)?;
            let said: Vec<String> = new.iter().map(|b| sent(b, &blocks)).collect();
            println!("{}", said.join("\n\n"));
            if new.iter().any(|b| b.kind == "abandon") {
                out::next("end your turn: there is nothing more to do");
            } else if new.iter().any(|b| b.is("agree")) {
                out::next(format!(
                    "the learner agreed to the plan; teaching has its own method: run `{}`",
                    typed.run("brief")
                ));
            }
            return Ok(0);
        }
        let over = stage_of(&lesson.page(vault)?, &blocks).over();
        if over || open_question(&blocks).is_none() {
            println!(
                "{}",
                if over {
                    "the lesson is over: there is nothing to wait for"
                } else {
                    "nothing waits for the learner: post the next block"
                }
            );
            return Ok(0);
        }
        if Instant::now() >= until {
            println!(
                "The learner has not answered: they are away. End your turn now, posting nothing; you will be \
                 prompted when they answer."
            );
            return Ok(0);
        }
        // the app reads this lock to know that somebody listens; it may be looking just now
        waiting = waiting || lock.try_lock().is_ok();
        std::thread::sleep(Duration::from_millis(300));
    }
}
