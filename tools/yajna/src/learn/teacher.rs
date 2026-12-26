//! A lesson's teacher as a server sees it: what it is doing, and when it is to be woken. A session is
//! nudged on events, a learner's write or a change of the session's state, and once for what it is
//! nudged about; what that was is kept in the checkout, so that two servers wake it once.

use std::collections::{BTreeSet, HashMap};
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime};

use serde_json::{json, Value};

use super::desk::Desk;
use super::driver::{config, driver, Driver, Failed, Works};
use super::page::{pages, parent, stage_of, Lesson};
use super::stage::{waits, Stage};
use super::Typed;
use crate::frontmatter::set_fields;
use crate::review::page::worktree_roots;
use crate::vault::{At, Page, Res, Vault};

/// How long a teacher nobody can ask may be quiet before it is said to have stopped.
const QUIET: Duration = Duration::from_secs(60);

/// How often the lessons are looked at though nothing was heard: a learner may answer from a terminal, and
/// a node that was away may be back.
const LOOK: Duration = Duration::from_secs(15);

/// What starts teachers here, or why nothing does.
type Runner = Result<Option<Arc<dyn Driver>>, String>;

/// Why a teacher is woken.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Why {
    /// the learner sent something it has not been shown
    Answered,
    /// its turn ended and the lesson waits for nothing
    Stopped,
}

/// Where a lesson stands, for deciding whether its teacher is to be woken.
#[derive(Debug, Clone)]
struct Stand {
    id: String,
    session: Option<String>,
    stage: Stage,
    /// the number of the last block
    n: u64,
    /// the next word is the learner's
    waits: bool,
    /// the learner sent something the teacher has not been shown
    unseen: bool,
    /// a `yajna learn wait` runs
    listens: bool,
    /// its teacher has worked in this checkout: another has a copy of the lesson as it was committed
    here: bool,
}

fn stand(vault: &Vault, page: &Page) -> Res<Stand> {
    let lesson = Lesson::of(page);
    let blocks = lesson.readable()?;
    let desk = Desk::of(vault, &lesson.id);
    let shown = desk.shown();
    let session = page.field("session_id").filter(|s| !s.is_empty());
    let stage = stage_of(page, &blocks);
    Ok(Stand {
        session: session.map(str::to_string),
        stage,
        n: blocks.last().map_or(0, |b| b.n),
        waits: waits(stage, &blocks),
        unseen: blocks.iter().any(|b| b.is_sent() && b.n > shown),
        listens: desk.is_waiting(),
        here: desk.last_call().is_some(),
        id: lesson.id,
    })
}

/// Why the teacher of a lesson is to be woken now, if it is. One in the middle of a turn finds what
/// was sent at its next `wait`; one that has not taken the lesson yet is its owner's to look at.
fn due(s: &Stand, works: Option<Works>) -> Option<Why> {
    let at_rest = matches!(works, Some(Works::Idle | Works::Ended));
    if !at_rest || !s.here || s.listens || s.stage.over() || s.stage == Stage::Waiting {
        None
    } else if s.unseen {
        Some(Why::Answered)
    } else if !s.waits {
        Some(Why::Stopped)
    } else {
        None
    }
}

/// What a teacher was last woken for: the lesson's last block then, and why.
struct Nudged(File);

impl Nudged {
    /// Held by one server at a time, from the look to the nudge.
    fn hold(vault: &Vault, id: &str) -> Res<Nudged> {
        let desk = Desk::of(vault, id);
        desk.make()?;
        let path = desk.file("nudge");
        let mut open = OpenOptions::new();
        open.append(true).create(true);
        let file = open.open(&path).at(&path)?;
        file.lock().at(&path)?;
        Ok(Nudged(file))
    }

    fn set(&mut self, s: &Stand, why: Why) {
        let _ = self.0.set_len(0);
        let _ = self.0.write_all(format!("{} {why:?}\n", s.n).as_bytes());
    }
}

/// Whether the teacher was woken for this already.
fn woken(vault: &Vault, s: &Stand, why: Why) -> bool {
    let said = std::fs::read_to_string(Desk::of(vault, &s.id).file("nudge"));
    said.is_ok_and(|t| t.trim() == format!("{} {why:?}", s.n))
}

fn line(s: &Stand, why: Why) -> String {
    let typed = Typed::of(&s.id);
    match why {
        _ if s.stage == Stage::Waiting => sentence(&typed),
        Why::Answered => format!(
            "The learner answered in {}. Run: {}",
            s.id,
            typed.run("wait")
        ),
        Why::Stopped => format!(
            "{} is not finished and waits for nothing. Run: {}",
            s.id,
            typed.run("brief")
        ),
    }
}

/// What a session is started with; the method is what the command prints.
fn sentence(typed: &Typed) -> String {
    format!(
        "You are the teacher of lesson {} in this notebook. Run `{}` and do what it prints.",
        typed.id,
        typed.run("teach")
    )
}

/// Wake the session, resuming it when it is there no more; whether it was, since it is not when it was
/// already for this. `by_hand`, it is whatever it was woken for.
fn nudge(
    vault: &Vault,
    s: &Stand,
    why: Why,
    driver: &dyn Driver,
    by_hand: bool,
) -> Result<bool, Failed> {
    let session = s.session.as_deref().unwrap_or("");
    let mut nudged = Nudged::hold(vault, &s.id).map_err(Failed::Unreached)?;
    if !by_hand && woken(vault, s, why) {
        return Ok(false);
    }
    let text = line(s, why);
    let mut done = driver.prompt(session, &text);
    if let Err(Failed::Refused(_)) = done {
        done = driver.resume(session, &text).and_then(|now| {
            // it went on as another session, and the lesson is that one's from here on
            if now != session {
                let lesson = Lesson::find(vault, &s.id).map_err(Failed::Refused)?;
                took(&lesson, now)?;
            }
            Ok(())
        });
    }
    // a hub that could not be asked is asked again when it is back
    if !matches!(done, Err(Failed::Unreached(_))) {
        nudged.set(s, why);
    }
    done.map(|()| true)
}

/// Start a session on a lesson and write it on the lesson's page.
pub(crate) fn start(vault: &Vault, lesson: &Lesson, driver: &dyn Driver) -> Result<String, Failed> {
    let page = lesson.page(vault).map_err(Failed::Refused)?;
    // a start whose answer was lost may have started one all the same. It is none that a lesson names: this one's is
    // why another is asked for, and a fork may have the label of the lesson it came from
    let lessons: Vec<Page> = pages(vault);
    let named: Vec<&str> = lessons
        .iter()
        .filter_map(|p| p.field("session_id"))
        .collect();
    let there = driver.find(("yajna.lesson", &lesson.id), &named)?;
    if let Some(session) = there.into_iter().next() {
        return took(lesson, session);
    }
    let typed = Typed::of(&lesson.id);
    let notebook = vault.namespace().unwrap_or("");
    let labels = [
        ("yajna.lesson", lesson.id.as_str()),
        ("yajna.notebook", notebook),
    ];
    let root = vault.root.canonicalize().unwrap_or(vault.root.clone());
    let session = match forked(vault, &page, driver, &root, &labels)? {
        Some(session) => session,
        None => driver.start(&root, &sentence(&typed), &labels)?,
    };
    took(lesson, session)
}

/// The teacher of a tangent: a fork of the lesson's own, which knows all that was said (ADR-0065). None for a
/// lesson, and where there is nothing to fork: the brief tells a new session what it needs.
fn forked(
    vault: &Vault,
    page: &Page,
    driver: &dyn Driver,
    root: &Path,
    labels: &[(&str, &str)],
) -> Result<Option<String>, Failed> {
    let Some(from) = parent(page) else {
        return Ok(None);
    };
    let lesson = Lesson::find(vault, from).and_then(|l| l.page(vault));
    let lesson = lesson.map_err(Failed::Refused)?;
    let Some(session) = lesson.field("session_id").filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    let typed = Typed::of(page.id().unwrap_or_default());
    let text = format!(
        "You are now a fork of the teacher of {from}, who goes on with that lesson without you: from here on, \
         do nothing more on {from}. The learner went off on a tangent, {}, and you are its teacher. Run `{}` and do \
         what it prints.",
        typed.id,
        typed.run("teach")
    );
    match driver.fork(session, root, &text, labels) {
        Ok(session) => Ok(Some(session)),
        Err(Failed::Refused(_)) => Ok(None),
        Err(why) => Err(why),
    }
}

/// Write the session a lesson is taught in on its page.
fn took(lesson: &Lesson, session: String) -> Result<String, Failed> {
    let _held = lesson.hold().map_err(Failed::Refused)?;
    set_fields(&lesson.path, &[("session_id", &session)]).map_err(Failed::Refused)?;
    Ok(session)
}

/// The teachers of one checkout's lessons, for every part of a server that shows it.
pub(crate) struct Teachers {
    root: PathBuf,
    runner: Runner,
    /// lessons whose teacher could not be started or woken: when, and why
    failed: Mutex<HashMap<String, (SystemTime, String)>>,
    /// lessons whose teacher is still to be woken, since it could not be asked, and why
    late: Mutex<HashMap<String, String>>,
    /// lessons whose teacher is being started or woken now
    calling: Mutex<BTreeSet<String>>,
    look: Mutex<Option<Sender<()>>>,
}

impl Teachers {
    fn new(root: PathBuf, runner: Runner) -> Teachers {
        Teachers {
            root,
            runner,
            failed: Mutex::default(),
            late: Mutex::default(),
            calling: Mutex::default(),
            look: Mutex::default(),
        }
    }

    /// The teachers of the checkout at `root`, watched from the first time they are asked for.
    pub fn of(root: &Path) -> Arc<Teachers> {
        static RUNNER: OnceLock<Runner> = OnceLock::new();
        static ALL: LazyLock<Mutex<HashMap<PathBuf, Arc<Teachers>>>> =
            LazyLock::new(Mutex::default);
        let mut all = ALL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(t) = all.get(root) {
            return t.clone();
        }
        let runner = RUNNER.get_or_init(|| {
            let runner = config().and_then(|cfg| driver(&cfg));
            if let Err(why) = &runner {
                crate::out::note(format!("no teacher is started from here: {why}"));
            }
            runner
        });
        let t = Arc::new(Teachers::new(root.to_path_buf(), runner.clone()));
        t.clone().watch();
        all.insert(root.to_path_buf(), t.clone());
        t
    }

    /// Look at the lessons whenever a session changes or a learner writes, for as long as the checkout
    /// is there.
    fn watch(self: Arc<Self>) {
        let Ok(Some(driver)) = &self.runner else {
            return;
        };
        let (tx, rx) = channel();
        driver.tell(tx.clone());
        *self.look.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
        std::thread::spawn(move || {
            // by which a command knows that somebody watches
            let _watching = watching_file(&self.root).and_then(|f| {
                f.lock_shared().ok()?;
                Some(f)
            });
            while self.root.is_dir() {
                self.round();
                if rx.recv_timeout(LOOK) == Err(RecvTimeoutError::Disconnected) {
                    break;
                }
                while rx.try_recv().is_ok() {}
            }
        });
    }

    /// Watch the lessons of every worktree of this notebook, though nobody has opened it yet: one may have
    /// been answered while no server ran.
    pub fn of_worktrees(vault: Vault) {
        std::thread::spawn(move || {
            if Teachers::of(&vault.root).driver().is_some() {
                for root in worktree_roots(&vault) {
                    Teachers::of(&root);
                }
            }
        });
    }

    /// The learner wrote something.
    pub fn wrote(&self) {
        if let Some(tx) = &*self.look.lock().unwrap_or_else(|e| e.into_inner()) {
            let _ = tx.send(());
        }
    }

    fn driver(&self) -> Option<&dyn Driver> {
        self.runner.as_ref().ok()?.as_deref()
    }

    fn failures(&self) -> MutexGuard<'_, HashMap<String, (SystemTime, String)>> {
        self.failed.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Keep what came of a start or a nudge: a refusal leaves the lesson without a teacher.
    fn keep<T>(&self, id: &str, done: &Result<T, Failed>) {
        match done {
            Ok(_) => self.failures().remove(id),
            Err(why) => {
                let why = (SystemTime::now(), why.why().to_string());
                self.failures().insert(id.to_string(), why)
            }
        };
    }

    /// Why a lesson has no teacher, unless one took it up since, by hand or from another server.
    fn lost(&self, vault: &Vault, id: &str) -> Option<String> {
        let (when, why) = self.failures().get(id).cloned()?;
        let since = Desk::of(vault, id).last_call().is_some_and(|t| t > when);
        (!since).then_some(why)
    }

    /// Start or wake the teacher of one lesson, one at a time.
    fn alone<T>(&self, id: &str, f: impl FnOnce() -> Result<T, Failed>) -> Result<T, Failed> {
        if !self.calling().insert(id.to_string()) {
            return Err(Failed::Refused("a teacher is being called already".into()));
        }
        let done = f();
        self.calling().remove(id);
        done
    }

    fn late(&self) -> MutexGuard<'_, HashMap<String, String>> {
        self.late.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn calling(&self) -> MutexGuard<'_, BTreeSet<String>> {
        self.calling.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Wake each teacher that is to be.
    fn round(&self) {
        let (Some(driver), Ok(vault)) = (self.driver(), Vault::open(self.root.clone())) else {
            return;
        };
        for page in pages(&vault) {
            let open = matches!(page.field("status"), Some("open"));
            let Some(s) = stand(&vault, &page).ok().filter(|_| open) else {
                continue;
            };
            let works = s.session.as_deref().and_then(|id| driver.works(id));
            let Some(why) = due(&s, works) else { continue };
            let done = nudge(&vault, &s, why, driver, false);
            match &done {
                // tried again when the hub or the node is back, which is told
                Err(Failed::Unreached(why)) => {
                    self.late().insert(s.id.clone(), why.clone());
                    continue;
                }
                _ => self.late().remove(&s.id),
            };
            if !matches!(done, Ok(false)) {
                self.keep(&s.id, &done);
            }
        }
    }

    /// Start a teacher for a lesson, when something here does.
    #[cfg(test)]
    fn started(&self, vault: &Vault, lesson: &Lesson) {
        if let Some(driver) = self.driver() {
            let _ = self.alone(&lesson.id, || {
                let done = start(vault, lesson, driver);
                self.keep(&lesson.id, &done);
                done
            });
        }
    }

    /// Start a teacher for a new lesson, when something here does; on a thread of its own, since a hub may
    /// take its time and the lesson is there already.
    pub fn starting(self: &Arc<Self>, lesson: Lesson) {
        if self.driver().is_none() {
            return;
        }
        // from here on, so that the lesson is not shown without a teacher first
        self.calling().insert(lesson.id.clone());
        let own = self.clone();
        std::thread::spawn(move || {
            if let (Ok(vault), Some(driver)) = (Vault::open(own.root.clone()), own.driver()) {
                own.keep(&lesson.id, &start(&vault, &lesson, driver));
            }
            own.calling().remove(&lesson.id);
        });
    }

    /// The owner's click on a lesson's line: start a teacher, or wake the one that is there.
    pub fn call(&self, vault: &Vault, page: &Page) -> Result<(), Failed> {
        let Some(driver) = self.driver() else {
            return Ok(());
        };
        let s = stand(vault, page).map_err(Failed::Refused)?;
        if s.stage.over() {
            return Err(Failed::Refused(format!("{} is over", s.id)));
        }
        let works = s.session.as_deref().and_then(|id| driver.works(id));
        let lost = self.lost(vault, &s.id).is_some();
        match works {
            Some(Works::Busy) => Err(Failed::Refused("the teacher is at work".into())),
            Some(_) if !lost => self.alone(&s.id, || {
                let why = if s.unseen {
                    Why::Answered
                } else {
                    Why::Stopped
                };
                let done = nudge(vault, &s, why, driver, true);
                // one that could not be asked is still the lesson's teacher: the click is told, and the next
                // is a nudge again and not another teacher
                if !matches!(done, Err(Failed::Unreached(_))) {
                    self.keep(&s.id, &done);
                }
                done.map(|_| ())
            }),
            _ => self.alone(&s.id, || {
                let done = start(vault, &Lesson::of(page), driver);
                self.keep(&s.id, &done);
                done.map(|_| ())
            }),
        }
    }

    /// The owner's answer to what a teacher asks to be allowed.
    pub fn allow(&self, page: &Page, held: &str, allow: bool) -> Result<(), Failed> {
        let session = page.field("session_id").unwrap_or("");
        match self.driver() {
            Some(driver) => driver.answer(session, held, allow),
            None => Err(Failed::Refused("no session is started from here".into())),
        }
    }

    /// The teacher of a lesson as its line says it. `state` is `none`; `starting`; `writing`; `waiting` for the
    /// learner; `asks`, for one of `held` to be allowed; `away`, its turn ended while the learner was;
    /// `stopped`. `line` is what to type in a session when nothing here wakes it, `why` what went wrong:
    /// for one that stopped, the error its turn ended on.
    /// Null for a lesson that is over.
    pub fn state(&self, vault: &Vault, page: &Page) -> Value {
        let Ok(s) = stand(vault, page) else {
            return Value::Null;
        };
        if s.stage.over() {
            return Value::Null;
        }
        let by = page.field("teacher");
        let starts = self.driver().is_some();
        let mut held = Vec::new();
        let mut why = match (&self.runner, self.driver()) {
            (Err(why), _) => Some(why.clone()),
            (_, Some(d)) => d.silent(),
            _ => None,
        };
        let lost = self.lost(vault, &s.id);
        let calling = self.calling().contains(&s.id);
        let works = self.driver().and_then(|d| d.works(s.session.as_deref()?));
        let state = match works {
            None if calling => "starting",
            _ if lost.is_some() => {
                why = lost;
                "none"
            }
            Some(_) if s.listens => "waiting",
            Some(Works::Busy) => {
                let driver = self.driver();
                held = driver.map_or(Vec::new(), |d| d.held(s.session.as_deref().unwrap_or("")));
                if held.is_empty() {
                    "writing"
                } else {
                    "asks"
                }
            }
            Some(_) if s.waits => "away",
            // it is about to be woken, or was and stopped again
            Some(_) => match due(&s, works) {
                Some(cause) if !woken(vault, &s, cause) => {
                    // about to be woken, or as soon as it can be asked
                    let late = self.late().get(&s.id).cloned();
                    let state = if late.is_some() { "away" } else { "writing" };
                    why = why.or(late);
                    state
                }
                _ => {
                    why = self.driver().and_then(|d| d.error(s.session.as_deref()?));
                    "stopped"
                }
            },
            None => self.guess(vault, &s, by.is_some()),
        };
        // a session nothing here hears of is its owner's to talk to
        let verb = match state {
            "none" => Some("teach"),
            "away" => Some("wait"),
            "stopped" => Some("brief"),
            _ => None,
        };
        let by_hand = works.is_none() && !(starts && state == "none");
        let line = verb
            .filter(|_| by_hand)
            .map(|v| format!("yajna learn {v} {}", s.id));
        json!({ "state": state, "by": by, "line": line, "starts": starts, "why": why, "held": held })
    }

    /// What can be told of a session that nothing here can ask about: from the lock its `wait` holds and
    /// its last command.
    fn guess(&self, vault: &Vault, s: &Stand, taught: bool) -> &'static str {
        let quiet = Desk::of(vault, &s.id).last_call();
        let quiet = quiet.and_then(|t| t.elapsed().ok());
        if !taught && s.session.is_none() {
            "none"
        } else if s.listens {
            "waiting"
        } else if quiet.is_some_and(|q| q < QUIET) {
            "writing"
        } else if s.waits {
            "away"
        } else {
            "stopped"
        }
    }
}

fn watching_file(root: &Path) -> Option<File> {
    let vault = Vault::open(root.to_path_buf()).ok()?;
    let desk = Desk::of(&vault, "server");
    desk.make().ok()?;
    desk.waiting_file().ok()
}

/// Whether a server watches this checkout's lessons.
pub(crate) fn watched(vault: &Vault) -> bool {
    // each server holds it with the others
    let file = File::open(Desk::of(vault, "server").file("wait"));
    file.is_ok_and(|f| f.try_lock().is_err())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::super::driver::Held;
    use super::*;

    /// A runner whose one session does as it is told, and that keeps what was said to it.
    #[derive(Default)]
    struct Script {
        works: Mutex<Option<Works>>,
        said: Mutex<Vec<String>>,
        /// what a prompt, a resume and a start answer when they fail
        prompt: Option<Failed>,
        resume: Option<Failed>,
        /// the session a resume goes on as, when it is another
        goes_on_as: Option<String>,
        start: Option<Failed>,
        fork: Option<Failed>,
        held: Vec<Held>,
        error: Option<String>,
        /// a session a start left behind
        there: Vec<String>,
    }

    impl Script {
        fn say(&self, what: &str, text: &str, fails: &Option<Failed>) -> Result<(), Failed> {
            // as long as a hub takes, so that two servers are in it together
            std::thread::sleep(Duration::from_millis(20));
            self.said.lock().unwrap().push(format!("{what}: {text}"));
            fails.clone().map_or(Ok(()), Err)
        }
    }

    impl Driver for Script {
        fn start(&self, _: &Path, prompt: &str, _: &[(&str, &str)]) -> Result<String, Failed> {
            self.say("start", prompt, &self.start)?;
            Ok("s-new".into())
        }
        fn fork(
            &self,
            of: &str,
            _: &Path,
            prompt: &str,
            _: &[(&str, &str)],
        ) -> Result<String, Failed> {
            self.say(&format!("fork {of}"), prompt, &self.fork)?;
            Ok("s-fork".into())
        }
        fn find(&self, _: (&str, &str), but: &[&str]) -> Result<Vec<String>, Failed> {
            let others = self.there.iter().filter(|s| !but.contains(&s.as_str()));
            Ok(others.cloned().collect())
        }
        fn prompt(&self, _: &str, text: &str) -> Result<(), Failed> {
            self.say("prompt", text, &self.prompt)
        }
        fn resume(&self, session: &str, text: &str) -> Result<String, Failed> {
            self.say("resume", text, &self.resume)?;
            Ok(self.goes_on_as.clone().unwrap_or(session.to_string()))
        }
        fn works(&self, session: &str) -> Option<Works> {
            (*self.works.lock().unwrap()).filter(|_| session.starts_with("s-"))
        }
        fn error(&self, _: &str) -> Option<String> {
            self.error.clone()
        }
        fn held(&self, _: &str) -> Vec<Held> {
            self.held.clone()
        }
        fn answer(&self, _: &str, _: &str, _: bool) -> Result<(), Failed> {
            Ok(())
        }
        fn silent(&self) -> Option<String> {
            None
        }
        fn tell(&self, _: Sender<()>) {}
        fn check(&self, _: &Path) -> Vec<(bool, String)> {
            Vec::new()
        }
    }

    const PAGE: &str = "---\nid: LSN-20261021-000001\ntype: lesson\nschema_version: 1\ntitle: x\nasks: x\nfound: null\nkind: teach\nstatus: open\nlearner: ada\nteacher: agent:claude\nsession_id: s-1\ncreated: 2026-10-21\nauthor: ada\n---\n\n## Goal\n";
    const ASK: &str = r#"{"n":1,"at":"2026-10-21T00:00:00Z","by":"agent:claude","kind":"ask","v":1,"question":"?"}"#;
    const ANSWER: &str =
        r#"{"n":2,"at":"2026-10-21T00:00:01Z","by":"ada","kind":"answer","v":1,"to":1,"text":"x"}"#;

    /// A notebook with one lesson, its blocks these lines.
    struct Scene {
        dir: tempfile::TempDir,
        script: Arc<Script>,
        teachers: Teachers,
    }

    fn scene(works: Works, script: Script) -> Scene {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        fs::create_dir_all(root.join("notes/lessons/LSN-20261021-000001")).unwrap();
        let config = "shape = \"lab\"\nnamespace = \"t\"\nauthor = \"ada\"\n";
        fs::write(root.join("yajna.toml"), config).unwrap();
        fs::write(root.join("notes/lessons/LSN-20261021-000001-x.md"), PAGE).unwrap();
        *script.works.lock().unwrap() = Some(works);
        let script = Arc::new(script);
        let vault = Vault::open(root.clone()).unwrap();
        Desk::of(&vault, "LSN-20261021-000001").called(0).unwrap();
        let teachers = Teachers::new(root, Ok(Some(script.clone())));
        Scene {
            dir,
            script,
            teachers,
        }
    }

    impl Scene {
        fn vault(&self) -> Vault {
            Vault::open(self.dir.path().to_path_buf()).unwrap()
        }
        fn blocks(&self, lines: &[&str]) {
            let file = "notes/lessons/LSN-20261021-000001/blocks.jsonl";
            let text: String = lines.iter().map(|l| format!("{l}\n")).collect();
            fs::write(self.dir.path().join(file), text).unwrap();
        }
        fn page(&self) -> Page {
            pages(&self.vault()).remove(0)
        }
        fn works(&self, w: Works) {
            *self.script.works.lock().unwrap() = Some(w);
        }
        fn state(&self) -> Value {
            self.teachers.state(&self.vault(), &self.page())
        }
        /// What was said to the session since the last time.
        fn said(&self) -> Vec<String> {
            std::mem::take(&mut *self.script.said.lock().unwrap())
        }
    }

    #[test]
    fn an_idle_teacher_is_woken_once_for_an_answer_it_has_not_seen() {
        let s = scene(Works::Busy, Script::default());
        s.blocks(&[ASK, ANSWER]);
        // in the middle of a turn it finds the answer by itself
        s.teachers.round();
        assert!(s.said().is_empty());
        s.works(Works::Idle);
        s.teachers.round();
        s.teachers.round();
        let said = s.said();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].starts_with("prompt: The learner answered in LSN-20261021-000001. Run: "));
        assert!(
            said[0].ends_with(" learn wait LSN-20261021-000001"),
            "{said:?}"
        );
        // it was woken for this and ended its turn again: that is not writing, and its owner may nudge it
        assert_eq!(s.state()["state"], "stopped");
        // something new is another reason
        let note =
            r#"{"n":3,"at":"2026-10-21T00:00:02Z","by":"ada","kind":"note","v":1,"text":"and"}"#;
        s.blocks(&[ASK, ANSWER, note]);
        s.teachers.round();
        assert_eq!(s.said().len(), 1);
    }

    #[test]
    fn a_teacher_whose_learner_is_away_is_left_alone_and_one_that_listens_too() {
        let s = scene(Works::Idle, Script::default());
        s.blocks(&[ASK]);
        s.teachers.round();
        assert!(s.said().is_empty());
        assert_eq!(s.state()["state"], "away");
        assert!(
            s.state()["line"].is_null(),
            "it is woken when the learner answers"
        );
        // a wait that outlives its turn hears the answer itself
        s.blocks(&[ASK, ANSWER]);
        let lock = Desk::of(&s.vault(), "LSN-20261021-000001")
            .waiting_file()
            .unwrap();
        lock.lock().unwrap();
        s.teachers.round();
        assert!(s.said().is_empty());
        assert_eq!(s.state()["state"], "waiting");
    }

    #[test]
    fn a_teacher_that_stopped_is_woken_once_and_then_said_to_have_stopped() {
        let s = scene(Works::Idle, Script::default());
        s.blocks(&[ASK, ANSWER]);
        Desk::of(&s.vault(), "LSN-20261021-000001")
            .called(2)
            .unwrap();
        assert_eq!(s.state()["state"], "writing");
        s.teachers.round();
        s.teachers.round();
        let said = s.said();
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0].contains("waits for nothing. Run: ") && said[0].contains(" learn brief "));
        assert_eq!(s.state()["state"], "stopped");
        // its owner wakes it again whatever it was woken for
        s.teachers.call(&s.vault(), &s.page()).unwrap();
        assert_eq!(s.said().len(), 1);
        s.works(Works::Busy);
        assert!(s.teachers.call(&s.vault(), &s.page()).is_err());
        assert_eq!(s.state()["state"], "writing");
        // a lesson that is over wakes nobody
        s.works(Works::Idle);
        fs::write(&s.page().path, PAGE.replace("status: open", "status: done")).unwrap();
        s.teachers.round();
        assert!(s.said().is_empty() && s.state().is_null());
    }

    #[test]
    fn a_teacher_that_stopped_on_an_error_says_which() {
        let limit = "You've hit your 5-hour limit · resets 5am";
        let s = scene(
            Works::Idle,
            Script {
                error: Some(limit.into()),
                ..Default::default()
            },
        );
        s.blocks(&[ASK, ANSWER]);
        // about to be woken: that may be all it takes
        assert!(s.state()["why"].is_null());
        s.teachers.round();
        let state = s.state();
        assert_eq!(
            (&state["state"], &state["why"]),
            (&json!("stopped"), &json!(limit))
        );
        s.works(Works::Busy);
        assert!(s.state()["why"].is_null());
    }

    #[test]
    fn two_servers_wake_a_teacher_once() {
        let s = scene(Works::Idle, Script::default());
        s.blocks(&[ASK, ANSWER]);
        let runner = || Ok(Some(s.script.clone() as Arc<dyn Driver>));
        let other = Teachers::new(s.dir.path().to_path_buf(), runner());
        std::thread::scope(|t| {
            t.spawn(|| s.teachers.round());
            t.spawn(|| other.round());
        });
        assert_eq!(s.said().len(), 1);
        // and one that starts later finds it done
        Teachers::new(s.dir.path().to_path_buf(), runner()).round();
        assert!(s.said().is_empty());
    }

    #[test]
    fn a_session_that_is_gone_is_resumed_and_when_that_fails_there_is_no_teacher() {
        let gone = || Some(Failed::Refused("the spawned session is not running".into()));
        let s = scene(
            Works::Ended,
            Script {
                prompt: gone(),
                ..Default::default()
            },
        );
        s.blocks(&[ASK, ANSWER]);
        s.teachers.round();
        let said = s.said();
        assert!(
            said.len() == 2 && said[1].starts_with("resume: The learner answered"),
            "{said:?}"
        );

        let lost = Some(Failed::Refused("no such session".into()));
        let s = scene(
            Works::Ended,
            Script {
                prompt: gone(),
                resume: lost,
                ..Default::default()
            },
        );
        s.blocks(&[ASK, ANSWER]);
        s.teachers.round();
        let state = s.state();
        assert_eq!(
            (&state["state"], &state["why"]),
            (&json!("none"), &json!("no such session"))
        );
        assert_eq!(
            (&state["starts"], &state["line"]),
            (&json!(true), &Value::Null)
        );
        s.said();
        // Start one: a new session on the same lesson
        s.teachers.call(&s.vault(), &s.page()).unwrap();
        assert!(s.said()[0].starts_with("start: You are the teacher of lesson LSN-20261021-000001"));
        assert_eq!(s.page().field("session_id"), Some("s-new"));
        assert!(s.state()["why"].is_null());
    }

    #[test]
    fn a_hub_that_could_not_be_asked_is_asked_again() {
        let away = Some(Failed::Unreached("no answer".into()));
        let s = scene(
            Works::Idle,
            Script {
                prompt: away.clone(),
                start: away,
                ..Default::default()
            },
        );
        s.blocks(&[ASK, ANSWER]);
        s.teachers.round();
        s.teachers.round();
        assert_eq!(
            s.said().len(),
            2,
            "nobody was woken, so it is still to be done"
        );
        assert_eq!(
            (&s.state()["state"], &s.state()["why"]),
            (&json!("away"), &json!("no answer"))
        );
        // a new lesson says why it has no teacher
        s.teachers.started(&s.vault(), &Lesson::of(&s.page()));
        assert_eq!(
            (&s.state()["state"], &s.state()["why"]),
            (&json!("none"), &json!("no answer"))
        );
        // until somebody teaches it, however they came to
        std::thread::sleep(Duration::from_millis(20));
        Desk::of(&s.vault(), "LSN-20261021-000001")
            .called(0)
            .unwrap();
        assert_ne!(s.state()["state"], "none");
    }

    #[test]
    fn a_nudge_that_reached_nobody_leaves_the_lesson_its_teacher() {
        let s = scene(
            Works::Idle,
            Script {
                prompt: Some(Failed::Unreached("the node is not connected".into())),
                ..Default::default()
            },
        );
        s.blocks(&[ASK, ANSWER]);
        for _ in 0..2 {
            let why = s.teachers.call(&s.vault(), &s.page()).unwrap_err();
            assert_eq!(why.why(), "the node is not connected");
            assert_ne!(s.state()["state"], "none");
        }
        let said = s.said();
        assert!(
            said.len() == 2 && said.iter().all(|t| t.starts_with("prompt: ")),
            "{said:?}"
        );
        assert_eq!(s.page().field("session_id"), Some("s-1"));
    }

    #[test]
    fn a_start_whose_answer_was_lost_is_found_again_and_a_lesson_that_is_over_is_not_started() {
        let s = scene(
            Works::Busy,
            Script {
                there: vec!["s-1".into(), "s-lost".into()],
                ..Default::default()
            },
        );
        s.blocks(&[]);
        let path = s.page().path;
        fs::write(
            &path,
            PAGE.replace("status: open", "status: waiting")
                .replace("session_id: s-1\n", "session_id: null\n"),
        )
        .unwrap();
        s.teachers.started(&s.vault(), &Lesson::of(&s.page()));
        assert_eq!(s.page().field("session_id"), Some("s-1"));
        assert!(s.said().is_empty(), "no second teacher");
        // nor when the page names one that is lost and the answer about the next was lost too
        fs::write(&path, PAGE).unwrap();
        s.teachers.started(&s.vault(), &Lesson::of(&s.page()));
        assert_eq!(s.page().field("session_id"), Some("s-lost"));
        assert!(s.said().is_empty());
        fs::write(&path, PAGE.replace("status: open", "status: abandoned")).unwrap();
        let why = s.teachers.call(&s.vault(), &s.page()).unwrap_err();
        assert!(why.why().contains("is over") && s.said().is_empty());
    }

    #[test]
    fn a_teacher_that_goes_on_as_another_session_is_the_one_on_the_page() {
        for (as_, on_page) in [(Some("s-2".to_string()), "s-2"), (None, "s-1")] {
            let s = scene(
                Works::Ended,
                Script {
                    prompt: Some(Failed::Refused("it has ended".into())),
                    goes_on_as: as_,
                    ..Default::default()
                },
            );
            s.blocks(&[ASK, ANSWER]);
            s.teachers.round();
            assert!(s.said()[1].starts_with("resume: "), "{:?}", s.said());
            assert_eq!(s.page().field("session_id"), Some(on_page));
        }
    }

    #[test]
    fn the_teacher_of_a_tangent_is_a_fork_of_the_lessons() {
        let page = PAGE
            .replace("LSN-20261021-000001", "LSN-20261021-000002")
            .replace(
                "kind: teach",
                "kind: tangent\nparent: LSN-20261021-000001\nfrom: B1",
            )
            .replace("status: open", "status: waiting")
            .replace("session_id: s-1", "session_id: null");
        let went = |s: &Scene| {
            let path = s.page().path.with_file_name("LSN-20261021-000002-x.md");
            fs::write(&path, &page).unwrap();
            let tangent = Lesson::find(&s.vault(), "LSN-20261021-000002").unwrap();
            s.teachers.started(&s.vault(), &tangent);
            (s.said(), fs::read_to_string(&path).unwrap())
        };
        // the hub still has the lesson's label on another tangent's fork, and that is no lost start
        let s = scene(
            Works::Idle,
            Script {
                there: vec!["s-1".into()],
                ..Default::default()
            },
        );
        let (said, page_now) = went(&s);
        assert_eq!(said.len(), 1, "{said:?}");
        assert!(said[0]
            .starts_with("fork s-1: You are now a fork of the teacher of LSN-20261021-000001"));
        assert!(
            said[0].contains(" learn teach LSN-20261021-000002`"),
            "{said:?}"
        );
        assert!(page_now.contains("session_id: s-fork"), "{page_now}");
        // one that cannot be forked has a new session, which the brief tells what it needs
        let no = Some(Failed::Refused("the hub holds no conversation".into()));
        let s = scene(
            Works::Idle,
            Script {
                fork: no,
                ..Default::default()
            },
        );
        let (said, page_now) = went(&s);
        assert!(
            said[1].starts_with("start: You are the teacher of lesson LSN-20261021-000002"),
            "{said:?}"
        );
        assert!(page_now.contains("session_id: s-new"), "{page_now}");
        // and a hub that is away is no reason for one
        let away = Some(Failed::Unreached("away".into()));
        let s = scene(
            Works::Idle,
            Script {
                fork: away,
                ..Default::default()
            },
        );
        assert_eq!(went(&s).0.len(), 1);
    }

    #[test]
    fn a_copy_of_a_lesson_in_another_worktree_wakes_nobody() {
        for works in [Works::Idle, Works::Ended] {
            let s = scene(works, Script::default());
            s.blocks(&[ASK, ANSWER]);
            // as a worktree made after the lesson was committed has it
            fs::remove_dir_all(s.dir.path().join(".yajna")).unwrap();
            s.teachers.round();
            assert!(s.said().is_empty());
        }
    }

    #[test]
    fn what_a_teacher_asks_for_is_on_its_line() {
        let held = Held {
            id: "p1".into(),
            tool: "Bash".into(),
            input: "{\"command\":\"rm x\"}".into(),
        };
        let s = scene(
            Works::Busy,
            Script {
                held: vec![held],
                ..Default::default()
            },
        );
        s.blocks(&[]);
        let state = s.state();
        assert_eq!(
            (&state["state"], &state["held"][0]["tool"]),
            (&json!("asks"), &json!("Bash"))
        );
    }
}
