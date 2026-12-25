//! What a fork of a session knows and may do, by when it is made: as the client whose token is in `$APP_TOKEN_FILE`, at `$SAARTHI_HUB`,
//! on the node `$SAARTHI_NODE`, in the directory `$WORK`. A JSON line a thing; no token is printed.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use saarthi_client::control::*;
use saarthi_client::event::{Session, SessionStatus};
use saarthi_client::Client;
use serde_json::json;

type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

const FIRST: &str = "The first word is heron. Run `sh second.sh`. Then, in a second call with a timeout of 120 seconds and not in \
    the background, run `sh wait.sh`. When it has ended, say the word DONE and end your turn.";
const ASK: &str = "You are a fork of the session above, which goes on without you: do not go on with its work. Which words were \
    named so far, in order? Run `sh post.sh <name> <the words>` with <name> being NAME. Then run `git init scratch-NAME` and end your turn.";

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

fn ok(r: CommandResponse) -> Res<String> {
    if r.ok { Ok(r.session_id) } else { Err(r.error.into()) }
}

struct Ctx {
    hub: Client,
    you: String,
    node: String,
    start: Instant,
    work: PathBuf,
}

impl Ctx {
    fn t(&self) -> f64 {
        (self.start.elapsed().as_millis() as f64) / 1000.0
    }

    /// The session as the hub has it, among those this client launched.
    async fn session(&self, id: &str) -> Res<Option<Session>> {
        let list = ListSessionsRequest { include_ended: true, launched_by: self.you.clone(), ..Default::default() };
        let all = self.hub.clone().list_sessions(list).await?.into_inner().sessions;
        Ok(all.into_iter().find(|s| s.id == id))
    }

    async fn tell(&self, name: &str, id: &str) -> Res<()> {
        let s = self.session(id).await?;
        println!("{}", json!({"t": self.t(), "session": name, "id": id, "in_launched_by": s.is_some(),
            "status": s.as_ref().map(|s| format!("{:?}", s.status())), "mode": s.as_ref().map(|s| s.permission_mode.clone()),
            "labels": s.as_ref().map(|s| s.labels.iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>()),
            "parent": s.as_ref().map(|s| s.parent_id.clone()), "last_reply": s.map(|s| s.last_reply)}));
        Ok(())
    }

    /// What is held for an answer, of these sessions.
    async fn held(&self, id: &str) -> Res<Option<String>> {
        let all = self.hub.clone().list_pending(ListPendingRequest {}).await?.into_inner().pending;
        let its = all.into_iter().filter_map(|p| p.request).find(|r| r.session_id == id);
        Ok(its.map(|r| format!("{} {}", r.tool_name, r.tool_input_json)))
    }

    /// Follow a fork until it rests or something of it is held, 90 s at most.
    async fn rests(&self, name: &str, id: &str, asked: f64) -> Res<()> {
        let mut busy = false;
        let mut posted = None;
        while self.t() - asked < 90.0 {
            tokio::time::sleep(Duration::from_millis(500)).await;
            if posted.is_none() && std::fs::read_to_string(self.work.join("posts.tsv")).unwrap_or_default().contains(&format!("\t{name} ")) {
                posted = Some(self.t() - asked);
            }
            if let Some(what) = self.held(id).await? {
                println!("{}", json!({"t": self.t(), "session": name, "held": what, "first_post_after_s": posted}));
                return self.tell(name, id).await;
            }
            let Some(s) = self.session(id).await? else { continue };
            busy |= s.status() == SessionStatus::Busy;
            if busy && s.status() == SessionStatus::Idle {
                break;
            }
        }
        let made = self.work.join(format!("scratch-{name}")).is_dir();
        println!("{}", json!({"t": self.t(), "session": name, "first_post_after_s": posted, "other_command_ran": made}));
        self.tell(name, id).await
    }

    fn fork_of(&self, id: &str, prompt: String) -> ForkRequest {
        ForkRequest { node_id: self.node.clone(), session_id: id.into(), to_node_id: self.node.clone(),
            cwd: self.work.to_string_lossy().into_owned(), prompt, model: "opus".into(), ..Default::default() }
    }

    /// A fork that is asked at once.
    async fn at_once(&self, name: &str, of: &str) -> Res<()> {
        let asked = self.t();
        let id = ok(self.hub.clone().fork(self.fork_of(of, ASK.replace("NAME", name))).await?.into_inner())?;
        println!("{}", json!({"t": self.t(), "session": name, "forked_in_s": self.t() - asked}));
        self.rests(name, &id, asked).await
    }

    /// A fork that starts idle, is put in `auto` and given labels of its own, and is asked then.
    async fn prepared(&self, name: &str, of: &str) -> Res<()> {
        let asked = self.t();
        let mut hub = self.hub.clone();
        let id = ok(hub.fork(self.fork_of(of, String::new())).await?.into_inner())?;
        let node_id = self.node.clone();
        let mode = SetPermissionModeRequest { node_id: node_id.clone(), session_id: id.clone(), mode: "auto".into(), ..Default::default() };
        let mode = hub.set_permission_mode(mode).await?.into_inner();
        let labels = SetLabelsRequest { node_id: node_id.clone(), session_id: id.clone(),
            set: [("yajna.tangent".to_string(), name.to_string())].into(), remove: vec!["yajna.lesson".into()] };
        let labels = hub.set_labels(labels).await?.into_inner();
        println!("{}", json!({"t": self.t(), "session": name, "set_mode": mode.ok, "why": mode.error, "set_labels": labels.ok, "why_labels": labels.error}));
        let ask = PromptRequest { node_id, session_id: id.clone(), text: ASK.replace("NAME", name), ..Default::default() };
        ok(hub.prompt(ask).await?.into_inner())?;
        println!("{}", json!({"t": self.t(), "session": name, "forked_in_s": self.t() - asked}));
        self.rests(name, &id, asked).await
    }
}

#[tokio::main]
async fn main() -> Res<()> {
    let token = std::fs::read_to_string(env("APP_TOKEN_FILE"))?;
    let mut hub = Client::connect(&env("SAARTHI_HUB"), &token).await?;
    let you = hub.list_nodes(ListNodesRequest {}).await?.into_inner().you;
    let node = hub.node_id(&env("SAARTHI_NODE")).await?;
    let work = PathBuf::from(env("WORK"));
    let ctx = Ctx { hub: hub.clone(), you, node: node.clone(), start: Instant::now(), work: work.clone() };
    let spawn = SpawnRequest { node_id: node, cwd: work.to_string_lossy().into_owned(), prompt: FIRST.into(), model: "opus".into(),
        permission_mode: "auto".into(), labels: [("yajna.probe".to_string(), "fork".to_string()), ("yajna.lesson".to_string(), "x".to_string())].into(),
        ..Default::default() };
    let teacher = ok(hub.spawn(spawn).await?.into_inner())?;
    let run = async {
        while !work.join("waiting").exists() {
            if ctx.t() > 60.0 { return Err("the first session never waited".into()) }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
        ctx.tell("teacher", &teacher).await?;
        let (a, b) = tokio::join!(ctx.at_once("midturn", &teacher), ctx.prepared("prepared", &teacher));
        for r in [a, b] {
            if let Err(why) = r { println!("{}", json!({"failed": why.to_string()})) }
        }
        while ctx.session(&teacher).await?.is_some_and(|s| s.status() != SessionStatus::Idle) && ctx.t() < 150.0 {
            tokio::time::sleep(Duration::from_millis(500)).await;
        }
        ctx.tell("teacher", &teacher).await?;
        ctx.at_once("atrest", &teacher).await
    };
    let done: Res<()> = run.await;
    if let Err(why) = done { println!("{}", json!({"failed": why.to_string()})) }
    // forks carry the label; every one is ended
    let ask = ListSessionsRequest { labels: [("yajna.probe".to_string(), "fork".to_string())].into(), ..Default::default() };
    for s in hub.list_sessions(ask).await?.into_inner().sessions {
        let r = hub.kill(KillRequest { node_id: s.node_id, session_id: s.id }).await?.into_inner();
        println!("{}", json!({"ended": r.ok}));
    }
    Ok(())
}
