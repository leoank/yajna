//! A node (ADR-0049) and a server on a unix socket (ADR-0036): several notebooks, each under
//! `/n/<namespace>/`, the node's home page across them, and the token its loopback port asks for.

use std::net::{Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;

use axum::body::Body;
use axum::extract::{Request, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;

use crate::assets::{web_asset, web_index};
use crate::auth::{host_allowed, same};
use crate::{hub, not_found, router, App, Config};

/// What the node's home page shows across its notebooks (ADR-0049), from a blocking thread:
/// `""` the projects, recent activity and agents at work, quickly; `"waiting"` what waits
/// for the human, which reads every review's diff and is slower.
pub type Home = Arc<dyn Fn(&str) -> Result<serde_json::Value, String> + Send + Sync>;

/// A node (ADR-0049): every notebook of the machine on the owner's unix socket, and on a
/// loopback port where every request needs `token` (ADR-0049, amended).
pub struct NodeConfig {
    pub socket: PathBuf,
    /// `None`: the socket only
    pub port: Option<u16>,
    pub token: String,
    pub home: Home,
    pub version: String,
    /// a hub to dial and hold a link to, with this node's token for it (ADR-0049)
    pub hub: Option<(String, String)>,
    /// a command whose stdin and stdout reach the hub, `%h` and `%p` its host and port
    pub hub_proxy: Option<String>,
}

/// One notebook of a server on a unix socket (ADR-0036).
pub struct Notebook {
    /// the namespace it is served under, `/n/<namespace>/`
    pub namespace: String,
    /// where its checkout is, and its shape, for `/api/notebooks`
    pub path: PathBuf,
    pub shape: String,
    /// as for a server of one notebook; `port`, `hosts` and `token` are not used
    pub config: Config,
}

/// Serve several notebooks on a unix socket until the process is killed (ADR-0036). The
/// socket's directory is made for this user only, a stale socket is replaced, and one a
/// server still answers on is an error. `ready` is called once it accepts connections.
/// Unix only: Windows has no unix sockets in std or tokio.
#[cfg(unix)]
pub fn run_socket(
    socket: &std::path::Path,
    notebooks: Vec<Notebook>,
    ready: impl FnOnce(),
) -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_io()
        .enable_time()
        .build()
        .map_err(|e| format!("runtime: {e}"))?;
    rt.block_on(async {
        let listener = bind_socket(socket).await?;
        ready();
        axum::serve(listener, many(notebooks, None, String::new()))
            .await
            .map_err(|e| format!("serve: {e}"))
    })
}

/// A unix socket for this user only: its directory made 0700, a stale socket replaced, one
/// a server still answers on an error.
#[cfg(unix)]
pub(crate) async fn bind_socket(
    socket: &std::path::Path,
) -> Result<tokio::net::UnixListener, String> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(dir) = socket.parent().filter(|d| !d.as_os_str().is_empty()) {
        if !dir.exists() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))
                .map_err(|e| format!("{}: {e}", dir.display()))?;
        }
    }
    if socket.exists() {
        if tokio::net::UnixStream::connect(socket).await.is_ok() {
            return Err(format!(
                "{}: a server already answers there",
                socket.display()
            ));
        }
        std::fs::remove_file(socket).map_err(|e| format!("{}: {e}", socket.display()))?;
    }
    let listener = tokio::net::UnixListener::bind(socket)
        .map_err(|e| format!("bind {}: {e}", socket.display()))?;
    std::fs::set_permissions(socket, std::fs::Permissions::from_mode(0o600))
        .map_err(|e| format!("{}: {e}", socket.display()))?;
    Ok(listener)
}

/// Run a node until the process is killed (ADR-0049): the notebooks and the home page on
/// the socket, as the owner, and the same on a loopback port behind `front`. `ready` gets
/// the port's address once both accept connections.
#[cfg(unix)]
pub fn run_node(
    node: NodeConfig,
    notebooks: Vec<Notebook>,
    ready: impl FnOnce(Option<SocketAddr>),
) -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_io()
        .enable_time()
        .build()
        .map_err(|e| format!("runtime: {e}"))?;
    rt.block_on(async {
        let router = many(notebooks, Some(node.home), node.version);
        if let Some((hub, token)) = node.hub {
            tokio::spawn(hub::hold_link(hub, token, node.hub_proxy, router.clone()));
        }
        let socket = bind_socket(&node.socket).await?;
        let tcp = match node.port {
            Some(port) => Some(
                tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, port))
                    .await
                    .map_err(|e| format!("bind 127.0.0.1:{port}: {e}"))?,
            ),
            None => None,
        };
        ready(tcp.as_ref().and_then(|l| l.local_addr().ok()));
        let on_socket = axum::serve(socket, router.clone());
        match tcp {
            Some(listener) => {
                let front = Arc::new(Front { token: node.token });
                let guarded = router.layer(middleware::from_fn_with_state(front, front_door));
                let on_port = axum::serve(listener, guarded);
                tokio::try_join!(on_socket, on_port)
                    .map(|_| ())
                    .map_err(|e| format!("serve: {e}"))
            }
            None => on_socket.await.map_err(|e| format!("serve: {e}")),
        }
    })
}

/// What the node's loopback port checks: the token every request must carry.
pub(crate) struct Front {
    token: String,
}

/// The cookie a browser keeps the node's token in, once it opened `yajna node url`.
pub(crate) const NODE_COOKIE: &str = "yajna_node";

/// The node's port (ADR-0049, amended): requests addressed to a loopback name only, and
/// every one carrying the token. Other users of a shared machine can reach a loopback port,
/// so reading needs it as much as writing (saarthi's ADR-0052 kept its services off loopback
/// for this). A browser brings it once, as `?token=` from `yajna node url`, and keeps it in
/// an HttpOnly, SameSite=Strict cookie; a write must also name this host as its `Origin`.
pub(crate) async fn front_door(State(f): State<Arc<Front>>, req: Request, next: Next) -> Response {
    if !host_allowed(req.headers(), &[]) {
        return (
            StatusCode::FORBIDDEN,
            "the node's port answers to localhost only\n",
        )
            .into_response();
    }
    let header = req
        .headers()
        .get("x-yajna-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    let cookie = req
        .headers()
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .find_map(|c| {
            c.trim()
                .strip_prefix(NODE_COOKIE)
                .and_then(|r| r.strip_prefix('='))
        })
        .unwrap_or("")
        .to_string();
    let query = req
        .uri()
        .query()
        .into_iter()
        .flat_map(|q| q.split('&'))
        .find_map(|kv| kv.strip_prefix("token="))
        .unwrap_or("")
        .to_string();
    let reading = matches!(
        *req.method(),
        axum::http::Method::GET | axum::http::Method::HEAD
    );
    let by_link = reading && same(&query, &f.token);
    if !(same(header, &f.token) || same(&cookie, &f.token) || by_link) {
        let msg = "this node needs its token: open the address yajna node url prints";
        return (
            StatusCode::UNAUTHORIZED,
            axum::Json(serde_json::json!({ "error": msg })),
        )
            .into_response();
    }
    if !reading {
        let host = req
            .headers()
            .get(header::HOST)
            .and_then(|h| h.to_str().ok());
        let origin = req
            .headers()
            .get(header::ORIGIN)
            .and_then(|h| h.to_str().ok());
        let ours = matches!((host, origin), (Some(h), Some(o)) if o == format!("http://{h}"));
        if !ours {
            let msg = "a write must come from the app this node serves";
            return (
                StatusCode::FORBIDDEN,
                axum::Json(serde_json::json!({ "error": msg })),
            )
                .into_response();
        }
    }
    let mut res = next.run(req).await;
    if by_link && !same(&cookie, &f.token) {
        let set = format!(
            "{NODE_COOKIE}={}; Path=/; HttpOnly; SameSite=Strict",
            f.token
        );
        if let Ok(v) = HeaderValue::from_str(&set) {
            res.headers_mut().append(header::SET_COOKIE, v);
        }
    }
    res
}

/// The router of a server of several notebooks: the list, and each one under its prefix.
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) fn many(notebooks: Vec<Notebook>, home: Option<Home>, version: String) -> Router {
    let mut list = Vec::new();
    let mut by_name = std::collections::HashMap::new();
    for n in notebooks {
        let app = App::new(n.config, true);
        list.push((
            serde_json::json!({
                "namespace": n.namespace,
                "path": n.path,
                "shape": n.shape,
                "url": format!("/n/{}/", n.namespace),
            }),
            app.worktrees.clone(),
        ));
        by_name.insert(n.namespace, router(app));
    }
    let by_name = Arc::new(by_name);
    let list = Arc::new(list);
    let mut top = Router::new();
    // a node's home page (ADR-0049): the app at the root, across every notebook
    if let Some(home) = home {
        let count = by_name.len();
        top = top
            .route("/", get(web_index))
            .route("/assets/{*asset}", get(web_asset))
            .route(
                "/api/info",
                get(move || {
                    let version = version.clone();
                    async move {
                        axum::Json(serde_json::json!({
                            "node": true, "version": version, "notebooks": count,
                            "review": true, "write": true, "local": true,
                        }))
                        .into_response()
                    }
                }),
            )
            // a stream of n events, one every ms, for timing what reaches a client through a
            // hub (EXP-20261214-g3c206)
            .route("/api/hub/tick", get(tick))
            .route("/api/hub/bytes", get(bytes))
            .route("/api/home", get(home_part(home.clone(), "")))
            .route("/api/home/waiting", get(home_part(home, "waiting")));
    }
    top.route(
        "/api/notebooks",
        get(move || {
            let list = list.clone();
            async move {
                // each notebook's worktrees, with what is uncommitted in each (ADR-0039)
                let all = tokio::task::spawn_blocking(move || {
                    list.iter()
                        .map(|(n, wt)| {
                            let mut n = n.clone();
                            if let Some(Ok(w)) = wt.as_ref().map(|w| w.with_counts()) {
                                n["worktrees"] = w.into();
                            }
                            n
                        })
                        .collect::<Vec<_>>()
                })
                .await
                .unwrap_or_default();
                axum::Json(serde_json::json!({ "notebooks": all })).into_response()
            }
        }),
    )
    .fallback(move |req: Request| {
        let by_name = by_name.clone();
        async move { dispatch(&by_name, req).await }
    })
}

#[derive(serde::Deserialize)]
pub(crate) struct Tick {
    n: Option<u32>,
    ms: Option<u64>,
}

/// `GET /api/hub/tick?n=20&ms=200`: server-sent events `data: <i>`, one every `ms`.
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) async fn tick(axum::extract::Query(t): axum::extract::Query<Tick>) -> Response {
    let (n, ms) = (t.n.unwrap_or(20).min(1000), t.ms.unwrap_or(200).min(10_000));
    let (tx, rx) =
        tokio::sync::mpsc::channel::<Result<axum::body::Bytes, std::convert::Infallible>>(4);
    tokio::spawn(async move {
        for i in 0..n {
            if tx.send(Ok(format!("data: {i}\n\n").into())).await.is_err() {
                return;
            }
            tokio::time::sleep(std::time::Duration::from_millis(ms)).await;
        }
    });
    let mut res = Response::new(Body::from_stream(
        tokio_stream::wrappers::ReceiverStream::new(rx),
    ));
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/event-stream"),
    );
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    res
}

#[derive(serde::Deserialize)]
pub(crate) struct Bytes_ {
    n: Option<usize>,
}

/// `GET /api/hub/bytes?n=1048576`: n bytes in 64 KiB pieces, for timing a large answer
/// through a hub (EXP-20261214-g3c206).
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) async fn bytes(axum::extract::Query(b): axum::extract::Query<Bytes_>) -> Response {
    let n = b.n.unwrap_or(1 << 20).min(64 << 20);
    let piece = axum::body::Bytes::from(vec![b'y'; 64 << 10]);
    let pieces = (0..n.div_ceil(64 << 10)).map(move |i| {
        let len = (n - i * (64 << 10)).min(64 << 10);
        Ok::<_, std::convert::Infallible>(piece.slice(..len))
    });
    let mut res = Response::new(Body::from_stream(tokio_stream::iter(pieces)));
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("application/octet-stream"),
    );
    res
}

/// A handler answering one part of the node's home page.
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) fn home_part(
    home: Home,
    part: &'static str,
) -> impl Fn() -> std::pin::Pin<Box<dyn std::future::Future<Output = Response> + Send>>
       + Clone
       + Send
       + 'static {
    move || {
        let home = home.clone();
        Box::pin(async move {
            match tokio::task::spawn_blocking(move || home(part)).await {
                Ok(Ok(v)) => axum::Json(v).into_response(),
                Ok(Err(e)) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    axum::Json(serde_json::json!({ "error": e })),
                )
                    .into_response(),
                Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
            }
        })
    }
}

/// `/n/<namespace>/<rest>` to that notebook's router as `/<rest>`; `/n/<namespace>` is
/// redirected to the slash form, which relative links in its pages need.
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) async fn dispatch(
    by_name: &std::collections::HashMap<String, Router>,
    mut req: Request,
) -> Response {
    use tower::ServiceExt;
    let path = req.uri().path().to_string();
    let Some(rest) = path.strip_prefix("/n/") else {
        return not_found(path.trim_start_matches('/'));
    };
    let (name, inner) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => {
            return axum::response::Redirect::permanent(&format!("{path}/")).into_response();
        }
    };
    let Some(router) = by_name.get(name) else {
        return (StatusCode::NOT_FOUND, format!("no notebook named {name}\n")).into_response();
    };
    let inner = match req.uri().query() {
        Some(q) => format!("{inner}?{q}"),
        None => inner.to_string(),
    };
    match inner.parse() {
        Ok(uri) => *req.uri_mut() = uri,
        Err(_) => return (StatusCode::BAD_REQUEST, "a bad path\n").into_response(),
    }
    match router.clone().oneshot(req).await {
        Ok(r) => r,
        Err(never) => match never {},
    }
}
