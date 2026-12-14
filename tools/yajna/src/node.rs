//! `yajna node` (ADR-0049): every notebook registered on this machine, always on, on the
//! owner's unix socket and on a loopback port, with a home page across all of them: every
//! project, what waits for the human, recent activity and the agents at work.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{json, Value};

use crate::parallel::git;
use crate::vault::{Res, Vault};

/// The port a node listens on unless told otherwise.
pub const PORT: u16 = 7464;

/// Where the node answers by default: the socket `yajna serve --socket` has used (ADR-0036).
pub fn default_socket() -> PathBuf {
    crate::anywhere::state_dir().join("serve.sock")
}

/// The token writes on the node's port carry: made once, kept for this user only, so the
/// address `yajna node url` prints survives a restart of the service.
fn token() -> Res<String> {
    let path = crate::anywhere::state_dir().join("node.token");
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
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).map_err(|e| e.to_string())?;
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
        NodeAction::Run { socket, port, no_port, hub, hub_token_file, hub_proxy_command } => {
            let hub = match (hub, hub_token_file) {
                (Some(h), Some(f)) => Some((h.clone(), read_secret(f)?)),
                _ => None,
            };
            cmd_run(socket.as_deref(), (!no_port).then_some(*port), hub, hub_proxy_command.clone())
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
pub fn cmd_run(_socket: Option<&Path>, _port: Option<u16>, _hub: Option<(String, String)>, _proxy: Option<String>) -> Res<i32> {
    Err("yajna node needs unix sockets, which this system does not have".to_string())
}

/// `yajna node run`: serve every registered notebook until stopped.
#[cfg(unix)]
pub fn cmd_run(socket: Option<&Path>, port: Option<u16>, hub: Option<(String, String)>, hub_proxy: Option<String>) -> Res<i32> {
    let socket = socket
        .map(|s| PathBuf::from(crate::serve::expand(&s.to_string_lossy())))
        .unwrap_or_else(default_socket);
    let (notebooks, served) = crate::serve::registered_notebooks();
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

/// The home page's data across the notebooks served: `(namespace, checkout)`.
pub(crate) fn home(served: &[(String, PathBuf)]) -> Res<Value> {
    let mut notebooks = Vec::new();
    let mut projects = Vec::new();
    let mut log = Vec::new();
    let mut commits = Vec::new();
    let mut sessions = Vec::new();
    let mut worktrees = Vec::new();
    for (ns, path) in served {
        let Ok(vault) = Vault::open(path.clone()) else { continue };
        let today = vault.now().date();
        let url = |rest: &str| format!("/n/{ns}/{rest}");
        notebooks.push(json!({ "namespace": ns, "shape": vault.shape(), "url": url("") }));
        let pages = vault.pages().unwrap_or_default();
        for p in pages.iter().filter(|p| p.field("type") == Some("project")) {
            let Some(id) = p.id() else { continue };
            let status = p.field("status").unwrap_or("");
            if matches!(status, "archived" | "moved") {
                continue;
            }
            let phase = pages
                .iter()
                .filter(|q| q.field("type") == Some("phase") && q.field("project") == Some(id))
                .find(|q| q.field("status") == Some("active"))
                .map(|q| {
                    let items = crate::review::progress(&q.body);
                    json!({
                        "id": q.id(), "title": q.field("title"),
                        "done": items.iter().filter(|i| i.done).count(), "total": items.len(),
                        "url": url(&format!("p/{}", q.id().unwrap_or(""))),
                    })
                });
            projects.push(json!({
                "notebook": ns, "id": id, "title": p.field("title"), "status": status,
                "phase": phase, "url": url(&format!("p/{id}")),
            }));
        }
        log.extend(log_lines(&vault, ns, 30));
        if let Ok(out) = git(&vault.root, &["log", "-n", "15", "--no-merges", "--date=iso-strict", "--format=%H%x1f%ad%x1f%an%x1f%s"]) {
            for l in out.lines() {
                let f: Vec<&str> = l.split('\u{1f}').collect();
                if let [sha, date, author, subject] = f.as_slice() {
                    commits.push(json!({ "notebook": ns, "commit": sha, "date": date, "author": author, "subject": subject }));
                }
            }
        }
        // agents at work: sessions not finished, started in the last two weeks
        for p in pages.iter().filter(|p| p.field("type") == Some("agent_session")) {
            let open = matches!(p.field("outcome"), None | Some("pending"));
            let recent = p
                .field("created")
                .and_then(|d| d.parse::<jiff::civil::Date>().ok())
                .is_some_and(|d| (today - d).get_days() <= 14);
            if open && recent {
                sessions.push(json!({
                    "notebook": ns, "id": p.id(), "title": p.field("title"), "author": p.field("author"),
                    "started": p.field("started").or(p.field("created")), "url": url(&format!("p/{}", p.id().unwrap_or(""))),
                }));
            }
        }
        worktrees.extend(dirty_worktrees(&vault.root, ns));
    }
    // newest first across notebooks
    let key = |v: &Value, k: &str| v[k].as_str().unwrap_or("").to_string();
    log.sort_by_key(|v| std::cmp::Reverse(format!("{} {}", key(v, "date"), key(v, "time"))));
    log.truncate(30);
    commits.sort_by_key(|v| std::cmp::Reverse(key(v, "date")));
    commits.truncate(15);
    sessions.sort_by_key(|v| std::cmp::Reverse(key(v, "started")));
    projects.sort_by_key(|v| (v["status"] != "active", v["phase"].is_null(), key(v, "notebook"), key(v, "id")));
    Ok(json!({
        "notebooks": notebooks, "projects": projects,
        "recent": { "log": log, "commits": commits },
        "agents": { "sessions": sessions, "worktrees": worktrees },
    }))
}

/// What waits for the human in each notebook, counted as the inbox groups it.
pub(crate) fn waiting(served: &[(String, PathBuf)]) -> Res<Value> {
    let mut waiting = Vec::new();
    for (ns, path) in served {
        let Ok(vault) = Vault::open(path.clone()) else { continue };
        let url = |rest: &str| format!("/n/{ns}/{rest}");
        // what waits, counted as the inbox groups it
        if let Ok(inbox) = crate::review::inbox_data(&vault) {
            let count = |g: &str| {
                inbox["reviews"].as_array().map_or(0, |a| a.iter().filter(|r| r["group"] == g).count())
            };
            let pages_needed = inbox["pages"].as_array().map_or(0, |a| a.iter().filter(|p| p["needed"] == true).count());
            let decisions = inbox["decisions"].as_array().map_or(0, Vec::len);
            let (merge, sign, read) = (count("merge"), count("sign"), count("read"));
            if merge + sign + read + pages_needed + decisions > 0 {
                waiting.push(json!({
                    "notebook": ns, "merge": merge, "sign": sign, "read": read,
                    "pages": pages_needed, "decisions": decisions, "url": url("reviews"),
                }));
            }
        }
    }
    Ok(json!({ "waiting": waiting }))
}

/// The newest log lines of a notebook: `- HH:MM text` in `notes/log/<year>/<date>.<author>.md`.
fn log_lines(vault: &Vault, ns: &str, keep: usize) -> Vec<Value> {
    let mut files: Vec<PathBuf> = fs::read_dir(vault.notes.join("log"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|y| fs::read_dir(y.path()).ok())
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    // file names start with the date: the newest days first
    files.sort_by_key(|p| std::cmp::Reverse(p.file_name().map(|n| n.to_os_string())));
    let mut out = Vec::new();
    for f in files {
        // `<date>.md` is the notebook's owner's, `<date>.<author>.md` anyone else's; the
        // frontmatter says whose it is either way
        let name = f.file_stem().unwrap_or_default().to_string_lossy().to_string();
        let date = name.split('.').next().unwrap_or("").to_string();
        let Ok(text) = fs::read_to_string(&f) else { continue };
        let author = text
            .lines()
            .take_while(|l| !l.is_empty())
            .find_map(|l| l.strip_prefix("author:"))
            .map(|a| a.trim().to_string())
            .or_else(|| name.split_once('.').map(|(_, a)| a.to_string()))
            .unwrap_or_else(|| vault.author.clone());
        for l in text.lines() {
            let Some(rest) = l.strip_prefix("- ") else { continue };
            let Some((time, said)) = rest.split_once(' ') else { continue };
            if time.len() == 5 && time.as_bytes()[2] == b':' {
                out.push(json!({ "notebook": ns, "date": date, "time": time, "author": author, "text": said }));
            }
        }
        if out.len() >= keep * 3 {
            break;
        }
    }
    out
}

/// Worktrees of the checkout with uncommitted changes: what agents are working on now.
fn dirty_worktrees(root: &Path, ns: &str) -> Vec<Value> {
    let Ok(list) = git(root, &["worktree", "list", "--porcelain"]) else { return Vec::new() };
    let mut out = Vec::new();
    for block in list.split("\n\n") {
        let Some(path) = block.lines().find_map(|l| l.strip_prefix("worktree ")) else { continue };
        let branch = block.lines().find_map(|l| l.strip_prefix("branch refs/heads/")).unwrap_or("(detached)");
        let changed = git(Path::new(path), &["status", "--porcelain"]).map(|s| s.lines().count()).unwrap_or(0);
        if changed > 0 {
            out.push(json!({ "notebook": ns, "branch": branch, "path": path, "changed": changed }));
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

/// `yajna hub run` (ADR-0049, the prototype of EXP-20261214-g3c206).
pub fn hub(action: &crate::cli::HubAction) -> Res<i32> {
    let crate::cli::HubAction::Run { listen, node_tokens, client_tokens } = action;
    let text = |p: &Path| fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()));
    let mut nodes = std::collections::HashMap::new();
    for l in text(node_tokens)?.lines().filter(|l| !l.trim().is_empty() && !l.starts_with('#')) {
        let Some((name, token)) = l.trim().split_once(char::is_whitespace) else {
            return Err(format!("{}: `<name> <token>` per line", node_tokens.display()));
        };
        nodes.insert(token.trim().to_string(), name.to_string());
    }
    let clients: Vec<String> = text(client_tokens)?
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(str::to_string)
        .collect();
    let cfg = yajna_serve::hub::HubConfig { listen: *listen, nodes, clients };
    yajna_serve::hub::run_hub(cfg, |addr| println!("hub on http://{addr}/"))?;
    Ok(0)
}
