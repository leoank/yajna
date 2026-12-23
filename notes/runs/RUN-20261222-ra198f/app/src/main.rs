//! One call of saarthi's control service a subcommand, as the client whose token is in
//! `$APP_TOKEN_FILE`, at the hub `$SAARTHI_HUB`; and `node`, which runs a saarthi node of the
//! app's own in this process (token in `$APP_NODE_TOKEN_FILE`) until it is told to stop.
//! Everything is printed as JSON, a line a thing; no token is ever printed.
//!
//! Where a command takes a node, `@mine` is the connected node the hub records as this app's.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use saarthi_client::control::*;
use saarthi_client::event as ev;
use saarthi_client::Client;
use serde_json::{json, Value};

type Res<T> = Result<T, Box<dyn std::error::Error>>;

/// The arguments that are not flags, and the flags: `--label k=v` (repeatable), `--model`,
/// `--mode`, `--queue`, `--mine`, `--all`.
struct Args {
    pos: Vec<String>,
    labels: HashMap<String, String>,
    model: String,
    mode: String,
    claude_token: Option<String>,
    queue: bool,
    mine: bool,
    all: bool,
}

fn args() -> Args {
    let mut a = Args { pos: vec![], labels: HashMap::new(), model: String::new(), mode: String::new(), claude_token: None, queue: false, mine: false, all: false };
    let mut it = std::env::args().skip(1);
    while let Some(x) = it.next() {
        match x.as_str() {
            "--label" => {
                let kv = it.next().unwrap_or_default();
                if let Some((k, v)) = kv.split_once('=') {
                    a.labels.insert(k.to_string(), v.to_string());
                }
            }
            "--model" => a.model = it.next().unwrap_or_default(),
            "--mode" => a.mode = it.next().unwrap_or_default(),
            "--claude-token" => a.claude_token = it.next(),
            "--queue" => a.queue = true,
            "--mine" => a.mine = true,
            "--all" => a.all = true,
            _ => a.pos.push(x),
        }
    }
    a
}

/// A node's hub id from its name or id, or, for `@mine`, the app's own connected node.
async fn node_of(hub: &mut Client, node: &str) -> Res<String> {
    if node != "@mine" {
        return Ok(hub.node_id(node).await?);
    }
    let r = hub.list_nodes(ListNodesRequest {}).await?.into_inner();
    let mine = r.nodes.iter().find(|n| n.connected && !r.you.is_empty() && n.app == r.you);
    Ok(mine.ok_or("the hub lists no connected node of this app's")?.id.clone())
}

/// Run an embedded node on `state`, spawning under `roots`, until SIGTERM or Ctrl-C.
async fn embedded(hub: &mut Client, address: &str, state: &str, roots: &[String]) -> Res<()> {
    use saarthi_node::node::{Hub, Node, Options};
    let file = std::env::var("APP_NODE_TOKEN_FILE").map_err(|_| "APP_NODE_TOKEN_FILE is not set")?;
    let token = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?.trim().to_string();
    let mut opts = Options::new("yajna-spike", state.into());
    opts.hub = Some(Hub::direct(address.to_string(), token));
    opts.spawn_roots = roots.iter().map(Into::into).collect();
    opts.prompt_suggestions = false;
    let started = Instant::now();
    let node = Node::start(opts).await.map_err(|e| format!("starting the node: {e:#}"))?;
    let mut id = String::new();
    for _ in 0..150 {
        if let Ok(found) = node_of(hub, "@mine").await {
            id = found;
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    println!("{}", json!({"node_id": id, "claude_dir": node.claude_dir(), "hook_addr": node.hook_addr().to_string(),
                          "linked_after_s": started.elapsed().as_secs_f64()}));
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    tokio::select! { _ = term.recv() => {}, _ = tokio::signal::ctrl_c() => {} }
    node.stop().await;
    println!("{}", json!({"stopped": true}));
    Ok(())
}

fn command(r: CommandResponse) -> Value {
    json!({"ok": r.ok, "error": r.error, "note": r.note, "session_id": r.session_id, "queued": r.queued})
}

fn session(s: &ev::Session) -> Value {
    json!({
        "id": s.id, "status": format!("{:?}", s.status()), "ended": s.ended_ms.is_some(), "pid": s.pid,
        "launched_by": s.launched_by, "labels": s.labels, "parent_id": s.parent_id,
        "permission_mode": s.permission_mode, "cwd": s.cwd, "claude_token": s.claude_token, "profile": s.profile,
    })
}

fn pending(p: &PendingOnNode) -> Value {
    let q = p.request.clone().unwrap_or_default();
    json!({"node_id": p.node_id, "id": q.id, "session_id": q.session_id, "kind": format!("{:?}", q.kind()),
           "tool": q.tool_name, "input": q.tool_input_json})
}

#[tokio::main]
async fn main() -> Res<()> {
    let a = args();
    let address = std::env::var("SAARTHI_HUB").map_err(|_| "SAARTHI_HUB is not set")?;
    let file = std::env::var("APP_TOKEN_FILE").map_err(|_| "APP_TOKEN_FILE is not set")?;
    let token = std::fs::read_to_string(&file).map_err(|e| format!("{file}: {e}"))?;
    let mut hub = Client::connect(&address, &token).await?;
    let p = |i: usize| a.pos.get(i).cloned().unwrap_or_default();
    if p(0) == "node" {
        tracing_subscriber::fmt().with_writer(std::io::stderr).with_env_filter("warn,saarthi_node=info").init();
        return embedded(&mut hub, &address, &p(1), &a.pos[2..]).await;
    }
    let you = || async {
        let mut h = hub.clone();
        h.list_nodes(ListNodesRequest {}).await.map(|r| r.into_inner().you)
    };
    match p(0).as_str() {
        "whoami" => {
            let r = hub.list_nodes(ListNodesRequest {}).await?.into_inner();
            let nodes: Vec<Value> = r
                .nodes
                .iter()
                .map(|n| json!({"id": n.id, "name": n.name, "connected": n.connected, "app": n.app, "spawn_roots": n.spawn_roots,
                                "services": n.services, "default_claude_token": n.default_claude_token}))
                .collect();
            println!("{}", json!({"you": r.you, "tailnet": r.tailnet, "nodes": nodes}));
        }
        "spawn" => {
            let node_id = node_of(&mut hub, &p(1)).await?;
            let r = hub
                .spawn(SpawnRequest {
                    node_id,
                    cwd: p(2),
                    prompt: p(3),
                    model: a.model.clone(),
                    create: true,
                    permission_mode: a.mode.clone(),
                    claude_token: a.claude_token.clone(),
                    labels: a.labels.clone(),
                    ..Default::default()
                })
                .await?
                .into_inner();
            println!("{}", command(r));
        }
        "prompt" => {
            let node_id = node_of(&mut hub, &p(1)).await?;
            let r = hub
                .prompt(PromptRequest { node_id, session_id: p(2), text: p(3), queue: a.queue, attachments: vec![] })
                .await?
                .into_inner();
            println!("{}", command(r));
        }
        "await" => {
            let node_id = node_of(&mut hub, &p(1)).await?;
            let r = hub
                .await_turn(AwaitTurnRequest {
                    node_id,
                    session_id: p(2),
                    after_seq: p(3).parse().unwrap_or(0),
                    timeout_s: p(4).parse().unwrap_or(0),
                })
                .await?
                .into_inner();
            println!("{}", json!({"done": r.done, "end": r.end, "seq": r.seq, "reply": r.reply, "time_ms": r.time_ms}));
        }
        "resume" => {
            let node_id = node_of(&mut hub, &p(1)).await?;
            let r = hub
                .resume(ResumeRequest { node_id, session_id: p(2), prompt: p(3), model: a.model.clone(), ..Default::default() })
                .await?
                .into_inner();
            println!("{}", command(r));
        }
        "kill" => {
            let node_id = node_of(&mut hub, &p(1)).await?;
            let r = hub.kill(KillRequest { node_id, session_id: p(2) }).await?.into_inner();
            println!("{}", command(r));
        }
        "sessions" => {
            let launched_by = if a.mine { you().await? } else { String::new() };
            let r = hub
                .list_sessions(ListSessionsRequest { node_id: String::new(), include_ended: a.all, labels: a.labels.clone(), launched_by })
                .await?
                .into_inner();
            for s in &r.sessions {
                println!("{}", session(s));
            }
        }
        "pending" => {
            for q in &hub.list_pending(ListPendingRequest {}).await?.into_inner().pending {
                println!("{}", pending(q));
            }
        }
        "resolve" => {
            let node_id = node_of(&mut hub, &p(1)).await?;
            let decision = match p(3).as_str() {
                "allow" => ev::resolution::Decision::Allow(ev::Allow {}),
                _ => ev::resolution::Decision::Deny(ev::Deny { message: p(4) }),
            };
            let r = hub
                .resolve(ResolveRequest { node_id, resolution: Some(ev::Resolution { pending_id: p(2), decision: Some(decision) }) })
                .await?
                .into_inner();
            println!("{}", command(r));
        }
        // every update for the app's sessions for so many seconds, each with the time since the start
        "watch" => {
            let secs: u64 = p(1).parse().unwrap_or(30);
            let launched_by = if a.mine { you().await? } else { String::new() };
            let mut stream = hub.watch(WatchRequest { launched_by, labels: a.labels.clone() }).await?.into_inner();
            let start = Instant::now();
            println!("{}", json!({"t": 0.0, "watch": "open", "epoch_ms": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_millis() as u64}));
            loop {
                let left = Duration::from_secs(secs).saturating_sub(start.elapsed());
                if left.is_zero() {
                    break;
                }
                let Ok(next) = tokio::time::timeout(left, stream.message()).await else { break };
                let Some(u) = next? else { break };
                let t = (start.elapsed().as_millis() as f64) / 1000.0;
                match u.body {
                    Some(update::Body::Session(s)) => println!("{}", json!({"t": t, "session": session(&s)})),
                    Some(update::Body::Pending(q)) => println!("{}", json!({"t": t, "pending": pending(&q)})),
                    Some(update::Body::PendingClosed(_)) => println!("{}", json!({"t": t, "pending_closed": true})),
                    _ => {}
                }
            }
        }
        other => return Err(format!("`{other}` is not a command").into()),
    }
    Ok(())
}
