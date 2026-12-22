//! The hub and a node's link to it (ADR-0049, ADR-0050).
//!
//! A node dials the hub and holds one HTTP/2 connection: `GET /node/link` streams the hub's
//! `open` messages to it, one JSON line each. A client's request to `/m/<node>/<rest>` is
//! sent down that node's link with its head and any body (saarthi's pattern, its ADR-0052
//! and ADR-0057: a request with no body costs one round trip between hub and node,
//! EXP-20261214-g3c206); the node answers it on a new request on the same connection,
//! `POST /node/answer/<id>`, whose body is the answer's, streamed through to the client as
//! it comes, at most a window of it in flight. The network between them is sandhi's: the
//! hub listens on loopback where sandhi forwards its port.
//!
//! Who is who (ADR-0050): every node and every client device has a token of its own, kept by
//! the hub only as its SHA-256 in `tokens.json` in the hub's state directory, and revoked
//! there. A node is the name its token was issued to, never what it says. A client's token
//! carries grants, `(node, notebook, read | write)`: the hub checks each request against
//! them, and filters what a node says across its notebooks (its home page, its list of
//! notebooks) down to the ones granted. The node trusts what reaches it over its link.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::{Path as FsPath, PathBuf};
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::{Duration, SystemTime};

use axum::body::{Body, Bytes};
use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::Router;
use http_body_util::BodyExt;
use sha2::{Digest, Sha256};
use tokio::sync::{mpsc, oneshot};

/// Where the hub listens and keeps its tokens.
pub struct HubConfig {
    pub listen: SocketAddr,
    /// the hub's state directory: `tokens.json`
    pub state: PathBuf,
    pub version: String,
}

/// How much of one answer may be in flight between a node and the hub (ADR-0050): a small
/// request on the same path waits behind at most this much, about 0.25 s at the 1 MB/s of
/// the relayed paths EXP-20261214-g3c206 measured.
pub const ANSWER_WINDOW: u32 = 256 << 10;

// --- tokens ------------------------------------------------------------------------------

/// A grant: a client may read, or read and write, a notebook (`*`: every one) of a node
/// (`*`: every node).
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug, PartialEq)]
pub struct Grant {
    pub node: String,
    pub notebook: String,
    pub access: String,
}

impl Grant {
    /// `<node>:<notebook>:<read|write>`
    pub fn parse(s: &str) -> Result<Grant, String> {
        let parts: Vec<&str> = s.split(':').collect();
        match parts.as_slice() {
            [node, notebook, access]
                if !node.is_empty()
                    && !notebook.is_empty()
                    && matches!(*access, "read" | "write") =>
            {
                Ok(Grant {
                    node: node.to_string(),
                    notebook: notebook.to_string(),
                    access: access.to_string(),
                })
            }
            _ => Err(format!(
                "{s}: a grant is <node>:<notebook>:<read|write>, `*` for every node or notebook"
            )),
        }
    }
    fn covers(&self, node: &str, notebook: Option<&str>, write: bool) -> bool {
        (self.node == "*" || self.node == node)
            && notebook.is_none_or(|n| self.notebook == "*" || self.notebook == n)
            && (!write || self.access == "write")
    }
}

/// A token the hub issued, kept as its SHA-256.
#[derive(serde::Serialize, serde::Deserialize, Clone, Debug)]
pub struct TokenRecord {
    /// short, for listing and revoking: the first 8 characters of the hash
    pub id: String,
    /// `node` or `client`
    pub kind: String,
    /// the node's name, or the client device's
    pub name: String,
    pub sha256: String,
    #[serde(default)]
    pub grants: Vec<Grant>,
    pub created: String,
    #[serde(default)]
    pub revoked: bool,
}

fn sha256_hex(s: &str) -> String {
    Sha256::digest(s.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn tokens_file(state: &FsPath) -> PathBuf {
    state.join("tokens.json")
}

/// Every token record of a hub's state directory.
pub fn read_tokens(state: &FsPath) -> Result<Vec<TokenRecord>, String> {
    let path = tokens_file(state);
    match std::fs::read_to_string(&path) {
        Ok(t) => serde_json::from_str(&t).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

fn write_tokens(state: &FsPath, records: &[TokenRecord]) -> Result<(), String> {
    std::fs::create_dir_all(state).map_err(|e| format!("{}: {e}", state.display()))?;
    let path = tokens_file(state);
    let tmp = path.with_extension("json.tmp");
    let text = serde_json::to_string_pretty(records).map_err(|e| e.to_string())? + "\n";
    std::fs::write(&tmp, text).map_err(|e| format!("{}: {e}", tmp.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600))
            .map_err(|e| e.to_string())?;
    }
    std::fs::rename(&tmp, &path).map_err(|e| format!("{}: {e}", path.display()))
}

/// Issue a token (ADR-0050, as saarthi's ADR-0082): `yn_` for a node, `yc_` for a client, 32
/// random bytes; only its hash is kept, so it is shown this once.
pub fn issue_token(
    state: &FsPath,
    kind: &str,
    name: &str,
    grants: Vec<Grant>,
    created: &str,
) -> Result<(String, TokenRecord), String> {
    let prefix = match kind {
        "node" => "yn_",
        "client" => "yc_",
        _ => return Err(format!("{kind}: a token is for a node or a client")),
    };
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    {
        return Err(format!("{name:?}: a name of letters, digits, - _ and ."));
    }
    let mut records = read_tokens(state)?;
    if kind == "node"
        && records
            .iter()
            .any(|r| r.kind == "node" && r.name == name && !r.revoked)
    {
        return Err(format!("{name} has a node token already; revoke it first"));
    }
    let mut bytes = [0u8; 32];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut bytes))
        .map_err(|e| format!("/dev/urandom: {e}"))?;
    let token = format!(
        "{prefix}{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    );
    let sha256 = sha256_hex(&token);
    let record = TokenRecord {
        id: sha256[..8].to_string(),
        kind: kind.to_string(),
        name: name.to_string(),
        sha256,
        grants,
        created: created.to_string(),
        revoked: false,
    };
    records.push(record.clone());
    write_tokens(state, &records)?;
    Ok((token, record))
}

/// Revoke a token by its id; its node's link and its client's requests end at once.
pub fn revoke_token(state: &FsPath, id: &str) -> Result<TokenRecord, String> {
    let mut records = read_tokens(state)?;
    let Some(r) = records.iter_mut().find(|r| r.id == id) else {
        return Err(format!("{id}: no such token"));
    };
    r.revoked = true;
    let out = r.clone();
    write_tokens(state, &records)?;
    Ok(out)
}

/// The hub's tokens, read again whenever `tokens.json` changes, so an issue or a revocation
/// from the CLI takes effect without a restart.
struct Tokens {
    state: PathBuf,
    cache: Mutex<(Option<SystemTime>, Vec<TokenRecord>)>,
}

impl Tokens {
    fn current(&self) -> Vec<TokenRecord> {
        let mtime = std::fs::metadata(tokens_file(&self.state))
            .and_then(|m| m.modified())
            .ok();
        let mut c = self.cache.lock().unwrap();
        if c.0 != mtime || mtime.is_none() {
            match read_tokens(&self.state) {
                Ok(r) => *c = (mtime, r),
                Err(e) => eprintln!("hub: {e}"),
            }
        }
        c.1.clone()
    }
    fn find(&self, token: &str, kind: &str) -> Option<TokenRecord> {
        if token.is_empty() {
            return None;
        }
        let h = sha256_hex(token);
        self.current()
            .into_iter()
            .find(|r| r.kind == kind && !r.revoked && same(&r.sha256, &h))
    }
}

// --- the hub ----------------------------------------------------------------------------

/// A request sent down a node's link.
#[derive(serde::Serialize, serde::Deserialize)]
struct Open {
    id: u64,
    method: String,
    /// the path and query under the node, `/n/manthan/api/log?skip=0`
    path: String,
    headers: Vec<(String, String)>,
    /// a request's body, as text; none for a GET
    body: Option<String>,
}

/// A node's answer, its body still streaming.
struct Answer {
    status: u16,
    headers: Vec<(String, String)>,
    body: Body,
}

#[derive(Clone)]
struct Hub {
    tokens: Arc<Tokens>,
    version: Arc<String>,
    links: Arc<Mutex<HashMap<String, mpsc::Sender<Bytes>>>>,
    waiting: Arc<Mutex<HashMap<u64, oneshot::Sender<Answer>>>>,
    next: Arc<AtomicU64>,
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

fn bearer(headers: &HeaderMap) -> &str {
    headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("")
}

fn json_error(status: StatusCode, msg: &str) -> Response {
    (status, axum::Json(serde_json::json!({ "error": msg }))).into_response()
}

/// Headers that belong to one hop, never passed on.
const HOP: &[&str] = &[
    "connection",
    "keep-alive",
    "proxy-connection",
    "transfer-encoding",
    "upgrade",
    "te",
    "trailer",
    "host",
    "content-length",
];

/// Run the hub until the process is killed. HTTP/1.1 and HTTP/2 on one port; an answer's
/// stream from a node gets `ANSWER_WINDOW`.
pub fn run_hub(cfg: HubConfig, ready: impl FnOnce(SocketAddr)) -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_io()
        .enable_time()
        .build()
        .map_err(|e| format!("runtime: {e}"))?;
    rt.block_on(async {
        let listener = tokio::net::TcpListener::bind(cfg.listen)
            .await
            .map_err(|e| format!("bind {}: {e}", cfg.listen))?;
        ready(listener.local_addr().map_err(|e| e.to_string())?);
        let hub = Hub {
            tokens: Arc::new(Tokens {
                state: cfg.state,
                cache: Mutex::new((None, Vec::new())),
            }),
            version: Arc::new(cfg.version),
            links: Arc::default(),
            waiting: Arc::default(),
            next: Arc::new(AtomicU64::new(1)),
        };
        let app = Router::new()
            .route("/", get(root))
            .route("/assets/{*asset}", get(crate::assets::web_asset))
            .route("/api/info", get(info))
            .route("/node/link", get(link))
            .route("/node/answer/{id}", post(answer))
            .route("/api/hub/nodes", get(nodes))
            .route("/m/{node}", any(relay_root))
            .route("/m/{node}/", any(relay_root))
            .route("/m/{node}/{*rest}", any(relay))
            .with_state(hub);
        let mut builder =
            hyper_util::server::conn::auto::Builder::new(hyper_util::rt::TokioExecutor::new());
        builder
            .http2()
            .initial_stream_window_size(ANSWER_WINDOW)
            .initial_connection_window_size(4 * ANSWER_WINDOW)
            .keep_alive_interval(Duration::from_secs(15))
            .keep_alive_timeout(Duration::from_secs(10))
            .timer(hyper_util::rt::TokioTimer::new());
        let builder = Arc::new(builder);
        loop {
            let (stream, _) = match listener.accept().await {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("hub: accept: {e}");
                    continue;
                }
            };
            let _ = stream.set_nodelay(true);
            let service = hyper_util::service::TowerToHyperService::new(app.clone());
            let builder = builder.clone();
            tokio::spawn(async move {
                let _ = builder
                    .serve_connection(hyper_util::rt::TokioIo::new(stream), service)
                    .await;
            });
        }
    })
}

/// `GET /`: the app; `?token=` with a client's token sets the hub's cookie, as `yajna node
/// url`'s address does on a node's port.
async fn root(State(hub): State<Hub>, req: Request) -> Response {
    let token = req
        .uri()
        .query()
        .unwrap_or("")
        .split('&')
        .find_map(|kv| kv.strip_prefix("token="))
        .unwrap_or("")
        .to_string();
    let mut res = crate::assets::web_index().await;
    if hub.tokens.find(&token, "client").is_some() {
        if let Ok(v) = HeaderValue::from_str(&format!(
            "{HUB_COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict"
        )) {
            res.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    res
}

/// `GET /api/info`: a hub, for the app; who asks with a client token sees its name.
async fn info(State(hub): State<Hub>, headers: HeaderMap) -> Response {
    let client = client_of(&hub, &headers, "");
    axum::Json(serde_json::json!({
        "hub": true,
        "version": *hub.version,
        "client": client.map(|c| c.name),
        "notebook": "hub",
        "review": false,
    }))
    .into_response()
}

/// The node a request's bearer token was issued to.
fn node_of(hub: &Hub, headers: &HeaderMap) -> Option<String> {
    hub.tokens.find(bearer(headers), "node").map(|r| r.name)
}

/// `GET /node/link`: the node's open messages, a JSON line each, and a ping line every 15 s
/// so a dead link is found by both ends; a link whose token is revoked ends at the next.
async fn link(State(hub): State<Hub>, headers: HeaderMap) -> Response {
    let token = bearer(&headers).to_string();
    let Some(name) = node_of(&hub, &headers) else {
        return json_error(StatusCode::UNAUTHORIZED, "not a node of this hub");
    };
    let (tx, rx) = mpsc::channel::<Bytes>(256);
    // a node that dials again replaces its old link
    hub.links.lock().unwrap().insert(name.clone(), tx.clone());
    eprintln!("hub: {name} linked");
    let (links, tokens) = (hub.links.clone(), hub.tokens.clone());
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(15)).await;
            let valid = tokens.find(&token, "node").is_some_and(|r| r.name == name);
            if !valid
                || tx
                    .send(Bytes::from_static(b"{\"ping\":1}\n"))
                    .await
                    .is_err()
            {
                let mut l = links.lock().unwrap();
                if l.get(&name).is_some_and(|t| t.same_channel(&tx)) {
                    l.remove(&name);
                    eprintln!(
                        "hub: {name} gone{}",
                        if valid { "" } else { ", its token revoked" }
                    );
                }
                return;
            }
        }
    });
    let stream = tokio_stream::wrappers::ReceiverStream::new(rx);
    let body = Body::from_stream(tokio_stream::StreamExt::map(
        stream,
        Ok::<_, std::convert::Infallible>,
    ));
    Response::builder()
        .header(header::CONTENT_TYPE, "application/x-ndjson")
        .body(body)
        .unwrap()
}

/// A body that says when it has been read to its end or dropped, so the node's answer is
/// held open until the client has all of it.
struct Watched {
    inner: Body,
    done: Option<oneshot::Sender<()>>,
}

impl http_body::Body for Watched {
    type Data = Bytes;
    type Error = axum::Error;
    fn poll_frame(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<http_body::Frame<Bytes>, axum::Error>>> {
        let p = Pin::new(&mut self.inner).poll_frame(cx);
        if let Poll::Ready(None) = p {
            if let Some(d) = self.done.take() {
                let _ = d.send(());
            }
        }
        p
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        if let Some(d) = self.done.take() {
            let _ = d.send(());
        }
    }
}

/// `POST /node/answer/<id>`: the node's answer to an open message; its status and headers in
/// `x-yajna-status` and `x-yajna-headers`, its body the request's.
async fn answer(State(hub): State<Hub>, Path(id): Path<u64>, req: Request) -> Response {
    if node_of(&hub, req.headers()).is_none() {
        return json_error(StatusCode::UNAUTHORIZED, "not a node of this hub");
    }
    let Some(waiter) = hub.waiting.lock().unwrap().remove(&id) else {
        return json_error(StatusCode::GONE, "nobody waits for this answer any more");
    };
    let status = req
        .headers()
        .get("x-yajna-status")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .unwrap_or(502);
    let headers: Vec<(String, String)> = req
        .headers()
        .get("x-yajna-headers")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| serde_json::from_str(v).ok())
        .unwrap_or_default();
    let (done_tx, done_rx) = oneshot::channel();
    let body = Body::new(Watched {
        inner: req.into_body(),
        done: Some(done_tx),
    });
    if waiter
        .send(Answer {
            status,
            headers,
            body,
        })
        .is_err()
    {
        return json_error(StatusCode::GONE, "the client went away");
    }
    let _ = done_rx.await;
    StatusCode::NO_CONTENT.into_response()
}

/// `GET /api/hub/nodes`: the linked nodes this client has a grant on, and its grants.
async fn nodes(State(hub): State<Hub>, headers: HeaderMap) -> Response {
    let Some(client) = client_of(&hub, &headers, "") else {
        return json_error(StatusCode::UNAUTHORIZED, "this hub needs a client token");
    };
    let mut names: Vec<String> = hub
        .links
        .lock()
        .unwrap()
        .keys()
        .filter(|n| client.grants.iter().any(|g| g.covers(n, None, false)))
        .cloned()
        .collect();
    names.sort();
    axum::Json(
        serde_json::json!({ "nodes": names, "client": client.name, "grants": client.grants }),
    )
    .into_response()
}

const HUB_COOKIE: &str = "yajna_hub";

/// The client a request comes from: its bearer token, the hub's cookie, or `?token=`.
fn client_of(hub: &Hub, headers: &HeaderMap, query_token: &str) -> Option<TokenRecord> {
    let cookie = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| {
            c.trim()
                .strip_prefix(HUB_COOKIE)
                .and_then(|r| r.strip_prefix('='))
        })
        .unwrap_or("");
    // the app sends the token it was opened with as `x-yajna-token`
    let app = headers
        .get("x-yajna-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    [bearer(headers), cookie, query_token, app]
        .into_iter()
        .find_map(|t| hub.tokens.find(t, "client"))
}

/// What a client may do with a request under a node.
#[derive(Debug, PartialEq)]
enum Decision {
    Allow,
    /// allowed, and the answer's JSON keeps only what these notebooks own (`None`: all)
    Filter(Option<Vec<String>>),
    Deny,
}

/// Node-level answers that span the node's notebooks: filtered by the client's grants.
const SPANNING: &[&str] = &["api/home", "api/home/waiting", "api/notebooks"];

fn decide(client: &TokenRecord, node: &str, rest: &str, method: &Method) -> Decision {
    let write = !matches!(*method, Method::GET | Method::HEAD);
    let grants = &client.grants;
    // a notebook's own pages and API: `n/<namespace>/…`
    if let Some(after) = rest.strip_prefix("n/") {
        let ns = after.split('/').next().unwrap_or("");
        return if grants.iter().any(|g| g.covers(node, Some(ns), write)) {
            Decision::Allow
        } else {
            Decision::Deny
        };
    }
    if !grants.iter().any(|g| g.covers(node, None, false)) {
        return Decision::Deny;
    }
    if write {
        // a write outside one notebook needs every notebook
        return if grants
            .iter()
            .any(|g| g.covers(node, Some("*"), true) && g.notebook == "*")
        {
            Decision::Allow
        } else {
            Decision::Deny
        };
    }
    if SPANNING.contains(&rest.trim_end_matches('/')) {
        if grants
            .iter()
            .any(|g| g.covers(node, None, false) && g.notebook == "*")
        {
            return Decision::Filter(None);
        }
        let mut keep: Vec<String> = grants
            .iter()
            .filter(|g| g.covers(node, None, false))
            .map(|g| g.notebook.clone())
            .collect();
        keep.sort();
        keep.dedup();
        return Decision::Filter(Some(keep));
    }
    // the app itself, the node's info and its test streams
    Decision::Allow
}

/// Keep, in every array of objects, only those whose `notebook` (or `namespace`) is kept.
fn filter_json(v: &mut serde_json::Value, keep: Option<&[String]>) {
    match v {
        serde_json::Value::Array(items) => {
            if let Some(keep) = keep {
                items.retain(|it| {
                    let owner = it
                        .get("notebook")
                        .or_else(|| it.get("namespace"))
                        .and_then(|n| n.as_str());
                    owner.is_none_or(|o| keep.iter().any(|k| k == o))
                });
            }
            for it in items {
                filter_json(it, keep);
            }
        }
        serde_json::Value::Object(map) => {
            for (_, it) in map.iter_mut() {
                filter_json(it, keep);
            }
        }
        _ => {}
    }
}

async fn relay_root(State(hub): State<Hub>, Path(node): Path<String>, req: Request) -> Response {
    forward(hub, node, String::new(), req).await
}

async fn relay(
    State(hub): State<Hub>,
    Path((node, rest)): Path<(String, String)>,
    req: Request,
) -> Response {
    forward(hub, node, rest, req).await
}

/// A client's request to a node: checked against its grants, its head and body down the
/// link, the answer back as it streams (filtered, for an answer spanning notebooks).
async fn forward(hub: Hub, node: String, rest: String, req: Request) -> Response {
    let query = req.uri().query().unwrap_or("").to_string();
    let query_token = query
        .split('&')
        .find_map(|kv| kv.strip_prefix("token="))
        .unwrap_or("")
        .to_string();
    let Some(client) = client_of(&hub, req.headers(), &query_token) else {
        return json_error(StatusCode::UNAUTHORIZED, "this hub needs a client token");
    };
    let decision = decide(&client, &node, &rest, req.method());
    if decision == Decision::Deny {
        return json_error(
            StatusCode::FORBIDDEN,
            &format!("{} has no grant for this on {node}", client.name),
        );
    }
    // a write must come from the app the hub serves, as on a node's port
    if !matches!(*req.method(), Method::GET | Method::HEAD) {
        let host = req
            .headers()
            .get(header::HOST)
            .and_then(|h| h.to_str().ok());
        let origin = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|h| h.to_str().ok());
        let from_app = matches!((host, origin), (Some(h), Some(o)) if o == format!("http://{h}") || o == format!("https://{h}"));
        if !from_app && bearer(req.headers()).is_empty() {
            return json_error(
                StatusCode::FORBIDDEN,
                "a write must come from the app this hub serves",
            );
        }
    }
    let Some(tx) = hub.links.lock().unwrap().get(&node).cloned() else {
        return json_error(
            StatusCode::BAD_GATEWAY,
            &format!("{node} is not linked to this hub"),
        );
    };
    let id = hub.next.fetch_add(1, Ordering::Relaxed);
    let method = req.method().to_string();
    // the token stays with the hub
    let query_kept: String = query
        .split('&')
        .filter(|kv| !kv.starts_with("token=") && !kv.is_empty())
        .collect::<Vec<_>>()
        .join("&");
    let path = if query_kept.is_empty() {
        format!("/{rest}")
    } else {
        format!("/{rest}?{query_kept}")
    };
    let headers: Vec<(String, String)> = req
        .headers()
        .iter()
        .filter(|(k, _)| {
            !HOP.contains(&k.as_str()) && k.as_str() != "authorization" && k.as_str() != "cookie"
        })
        .filter_map(|(k, v)| Some((k.to_string(), v.to_str().ok()?.to_string())))
        .collect();
    let bytes = match req.into_body().collect().await {
        Ok(b) => b.to_bytes(),
        Err(e) => return json_error(StatusCode::BAD_REQUEST, &e.to_string()),
    };
    let body = if bytes.is_empty() {
        None
    } else {
        match String::from_utf8(bytes.to_vec()) {
            Ok(s) => Some(s),
            Err(_) => {
                return json_error(
                    StatusCode::BAD_REQUEST,
                    "the hub relays text bodies only, so far",
                )
            }
        }
    };
    let (atx, arx) = oneshot::channel();
    hub.waiting.lock().unwrap().insert(id, atx);
    let mut line = serde_json::to_vec(&Open {
        id,
        method,
        path,
        headers,
        body,
    })
    .unwrap_or_default();
    line.push(b'\n');
    if tx.send(Bytes::from(line)).await.is_err() {
        hub.waiting.lock().unwrap().remove(&id);
        return json_error(StatusCode::BAD_GATEWAY, &format!("{node}'s link is gone"));
    }
    let answer = match tokio::time::timeout(Duration::from_secs(30), arx).await {
        Ok(Ok(a)) => a,
        _ => {
            hub.waiting.lock().unwrap().remove(&id);
            return json_error(
                StatusCode::GATEWAY_TIMEOUT,
                &format!("{node} did not answer"),
            );
        }
    };
    let body = match decision {
        Decision::Filter(keep) => {
            let Ok(all) = answer.body.collect().await.map(|b| b.to_bytes()) else {
                return json_error(
                    StatusCode::BAD_GATEWAY,
                    &format!("{node}'s answer broke off"),
                );
            };
            match serde_json::from_slice::<serde_json::Value>(&all) {
                Ok(mut v) => {
                    filter_json(&mut v, keep.as_deref());
                    Body::from(v.to_string())
                }
                Err(_) => Body::from(all),
            }
        }
        _ => answer.body,
    };
    let mut res = Response::new(body);
    *res.status_mut() = StatusCode::from_u16(answer.status).unwrap_or(StatusCode::BAD_GATEWAY);
    for (k, v) in answer.headers {
        if let (Ok(k), Ok(v)) = (HeaderName::try_from(k), HeaderValue::from_str(&v)) {
            if !HOP.contains(&k.as_str()) {
                res.headers_mut().append(k, v);
            }
        }
    }
    if !query_token.is_empty() {
        if let Ok(v) = HeaderValue::from_str(&format!(
            "{HUB_COOKIE}={query_token}; Path=/; HttpOnly; SameSite=Strict"
        )) {
            res.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    res
}

/// A node's side: dial the hub, hold the link, answer each open message from `router` (the
/// node's own, as on its socket: the hub decides who may ask). Dials again after a failure,
/// waiting 1 s, doubling to 30 s while dialling fails, and back to 1 s once a link was
/// made: a hub restarted every few seconds must not push the wait to its cap
/// (RUN-20261214-mqpdce).
pub async fn hold_link(hub: String, token: String, proxy: Option<String>, router: Router) {
    let mut wait = Duration::from_secs(1);
    loop {
        let mut linked = false;
        match link_once(&hub, &token, proxy.as_deref(), router.clone(), &mut linked).await {
            Ok(()) => eprintln!("node: the link to {hub} ended"),
            Err(e) => eprintln!("node: the link to {hub}: {e}"),
        }
        if linked {
            wait = Duration::from_secs(1);
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(Duration::from_secs(30));
    }
}

/// The connection to the hub: TCP, or a command's stdin and stdout (`proxy`, with `%h` and
/// `%p` for the hub's host and port, as ssh's ProxyCommand), for a machine where the hub's
/// name only resolves through a program, as `sandhi connect %h %p` on a spark without
/// sandhi's TUN.
async fn dial(authority: &str, proxy: Option<&str>) -> Result<Box<dyn Io>, String> {
    let Some(cmd) = proxy else {
        let tcp = tokio::net::TcpStream::connect(authority)
            .await
            .map_err(|e| format!("dial {authority}: {e}"))?;
        let _ = tcp.set_nodelay(true);
        return Ok(Box::new(tcp));
    };
    let (host, port) = authority
        .rsplit_once(':')
        .ok_or_else(|| format!("{authority}: no port"))?;
    let line = cmd.replace("%h", host).replace("%p", port);
    let mut child = tokio::process::Command::new("sh")
        .args(["-c", &line])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("{line}: {e}"))?;
    let (out, inp) = (
        child.stdout.take().ok_or("no stdout")?,
        child.stdin.take().ok_or("no stdin")?,
    );
    Ok(Box::new(Proxied {
        io: tokio::io::join(out, inp),
        _child: child,
    }))
}

trait Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin {}
impl<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin> Io for T {}

/// A proxy command's pipes as one stream, the command killed with it.
struct Proxied {
    io: tokio::io::Join<tokio::process::ChildStdout, tokio::process::ChildStdin>,
    _child: tokio::process::Child,
}

impl tokio::io::AsyncRead for Proxied {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.io).poll_read(cx, buf)
    }
}

impl tokio::io::AsyncWrite for Proxied {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.io).poll_write(cx, buf)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.io).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.io).poll_shutdown(cx)
    }
}

async fn link_once(
    hub: &str,
    token: &str,
    proxy: Option<&str>,
    router: Router,
    linked: &mut bool,
) -> Result<(), String> {
    let authority = hub
        .trim_start_matches("http://")
        .trim_end_matches('/')
        .to_string();
    let io = dial(&authority, proxy).await?;
    let (send, conn) =
        hyper::client::conn::http2::Builder::new(hyper_util::rt::TokioExecutor::new())
            .timer(hyper_util::rt::TokioTimer::new())
            .keep_alive_interval(Duration::from_secs(15))
            .keep_alive_timeout(Duration::from_secs(10))
            .keep_alive_while_idle(true)
            .handshake::<_, Body>(hyper_util::rt::TokioIo::new(io))
            .await
            .map_err(|e| format!("http/2 with {authority}: {e}"))?;
    tokio::spawn(async move {
        if let Err(e) = conn.await {
            eprintln!("node: the connection to the hub: {e}");
        }
    });
    let mut send = send;
    let req = axum::http::Request::get(format!("http://{authority}/node/link"))
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .map_err(|e| e.to_string())?;
    let res = send
        .send_request(req)
        .await
        .map_err(|e| format!("link: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("the hub refused the link: {}", res.status()));
    }
    eprintln!("node: linked to {authority}");
    *linked = true;
    let mut body = res.into_body();
    let mut buf: Vec<u8> = Vec::new();
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|e| e.to_string())?;
        let Some(data) = frame.data_ref() else {
            continue;
        };
        buf.extend_from_slice(data);
        while let Some(i) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=i).collect();
            let Ok(open) = serde_json::from_slice::<Open>(&line) else {
                continue;
            };
            let (send, router, authority, token) = (
                send.clone(),
                router.clone(),
                authority.clone(),
                token.to_string(),
            );
            tokio::spawn(async move {
                if let Err(e) = serve_open(send, router, &authority, &token, open).await {
                    eprintln!("node: an answer: {e}");
                }
            });
        }
    }
    Ok(())
}

/// One open message: the request to the node's own router, its answer back to the hub.
async fn serve_open(
    mut send: hyper::client::conn::http2::SendRequest<Body>,
    router: Router,
    authority: &str,
    token: &str,
    open: Open,
) -> Result<(), String> {
    use tower::ServiceExt;
    let mut req = axum::http::Request::builder()
        .method(open.method.as_str())
        .uri(&open.path);
    for (k, v) in &open.headers {
        req = req.header(k, v);
    }
    let req = req
        .header(header::HOST, "localhost")
        .body(open.body.map(Body::from).unwrap_or_else(Body::empty))
        .map_err(|e| e.to_string())?;
    let Ok(res) = router.oneshot(req).await;
    let (parts, body) = res.into_parts();
    let headers: Vec<(String, String)> = parts
        .headers
        .iter()
        .filter(|(k, _)| !HOP.contains(&k.as_str()))
        .filter_map(|(k, v)| Some((k.to_string(), v.to_str().ok()?.to_string())))
        .collect();
    let up = axum::http::Request::post(format!("http://{authority}/node/answer/{}", open.id))
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .header("x-yajna-status", parts.status.as_u16().to_string())
        .header(
            "x-yajna-headers",
            serde_json::to_string(&headers).unwrap_or_default(),
        )
        .body(body)
        .map_err(|e| e.to_string())?;
    send.ready().await.map_err(|e| e.to_string())?;
    let res = send.send_request(up).await.map_err(|e| e.to_string())?;
    let _ = res.into_body().collect().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn client(grants: &[&str]) -> TokenRecord {
        TokenRecord {
            id: "x".into(),
            kind: "client".into(),
            name: "phone".into(),
            sha256: String::new(),
            grants: grants.iter().map(|g| Grant::parse(g).unwrap()).collect(),
            created: String::new(),
            revoked: false,
        }
    }

    #[test]
    fn grants_decide_per_notebook() {
        let c = client(&["rogue:manthan:read", "lgspark1:*:write"]);
        let get = Method::GET;
        let post = Method::POST;
        assert_eq!(
            decide(&c, "rogue", "n/manthan/api/pages", &get),
            Decision::Allow
        );
        assert_eq!(
            decide(&c, "rogue", "n/manthan/api/log", &post),
            Decision::Deny
        );
        assert_eq!(
            decide(&c, "rogue", "n/yajna/api/pages", &get),
            Decision::Deny
        );
        assert_eq!(
            decide(&c, "rogue", "api/home", &get),
            Decision::Filter(Some(vec!["manthan".into()]))
        );
        assert_eq!(decide(&c, "rogue", "", &get), Decision::Allow);
        assert_eq!(
            decide(&c, "lgspark1", "api/home/waiting", &get),
            Decision::Filter(None)
        );
        assert_eq!(
            decide(&c, "lgspark1", "n/anything/api/approve", &post),
            Decision::Allow
        );
        assert_eq!(decide(&c, "oppy", "", &get), Decision::Deny);
        assert!(Grant::parse("rogue:manthan").is_err());
        assert!(Grant::parse("rogue:manthan:admin").is_err());
    }

    #[test]
    fn spanning_answers_keep_only_granted_notebooks() {
        let mut v = serde_json::json!({
            "notebooks": [{ "namespace": "manthan" }, { "namespace": "yajna" }],
            "projects": [{ "notebook": "manthan", "id": "PRJ-0001" }, { "notebook": "yajna", "id": "PRJ-0001" }],
            "recent": { "log": [{ "notebook": "yajna", "text": "x" }] },
        });
        filter_json(&mut v, Some(&["manthan".to_string()]));
        assert_eq!(v["notebooks"].as_array().unwrap().len(), 1);
        assert_eq!(v["projects"][0]["notebook"], "manthan");
        assert_eq!(v["projects"].as_array().unwrap().len(), 1);
        assert_eq!(v["recent"]["log"].as_array().unwrap().len(), 0);
    }
}
