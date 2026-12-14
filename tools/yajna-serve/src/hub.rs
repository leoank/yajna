//! The hub and a node's link to it (ADR-0049), as the prototype EXP-20261214-g3c206 runs.
//!
//! A node dials the hub and holds one HTTP/2 connection: `GET /node/link` streams the hub's
//! `open` messages to it, one JSON line each. A client's request to `/m/<node>/<rest>` is
//! sent down that node's link with its head and any body (saarthi's pattern, its ADR-0052
//! and ADR-0057, so a request with no body costs one round trip between hub and node); the
//! node answers it on a new request on the same connection, `POST /node/answer/<id>`,
//! whose body is the answer's, streamed through to the client as it comes. The network
//! between them is sandhi's: the hub listens on loopback where sandhi forwards its port.
//!
//! Prototype: a node is known by its token (a file of `<name> <token>` lines) and a client
//! by one of the client tokens; the per-notebook rules of the hub come after the experiment.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::extract::{Path, Request, State};
use axum::http::{header, HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::Router;
use http_body_util::BodyExt;
use tokio::sync::{mpsc, oneshot};

/// What the hub knows of its nodes and clients.
pub struct HubConfig {
    pub listen: SocketAddr,
    /// a node's token to its name: the name is the hub's, never what a node says
    pub nodes: HashMap<String, String>,
    pub clients: Vec<String>,
}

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
    cfg: Arc<HubConfig>,
    links: Arc<Mutex<HashMap<String, mpsc::Sender<Bytes>>>>,
    waiting: Arc<Mutex<HashMap<u64, oneshot::Sender<Answer>>>>,
    next: Arc<AtomicU64>,
}

fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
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
const HOP: &[&str] = &["connection", "keep-alive", "proxy-connection", "transfer-encoding", "upgrade", "te", "trailer", "host", "content-length"];

/// Run the hub until the process is killed.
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
            cfg: Arc::new(cfg),
            links: Arc::default(),
            waiting: Arc::default(),
            next: Arc::new(AtomicU64::new(1)),
        };
        let app = Router::new()
            .route("/node/link", get(link))
            .route("/node/answer/{id}", post(answer))
            .route("/api/hub/nodes", get(nodes))
            .route("/m/{node}", any(relay_root))
            .route("/m/{node}/", any(relay_root))
            .route("/m/{node}/{*rest}", any(relay))
            .with_state(hub);
        axum::serve(listener, app).await.map_err(|e| format!("serve: {e}"))
    })
}

/// The node a request's bearer token names.
fn node_of(hub: &Hub, headers: &HeaderMap) -> Option<String> {
    let given = bearer(headers);
    hub.cfg.nodes.iter().find(|(t, _)| same(t, given)).map(|(_, n)| n.clone())
}

/// `GET /node/link`: the node's open messages, a JSON line each, and a ping line every 15 s
/// so a dead link is found by both ends.
async fn link(State(hub): State<Hub>, headers: HeaderMap) -> Response {
    let Some(name) = node_of(&hub, &headers) else {
        return json_error(StatusCode::UNAUTHORIZED, "not a node of this hub");
    };
    let (tx, rx) = mpsc::channel::<Bytes>(256);
    // a node that dials again replaces its old link
    hub.links.lock().unwrap().insert(name.clone(), tx.clone());
    eprintln!("hub: {name} linked");
    let links = hub.links.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(15)).await;
            if tx.send(Bytes::from_static(b"{\"ping\":1}\n")).await.is_err() {
                let mut l = links.lock().unwrap();
                if l.get(&name).is_some_and(|t| t.same_channel(&tx)) {
                    l.remove(&name);
                    eprintln!("hub: {name} gone");
                }
                return;
            }
        }
    });
    let stream = tokio_stream::wrappers::ReceiverStream::new(rx);
    let body = Body::from_stream(tokio_stream::StreamExt::map(stream, Ok::<_, std::convert::Infallible>));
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
    fn poll_frame(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Result<http_body::Frame<Bytes>, axum::Error>>> {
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
    let status = req.headers().get("x-yajna-status").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(502);
    let headers: Vec<(String, String)> = req
        .headers()
        .get("x-yajna-headers")
        .and_then(|v| v.to_str().ok())
        .and_then(|v| serde_json::from_str(v).ok())
        .unwrap_or_default();
    let (done_tx, done_rx) = oneshot::channel();
    let body = Body::new(Watched { inner: req.into_body(), done: Some(done_tx) });
    if waiter.send(Answer { status, headers, body }).is_err() {
        return json_error(StatusCode::GONE, "the client went away");
    }
    let _ = done_rx.await;
    StatusCode::NO_CONTENT.into_response()
}

async fn nodes(State(hub): State<Hub>, headers: HeaderMap) -> Response {
    if !client_ok(&hub, &headers, "") {
        return json_error(StatusCode::UNAUTHORIZED, "this hub needs a client token");
    }
    let names: Vec<String> = hub.links.lock().unwrap().keys().cloned().collect();
    axum::Json(serde_json::json!({ "nodes": names })).into_response()
}

const HUB_COOKIE: &str = "yajna_hub";

fn client_ok(hub: &Hub, headers: &HeaderMap, query_token: &str) -> bool {
    let cookie = headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| c.trim().strip_prefix(HUB_COOKIE).and_then(|r| r.strip_prefix('=')))
        .unwrap_or("");
    let given = [bearer(headers), cookie, query_token];
    hub.cfg.clients.iter().any(|t| given.iter().any(|g| same(t, g)))
}

async fn relay_root(State(hub): State<Hub>, Path(node): Path<String>, req: Request) -> Response {
    forward(hub, node, String::new(), req).await
}

async fn relay(State(hub): State<Hub>, Path((node, rest)): Path<(String, String)>, req: Request) -> Response {
    forward(hub, node, rest, req).await
}

/// A client's request to a node: its head and body down the link, the answer back as it
/// streams.
async fn forward(hub: Hub, node: String, rest: String, req: Request) -> Response {
    let query = req.uri().query().unwrap_or("").to_string();
    let query_token = query.split('&').find_map(|kv| kv.strip_prefix("token=")).unwrap_or("").to_string();
    if !client_ok(&hub, req.headers(), &query_token) {
        return json_error(StatusCode::UNAUTHORIZED, "this hub needs a client token");
    }
    let Some(tx) = hub.links.lock().unwrap().get(&node).cloned() else {
        return json_error(StatusCode::BAD_GATEWAY, &format!("{node} is not linked to this hub"));
    };
    let id = hub.next.fetch_add(1, Ordering::Relaxed);
    let method = req.method().to_string();
    let path = if query.is_empty() { format!("/{rest}") } else { format!("/{rest}?{query}") };
    let headers: Vec<(String, String)> = req
        .headers()
        .iter()
        .filter(|(k, _)| !HOP.contains(&k.as_str()) && k.as_str() != "authorization" && k.as_str() != "cookie")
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
            Err(_) => return json_error(StatusCode::BAD_REQUEST, "the prototype relays text bodies only"),
        }
    };
    let (atx, arx) = oneshot::channel();
    hub.waiting.lock().unwrap().insert(id, atx);
    let mut line = serde_json::to_vec(&Open { id, method, path, headers, body }).unwrap_or_default();
    line.push(b'\n');
    if tx.send(Bytes::from(line)).await.is_err() {
        hub.waiting.lock().unwrap().remove(&id);
        return json_error(StatusCode::BAD_GATEWAY, &format!("{node}'s link is gone"));
    }
    let answer = match tokio::time::timeout(Duration::from_secs(30), arx).await {
        Ok(Ok(a)) => a,
        _ => {
            hub.waiting.lock().unwrap().remove(&id);
            return json_error(StatusCode::GATEWAY_TIMEOUT, &format!("{node} did not answer"));
        }
    };
    let mut res = Response::new(answer.body);
    *res.status_mut() = StatusCode::from_u16(answer.status).unwrap_or(StatusCode::BAD_GATEWAY);
    for (k, v) in answer.headers {
        if let (Ok(k), Ok(v)) = (HeaderName::try_from(k), HeaderValue::from_str(&v)) {
            if !HOP.contains(&k.as_str()) {
                res.headers_mut().append(k, v);
            }
        }
    }
    if !query_token.is_empty() {
        if let Ok(v) = HeaderValue::from_str(&format!("{HUB_COOKIE}={query_token}; Path=/; HttpOnly; SameSite=Strict")) {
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
        let tcp = tokio::net::TcpStream::connect(authority).await.map_err(|e| format!("dial {authority}: {e}"))?;
        let _ = tcp.set_nodelay(true);
        return Ok(Box::new(tcp));
    };
    let (host, port) = authority.rsplit_once(':').ok_or_else(|| format!("{authority}: no port"))?;
    let line = cmd.replace("%h", host).replace("%p", port);
    let mut child = tokio::process::Command::new("sh")
        .args(["-c", &line])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(|e| format!("{line}: {e}"))?;
    let (out, inp) = (child.stdout.take().ok_or("no stdout")?, child.stdin.take().ok_or("no stdin")?);
    Ok(Box::new(Proxied { io: tokio::io::join(out, inp), _child: child }))
}

trait Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin {}
impl<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Send + Unpin> Io for T {}

/// A proxy command's pipes as one stream, the command killed with it.
struct Proxied {
    io: tokio::io::Join<tokio::process::ChildStdout, tokio::process::ChildStdin>,
    _child: tokio::process::Child,
}

impl tokio::io::AsyncRead for Proxied {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut tokio::io::ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.io).poll_read(cx, buf)
    }
}

impl tokio::io::AsyncWrite for Proxied {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<std::io::Result<usize>> {
        Pin::new(&mut self.io).poll_write(cx, buf)
    }
    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.io).poll_flush(cx)
    }
    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.io).poll_shutdown(cx)
    }
}

async fn link_once(hub: &str, token: &str, proxy: Option<&str>, router: Router, linked: &mut bool) -> Result<(), String> {
    let authority = hub.trim_start_matches("http://").trim_end_matches('/').to_string();
    let io = dial(&authority, proxy).await?;
    let (send, conn) = hyper::client::conn::http2::Builder::new(hyper_util::rt::TokioExecutor::new())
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
    let res = send.send_request(req).await.map_err(|e| format!("link: {e}"))?;
    if !res.status().is_success() {
        return Err(format!("the hub refused the link: {}", res.status()));
    }
    eprintln!("node: linked to {authority}");
    *linked = true;
    let mut body = res.into_body();
    let mut buf: Vec<u8> = Vec::new();
    while let Some(frame) = body.frame().await {
        let frame = frame.map_err(|e| e.to_string())?;
        let Some(data) = frame.data_ref() else { continue };
        buf.extend_from_slice(data);
        while let Some(i) = buf.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = buf.drain(..=i).collect();
            let Ok(open) = serde_json::from_slice::<Open>(&line) else { continue };
            let (send, router, authority, token) = (send.clone(), router.clone(), authority.clone(), token.to_string());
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
    let mut req = axum::http::Request::builder().method(open.method.as_str()).uri(&open.path);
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
        .header("x-yajna-headers", serde_json::to_string(&headers).unwrap_or_default())
        .body(body)
        .map_err(|e| e.to_string())?;
    send.ready().await.map_err(|e| e.to_string())?;
    let res = send.send_request(up).await.map_err(|e| e.to_string())?;
    let _ = res.into_body().collect().await;
    Ok(())
}
