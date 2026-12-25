//! Teachers as sessions of saarthi (ADR-0063): yajna is a client of its hub, with a token of its own, and
//! starts, prompts, resumes and watches sessions on this machine's own node. The client is
//! asynchronous and the rest of yajna is not: a small runtime lives here, and the calls are plain
//! functions. It answers no permission request by itself; `answer` is the owner's click.
//!
//! The token is read from its file when it is used, and is in no message.

use std::collections::HashMap;
use std::future::Future;
use std::path::Path;
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use saarthi_client::control::{update::Body, *};
use saarthi_client::event::{self, resolution::Decision, Resolution};
use saarthi_client::{tonic, Client, Error};

use super::{Config, Driver, Failed, Held, Works};
use crate::vault::Res;

/// How long a call may take.
const CALL: Duration = Duration::from_secs(20);
/// How long to wait before the hub is asked again after it was lost: at first, and at most.
const AGAIN: Duration = Duration::from_secs(2);
const AT_MOST: Duration = Duration::from_secs(60);
/// How long after a turn's end its last line is read: the hub says that a session is idle before it has
/// that line, and says nothing when it comes, within 250 ms (EXP-20261223-e8g2m9).
const WRITTEN: Duration = Duration::from_secs(1);
/// How many of a transcript's last lines are read for the error a turn ended on, and how much of it is shown.
const TAIL: u32 = 20;
const SHOWN: usize = 280;

pub(super) struct Hub {
    at: At,
    heard: Arc<Mutex<Heard>>,
    runtime: tokio::runtime::Runtime,
}

/// Where the hub is and who yajna is there.
#[derive(Clone)]
struct At {
    hub: String,
    token_file: String,
    node: String,
    model: String,
}

/// What the watch has heard.
#[derive(Default)]
struct Heard {
    sessions: HashMap<String, Works>,
    held: Vec<(String, Held)>,
    /// the error the last turn ended on, of each session at rest that was asked about
    errors: HashMap<String, Option<String>>,
    /// why nothing is heard now; before the first answer, that there is none yet
    silent: Option<String>,
    tell: Vec<Sender<()>>,
}

impl Heard {
    fn told(&mut self) {
        self.tell.retain(|tx| tx.send(()).is_ok());
    }
}

fn lock(heard: &Mutex<Heard>) -> MutexGuard<'_, Heard> {
    heard.lock().unwrap_or_else(|e| e.into_inner())
}

impl From<Error> for Failed {
    fn from(e: Error) -> Failed {
        match e {
            Error::Connect { .. } => {
                Failed::Unreached(format!("{e}: is it up, and is the address right?"))
            }
            Error::Status(s) => s.into(),
            e => Failed::Refused(e.to_string()),
        }
    }
}

impl From<tonic::Status> for Failed {
    fn from(s: tonic::Status) -> Failed {
        use tonic::Code::{Cancelled, DeadlineExceeded, Unavailable, Unknown};
        let said = format!("the hub says: {}", s.message());
        match s.code() {
            Unavailable | DeadlineExceeded | Cancelled | Unknown => Failed::Unreached(said),
            _ => Failed::Refused(said),
        }
    }
}

/// Why there is no token, without what `token_file` says: the token itself may have been put there.
fn unread(e: &std::io::Error) -> String {
    format!("the file that `token_file` names cannot be read: {e}")
}

/// A command's answer: the session it names, or why it was refused.
fn done(r: CommandResponse) -> Result<String, Failed> {
    if r.ok {
        Ok(r.session_id)
    } else {
        Err(Failed::Refused(r.error))
    }
}

impl At {
    async fn connect(&self) -> Result<Client, Failed> {
        let token =
            std::fs::read_to_string(&self.token_file).map_err(|e| Failed::Refused(unread(&e)))?;
        Ok(Client::connect(&self.hub, &token).await?)
    }

    /// The hub, and what it says of this machine's node, connected or not.
    async fn known(&self) -> Result<(Client, Node), Failed> {
        let mut hub = self.connect().await?;
        let nodes = hub
            .list_nodes(ListNodesRequest {})
            .await?
            .into_inner()
            .nodes;
        let its = |n: &&Node| n.name == self.node || n.id == self.node;
        match nodes.iter().find(its) {
            Some(n) => Ok((hub, n.clone())),
            None => Err(Failed::Refused(format!(
                "the hub knows no node {}",
                self.node
            ))),
        }
    }

    /// The hub, and its ID for this machine's node, to ask something of the node.
    async fn node(&self) -> Result<(Client, String), Failed> {
        match self.known().await? {
            (hub, n) if n.connected => Ok((hub, n.id)),
            // as while saarthi's node is started again: what is asked of it now is asked later
            _ => Err(Failed::Unreached(format!(
                "the node {} is not connected",
                self.node
            ))),
        }
    }

    /// The error a session's last turn ended on, if it did.
    async fn error(&self, session: &str) -> Result<Option<String>, Failed> {
        // from the hub's own record: the node may be away
        let (mut hub, node) = self.known().await?;
        let ask = StreamSessionRequest {
            node_id: node.id,
            session_id: session.to_string(),
            tail: TAIL,
            // a page and its end, not what comes after
            before_seq: i64::MAX as u64,
            ..Default::default()
        };
        let mut lines = hub.stream_session(ask).await?.into_inner();
        let mut error = None;
        while let Some(line) = lines.message().await? {
            said(&line, &mut error);
        }
        Ok(error)
    }

    /// Follow the sessions this client launched until the hub is lost.
    async fn follow(&self, heard: &Mutex<Heard>) -> Result<(), Failed> {
        let mut hub = self.connect().await?;
        let you = hub.list_nodes(ListNodesRequest {}).await?.into_inner().you;
        // the stream first: what changes while the lists are read is not missed
        let watch = WatchRequest {
            launched_by: you.clone(),
            ..Default::default()
        };
        let mut updates = hub.watch(watch).await?.into_inner();
        let list = ListSessionsRequest {
            include_ended: true,
            launched_by: you,
            ..Default::default()
        };
        let sessions = hub.list_sessions(list).await?.into_inner().sessions;
        let pending = hub.list_pending(ListPendingRequest {}).await?.into_inner();
        {
            let mut h = lock(heard);
            h.sessions = sessions.iter().map(|s| (s.id.clone(), works(s))).collect();
            h.held.clear();
            h.errors.clear();
            for p in pending.pending {
                hold(&mut h, p);
            }
            h.silent = None;
            h.told();
        }
        while let Some(update) = updates.message().await? {
            let mut h = lock(heard);
            match update.body {
                Some(Body::Session(s)) => {
                    let now = works(&s);
                    if now == Works::Busy {
                        h.errors.remove(&s.id);
                    }
                    if h.sessions.insert(s.id, now) == Some(now) {
                        continue;
                    }
                }
                Some(Body::Pending(p)) => hold(&mut h, p),
                // a node that came back may be asked again what it could not be
                Some(Body::Node(n)) if n.connected => {}
                Some(Body::PendingClosed(p)) => {
                    let id = p.closed.map(|c| c.pending_id).unwrap_or_default();
                    h.held.retain(|(_, held)| held.id != id);
                }
                _ => continue,
            }
            h.told();
        }
        Err(Failed::Unreached("the hub closed the connection".into()))
    }
}

fn works(s: &event::Session) -> Works {
    if s.ended_ms.is_some() {
        Works::Ended
    } else if s.status() == event::SessionStatus::Idle {
        Works::Idle
    } else {
        Works::Busy
    }
}

/// What one more line of a transcript makes of the error it ends on: Claude Code writes one as a reply
/// with `isApiErrorMessage`, and whatever was said after it is no error.
fn said(line: &event::Event, error: &mut Option<String>) {
    let spoken = matches!(line.kind.as_str(), "assistant" | "user");
    if line.source() != event::EventSource::Transcript || !spoken {
        return;
    }
    let v: serde_json::Value = serde_json::from_str(&line.payload_json).unwrap_or_default();
    if v["isSidechain"] == true {
        return;
    }
    *error = None;
    if v["isApiErrorMessage"] == true {
        let parts = v["message"]["content"].as_array().into_iter().flatten();
        let text: Vec<&str> = parts
            .filter_map(|p| p["text"].as_str())
            .flat_map(str::split_whitespace)
            .collect();
        let text = text.join(" ");
        *error = Some(match text.char_indices().nth(SHOWN) {
            Some((at, _)) => format!("{}…", &text[..at]),
            None => text,
        })
        .filter(|t| !t.is_empty());
    }
}

/// Keep a permission request, when it is of a session of ours.
fn hold(h: &mut Heard, p: PendingOnNode) {
    let Some(r) = p.request else { return };
    let known = h.held.iter().any(|(_, held)| held.id == r.id);
    if known || !h.sessions.contains_key(&r.session_id) {
        return;
    }
    let held = Held {
        id: r.id,
        tool: r.tool_name,
        input: r.tool_input_json,
    };
    h.held.push((r.session_id, held));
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
        let hub = need(&cfg.hub, "hub")?;
        // anything else may be a token in the wrong place, which a failure to connect would repeat
        if !hub.starts_with("http://") && !hub.starts_with("https://") {
            let path = super::config_path();
            return Err(format!(
                "{}: `hub` is an address, http://<host>:<port>",
                path.display()
            ));
        }
        let host = crate::run::record::host();
        let at = At {
            hub,
            token_file: crate::serve::expand(&need(&cfg.token_file, "token_file")?),
            node: cfg.node.clone().or(host).unwrap_or_default(),
            model: cfg.model.clone().unwrap_or_default(),
        };
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("yajna-teacher")
            .enable_all()
            .build()
            .map_err(|e| format!("runtime: {e}"))?;
        let heard = Heard {
            silent: Some("the hub has not answered yet".into()),
            ..Default::default()
        };
        Ok(Hub {
            at,
            heard: Arc::new(Mutex::new(heard)),
            runtime,
        })
    }

    /// Follow the sessions from now on, asking again whenever the hub is lost.
    pub fn watch(&self) {
        let (at, heard) = (self.at.clone(), self.heard.clone());
        self.runtime.spawn(async move {
            let mut pause = AGAIN;
            loop {
                let Err(why) = at.follow(&heard).await else {
                    continue;
                };
                let was_heard = {
                    let mut h = lock(&heard);
                    let was_heard = h.silent.is_none();
                    h.silent = Some(why.why().to_string());
                    if was_heard {
                        h.told();
                    }
                    was_heard
                };
                pause = if was_heard {
                    AGAIN
                } else {
                    (pause * 2).min(AT_MOST)
                };
                tokio::time::sleep(pause).await;
            }
        });
    }

    fn call<T>(&self, f: impl Future<Output = Result<T, Failed>>) -> Result<T, Failed> {
        let late = || Failed::Unreached(format!("{} did not answer", self.at.hub));
        let done = async { tokio::time::timeout(CALL, f).await.map_err(|_| late())? };
        self.runtime.block_on(done)
    }

    /// What is known before the hub says it: a session that was just spoken to works.
    fn busy(&self, session: &str) {
        let mut h = lock(&self.heard);
        h.sessions.insert(session.to_string(), Works::Busy);
        h.errors.remove(session);
        h.told();
    }
}

impl Driver for Hub {
    fn start(&self, cwd: &Path, prompt: &str, labels: &[(&str, &str)]) -> Result<String, Failed> {
        let labels = labels.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        let session = self.call(async {
            let (mut hub, node_id) = self.at.node().await?;
            let ask = SpawnRequest {
                node_id,
                cwd: cwd.to_string_lossy().into_owned(),
                prompt: prompt.to_string(),
                model: self.at.model.clone(),
                // what it holds back is the owner's to allow, in the lesson or where saarthi shows it
                permission_mode: "auto".to_string(),
                labels: labels.collect(),
                ..Default::default()
            };
            done(hub.spawn(ask).await?.into_inner())
        })?;
        self.busy(&session);
        Ok(session)
    }

    fn fork(
        &self,
        session: &str,
        cwd: &Path,
        prompt: &str,
        labels: &[(&str, &str)],
    ) -> Result<String, Failed> {
        let labels = labels.iter().map(|(k, v)| (k.to_string(), v.to_string()));
        let forked = self.call(async {
            let (mut hub, node_id) = self.at.node().await?;
            // it keeps the mode of the session it comes from, and its labels until it is given others
            // (EXP-20261225-rnewsb)
            let ask = ForkRequest {
                node_id: node_id.clone(),
                session_id: session.to_string(),
                to_node_id: node_id.clone(),
                cwd: cwd.to_string_lossy().into_owned(),
                prompt: prompt.to_string(),
                model: self.at.model.clone(),
                ..Default::default()
            };
            let forked = done(hub.fork(ask).await?.into_inner())?;
            let ask = SetLabelsRequest {
                node_id,
                session_id: forked.clone(),
                set: labels.collect(),
                ..Default::default()
            };
            // the session is there and works whatever comes of its labels
            let _ = hub.set_labels(ask).await;
            Ok(forked)
        })?;
        self.busy(&forked);
        Ok(forked)
    }

    fn find(&self, label: (&str, &str)) -> Result<Vec<String>, Failed> {
        let found = self.call(async {
            let mut hub = self.at.connect().await?;
            let you = hub.list_nodes(ListNodesRequest {}).await?.into_inner().you;
            let list = ListSessionsRequest {
                labels: [(label.0.to_string(), label.1.to_string())].into(),
                launched_by: you,
                ..Default::default()
            };
            Ok(hub.list_sessions(list).await?.into_inner().sessions)
        })?;
        let there = found.into_iter().filter(|s| s.ended_ms.is_none());
        Ok(there.map(|s| s.id).collect())
    }

    fn prompt(&self, session: &str, text: &str) -> Result<(), Failed> {
        self.call(async {
            let (mut hub, node_id) = self.at.node().await?;
            let ask = PromptRequest {
                node_id,
                session_id: session.to_string(),
                text: text.to_string(),
                ..Default::default()
            };
            done(hub.prompt(ask).await?.into_inner())
        })?;
        self.busy(session);
        Ok(())
    }

    fn resume(&self, session: &str, text: &str) -> Result<(), Failed> {
        self.call(async {
            let (mut hub, node_id) = self.at.node().await?;
            let ask = ResumeRequest {
                node_id,
                session_id: session.to_string(),
                prompt: text.to_string(),
                model: self.at.model.clone(),
                ..Default::default()
            };
            done(hub.resume(ask).await?.into_inner())
        })?;
        self.busy(session);
        Ok(())
    }

    fn works(&self, session: &str) -> Option<Works> {
        let h = lock(&self.heard);
        // what was last heard may be long over
        h.silent
            .is_none()
            .then(|| h.sessions.get(session).copied())?
    }

    fn error(&self, session: &str) -> Option<String> {
        let mut h = lock(&self.heard);
        if let Some(known) = h.errors.get(session) {
            return known.clone();
        }
        // read once for each time it stops
        h.errors.insert(session.to_string(), None);
        let (at, heard, session) = (self.at.clone(), self.heard.clone(), session.to_string());
        self.runtime.spawn(async move {
            tokio::time::sleep(WRITTEN).await;
            let Ok(Ok(read)) = tokio::time::timeout(CALL, at.error(&session)).await else {
                // not read, which is not that there was none: whoever looks after a while asks again
                tokio::time::sleep(AT_MOST).await;
                lock(&heard).errors.remove(&session);
                return;
            };
            let Some(error) = read else { return };
            let mut h = lock(&heard);
            // unless it was spoken to since
            if let Some(known) = h.errors.get_mut(&session) {
                *known = Some(error);
                h.told();
            }
        });
        None
    }

    fn held(&self, session: &str) -> Vec<Held> {
        let h = lock(&self.heard);
        let its = h.held.iter().filter(|(s, _)| s == session);
        its.map(|(_, held)| held.clone()).collect()
    }

    fn answer(&self, session: &str, held: &str, allow: bool) -> Result<(), Failed> {
        if !self.held(session).iter().any(|h| h.id == held) {
            return Err(Failed::Refused("that is no longer asked".into()));
        }
        let decision = if allow {
            Decision::Allow(event::Allow {})
        } else {
            Decision::Deny(event::Deny {
                message: "the learner, whose machine this is, does not allow it".into(),
            })
        };
        self.call(async {
            let (mut hub, node_id) = self.at.node().await?;
            let resolution = Some(Resolution {
                pending_id: held.to_string(),
                decision: Some(decision),
            });
            let ask = ResolveRequest {
                node_id,
                resolution,
            };
            done(hub.resolve(ask).await?.into_inner())
        })?;
        let mut h = lock(&self.heard);
        h.held.retain(|(_, h)| h.id != held);
        h.told();
        Ok(())
    }

    fn silent(&self) -> Option<String> {
        lock(&self.heard).silent.clone()
    }

    fn tell(&self, tx: Sender<()>) {
        lock(&self.heard).tell.push(tx);
    }

    fn check(&self, root: &Path) -> Vec<(bool, String)> {
        let file = &self.at.token_file;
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
        let nodes = self.call(async {
            let mut hub = self.at.connect().await?;
            Ok(hub.list_nodes(ListNodesRequest {}).await?.into_inner())
        });
        let nodes = match nodes {
            Ok(n) => n,
            Err(why) => {
                out.push((false, why.why().to_string()));
                return out;
            }
        };
        out.push((
            true,
            format!(
                "the hub {} answers, and yajna is {} there",
                self.at.hub, nodes.you
            ),
        ));
        let name = &self.at.node;
        let node = nodes
            .nodes
            .iter()
            .find(|n| n.name == *name || n.id == *name);
        out.push(match node {
            None => (
                false,
                format!(
                    "the hub knows no node {name}: set `node` in {}",
                    super::config_path().display()
                ),
            ),
            Some(n) if !n.connected => (false, format!("the node {name} is not connected")),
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
    use super::*;

    #[test]
    fn a_turn_that_failed_is_told_from_what_a_teacher_said() {
        let line = |kind: &str, payload: &str| event::Event {
            source: event::EventSource::Transcript.into(),
            kind: kind.into(),
            payload_json: payload.into(),
            ..Default::default()
        };
        let limit = line(
            "assistant",
            r#"{"isApiErrorMessage":true,"error":"rate_limit","message":{"model":"<synthetic>","content":[{"type":"text","text":"You've hit your 5-hour limit\n· resets 5am"}]}}"#,
        );
        let words = line(
            "assistant",
            r#"{"message":{"content":[{"type":"text","text":"It is the second one."}]}}"#,
        );
        let prompt = line("user", r#"{"message":{"content":"The learner answered"}}"#);
        let aside = line(
            "assistant",
            r#"{"isSidechain":true,"message":{"content":[]}}"#,
        );
        let other = line("system", "{}");
        let ends = |lines: &[&event::Event]| {
            let mut error = None;
            lines.iter().for_each(|l| said(l, &mut error));
            error
        };
        let why = Some("You've hit your 5-hour limit · resets 5am".to_string());
        assert_eq!(ends(&[&words, &prompt, &limit]), why);
        assert_eq!(ends(&[&limit, &aside, &other]), why);
        // its own words are never shown, and an error that was gone past is none
        assert_eq!(ends(&[&words]), None);
        assert_eq!(ends(&[&limit, &prompt]), None);
        assert_eq!(ends(&[&limit, &prompt, &words]), None);
        let long = format!(
            r#"{{"isApiErrorMessage":true,"message":{{"content":[{{"type":"text","text":"{}"}}]}}}}"#,
            "é".repeat(400)
        );
        assert_eq!(
            ends(&[&line("assistant", &long)]).unwrap().chars().count(),
            SHOWN + 1
        );
    }

    /// ADR-0063: a permission request is answered by its owner's click. The hub is told so in one place,
    /// `answer`, and that is called in one, for what the app sent.
    #[test]
    fn a_request_is_answered_from_one_place() {
        let code = |t: &'static str| t.split("#[cfg(test)]\nmod tests").next().unwrap();
        let own = code(include_str!("saarthi.rs"));
        assert_eq!(own.matches(".resolve(").count(), 1);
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
        assert!(!own.contains("allow_all") && own.contains("permission_mode: \"auto\""));
    }
}
