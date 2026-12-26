//! Teachers as sessions of saarthi (ADR-0063): yajna is a client of its hub, with a token of its own, and
//! starts, prompts, resumes and watches sessions on this machine's own node. saarthi's client keeps the watch
//! and asks again what got no answer. It is asynchronous and the rest of yajna is not: a small runtime lives
//! here, and the calls are plain functions. It answers no permission request by itself; `answer` is the
//! owner's click.
//!
//! A session has two IDs: the hub's, by which it is asked for, and its harness's, which a lesson has, since a
//! teacher knows itself by no other. A session is taken here by either, and given by its harness's.
//!
//! The token is read from its file when it is used, and is in no message.

use std::future::Future;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::time::Duration;

use saarthi_client::facts::{Item, Reason};
use saarthi_client::v2::{Filter, HelloResponse, Life, NodeAct, Session, State};
use saarthi_client::{mine, Change, Failure, On, Seen, Token};
use tokio::sync::watch::{Receiver, Sender as Sent};

use super::{Config, Driver, Failed, Held, Works};
use crate::vault::Res;

/// How long the hub may take to answer. A session that begins, a resumed one too, is waited for as long as its node takes,
/// which the hub gives 4 minutes when a conversation is brought there first: given up sooner, the ID of one that
/// went on as another would be lost. The other lessons of the checkout wait meanwhile.
const CALL: Duration = Duration::from_secs(20);
/// How long a hub may take to say that it is there, before a session is started and for `check`.
const THERE: Duration = Duration::from_secs(3);
/// How long after the watch gave up it is begun again.
const ANEW: Duration = Duration::from_secs(5);
/// How long to wait for the watch to say what the hub knew before it answered.
const HEARD: Duration = Duration::from_secs(2);
/// How many of a session's last records are read for where it is.
const LATELY: u32 = 50;
/// How much of the error a turn ended on is shown.
const SHOWN: usize = 280;

pub(super) struct Hub {
    hub: saarthi_client::Hub,
    /// the hub's address, the token's file, the node and the model, as `learn.toml` has them
    at: String,
    token_file: String,
    node: String,
    model: String,
    /// the sessions this client launched, ended ones too: a teacher is taken up again
    seen: Receiver<Seen>,
    runtime: tokio::runtime::Runtime,
}

/// A failure of the hub at `at`, as the owner is told it.
fn failed(at: &str, e: Failure) -> Failed {
    match e {
        Failure::Unreached { .. } | Failure::Unsure { .. } => {
            Failed::Unreached(format!("{at}: {e}: is it up, and is the address right?"))
        }
        Failure::Away { .. } => Failed::Unreached(e.to_string()),
        // no fault of the lesson's, and asking again does not help
        Failure::Outdated { .. } => Failed::Refused(format!(
            "this yajna and saarthi's hub are too far apart in age for a teacher: {}",
            // what a hub without the call says of it is nothing
            e.to_string().trim_end_matches([' ', ':'])
        )),
        e => Failed::Refused(format!("the hub says: {e}")),
    }
}

/// Why there is no token, without what `token_file` says: the token itself may have been put there.
fn unread(e: &std::io::Error) -> String {
    format!("the file that `token_file` names cannot be read: {e}")
}

/// The session a lesson names, by the harness's ID or, as it was started and not yet heard of, by the hub's.
/// Of several with one harness's ID, the one that lives, or began last.
fn named<'a>(all: impl IntoIterator<Item = &'a Session>, given: &str) -> Option<&'a Session> {
    let its = |s: &&Session| !given.is_empty() && (s.id == given || s.harness_session == given);
    let last = |s: &&Session| (s.state() != State::Ended, s.started_ms);
    all.into_iter().filter(its).max_by_key(last)
}

/// What a lesson calls a session: the harness's ID, by which the teacher finds itself on the page, or the hub's
/// while it has none.
fn called(s: &Session) -> &str {
    if s.harness_session.is_empty() {
        &s.id
    } else {
        &s.harness_session
    }
}

/// What a lesson would call each of these but those called one of `but`.
fn others(there: &[Session], but: &[&str]) -> Vec<String> {
    let is = |s: &Session| but.iter().any(|b| named([s], b).is_some());
    let others = there.iter().filter(|s| !is(s));
    others.map(|s| called(s).to_string()).collect()
}

/// The last thing a session said or did itself, a command that still runs among it: a fork is made there, and has
/// that command as interrupted.
fn latest(said: &[Item]) -> Option<&str> {
    let own = |i: &&Item| i.parent.is_empty() && !i.id.is_empty();
    said.iter().rev().find(own).map(|i| i.id.as_str())
}

/// The hub's ID of the session a lesson names, to ask something of it.
fn id_at_hub(seen: &Seen, given: &str) -> Result<String, Failed> {
    match (named(seen.sessions.values(), given), &seen.away) {
        (Some(s), _) => Ok(s.id.clone()),
        // it may well be there
        (None, Some(why)) => Err(Failed::Unreached(why.clone())),
        // the hub says that it has none
        (None, None) => Ok(given.to_string()),
    }
}

fn works(s: &Session) -> Works {
    match s.state() {
        State::Ended => Works::Ended,
        State::Idle => Works::Idle,
        _ => Works::Busy,
    }
}

/// The error a session's last turn ended on, on one line.
fn error(s: &Session) -> Option<String> {
    let rests = works(s) != Works::Busy;
    let last = s.last_turn.as_ref().filter(|_| rests)?;
    let text: Vec<&str> = last.error.split_whitespace().collect();
    let text = text.join(" ");
    let text = match text.char_indices().nth(SHOWN) {
        Some((at, _)) => format!("{}…", &text[..at]),
        None => text,
    };
    (last.reason() == Reason::Error && !text.is_empty()).then_some(text)
}

/// Keep what the hub tells, for as long as this runs. The client's watch asks again by itself after most
/// failures, and gives up on a fault of the hub's own or a hub of another age, which may be over a minute later.
async fn listen(hub: saarthi_client::Hub, of: Filter, tx: Sent<Seen>) {
    loop {
        let mut watch = hub.watch(of.clone());
        // what was heard before stands until all is told anew
        let mut now = Some(Seen::default());
        while let Some(told) = watch.next().await {
            take(&tx, &mut now, told);
        }
        tokio::time::sleep(ANEW).await;
    }
}

/// Take in what a watch told; `now` is what it has told until it has told all there is.
fn take(tx: &Sent<Seen>, now: &mut Option<Seen>, told: Result<Change, Failure>) {
    let change = told.unwrap_or_else(|e| Change::Away(e.to_string()));
    match (change, now.as_mut()) {
        (Change::Ready, Some(_)) => {
            tx.send_replace(now.take().unwrap_or_default());
        }
        (change @ Change::Away(_), _) | (change, None) => {
            tx.send_if_modified(|seen| seen.apply(change));
        }
        (change, Some(all)) => {
            all.apply(change);
        }
    }
}

impl Hub {
    pub fn new(cfg: &Config) -> Res<Hub> {
        let need = |what: &Option<String>, name: &str| {
            let missing = || {
                let path = super::config_path();
                format!("{}: teacher = \"saarthi\" needs `{name}`", path.display())
            };
            what.clone().ok_or_else(missing)
        };
        let at = need(&cfg.hub, "hub")?;
        let address = || {
            let path = super::config_path();
            format!(
                "{}: `hub` is an address, http://<host>:<port>",
                path.display()
            )
        };
        // anything else may be a token in the wrong place, which a failure to connect would repeat
        if !at.starts_with("http://") && !at.starts_with("https://") {
            return Err(address());
        }
        let token_file = crate::serve::expand(&need(&cfg.token_file, "token_file")?);
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("yajna-teacher")
            .enable_all()
            .build()
            .map_err(|e| format!("runtime: {e}"))?;
        let (hub, seen) = {
            let _in = runtime.enter();
            let token = Token::File(token_file.clone().into());
            let hub = saarthi_client::Hub::at(&at, token).map_err(|_| address())?;
            let hub = hub.patience(CALL);
            let every = Filter {
                life: Life::Both.into(),
                ..mine()
            };
            let away = Some("the hub has not answered yet".into());
            let (tx, seen) = tokio::sync::watch::channel(Seen {
                away,
                ..Default::default()
            });
            runtime.spawn(listen(hub.clone(), every, tx));
            (hub, seen)
        };
        Ok(Hub {
            hub,
            at,
            token_file,
            node: cfg
                .node
                .clone()
                .or(crate::run::record::host())
                .unwrap_or_default(),
            model: cfg.model.clone().unwrap_or_default(),
            seen,
            runtime,
        })
    }

    fn call<T>(&self, f: impl Future<Output = Result<T, Failure>>) -> Result<T, Failed> {
        // said by yajna: the hub was not asked
        std::fs::File::open(&self.token_file).map_err(|e| Failed::Refused(unread(&e)))?;
        let done = self.runtime.block_on(f);
        done.map_err(|e| failed(&self.at, e))
    }

    /// What the hub says of itself and of yajna; a hub that is away is not waited for long, nor is one of
    /// another age asked for anything.
    async fn hello(&self) -> Result<HelloResponse, Failure> {
        self.hub.clone().patience(THERE).hello().await
    }

    /// Wait until the watch has heard that a session works, which the hub was told before it answered; what it
    /// is called then.
    async fn heard(&self, id: &str) -> String {
        let at_work = |s: &Seen| {
            let s = s.sessions.get(id);
            s.is_some_and(|s| works(s) == Works::Busy && !s.harness_session.is_empty())
        };
        let mut seen = self.seen.clone();
        let _ = tokio::time::timeout(HEARD, seen.wait_for(at_work)).await;
        let seen = self.seen.borrow();
        let s = seen.sessions.get(id);
        s.map_or(id, called).to_string()
    }

    fn id_of(&self, session: &str) -> Result<String, Failed> {
        id_at_hub(&self.seen.borrow(), session)
    }

    /// What `f` says of a session, when it is one of these and something is heard.
    fn of<T>(&self, session: &str, f: impl Fn(&Session) -> Option<T>) -> Option<T> {
        let seen = self.seen.borrow();
        // what was last heard may be long over
        let there = seen.away.is_none();
        named(seen.sessions.values(), session)
            .filter(|_| there)
            .and_then(f)
    }
}

impl Driver for Hub {
    fn start(&self, cwd: &Path, prompt: &str, labels: &[(&str, &str)]) -> Result<String, Failed> {
        self.call(async {
            let on = On::node(&self.node).dir(cwd.to_string_lossy());
            let start = self.hub.start(on).prompt(prompt);
            let start = start.labels(labels.iter().copied()).model(&self.model);
            // what it holds back is the owner's to allow, in the lesson or where saarthi shows it
            let session = start.mode("auto").await?;
            Ok(self.heard(session.id()).await)
        })
    }

    fn fork(
        &self,
        session: &str,
        cwd: &Path,
        prompt: &str,
        labels: &[(&str, &str)],
    ) -> Result<String, Failed> {
        let id = self.id_of(session)?;
        let at_work = self.works(session) == Some(Works::Busy);
        self.call(async {
            let from = self.hub.session(id);
            let on = On::node(&self.node).dir(cwd.to_string_lossy());
            let fork = from.fork().on(on).prompt(prompt).mode("auto");
            let mut fork = fork.labels(labels.iter().copied()).model(&self.model);
            // a teacher waits for its learner inside a turn, and a fork has only the turns that are over unless it
            // is told how far to go; what is not known here, the brief tells it
            if at_work {
                let said = from.items().last(LATELY).all().await;
                if let Some(item) = latest(&said.unwrap_or_default()) {
                    fork = fork.at(item);
                }
            }
            let session = fork.await?;
            Ok(self.heard(session.id()).await)
        })
    }

    fn find(&self, label: (&str, &str), but: &[&str]) -> Result<Vec<String>, Failed> {
        let its = Filter {
            life: Life::Live.into(),
            labels: [(label.0.to_string(), label.1.to_string())].into(),
            ..mine()
        };
        let there = self.call(async {
            // asked before each start, so a hub that is away is found out here
            self.hello().await?;
            self.hub.sessions(its).await
        })?;
        Ok(others(&there, but))
    }

    fn prompt(&self, session: &str, text: &str) -> Result<(), Failed> {
        let id = self.id_of(session)?;
        self.call(async {
            self.hub.session(&id).send(text).await?;
            self.heard(&id).await;
            Ok(())
        })
    }

    fn resume(&self, session: &str, text: &str) -> Result<String, Failed> {
        let id = self.id_of(session)?;
        self.call(async {
            let mut s = self.hub.session(&id);
            s.resume().prompt(text).model(&self.model).await?;
            let now = self.heard(s.id()).await;
            // the hub forks one whose conversation went different ways there and at the node
            let same = s.id() == id;
            Ok(if same { session.to_string() } else { now })
        })
    }

    fn works(&self, session: &str) -> Option<Works> {
        self.of(session, |s| Some(works(s)))
    }

    fn error(&self, session: &str) -> Option<String> {
        self.of(session, error)
    }

    fn held(&self, session: &str) -> Vec<Held> {
        let seen = self.seen.borrow();
        let Some(id) = named(seen.sessions.values(), session).map(|s| &s.id) else {
            return Vec::new();
        };
        let its = seen.requests.values().filter(|r| r.session == *id);
        let mut its: Vec<_> = its.cloned().collect();
        its.sort_by(|a, b| a.id.cmp(&b.id));
        let held = its.into_iter().map(|r| Held {
            id: r.id,
            tool: r.tool.unwrap_or_default().name,
            input: r.input_json,
        });
        held.collect()
    }

    fn answer(&self, session: &str, held: &str, allow: bool) -> Result<(), Failed> {
        if !self.held(session).iter().any(|h| h.id == held) {
            return Err(Failed::Refused("that is no longer asked".into()));
        }
        let not = "the learner, whose machine this is, does not allow it";
        self.call(async {
            if allow {
                self.hub.allow(held).await
            } else {
                self.hub.deny(held, not).await
            }
        })
    }

    fn silent(&self) -> Option<String> {
        self.seen.borrow().away.clone()
    }

    fn tell(&self, tx: Sender<()>) {
        let mut seen = self.seen.clone();
        self.runtime
            .spawn(async move { while seen.changed().await.is_ok() && tx.send(()).is_ok() {} });
    }

    fn check(&self, root: &Path) -> Vec<(bool, String)> {
        let file = &self.token_file;
        let mut out = vec![match std::fs::metadata(file) {
            Err(e) => (false, unread(&e)),
            Ok(m) if others_read(&m) => (
                true,
                format!("the token file {file} is there, and others on this machine can read it: chmod 600 {file}"),
            ),
            Ok(_) => (true, format!("the token file {file} is there")),
        }];
        if !out[0].0 {
            return out;
        }
        let asked = self.call(async { Ok((self.hello().await?, self.hub.nodes().await?)) });
        let (hello, nodes) = match asked {
            Ok(asked) => asked,
            Err(why) => {
                out.push((false, why.why().to_string()));
                return out;
            }
        };
        let you = hello.you.unwrap_or_default().launcher;
        let you = you.strip_prefix("client:").unwrap_or(&you);
        out.push((
            true,
            format!("the hub {} answers, and yajna is {you} there", self.at),
        ));
        let name = &self.node;
        let node = nodes.iter().find(|n| n.name == *name || n.id == *name);
        out.push(match node {
            None => (
                false,
                format!(
                    "the hub knows no node {name}: set `node` in {}",
                    super::config_path().display()
                ),
            ),
            Some(n) if !n.connected => (false, format!("the node {name} is not connected")),
            Some(n) if !n.can.contains(&NodeAct::Start.into()) => (
                false,
                format!("the hub's policies let yajna start no session on the node {name}"),
            ),
            Some(n) if !n.spawn_roots.iter().any(|r| root.starts_with(r)) => (
                false,
                format!(
                    "the node {name} starts sessions under {}, and this notebook is not there",
                    n.spawn_roots.join(", ")
                ),
            ),
            Some(_) => (
                true,
                format!("the node {name} is connected, and may start sessions here"),
            ),
        });
        out
    }
}

#[cfg(unix)]
fn others_read(m: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    m.permissions().mode() & 0o077 != 0
}

#[cfg(not(unix))]
fn others_read(_: &std::fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use saarthi_client::v2::LastTurn;

    use super::*;

    fn session(id: &str, harness: &str, state: State) -> Session {
        Session {
            id: id.into(),
            harness_session: harness.into(),
            state: state.into(),
            ..Default::default()
        }
    }

    fn seen(all: Vec<Session>) -> Seen {
        Seen {
            sessions: all.into_iter().map(|s| (s.id.clone(), s)).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_session_is_found_by_either_of_its_names() {
        // the second as it is there from before the hub gave IDs of its own, the third not heard of yet
        let all = seen(vec![
            session("s_1", "4e0b9aff", State::Idle),
            session("s_2", "7d094cc5", State::Ended),
            session("s_3", "", State::Busy),
        ]);
        let at_hub = |given: &str| id_at_hub(&all, given).unwrap();
        for (given, id) in [
            ("4e0b9aff", "s_1"),
            ("s_1", "s_1"),
            ("7d094cc5", "s_2"),
            ("s_3", "s_3"),
        ] {
            assert_eq!(at_hub(given), id);
        }
        // a lesson that names none has none, though a session has no harness's ID yet
        assert!(named(all.sessions.values(), "").is_none());
        // the hub is asked for one nobody heard of, and says so itself; not while nothing is heard
        assert_eq!(at_hub("gone"), "gone");
        let mut away = all.clone();
        away.away = Some("no hub".into());
        assert_eq!(id_at_hub(&away, "s_1").unwrap(), "s_1");
        assert_eq!(
            id_at_hub(&away, "gone"),
            Err(Failed::Unreached("no hub".into()))
        );
    }

    #[test]
    fn a_lesson_is_given_the_name_its_teacher_knows_itself_by() {
        assert_eq!(called(&session("s_1", "4e0b9aff", State::Busy)), "4e0b9aff");
        assert_eq!(called(&session("s_1", "", State::Busy)), "s_1");
    }

    #[test]
    fn the_teacher_a_page_names_is_not_another_one_there() {
        let there = [
            session("s_1", "4e0b9aff", State::Busy),
            session("s_2", "7d094cc5", State::Busy),
        ];
        for page in ["4e0b9aff", "s_1"] {
            assert_eq!(others(&there, &[page]), ["7d094cc5"]);
        }
        assert_eq!(others(&there, &[]), ["4e0b9aff", "7d094cc5"]);
        // nor is what another lesson names, by either of its names
        assert!(others(&there, &["", "4e0b9aff", "s_2"]).is_empty());
    }

    #[test]
    fn a_fork_is_made_at_the_last_thing_the_session_did_itself() {
        let item = |id: &str, parent: &str| Item {
            id: id.into(),
            parent: parent.into(),
            ..Default::default()
        };
        // a call comes again once its result is there, and an agent of the session's has items of its own
        let said = [item("a#0", ""), item("call", ""), item("b#0", "agent")];
        assert_eq!(latest(&said), Some("call"));
        assert_eq!(latest(&said[2..]), None);
        assert_eq!(latest(&[]), None);
    }

    #[test]
    fn of_two_sessions_with_one_name_it_is_the_one_that_lives() {
        let mut later = session("s_2", "4e0b9aff", State::Ended);
        later.started_ms = 2;
        let lives = session("s_1", "4e0b9aff", State::Idle);
        let which = |all: &Seen| named(all.sessions.values(), "4e0b9aff").unwrap().id.clone();
        assert_eq!(which(&seen(vec![later.clone(), lives])), "s_1");
        let ended = session("s_1", "4e0b9aff", State::Ended);
        assert_eq!(which(&seen(vec![later, ended])), "s_2");
    }

    #[test]
    fn a_watch_begun_anew_tells_what_is_there_now_and_not_what_was() {
        let (tx, seen) = tokio::sync::watch::channel(Seen::default());
        let there = |id: &str| Ok(Change::Session(session(id, "", State::Idle)));
        let mut now = Some(Seen::default());
        for told in [there("s_1"), there("s_2"), Ok(Change::Ready)] {
            take(&tx, &mut now, told);
        }
        assert_eq!(seen.borrow().sessions.len(), 2);
        let fault = Failure::Outdated {
            message: "a fault of the hub's".into(),
        };
        take(&tx, &mut now, Err(fault));
        let away = || seen.borrow().away.clone();
        assert_eq!(away().as_deref(), Some("a fault of the hub's"));
        // begun again: until all is told, what was heard stands and is said to be old
        let mut now = Some(Seen::default());
        take(&tx, &mut now, there("s_2"));
        assert_eq!((seen.borrow().sessions.len(), away().is_some()), (2, true));
        take(&tx, &mut now, Ok(Change::Ready));
        assert_eq!((seen.borrow().sessions.len(), away()), (1, None));
        take(&tx, &mut now, there("s_3"));
        assert_eq!(seen.borrow().sessions.len(), 2);
    }

    #[test]
    fn why_a_turn_failed_is_told_once_it_rests_and_only_that() {
        let ends = |state: State, reason: Reason, said: &str| {
            let mut s = session("s_1", "", state);
            s.last_turn = Some(LastTurn {
                reason: reason.into(),
                error: said.into(),
                ..Default::default()
            });
            error(&s)
        };
        let limit = "You've hit your 5-hour limit\n· resets 5am";
        let line = Some("You've hit your 5-hour limit · resets 5am".to_string());
        assert_eq!(ends(State::Idle, Reason::Error, limit), line);
        assert_eq!(ends(State::Ended, Reason::Error, limit), line);
        assert_eq!(ends(State::Busy, Reason::Error, limit), None);
        assert_eq!(ends(State::Idle, Reason::Done, ""), None);
        assert_eq!(ends(State::Idle, Reason::Error, ""), None);
        assert_eq!(error(&session("s_1", "", State::Idle)), None);
        let long = ends(State::Idle, Reason::Error, &"é".repeat(400)).unwrap();
        assert_eq!(long.chars().count(), SHOWN + 1);
    }

    #[test]
    fn a_hub_that_is_too_old_is_said_so_and_one_that_is_away_is_asked_again() {
        let at = "http://h:7700";
        let message = || "the hub is older than this program".to_string();
        let Failed::Refused(why) = failed(at, Failure::Outdated { message: message() }) else {
            panic!("asking again does not make it younger");
        };
        assert!(why.contains("too far apart in age") && why.ends_with(&message()));
        let unsure = Failure::Unsure {
            message: "it closed".into(),
            request_id: None,
        };
        let why = failed(at, unsure);
        assert!(
            matches!(&why, Failed::Unreached(w) if w.contains(at)),
            "{why:?}"
        );
    }

    /// ADR-0063: a permission request is answered by its owner's click. The hub is told so in one place,
    /// `answer`, and that is called in one, for what the app sent.
    #[test]
    fn a_request_is_answered_from_one_place() {
        let code = |t: &'static str| t.split("#[cfg(test)]\nmod tests").next().unwrap();
        let own = code(include_str!("saarthi.rs"));
        assert_eq!(own.matches(".allow(").count(), 1);
        let rest = [
            include_str!("../teacher.rs"),
            include_str!("../served.rs"),
            include_str!("../mod.rs"),
            include_str!("../driver.rs"),
        ];
        let calls: usize = rest
            .iter()
            .map(|t| code(t).matches(".answer(").count())
            .sum();
        assert_eq!(calls, 1);
        assert!(own.contains(".mode(\"auto\")") && !own.contains(".bounds("));
    }
}
