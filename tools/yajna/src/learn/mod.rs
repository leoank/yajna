//! Lessons on a codebase (ADR-0062): an `LSN` page and the blocks beside it, written by an agent
//! session through these commands and answered by the learner. The CLI prints the method, holds the
//! lesson's order and keeps an agent off the learner's side; it knows no model and starts no session.

pub(crate) mod blocks;
mod brief;
pub(crate) mod check;
pub(crate) mod desk;
pub(crate) mod driver;
pub(crate) mod method;
pub(crate) mod page;
mod post;
pub(crate) mod served;
pub(crate) mod show;
pub(crate) mod stage;
pub(crate) mod teacher;

use std::io::{IsTerminal, Read};
use std::path::Path;

use serde_json::{json, Map, Value};

use crate::cli::LearnAction;
use crate::frontmatter::{edit_page, set_fields, set_line};
use crate::learn::blocks::Block;
use crate::learn::page::{nested, pages, parent, stage_of, went_off, Lesson};
use crate::learn::stage::{open_question, waits as rests, Stage};
use crate::new::agent_harness;
use crate::out;
use crate::review::resolve::flow_list;
use crate::review::update::one_line;
use crate::session::{instant, STALE_DAYS};
use crate::vault::{
    date_of, iso_minutes, rel, slugify, At, Page, Res, Vault, AUTHOR_RE, ID_FULL_RE,
};
use crate::yamlfmt::title_scalar;

/// How long `wait` waits, in seconds: under the ten minutes a harness gives one command.
pub(crate) const WAIT: u64 = 540;

/// This lesson's commands as they are typed: the binary by its path, since the `yajna` a session finds
/// may be another version.
pub(crate) struct Typed {
    pub exe: String,
    pub id: String,
}

impl Typed {
    pub fn of(id: &str) -> Typed {
        let exe = std::env::current_exe().map(|p| p.display().to_string());
        let exe = exe.unwrap_or_else(|_| "yajna".to_string());
        let exe = shlex::try_quote(&exe).map_or(exe.clone(), |q| q.into_owned());
        Typed {
            exe,
            id: id.to_string(),
        }
    }

    pub fn run(&self, verb: &str) -> String {
        format!("{} learn {verb} {}", self.exe, self.id)
    }
}

pub fn run(vault: &Vault, action: &LearnAction) -> Res<i32> {
    match action {
        LearnAction::Start { goal, about } => {
            let by = teacher(vault).unwrap_or_else(|_| vault.default_author());
            let lesson = start(vault, &goal.join(" "), about, &by)?;
            begin(vault, &lesson)?;
            println!("{}", rel(&lesson.path, &vault.root));
            Ok(0)
        }
        LearnAction::Tangent {
            lesson,
            question,
            on,
        } => {
            let by = learner(vault)?;
            let lesson = Lesson::find(vault, lesson)?;
            let tangent = tangent(vault, &lesson, *on, None, &question.join(" "), &by)?;
            begin(vault, &tangent)?;
            println!("{}", rel(&tangent.path, &vault.root));
            Ok(0)
        }
        LearnAction::Link { lesson, file } => {
            let tangent = Lesson::find(vault, lesson)?;
            let by = teacher(vault)?;
            attach_again(vault, &tangent, &by)?;
            let (lesson, block) = post::link(vault, &tangent, given(file.as_deref())?, &by)?;
            said(vault, &lesson, &block, true);
            Ok(0)
        }
        LearnAction::Teach { lesson } | LearnAction::Brief { lesson } => {
            let lesson = Lesson::find(vault, lesson)?;
            attach(vault, &lesson, &teacher(vault)?)?;
            brief::brief(vault, &lesson, &Typed::of(&lesson.id), waits())
        }
        LearnAction::Post { lesson, kind, file } => {
            let lesson = Lesson::find(vault, lesson)?;
            let by = teacher(vault)?;
            let body = given(file.as_deref())?;
            attach_again(vault, &lesson, &by)?;
            let typed = Typed::of(&lesson.id);
            let run = |verb: &str| typed.run(verb);
            let (block, page) = post::teachers(vault, &lesson, kind, body, &by, &run)?;
            let desk = desk::Desk::of(vault, &lesson.id);
            desk.called(desk.shown())?;
            said(vault, &lesson, &block, page);
            let blocks = lesson.blocks()?;
            if open_question(&blocks).is_some_and(|q| q.n == block.n) {
                out::next(format!("run `{}`", run("wait")));
            } else if stage_of(&lesson.page(vault)?, &blocks) == Stage::Tangent {
                out::next(format!("when you have said it all, run `{}`", run("wait")));
            } else if kind == "assess" {
                out::next(format!(
                    "the plan has its own method: run `{}`",
                    run("brief")
                ));
            }
            Ok(0)
        }
        LearnAction::Wait { lesson, timeout } => {
            let lesson = Lesson::find(vault, lesson)?;
            attach_again(vault, &lesson, &teacher(vault)?)?;
            brief::wait(
                vault,
                &lesson,
                &Typed::of(&lesson.id),
                timeout.unwrap_or_else(waits),
            )
        }
        LearnAction::Answer { lesson, kind } => {
            let by = learner(vault)?;
            let lesson = Lesson::find(vault, lesson)?;
            let (block, page) = post::learners(vault, &lesson, kind, given(None)?, &by)?;
            said(vault, &lesson, &block, page);
            Ok(0)
        }
        LearnAction::Abandon { lesson, text } => {
            let by = learner(vault)?;
            let lesson = Lesson::find(vault, lesson)?;
            let mut body = Map::new();
            body.insert("text".into(), text.join(" ").into());
            let (block, page) = post::learners(vault, &lesson, "abandon", body, &by)?;
            said(vault, &lesson, &block, page);
            Ok(0)
        }
        LearnAction::Show { lesson, json } => show(vault, &Lesson::find(vault, lesson)?, *json),
        LearnAction::List { open, json } => {
            list(vault, *open, *json);
            Ok(0)
        }
        LearnAction::Doctor => doctor(vault),
        LearnAction::Method { stage, sources } => {
            for f in method::method(vault, stage.as_deref())? {
                if *sources {
                    println!("{}  {}", f.name, f.file.as_deref().unwrap_or("yajna's own"));
                } else {
                    println!("{}\n", f.text.trim());
                }
            }
            Ok(0)
        }
    }
}

/// How long `wait` waits here: what this machine's `learn.toml` says, else [`WAIT`].
///
/// A teacher somebody started by hand is not stopped by a setting that is wrong.
fn waits() -> u64 {
    let wait = driver::config().map(|cfg| cfg.wait);
    if let Err(why) = &wait {
        out::warn(why);
    }
    wait.ok().flatten().unwrap_or(WAIT)
}

/// Get a teacher for a lesson just made, or say how it gets one.
fn begin(vault: &Vault, lesson: &Lesson) -> Res<()> {
    let by_hand = || {
        out::next(format!(
            "in an agent's session here, run `yajna learn teach {}`",
            lesson.id
        ))
    };
    let runner = driver::config().and_then(|cfg| driver::driver(&cfg));
    let started = match runner {
        Ok(None) => {
            by_hand();
            return Ok(());
        }
        Ok(Some(d)) => {
            teacher::start(vault, lesson, d.as_ref()).map_err(|why| why.why().to_string())
        }
        Err(why) => Err(why),
    };
    match started {
        Ok(session) => {
            out::note(format!("its teacher is session {session}"));
            if !teacher::watched(vault) {
                out::next(
                    "yajna serve: with none running here, nobody wakes the teacher after you were away",
                );
            }
        }
        Err(why) => {
            out::warn(format!("no teacher was started: {why}"));
            by_hand();
        }
    }
    Ok(())
}

/// `yajna learn doctor`: what a start would meet.
fn doctor(vault: &Vault) -> Res<i32> {
    let runner = driver::config().and_then(|cfg| driver::driver(&cfg));
    let mut found: Vec<(bool, String)> = Vec::new();
    match runner {
        Err(why) => found.push((false, why)),
        Ok(None) => found.push((
            true,
            format!(
                "teachers are started by hand, with `yajna learn teach`: {} names none",
                driver::config_path().display()
            ),
        )),
        Ok(Some(d)) => {
            let root = vault.root.canonicalize().unwrap_or(vault.root.clone());
            found.extend(d.check(&root));
            found.push(if teacher::watched(vault) {
                (true, "a server watches the lessons here".to_string())
            } else {
                (false, "no server watches the lessons here, so a teacher whose learner was away is not woken: yajna serve".to_string())
            });
        }
    }
    for (ok, what) in &found {
        println!("{}  {what}", if *ok { "ok" } else { "no" });
    }
    Ok(i32::from(found.iter().any(|(ok, _)| !ok)))
}

/// Every file a command changed, and last the block.
fn said(vault: &Vault, lesson: &Lesson, block: &Block, page: bool) {
    if page {
        println!("{}", rel(&lesson.path, &vault.root));
    }
    let id = block.text("id");
    let id = if id.is_empty() {
        String::new()
    } else {
        format!(" {id}")
    };
    println!(
        "{}: B{}{id}",
        rel(&lesson.blocks_file(), &vault.root),
        block.n
    );
}

/// A block's fields, as JSON on stdin or in a file.
fn given(file: Option<&Path>) -> Res<Map<String, Value>> {
    let text = match file {
        Some(f) => std::fs::read_to_string(f).at(f)?,
        None if std::io::stdin().is_terminal() => {
            return Err(out::usage(
                "the block is read as JSON from stdin, such as {\"text\": \"…\"}",
            ))
        }
        None => {
            let mut text = String::new();
            let read = std::io::stdin().read_to_string(&mut text);
            read.map_err(|e| format!("stdin: {e}"))?;
            text
        }
    };
    match serde_json::from_str(&text) {
        Ok(Value::Object(body)) => Ok(body),
        Ok(_) => Err("the block is not a JSON object".to_string()),
        Err(e) => Err(format!("the block is not JSON: {e}")),
    }
}

// --- who is who --------------------------------------------------------------------------

/// Who teaches: the agent the caller names, else the agent of the harness it runs in, which a session
/// yajna started has not been told to name.
pub(crate) fn teacher(vault: &Vault) -> Res<String> {
    let named = vault.default_author();
    if named.starts_with("agent:") {
        return Ok(named);
    }
    let harness = match agent_harness().0.as_str() {
        "" => None,
        "claude-code" => Some("claude".to_string()),
        other => Some(slugify(other)),
    };
    let by = harness.map(|h| format!("agent:{h}"));
    by.filter(|by| AUTHOR_RE.is_match(by)).ok_or_else(|| {
        format!("a lesson is taught by an agent, and you are {named}: --author agent:<name>, or YAJNA_AUTHOR")
    })
}

/// Who learns: a person, at a terminal of their own. An agent that did not name itself is still one.
fn learner(vault: &Vault) -> Res<String> {
    let by = vault.default_author();
    if by.starts_with("agent:") || in_a_session() {
        let who = if by.starts_with("agent:") {
            &by
        } else {
            "this is an agent's session"
        };
        return Err(format!(
            "the learner's side of a lesson is a person's to write: {who}"
        ));
    }
    Ok(by)
}

/// Whether this runs in an agent's session, by what its harness puts in the environment.
fn in_a_session() -> bool {
    let (harness, session, _) = agent_harness();
    !harness.is_empty() || !session.is_empty()
}

/// Write the calling session on the lesson's page, which starts a lesson that waited; a session that
/// comes later takes the lesson over.
fn attach(vault: &Vault, lesson: &Lesson, by: &str) -> Res<()> {
    let _held = lesson.hold()?;
    let page = lesson.page(vault)?;
    let status = page.field("status").unwrap_or("waiting");
    if !["waiting", "open"].contains(&status) {
        return Ok(());
    }
    let (harness, session, host) = agent_harness();
    one_lesson(vault, &page, &session)?;
    let now = iso_minutes(&vault.now());
    let mut fields: Vec<(&str, &str)> = Vec::new();
    if status == "waiting" {
        fields.push(("status", "open"));
    }
    if page.field("started").is_none() {
        fields.push(("started", &now));
    }
    if page.field("teacher") != Some(by) {
        fields.push(("teacher", by));
    }
    let where_ = [
        ("harness", &harness),
        ("session_id", &session),
        ("host", &host),
    ];
    for (key, value) in where_ {
        if !value.is_empty() && page.field(key) != Some(value) {
            fields.push((key, value));
        }
    }
    if !fields.is_empty() {
        set_fields(&lesson.path, &fields)?;
    }
    // a teacher whose harness names no session is not the session that was there
    if session.is_empty() && page.field("teacher").is_some_and(|t| t != by) {
        let keys = where_.iter().filter(|(_, value)| value.is_empty());
        let nulls: Vec<String> = keys.map(|(key, _)| format!("{key}: null")).collect();
        return edit_page(&lesson.path, |fm| {
            for line in &nulls {
                set_line(fm, line, "teacher");
            }
        });
    }
    Ok(())
}

/// Refuse a fork that goes on with the lesson it came from, which would take it from its teacher, and a
/// teacher that takes a tangent of its own lesson on in the same session (ADR-0065).
fn one_lesson(vault: &Vault, page: &Page, session: &str) -> Res<()> {
    if session.is_empty() {
        return Ok(());
    }
    let id = page.id().unwrap_or_default();
    let its = |p: &Page| p.field("session_id") == Some(session);
    if let Some(from) = parent(page) {
        return match vault.find_a("lesson", from) {
            Ok(p) if its(&p) => Err(format!(
                "this session teaches {from}, and {id} is a tangent of it: a fork of this session teaches that\n\
                 next: in a terminal of its own, `claude --resume {session} --fork-session`, and there `{}`",
                Typed::of(id).run("teach")
            )),
            _ => Ok(()),
        };
    }
    let off = page::tangents(vault, id).into_iter().find(its);
    off.map_or(Ok(()), |t| {
        let tangent = t.id().unwrap_or_default();
        Err(format!(
            "this session teaches {tangent}, a tangent of {id}, which goes on with its own teacher\nnext: run `{}`",
            Typed::of(tangent).run("brief")
        ))
    })
}

/// `attach`, for a lesson a session has begun.
fn attach_again(vault: &Vault, lesson: &Lesson, by: &str) -> Res<()> {
    let page = lesson.page(vault)?;
    let session = agent_harness().1;
    // a fork goes on as its transcript suggests, with the lesson it came from, before it has done what it was
    // told; only `teach` and `brief` take a lesson over (ADR-0065)
    // saarthi's own ID, which a page has when the harness's was not known yet, says nothing of who asks
    let named = page
        .field("session_id")
        .filter(|s| !s.is_empty() && !s.starts_with("s_"));
    let other = named.is_some_and(|s| s != session);
    if !session.is_empty() && other && page.field("status") == Some("open") {
        one_lesson(vault, &page, &session)?;
        return Err(format!(
            "another session teaches {}: if you are a fork of it, do what you were started with; to take it over, run `{}`",
            lesson.id,
            Typed::of(&lesson.id).run("teach")
        ));
    }
    match page.field("status") {
        Some("open") => attach(vault, lesson, by),
        _ => Ok(()),
    }
}

/// The open lesson that this session, by its harness's ID, teaches, when it has no session page of its
/// own: the lesson is its record (ADR-0062).
pub(crate) fn only_teaches(vault: &Vault) -> Option<String> {
    let session = agent_harness().1;
    if session.is_empty() {
        return None;
    }
    let its = |p: &Page| p.field("session_id") == Some(&session);
    // one a server started has the lesson before it takes it on
    let open = |p: &Page| matches!(p.field("status"), Some("waiting" | "open"));
    let lesson = pages(vault).into_iter().find(|p| open(p) && its(p))?;
    let working = crate::session::sessions(vault).iter().any(its);
    (!working).then(|| lesson.id().unwrap_or_default().to_string())
}

/// Refuse a session page or a log line from a session that only teaches.
pub(crate) fn refuse_teacher(vault: &Vault) -> Res<()> {
    match only_teaches(vault) {
        Some(id) => Err(format!(
            "this session teaches {id}; the lesson is its record\nnext: run `{}`",
            Typed::of(&id).run("brief")
        )),
        None => Ok(()),
    }
}

// --- starting, showing, listing ------------------------------------------------------------

/// Make a lesson's page: what the learner asked, and the pages and files it is about.
pub(crate) fn start(vault: &Vault, goal: &str, about: &[String], by: &str) -> Res<Lesson> {
    let goal = goal.trim();
    let asks = one_sentence(goal);
    if asks.is_empty() {
        return Err(out::usage("say what you want to understand"));
    }
    let (mut ids, mut sources): (Vec<String>, Vec<String>) = Default::default();
    for a in about {
        if ID_FULL_RE.is_match(&a.to_uppercase()) || ID_FULL_RE.is_match(a) {
            ids.push(a.clone());
        } else {
            sources.push(source(vault, a)?);
        }
    }
    let ids = vault.current_ids(&ids)?;
    let project = project_of(vault, &ids, &sources)?;
    let quoted: Vec<String> = sources.iter().map(|s| title_scalar(s)).collect();
    write_page(
        vault,
        goal,
        by,
        project.as_deref(),
        &[
            ("kind", "teach"),
            ("about", &flow_list(&ids)),
            ("sources", &flow_list(&quoted)),
        ],
    )
}

/// Write a new lesson's page, its fields those of `more` where they are not a lesson's usual ones.
fn write_page(
    vault: &Vault,
    goal: &str,
    by: &str,
    project: Option<&str>,
    more: &[(&str, &str)],
) -> Res<Lesson> {
    let asks = one_sentence(goal);
    let id = vault.allocate("LSN")?;
    // the learner is a person: whoever ran this, else the notebook's owner
    let learner = if by.starts_with("agent:") {
        &vault.author
    } else {
        by
    };
    let (line, goal, created) = (title_scalar(&asks), nested(goal), date_of(&vault.now()));
    let mut fields = vec![
        ("id", id.as_str()),
        ("title", &line),
        ("asks", &line),
        ("project", project.unwrap_or("null")),
        ("parent", "null"),
        ("from", "null"),
        ("about", "[]"),
        ("sources", "[]"),
        ("claims", "[]"),
        ("range", "null"),
        ("learner", learner),
        ("created", &created),
        ("author", by),
        ("goal", &goal),
    ];
    fields.retain(|(key, _)| !more.iter().any(|(k, _)| k == key));
    fields.extend(more);
    let text = vault.render("lesson", &fields)?;
    let home = match project {
        Some(p) => vault.project_dir(p)?,
        None => vault.notes.clone(),
    };
    let path = home
        .join("lessons")
        .join(format!("{id}-{}.md", slugify(&asks)));
    let dir = path.parent().unwrap_or(&home);
    std::fs::create_dir_all(dir).at(dir)?;
    crate::vault::write_new(&path, &text)?;
    Ok(Lesson { id, path })
}

/// Make a tangent of a lesson: a lesson of its own, about the block `on` of the other, whose first words are the
/// learner's question (ADR-0065).
pub(crate) fn tangent(
    vault: &Vault,
    lesson: &Lesson,
    on: u64,
    quote: Option<&str>,
    question: &str,
    by: &str,
) -> Res<Lesson> {
    let question = question.trim();
    let asks = one_sentence(question);
    if asks.is_empty() {
        return Err(out::usage("say what you want to ask"));
    }
    let page = lesson.page(vault)?;
    if let Some(from) = parent(&page) {
        return Err(format!(
            "{} is a tangent already: ask in it, or go off from {from} again",
            lesson.id
        ));
    }
    let shown = |b: &Block| b.n == on && !b.is_learners();
    if !lesson.blocks()?.iter().any(shown) {
        return Err(format!(
            "B{on} is nothing a teacher showed in {}",
            lesson.id
        ));
    }
    let from = format!("B{on}");
    let made = write_page(
        vault,
        question,
        by,
        page.field("project"),
        &[("kind", "tangent"), ("parent", &lesson.id), ("from", &from)],
    )?;
    let mut body = Map::new();
    body.insert("text".into(), question.into());
    if let Some(quote) = quote {
        body.insert("quote".into(), quote.into());
    }
    post::learners(vault, &made, "note", body, by)?;
    Ok(made)
}

/// The line a goal is listed by: its first, or when that is long its first sentence. The page has it
/// whole.
fn one_sentence(goal: &str) -> String {
    let line = one_line(&[goal.lines().next().unwrap_or("").to_string()]);
    let ends = [". ", "? ", "! "].iter().filter_map(|e| line.find(e));
    match ends.min() {
        Some(end) if line.chars().count() > 100 => line[..=end].to_string(),
        _ => line,
    }
}

/// A file or a directory a lesson is about, from the notebook's root.
fn source(vault: &Vault, given: &str) -> Res<String> {
    let path = Path::new(given.trim_end_matches('/'));
    let full = vault.root.join(path);
    let full = full.canonicalize().map_err(|_| {
        format!("--about {given}: no such page or file; a path is from the notebook's root")
    })?;
    let root = vault.root.canonicalize().unwrap_or(vault.root.clone());
    match full.strip_prefix(&root) {
        Ok(p) if p != Path::new("") => Ok(p
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/")),
        _ => Err(format!("--about {given}: it is not inside the notebook")),
    }
}

/// The project whose lesson it is: a project notebook's own; in a lab that of the first page or
/// `code/<slug>/` it is about, when one has it.
fn project_of(vault: &Vault, about: &[String], sources: &[String]) -> Res<Option<String>> {
    if vault.is_project() {
        return vault.single_project().map(Some);
    }
    for id in about {
        let page = vault.find(id)?;
        let project = match page.field("type") {
            Some("project") => page.id(),
            _ => page.field("project"),
        };
        if let Some(p) = project.filter(|p| !p.contains('/')) {
            return Ok(Some(p.to_string()));
        }
    }
    let slugs = sources.iter().filter_map(|s| s.strip_prefix("code/"));
    let mut projects = slugs.filter_map(|s| {
        crate::review::resolve::project_by_slug(vault, s.split('/').next().unwrap_or(s))
    });
    Ok(projects.next())
}

/// A lesson in lists: its line, where it stands, and whether it waits for the learner.
pub(crate) struct Listed {
    pub page: Page,
    pub stage: Stage,
    /// whether a question is open
    pub waits: bool,
    /// something is open and nothing was said for [`STALE_DAYS`]
    pub stale: bool,
    /// the number of its last block
    pub n: u64,
    /// when something was last said, else when it was made
    pub active: Option<String>,
}

impl Listed {
    /// Whether the learner has something to do here: a tangent that was answered rests, and asks for nothing.
    fn asks(&self) -> bool {
        self.waits && parent(&self.page).is_none()
    }
}

pub(crate) fn listed(vault: &Vault, page: Page) -> Res<Listed> {
    let blocks = Lesson::of(&page).readable()?;
    let stage = stage_of(&page, &blocks);
    let waits = rests(stage, &blocks);
    let last = blocks.last().map(|b| b.text("at").to_string());
    let quiet = last.as_deref().and_then(instant).is_some_and(|t| {
        let quiet = vault.now().timestamp().duration_since(t);
        quiet > jiff::SignedDuration::from_hours(24 * STALE_DAYS)
    });
    Ok(Listed {
        stage,
        waits,
        stale: waits && quiet && parent(&page).is_none(),
        n: blocks.last().map_or(0, |b| b.n),
        active: last.or_else(|| page.field("created").map(str::to_string)),
        page,
    })
}

/// Every lesson, those that wait for the learner first, then those under way, then the newest.
pub(crate) fn all(vault: &Vault) -> Vec<Listed> {
    let mut out: Vec<Listed> = pages(vault)
        .into_iter()
        .filter_map(|p| listed(vault, p).ok())
        .collect();
    out.sort_by(|a, b| {
        let key = |l: &Listed| (!l.asks(), l.stage.over());
        let newest = b
            .page
            .id()
            .map(|id| id.to_string())
            .cmp(&a.page.id().map(|id| id.to_string()));
        key(a).cmp(&key(b)).then(newest)
    });
    out
}

/// A lesson's summary, as the lists of the CLI and of the app give it.
pub(crate) fn summary(vault: &Vault, l: &Listed) -> Value {
    let f = |k: &str| l.page.field(k);
    json!({
        "id": f("id"), "title": f("title"), "asks": f("asks"), "found": f("found"),
        "kind": f("kind"), "status": f("status"), "stage": l.stage.name(), "waits": l.waits,
        "stale": l.stale, "n": l.n, "active": l.active, "project": f("project"),
        "parent": parent(&l.page), "on": parent(&l.page).and(went_off(&l.page)),
        "created": f("created"), "path": rel(&l.page.path, &vault.root),
    })
}

fn list(vault: &Vault, open: bool, json: bool) {
    let lessons = all(vault).into_iter().filter(|l| !open || !l.stage.over());
    let rows = lessons.map(|l| {
        let state = match (l.stale, l.asks()) {
            (true, _) => "stale: waits for you",
            (_, true) => "waits for you",
            _ => "",
        };
        let f = |k: &str| l.page.field(k).unwrap_or("").to_string();
        let of = parent(&l.page).map_or(String::new(), |p| format!(" (of {p})"));
        let cells = vec![
            f("id"),
            l.stage.name().to_string(),
            state.to_string(),
            f("asks") + &of,
        ];
        (summary(vault, &l), cells)
    });
    out::list_columns(json, rows.collect(), "no lessons");
}

fn show(vault: &Vault, lesson: &Lesson, json: bool) -> Res<i32> {
    let page = lesson.page(vault)?;
    let blocks = lesson.blocks()?;
    let l = listed(vault, page)?;
    let seen = show::for_learner(&blocks, l.stage.over());
    if json {
        let mut v = summary(vault, &l);
        v["blocks"] = seen.into_iter().map(Value::Object).collect();
        out::json(&v);
        return Ok(0);
    }
    let seen: Vec<Block> = seen
        .into_iter()
        .zip(&blocks)
        .map(|(all, b)| Block { all, ..b.clone() })
        .collect();
    println!(
        "# {}\n\n{} · {}",
        l.page.field("asks").unwrap_or(""),
        lesson.id,
        l.stage.name()
    );
    for b in &seen {
        println!("\n{}", show::block(b, &seen, false));
    }
    Ok(0)
}
