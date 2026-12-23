//! What saarthi's hub says of a session whose turn failed, and when: as the client whose token is in `$APP_TOKEN_FILE`, at
//! `$SAARTHI_HUB`, on the node `$SAARTHI_NODE`, in the directory `$WORK`. A JSON line a thing; no token is printed.

use std::sync::Arc;
use std::time::{Duration, Instant};

use saarthi_client::control::{update::Body, *};
use saarthi_client::Client;
use serde_json::{json, Value};
use tokio::sync::broadcast;

type Res<T> = Result<T, Box<dyn std::error::Error + Send + Sync>>;
const NO_MODEL: &str = "claude-no-such-model-1";

/// An update of a session: when it came, its ID, its status, its last reply.
type Seen = (f64, String, String, String);

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

fn ok(r: CommandResponse) -> Res<String> {
    if r.ok { Ok(r.session_id) } else { Err(r.error.into()) }
}

struct Ctx {
    hub: Client,
    node: String,
    start: Instant,
    tx: broadcast::Sender<Seen>,
}

impl Ctx {
    fn t(&self) -> f64 {
        (self.start.elapsed().as_millis() as f64) / 1000.0
    }

    /// The flags of the last assistant line that has text; not its other contents.
    async fn flags(&self, node: &str, session: &str) -> Res<Value> {
        let ask = StreamSessionRequest { node_id: node.into(), session_id: session.into(), tail: 40, before_seq: i64::MAX as u64, ..Default::default() };
        let mut events = self.hub.clone().stream_session(ask).await?.into_inner();
        let mut last = Value::Null;
        while let Ok(Ok(Some(e))) = tokio::time::timeout(Duration::from_secs(5), events.message()).await {
            if e.kind != "assistant" { continue }
            let v: Value = serde_json::from_str(&e.payload_json).unwrap_or_default();
            let text = v["message"]["content"].as_array().into_iter().flatten().any(|b| b["type"] == "text");
            if text {
                last = json!({"isApiErrorMessage": v["isApiErrorMessage"], "error": v["error"], "model": v["message"]["model"], "line_at": v["timestamp"]});
            }
        }
        Ok(last)
    }

    /// Follow one turn, already asked for, from `rx` to idle and 5 s on.
    async fn turn(&self, name: &str, id: &str, mut rx: broadcast::Receiver<Seen>, from: f64) -> Res<()> {
        let mut busy = false;
        let idle = loop {
            let (t, sid, status, reply) = tokio::time::timeout(Duration::from_secs(90), rx.recv()).await??;
            if sid != id || t < from { continue }
            println!("{}", json!({"turn": name, "t": t, "update": status, "last_reply": reply}));
            busy |= status == "Busy";
            if busy && status != "Busy" { break (t, reply) }
        };
        let since = Instant::now();
        let mut then = Vec::new();
        for at in [0u64, 250, 500, 1000, 2000, 5000] {
            tokio::time::sleep(Duration::from_millis(at).saturating_sub(since.elapsed())).await;
            let list = ListSessionsRequest { include_ended: true, node_id: self.node.clone(), ..Default::default() };
            let all = self.hub.clone().list_sessions(list).await?.into_inner().sessions;
            let reply = all.into_iter().find(|s| s.id == id).map(|s| s.last_reply);
            then.push(json!({"asked_after_ms": at, "last_reply": reply}));
        }
        let mut later = Vec::new();
        while let Ok((t, sid, status, reply)) = rx.try_recv() {
            if sid == id { later.push(json!({"t": t, "update": status, "last_reply": reply})) }
        }
        println!("{}", json!({"turn": name, "idle_at": idle.0, "in_the_idle_update": idle.1, "then": then, "updates_after": later,
                              "line": self.flags(&self.node, id).await?}));
        Ok(())
    }

    async fn spawn(&self, model: &str, prompt: &str) -> Res<String> {
        let ask = SpawnRequest {
            node_id: self.node.clone(), cwd: env("WORK"), prompt: prompt.into(), model: model.into(), create: true,
            permission_mode: "auto".into(), labels: [("yajna.probe".to_string(), "why".to_string())].into(), ..Default::default()
        };
        ok(self.hub.clone().spawn(ask).await?.into_inner())
    }

    async fn fails_at_once(&self, n: usize) -> Res<String> {
        let (rx, from) = (self.tx.subscribe(), self.t());
        let id = self.spawn(NO_MODEL, "Say hello.").await?;
        self.turn(&format!("fails-{n}"), &id, rx, from).await?;
        Ok(id)
    }

    async fn well_then_fails(&self, n: usize) -> Res<String> {
        let (rx, from) = (self.tx.subscribe(), self.t());
        let id = self.spawn("haiku", &format!("Reply with the word kingfisher{n} and nothing else.")).await?;
        self.turn(&format!("well-{n}"), &id, rx, from).await?;
        let model = SetModelRequest { node_id: self.node.clone(), session_id: id.clone(), model: NO_MODEL.into(), ..Default::default() };
        let set = self.hub.clone().set_model(model).await?.into_inner();
        println!("{}", json!({"turn": format!("well-{n}"), "set_model": set.ok, "error": set.error}));
        let (rx, from) = (self.tx.subscribe(), self.t());
        let ask = PromptRequest { node_id: self.node.clone(), session_id: id.clone(), text: "Say hello.".into(), ..Default::default() };
        ok(self.hub.clone().prompt(ask).await?.into_inner())?;
        self.turn(&format!("then-fails-{n}"), &id, rx, from).await?;
        Ok(id)
    }
}

#[tokio::main]
async fn main() -> Res<()> {
    let token = std::fs::read_to_string(env("APP_TOKEN_FILE"))?;
    let mut hub = Client::connect(&env("SAARTHI_HUB"), &token).await?;
    let you = hub.list_nodes(ListNodesRequest {}).await?.into_inner().you;
    let node = hub.node_id(&env("SAARTHI_NODE")).await?;
    let (tx, _keep) = broadcast::channel(1000);
    let ctx = Arc::new(Ctx { hub: hub.clone(), node, start: Instant::now(), tx: tx.clone() });

    // the sessions that met the limit, as the hub holds them
    let list = ListSessionsRequest { include_ended: true, launched_by: you.clone(), ..Default::default() };
    for s in hub.list_sessions(list).await?.into_inner().sessions {
        if env("LIMITED").split(' ').any(|id| id == s.id) {
            let line = ctx.flags(&s.node_id, &s.id).await?;
            println!("{}", json!({"limited": s.id, "last_reply": s.last_reply, "line": line}));
        }
    }

    let mut updates = hub.watch(WatchRequest { launched_by: you, ..Default::default() }).await?.into_inner();
    let c = ctx.clone();
    tokio::spawn(async move {
        while let Ok(Some(u)) = updates.message().await {
            if let Some(Body::Session(s)) = u.body {
                let status = if s.ended_ms.is_some() { "Ended".to_string() } else { format!("{:?}", s.status()) };
                let _ = tx.send((c.t(), s.id, status, s.last_reply));
            }
        }
    });
    let (a, b, c, d, e) = tokio::join!(ctx.fails_at_once(1), ctx.fails_at_once(2), ctx.fails_at_once(3), ctx.well_then_fails(1), ctx.well_then_fails(2));
    for r in [a, b, c, d, e] {
        if let Err(why) = r { println!("{}", json!({"failed": why.to_string()})) }
    }
    // end every session of the probe, those of a turn that went wrong too
    let ask = ListSessionsRequest { labels: [("yajna.probe".to_string(), "why".to_string())].into(), ..Default::default() };
    for s in hub.list_sessions(ask).await?.into_inner().sessions {
        let r = hub.kill(KillRequest { node_id: s.node_id, session_id: s.id }).await?.into_inner();
        println!("{}", json!({"ended": r.ok}));
    }
    Ok(())
}
