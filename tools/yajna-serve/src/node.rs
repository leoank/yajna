//! A node (ADR-0049) and a server on a unix socket (ADR-0036): several notebooks, each under
//! `/n/<namespace>/`, the node's home page across them, and the token its loopback port asks for.

use std::collections::HashMap;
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
use crate::auth::{
    cookie, from_here, host_allowed, reads, same, set_cookie, token_header, token_in,
};
use crate::response::{errors_as_json, json, not_found, nothing_at, nowhere, ApiError};
use crate::worktrees::forward;
use crate::{hub, router, App, Config};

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
    let rt = crate::runtime()?;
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
    let rt = crate::runtime()?;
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
        let why = "the node's port answers to localhost only";
        return ApiError(StatusCode::FORBIDDEN, why.to_string()).into_response();
    }
    let reading = reads(req.method());
    let known = same(cookie(req.headers(), NODE_COOKIE), &f.token);
    let by_link = reading && same(token_in(req.uri().query()), &f.token);
    if !(known || by_link || same(token_header(req.headers()), &f.token)) {
        let why = "this node needs its token: open the address yajna node url prints";
        return ApiError(StatusCode::UNAUTHORIZED, why.to_string()).into_response();
    }
    if !reading && !from_here(req.headers()) {
        let why = "a write must come from the app this node serves";
        return ApiError(StatusCode::FORBIDDEN, why.to_string()).into_response();
    }
    let mut res = next.run(req).await;
    if by_link && !known {
        set_cookie(&mut res, NODE_COOKIE, &f.token);
    }
    res
}

/// The router of a server of several notebooks: the list, and each one under its prefix.
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) fn many(notebooks: Vec<Notebook>, home: Option<Home>, version: String) -> Router {
    let mut list = Vec::new();
    let mut by_name = HashMap::new();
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
        let part = |name, home: Home| get(move || json(move || home(name)));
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
            .route("/api/home", part("", home.clone()))
            .route("/api/home/waiting", part("waiting", home));
    }
    top.route(
        "/api/notebooks",
        get(move || {
            let list = list.clone();
            // each notebook's worktrees, with what is uncommitted in each (ADR-0039)
            json(move || {
                let all = list.iter().map(|(n, wt)| {
                    let mut n = n.clone();
                    if let Some(Ok(w)) = wt.as_ref().map(|w| w.with_counts()) {
                        n["worktrees"] = w.into();
                    }
                    n
                });
                let all = all.collect::<Vec<_>>();
                Ok::<_, ApiError>(serde_json::json!({ "notebooks": all }))
            })
        }),
    )
    .fallback(move |req: Request| {
        let by_name = by_name.clone();
        async move { dispatch(&by_name, req).await }
    })
    .layer(middleware::from_fn(errors_as_json))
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

/// `/n/<namespace>/<rest>` to that notebook's router as `/<rest>`; `/n/<namespace>` is
/// redirected to the slash form, which relative links in its pages need.
#[cfg_attr(not(unix), allow(dead_code))]
pub(crate) async fn dispatch(by_name: &HashMap<String, Router>, req: Request) -> Response {
    let path = req.uri().path().to_string();
    let Some(rest) = path.strip_prefix("/n/") else {
        return nowhere(req).await;
    };
    let Some(i) = rest.find('/') else {
        return axum::response::Redirect::permanent(&format!("{path}/")).into_response();
    };
    let (name, inner) = rest.split_at(i);
    match by_name.get(name) {
        Some(router) => forward(router.clone(), req, inner.to_string()).await,
        None => nothing_at(&path, not_found(format!("no notebook named {name}"))),
    }
}
