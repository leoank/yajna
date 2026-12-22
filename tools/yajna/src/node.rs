//! `yajna node` (ADR-0049): every notebook registered on this machine, always on, on the
//! owner's unix socket and on a loopback port, with a home page across all of them: every
//! project, what waits for the human, recent activity and the agents at work.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Duration;

use serde_json::{json, Value};

use crate::git::git;
use crate::vault::{At, Res, Vault};

/// The port a node listens on unless told otherwise.
pub const PORT: u16 = 7464;

/// Where the node answers by default: the socket `yajna serve --socket` has used (ADR-0036).
pub fn default_socket() -> PathBuf {
    crate::user::state_dir().join("serve.sock")
}

/// The token writes on the node's port carry: made once, kept for this user only, so the
/// address `yajna node url` prints survives a restart of the service.
fn token() -> Res<String> {
    let path = crate::user::state_dir().join("node.token");
    if let Ok(t) = fs::read_to_string(&path) {
        let t = t.trim().to_string();
        if t.len() >= 32 {
            return Ok(t);
        }
    }
    let mut bytes = [0u8; 16];
    getrandom(&mut bytes)?;
    let t: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    fs::write(&path, format!("{t}\n")).map_err(|e| format!("{}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).at(&path)?;
    }
    Ok(t)
}

fn getrandom(buf: &mut [u8]) -> Res<()> {
    use std::io::Read;
    fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(buf))
        .map_err(|e| format!("/dev/urandom: {e}"))
}

pub fn run(action: &crate::cli::NodeAction) -> Res<i32> {
    use crate::cli::NodeAction;
    match action {
        NodeAction::Run {
            socket,
            port,
            no_port,
            hub,
            hub_token_file,
            hub_proxy_command,
        } => {
            let hub = match (hub, hub_token_file) {
                (Some(h), Some(f)) => Some((h.clone(), read_secret(f)?)),
                _ => None,
            };
            cmd_run(
                socket.as_deref(),
                (!no_port).then_some(*port),
                hub,
                hub_proxy_command.clone(),
            )
        }
        NodeAction::Url { port } => cmd_url(*port),
    }
}

/// `yajna node url`: the node's address with the token, for a browser on this machine.
pub fn cmd_url(port: u16) -> Res<i32> {
    println!("http://127.0.0.1:{port}/?token={}", token()?);
    Ok(0)
}

#[cfg(not(unix))]
pub fn cmd_run(
    _socket: Option<&Path>,
    _port: Option<u16>,
    _hub: Option<(String, String)>,
    _proxy: Option<String>,
) -> Res<i32> {
    Err("yajna node needs unix sockets, which this system does not have".to_string())
}

/// `yajna node run`: serve every registered notebook until stopped.
#[cfg(unix)]
pub fn cmd_run(
    socket: Option<&Path>,
    port: Option<u16>,
    hub: Option<(String, String)>,
    hub_proxy: Option<String>,
) -> Res<i32> {
    let socket = socket
        .map(|s| PathBuf::from(crate::serve::expand(&s.to_string_lossy())))
        .unwrap_or_else(default_socket);
    let (notebooks, served) = crate::serve::registered_notebooks();
    // what git says of each notebook (commits, worktrees at work, the inbox), recomputed in
    // the background, all notebooks at once; requests read the last (D9, ADR-0055)
    let refreshed = served.clone();
    std::thread::spawn(move || loop {
        refresh_git(&refreshed);
        std::thread::sleep(GIT_EVERY);
    });
    let home: yajna_serve::Home = Arc::new(move |part: &str| match part {
        "waiting" => waiting(&served),
        _ => home(&served),
    });
    let node = yajna_serve::NodeConfig {
        socket: socket.clone(),
        port,
        token: token()?,
        home,
        version: env!("CARGO_PKG_VERSION").to_string(),
        hub,
        hub_proxy,
    };
    yajna_serve::run_node(node, notebooks, move |addr| {
        println!("node on {}", socket.display());
        if let Some(a) = addr {
            println!("node on http://{a}/ (yajna node url gives the address with its token)");
        }
    })?;
    Ok(0)
}

/// How often what git says of each notebook is asked again.
const GIT_EVERY: Duration = Duration::from_secs(30);

/// A notebook's part of the home page from its index, kept under the worktree's generation.
static FROM_INDEX: LazyLock<Mutex<HashMap<String, (i64, Value)>>> = LazyLock::new(Default::default);
/// A notebook's part of the home page from git and its inbox's counts, kept until the
/// background refresh replaces them, or the index's generation moves.
static FROM_GIT: LazyLock<Mutex<HashMap<String, (i64, Value)>>> = LazyLock::new(Default::default);

/// What git says of every notebook served, each on its own thread.
fn refresh_git(served: &[(String, PathBuf)]) {
    std::thread::scope(|s| {
        for (ns, path) in served {
            s.spawn(move || {
                let Ok(vault) = Vault::open(path.clone()) else {
                    return;
                };
                let generation = crate::index::Index::open(&vault, false)
                    .map(|ix| ix.generation())
                    .unwrap_or(-1);
                let v = git_part(&vault, ns);
                if let Ok(mut m) = FROM_GIT.lock() {
                    m.insert(ns.clone(), (generation, v));
                }
            });
        }
    });
}

/// A notebook's recent commits, its worktrees with changes and what waits in its inbox.
fn git_part(vault: &Vault, ns: &str) -> Value {
    let mut commits = Vec::new();
    if let Ok(out) = git(
        &vault.root,
        &[
            "log",
            "-n",
            "15",
            "--no-merges",
            "--format=%H%x1f%at%x1f%an%x1f%s",
        ],
    ) {
        for l in out.lines() {
            let f: Vec<&str> = l.split('\u{1f}').collect();
            if let [sha, time, author, subject] = f.as_slice() {
                let mut c = crate::git::commit_json(sha, time, subject);
                c["namespace"] = ns.into();
                c["author"] = (*author).into();
                commits.push(c);
            }
        }
    }
    let waiting = crate::review::inbox::inbox_data(vault).ok().map(|inbox| {
        let count = |g: &str| inbox["reviews"].as_array().map_or(0, |a| a.iter().filter(|r| r["group"] == g).count());
        json!({
            "merge": count("merge"), "sign": count("sign"), "read": count("read"),
            "pages": inbox["pages"].as_array().map_or(0, |a| a.iter().filter(|p| p["needed"] == true).count()),
            "decisions": inbox["decisions"].as_array().map_or(0, Vec::len),
        })
    });
    json!({ "commits": commits, "worktrees": dirty_worktrees(&vault.root, ns), "waiting": waiting })
}

/// A notebook's git part, computed now when none is kept or the index moved since.
fn git_of(vault: &Vault, ns: &str, generation: i64) -> Value {
    if let Some((g, v)) = FROM_GIT.lock().ok().and_then(|m| m.get(ns).cloned()) {
        if g == generation {
            return v;
        }
    }
    let v = git_part(vault, ns);
    if let Ok(mut m) = FROM_GIT.lock() {
        m.insert(ns.to_string(), (generation, v.clone()));
    }
    v
}

/// A notebook's projects with their active phases, its agents' open sessions of the last two
/// weeks and its newest log lines, from its index.
fn index_part(vault: &Vault, ix: &crate::index::Index, ns: &str) -> Value {
    let url = |rest: &str| format!("/n/{ns}/{rest}");
    let mut projects = Vec::new();
    for p in ix.entities("WHERE type = 'project'", &[]) {
        let status = p.status.clone().unwrap_or_default();
        if matches!(status.as_str(), "archived" | "moved") {
            continue;
        }
        let phase = ix
            .entities_window(
                "WHERE type = 'phase' AND project = ?1 AND status = 'active'",
                &[&p.id],
                None,
                1,
            )
            .first()
            .map(|q| {
                let items = crate::phase::progress(&q.body);
                json!({
                    "id": q.id, "title": q.title,
                    "done": items.iter().filter(|i| i.done).count(), "total": items.len(),
                    "url": url(&format!("p/{}", q.id)),
                })
            });
        projects.push(json!({
            "namespace": ns, "id": p.id, "title": p.title, "status": status,
            "phase": phase, "url": url(&format!("p/{}", p.id)),
        }));
    }
    let today = vault.now().date();
    let since = (today - jiff::Span::new().days(14)).to_string();
    let sessions: Vec<Value> = ix
        .entities(
            "WHERE type = 'agent_session' AND (outcome IS NULL OR outcome = 'pending') AND created >= ?1",
            &[&since],
        )
        .iter()
        .map(|p| {
            json!({
                "namespace": ns, "id": p.id, "title": p.title, "author": p.author,
                "started": p.meta.get("started").and_then(Value::as_str).or(p.created.as_deref()),
                "url": url(&format!("p/{}", p.id)),
            })
        })
        .collect();
    let log: Vec<Value> = ix
        .log_window(None, 30)
        .iter()
        .map(|l| json!({ "namespace": ns, "date": l.date, "time": l.time, "author": l.author, "text": l.text }))
        .collect();
    json!({ "projects": projects, "sessions": sessions, "log": log })
}

/// A notebook's index part and generation, computed when the index moved since it was kept.
fn part_of(vault: &Vault, ns: &str) -> Option<(i64, Value)> {
    let ix = crate::index::Index::open(vault, false).ok()?;
    let generation = ix.generation();
    if let Some((g, v)) = FROM_INDEX.lock().ok().and_then(|m| m.get(ns).cloned()) {
        if g == generation {
            return Some((g, v));
        }
    }
    let v = index_part(vault, &ix, ns);
    if let Ok(mut m) = FROM_INDEX.lock() {
        m.insert(ns.to_string(), (generation, v.clone()));
    }
    Some((generation, v))
}

/// The home page's data across the notebooks served: `(namespace, checkout)`; each
/// notebook's part from what is kept for it (D9), its own thread when one must be computed.
pub(crate) fn home(served: &[(String, PathBuf)]) -> Res<Value> {
    let parts: Vec<Option<(String, Value, Value, Value)>> = std::thread::scope(|s| {
        let handles: Vec<_> = served
            .iter()
            .map(|(ns, path)| {
                s.spawn(move || {
                    let vault = Vault::open(path.clone()).ok()?;
                    let shape = json!({ "namespace": ns, "shape": vault.shape(), "url": format!("/n/{ns}/") });
                    let (generation, ix) = part_of(&vault, ns)?;
                    let g = git_of(&vault, ns, generation);
                    Some((ns.clone(), shape, ix, g))
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().ok().flatten())
            .collect()
    });
    let (mut notebooks, mut projects, mut log, mut commits, mut sessions, mut worktrees) = (
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    for (_, shape, ix, g) in parts.into_iter().flatten() {
        notebooks.push(shape);
        let take = |v: &Value, k: &str| v[k].as_array().cloned().unwrap_or_default();
        projects.extend(take(&ix, "projects"));
        sessions.extend(take(&ix, "sessions"));
        log.extend(take(&ix, "log"));
        commits.extend(take(&g, "commits"));
        worktrees.extend(take(&g, "worktrees"));
    }
    // newest first across notebooks
    let key = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    log.sort_by_key(|v| std::cmp::Reverse(format!("{} {}", key(v, "date"), key(v, "time"))));
    log.truncate(30);
    commits.sort_by_key(|v| std::cmp::Reverse(v["time"].as_i64()));
    commits.truncate(15);
    sessions.sort_by_key(|v| std::cmp::Reverse(key(v, "started")));
    projects.sort_by_key(|v| {
        (
            v["status"] != "active",
            v["phase"].is_null(),
            key(v, "namespace"),
            key(v, "id"),
        )
    });
    Ok(json!({
        "notebooks": notebooks, "projects": projects,
        "recent": { "log": log, "commits": commits },
        "agents": { "sessions": sessions, "worktrees": worktrees },
    }))
}

/// What waits for the human in each notebook, counted as the inbox groups it; from what is
/// kept for each notebook (D9).
pub(crate) fn waiting(served: &[(String, PathBuf)]) -> Res<Value> {
    let counts: Vec<Option<Value>> = std::thread::scope(|s| {
        let handles: Vec<_> = served
            .iter()
            .map(|(ns, path)| {
                s.spawn(move || {
                    let vault = Vault::open(path.clone()).ok()?;
                    let generation = crate::index::Index::open(&vault, false).ok()?.generation();
                    Some(git_of(&vault, ns, generation)["waiting"].clone())
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().ok().flatten())
            .collect()
    });
    let mut waiting = Vec::new();
    for ((ns, _), c) in served.iter().zip(counts) {
        let Some(c) = c.filter(|c| c.is_object()) else {
            continue;
        };
        let n = |k: &str| c[k].as_u64().unwrap_or(0);
        if n("merge") + n("sign") + n("read") + n("pages") + n("decisions") > 0 {
            waiting.push(json!({
                "namespace": ns, "merge": n("merge"), "sign": n("sign"), "read": n("read"),
                "pages": n("pages"), "decisions": n("decisions"), "url": format!("/n/{ns}/reviews"),
            }));
        }
    }
    Ok(json!({ "waiting": waiting }))
}

/// Worktrees of the checkout with uncommitted changes: what agents are working on now.
fn dirty_worktrees(root: &Path, ns: &str) -> Vec<Value> {
    let Ok(list) = git(root, &["worktree", "list", "--porcelain"]) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for block in list.split("\n\n") {
        let Some(path) = block.lines().find_map(|l| l.strip_prefix("worktree ")) else {
            continue;
        };
        let branch = block
            .lines()
            .find_map(|l| l.strip_prefix("branch refs/heads/"))
            .unwrap_or("(detached)");
        let changed = git(Path::new(path), &["status", "--porcelain"])
            .map(|s| s.lines().count())
            .unwrap_or(0);
        if changed > 0 {
            out.push(
                json!({ "namespace": ns, "branch": branch, "path": path, "changed": changed }),
            );
        }
    }
    out
}

/// A token from a file: its first line, trimmed.
fn read_secret(path: &Path) -> Res<String> {
    let t = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let t = t.lines().next().unwrap_or("").trim().to_string();
    if t.is_empty() {
        return Err(format!("{}: no token in it", path.display()));
    }
    Ok(t)
}

fn hub_state(given: &Option<PathBuf>) -> PathBuf {
    given
        .clone()
        .unwrap_or_else(|| crate::user::state_dir().join("hub"))
}

/// `yajna hub …` (ADR-0050).
pub fn hub(action: &crate::cli::HubAction) -> Res<i32> {
    use crate::cli::{HubAction, HubTokenAction};
    match action {
        HubAction::Run { listen, state } => {
            let cfg = yajna_serve::hub::HubConfig {
                listen: *listen,
                state: hub_state(state),
                version: env!("CARGO_PKG_VERSION").to_string(),
            };
            yajna_serve::hub::run_hub(cfg, |addr| println!("hub on http://{addr}/"))?;
            Ok(0)
        }
        HubAction::Token {
            action:
                HubTokenAction::New {
                    kind,
                    name,
                    grants,
                    state,
                },
        } => {
            let grants = grants
                .iter()
                .map(|g| yajna_serve::hub::Grant::parse(g))
                .collect::<Result<Vec<_>, _>>()?;
            if kind == "client" && grants.is_empty() {
                return Err(
                    "a client needs at least one --grant <node>:<notebook>:<read|write>"
                        .to_string(),
                );
            }
            if kind == "node" && !grants.is_empty() {
                return Err("a node takes no grants: it answers what the hub sends it".to_string());
            }
            let now = jiff::Zoned::now().strftime("%Y-%m-%d").to_string();
            let (token, r) =
                yajna_serve::hub::issue_token(&hub_state(state), kind, name, grants, &now)?;
            println!("{token}");
            eprintln!(
                "{} {} {} issued; this is the only time the token is shown",
                r.id, r.kind, r.name
            );
            Ok(0)
        }
        HubAction::Token {
            action: HubTokenAction::List { state, json },
        } => {
            let mut rows = Vec::new();
            for r in yajna_serve::hub::read_tokens(&hub_state(state))? {
                let grants: Vec<String> = r
                    .grants
                    .iter()
                    .map(|g| format!("{}:{}:{}", g.node, g.notebook, g.access))
                    .collect();
                let row = serde_json::json!({ "id": r.id, "kind": r.kind, "name": r.name, "grants": grants, "revoked": r.revoked });
                let line = format!(
                    "{}  {:<6} {:<16} {}{}",
                    r.id,
                    r.kind,
                    r.name,
                    grants.join(" "),
                    if r.revoked { "  (revoked)" } else { "" }
                );
                rows.push((row, line));
            }
            crate::out::list(*json, rows, "no tokens yet");
            Ok(0)
        }
        HubAction::Token {
            action: HubTokenAction::Revoke { id, state },
        } => {
            let r = yajna_serve::hub::revoke_token(&hub_state(state), id)?;
            println!("{} {} {}: revoked", r.id, r.kind, r.name);
            Ok(0)
        }
    }
}
