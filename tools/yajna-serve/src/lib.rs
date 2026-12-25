//! The server behind `yajna serve` and the node: the web app (`web/`, ADR-0041, built into
//! `web/dist` by `nix run .#web` and embedded here) and the APIs it reads and writes, on a loopback
//! address only (ADR-0027, `docs/files-viewer.md`).
//!
//! - `files`, `live`: named folders, read-only, and events for what is open in them (ADR-0028);
//! - `git`: what is changed, staged and committed in the worktree a path is in, and staging and
//!   committing (ADR-0038, ADR-0040); it needs only the folders, so it can be served alone;
//! - `pages`, `reviews`, `writes`: the notebook's pages, its reviews, and new log lines, todos and
//!   pages (ADR-0045);
//! - `lessons`: lessons and what the learner sends in them (ADR-0062);
//! - `worktrees`, `projects`: the same for each worktree and each project (ADR-0039, ADR-0043);
//! - `node`, `hub`: every notebook of a machine, and every machine (ADR-0049, ADR-0050);
//! - `auth`, `response`: who may ask, and the one shape of what goes wrong.
//!
//! The crate knows HTTP and files, not the notebook: the CLI hands it the folders, how markdown is
//! rendered, and what reads and writes pages and reviews.

pub(crate) mod assets;
pub(crate) mod auth;
pub mod files;
pub mod git;
pub mod hub;
pub mod lessons;
pub mod live;
pub(crate) mod node;
pub mod pages;
pub(crate) mod projects;
pub(crate) mod response;
pub mod reviews;
pub mod worktrees;
pub mod writes;

use std::net::{Ipv4Addr, SocketAddr};
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::middleware::{self};
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{any, get, post};
use axum::Router;

use assets::{shell, unless_kept, web_asset, web_index};
use auth::check_host;
pub use auth::random_hex;
#[cfg(unix)]
pub use node::{run_node, run_socket};
pub use node::{Home, NodeConfig, Notebook};
use response::{errors_as_json, not_found, nothing_at, nowhere};

/// Renders a markdown file for the files view, from a blocking thread.
pub type Render = Arc<dyn Fn(&std::path::Path) -> Result<Rendered, String> + Send + Sync>;

/// A rendered markdown file: its HTML, and its ID and title when it is a page.
#[derive(serde::Serialize)]
pub struct Rendered {
    pub html: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

pub struct Config {
    /// 0 picks a free port
    pub port: u16,
    /// `Host` names accepted besides the loopback ones, for a tunnel such as
    /// `tailscale serve`
    pub hosts: Vec<String>,
    /// the folders shown under Files
    pub roots: Vec<files::Root>,
    pub render: Render,
    /// the notebook's namespace
    pub notebook: String,
    /// the version of yajna serving it, shown in the app
    pub version: String,
    /// the notebook's reviews (ADR-0030)
    pub reviews: Option<Arc<dyn reviews::Reviews>>,
    /// the notebook's pages, for the web app (ADR-0041)
    pub pages: Option<Arc<dyn pages::Pages>>,
    /// log lines, todos and new pages written over HTTP (ADR-0045)
    pub writes: Option<Arc<dyn writes::Writes>>,
    /// the notebook's lessons (ADR-0062)
    pub lessons: Option<Arc<dyn lessons::Lessons>>,
    /// what a write to a review must carry; `None` keeps the server read-only
    pub token: Option<String>,
    /// serve every worktree of the checkout under `/w/<branch>/` (ADR-0039); `None` serves
    /// this checkout only
    pub worktrees: Option<worktrees::WorktreesConfig>,
}

#[derive(Clone)]
pub(crate) struct App {
    hosts: Arc<Vec<String>>,
    roots: Arc<Vec<files::Root>>,
    cache: Arc<files::Cache>,
    render: Render,
    notebook: Arc<String>,
    version: Arc<String>,
    reviews: Option<Arc<dyn reviews::Reviews>>,
    pages: Option<Arc<dyn pages::Pages>>,
    writes: Option<Arc<dyn writes::Writes>>,
    lessons: Option<Arc<dyn lessons::Lessons>>,
    token: Arc<Option<String>>,
    /// served on the owner's unix socket: writes need no token (ADR-0036)
    local: bool,
    /// the other worktrees of the notebook (ADR-0039)
    worktrees: Option<Arc<worktrees::Worktrees>>,
}

impl axum::extract::FromRef<App> for git::Roots {
    fn from_ref(app: &App) -> git::Roots {
        git::Roots(app.roots.clone())
    }
}

/// The git writes follow the reviews' rule: the owner's socket, or `--review`'s token
/// (ADR-0040); a server with neither, `dir_router`'s among them, refuses them.
impl axum::extract::FromRef<App> for git::Writes {
    fn from_ref(app: &App) -> git::Writes {
        git::Writes {
            token: app.token.clone(),
            local: app.local,
        }
    }
}

impl App {
    fn new(cfg: Config, local: bool) -> Self {
        let worktrees = cfg
            .worktrees
            .map(|w| Arc::new(worktrees::Worktrees::new(w, cfg.token.clone(), local)));
        App {
            worktrees,
            hosts: Arc::new(cfg.hosts),
            roots: Arc::new(cfg.roots),
            cache: Arc::default(),
            render: cfg.render,
            notebook: Arc::new(cfg.notebook),
            version: Arc::new(cfg.version),
            reviews: cfg.reviews,
            pages: cfg.pages,
            writes: cfg.writes,
            lessons: cfg.lessons,
            token: Arc::new(cfg.token),
            local,
        }
    }
}

/// What every server here runs on.
pub(crate) fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_io()
        .enable_time()
        .build()
        .map_err(|e| format!("runtime: {e}"))
}

/// Serve until the process is killed. `ready` gets the bound address once the server
/// accepts connections.
pub fn run(cfg: Config, ready: impl FnOnce(SocketAddr)) -> Result<(), String> {
    let rt = runtime()?;
    rt.block_on(async {
        let listener = tokio::net::TcpListener::bind((Ipv4Addr::LOCALHOST, cfg.port))
            .await
            .map_err(|e| format!("bind: {e}"))?;
        ready(listener.local_addr().map_err(|e| e.to_string())?);
        let app = App::new(cfg, false);
        let router = router(app.clone()).layer(middleware::from_fn_with_state(app, check_host));
        axum::serve(listener, router)
            .await
            .map_err(|e| format!("serve: {e}"))
    })
}

/// The files view, the changes view and the git API over `roots` alone (ADR-0038): no
/// site, reviews or worktree list, read-only. For a program with no notebook that serves a
/// directory of its own, such as saarthi's node serving a session's directory; it mounts
/// the router wherever it likes, under any prefix, and checks who reaches it itself, since
/// no `Host` check is applied. `render` renders a markdown file.
pub fn dir_router(roots: Vec<files::Root>, render: Render, version: &str) -> Router {
    let notebook = roots.first().map(|r| r.name.clone()).unwrap_or_default();
    router(App::new(
        Config {
            port: 0,
            hosts: Vec::new(),
            roots,
            render,
            notebook,
            version: version.to_string(),
            reviews: None,
            pages: None,
            writes: None,
            lessons: None,
            token: None,
            worktrees: None,
        },
        false,
    ))
}

/// The first word of each of the web app's routes; `web/src/router.tsx` reads the rest.
const SCREENS: &[&str] = &[
    "p", "c", "log", "tasks", "search", "reviews", "learn", "changes", "files",
];

fn router(app: App) -> Router {
    let mut screens = Router::new().route("/", get(web_root));
    for name in SCREENS {
        screens = screens
            .route(&format!("/{name}"), get(web_index))
            .route(&format!("/{name}/"), get(web_index))
            .route(&format!("/{name}/{{*rest}}"), get(web_index));
    }
    screens
        .route("/assets/{*asset}", get(web_asset))
        // the pages this server had before the app, for links made then (ADR-0059)
        .route("/{name}", get(classic))
        .route("/api/files/roots", get(files::roots_handler))
        .route("/api/files/list", get(files::list_handler))
        .route("/api/files/stat", get(files::stat_handler))
        .route("/api/files/raw", get(files::raw_handler))
        .route("/api/files/render", get(files::render_handler))
        .route("/api/events", get(live::events_handler))
        .route("/api/info", get(info))
        .route("/api/worktrees", get(worktrees::list_handler))
        .route("/api/notebook", get(pages::overview_handler))
        .route(
            "/api/pages",
            get(pages::list_handler).post(writes::page_handler),
        )
        .route("/api/pages/{id}", get(pages::page_handler))
        .route(
            "/api/log",
            get(pages::log_handler).post(writes::log_handler),
        )
        .route(
            "/api/tasks",
            get(pages::tasks_handler).post(writes::todo_handler),
        )
        .route("/api/search", get(pages::search_handler))
        .route("/w/{*rest}", any(worktrees::dispatch))
        .route("/api/projects", get(projects::list_handler))
        .route("/project/{*rest}", any(projects::dispatch))
        .route(
            "/api/reviews",
            get(reviews::list_handler).post(reviews::open_handler),
        )
        .route("/api/inbox", get(reviews::inbox_handler))
        .route("/api/approve", post(reviews::approve_handler))
        .route("/api/decisions/accept", post(reviews::accept_handler))
        .route("/api/decisions/reject", post(reviews::reject_handler))
        .route("/api/reviews/{id}", get(reviews::get_handler))
        .route("/api/reviews/{id}/file", get(reviews::file_handler))
        .route("/api/reviews/{id}/{action}", post(reviews::write_handler))
        .route(
            "/api/lessons",
            get(lessons::list_handler).post(lessons::start_handler),
        )
        .route("/api/lessons/{id}", get(lessons::get_handler))
        .route("/api/lessons/{id}/{action}", post(lessons::write_handler))
        .merge(git::routes())
        .fallback(nowhere)
        .layer(middleware::from_fn(errors_as_json))
        .with_state(app)
}

/// `GET /api/info`: what answers here, in one shape for a notebook, a node and a hub.
#[derive(serde::Serialize)]
pub(crate) struct Info {
    /// `notebook`, `node` (ADR-0049) or `hub` (ADR-0050)
    pub(crate) serves: &'static str,
    /// the notebook's, on a server of one
    pub(crate) namespace: Option<String>,
    pub(crate) version: String,
    /// on the owner's socket, where a write needs no token
    pub(crate) local: bool,
    /// whether reviews can be written here, and log lines, todos and new pages (ADR-0045)
    pub(crate) review: bool,
    pub(crate) write: bool,
    /// the client whose token the request brought, at a hub
    pub(crate) client: Option<String>,
}

async fn info(State(app): State<App>) -> axum::Json<Info> {
    let writes = app.token.is_some() || app.local;
    axum::Json(Info {
        serves: "notebook",
        namespace: Some(app.notebook.to_string()),
        version: app.version.to_string(),
        local: app.local,
        review: writes,
        write: writes && app.writes.is_some(),
        client: None,
    })
}

/// `/<ID>.html`, `/ref-<key>.html` and the three lists, which this server rendered before the app
/// showed them: a redirect to where the app does, relative, so that any prefix stays.
async fn classic(State(app): State<App>, Path(name): Path<String>) -> Response {
    let to = match name.strip_suffix(".html") {
        _ if app.pages.is_none() => None,
        Some("index") => Some("./".to_string()),
        Some(list @ ("log" | "tasks")) => Some(list.to_string()),
        Some(page) => Some(match page.strip_prefix("ref-") {
            Some(key) => format!("p/@{key}"),
            None => format!("p/{page}"),
        }),
        None => None,
    };
    match to {
        Some(to) => Redirect::permanent(&to).into_response(),
        None => nothing_at(
            &format!("/{name}"),
            not_found(format!("nothing at /{name}")),
        ),
    }
}

/// The app's overview: only where there is a notebook. A directory served alone
/// (`dir_router`) has its files and changes routes and nothing at its root.
async fn web_root(State(app): State<App>, headers: HeaderMap) -> Response {
    if app.pages.is_none() {
        return nothing_at("/", not_found("there is no notebook here"));
    }
    unless_kept(&headers, shell("/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::host_allowed;
    use crate::node::many;
    use axum::body::Body;
    use axum::extract::Request;
    use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
    use std::path::PathBuf;
    use tower::ServiceExt;

    fn config(name: &str) -> Config {
        Config {
            port: 0,
            hosts: Vec::new(),
            roots: Vec::new(),
            render: Arc::new(|_| Err(String::new())),
            notebook: name.to_string(),
            version: "test".to_string(),
            reviews: None,
            pages: None,
            writes: None,
            lessons: None,
            token: None,
            worktrees: None,
        }
    }

    fn notebooks() -> Vec<Notebook> {
        ["lab", "proj"]
            .into_iter()
            .map(|n| Notebook {
                namespace: n.to_string(),
                path: PathBuf::from(format!("/nb/{n}")),
                shape: "lab".to_string(),
                config: config(n),
            })
            .collect()
    }

    async fn get_path(router: Router, path: &str) -> (StatusCode, HeaderMap, String) {
        let req = Request::builder().uri(path).body(Body::empty()).unwrap();
        let res = router.oneshot(req).await.unwrap();
        let (parts, body) = res.into_parts();
        let bytes = axum::body::to_bytes(body, 1 << 20).await.unwrap();
        (
            parts.status,
            parts.headers,
            String::from_utf8_lossy(&bytes).into_owned(),
        )
    }

    #[tokio::test]
    async fn several_notebooks_each_under_its_namespace() {
        let r = many(notebooks(), None, String::new());
        let (s, _, body) = get_path(r.clone(), "/api/notebooks").await;
        assert_eq!(s, StatusCode::OK);
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        let names: Vec<_> = v["notebooks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|n| n["namespace"].clone())
            .collect();
        assert_eq!(names, ["lab", "proj"]);
        assert_eq!(v["notebooks"][1]["url"], "/n/proj/");

        // each notebook's own routes, as a server of one serves them at /; no Host needed
        let (s, _, body) = get_path(r.clone(), "/n/proj/api/info").await;
        assert_eq!(s, StatusCode::OK);
        let info: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            (
                info["namespace"].as_str(),
                info["local"].as_bool(),
                info["review"].as_bool()
            ),
            (Some("proj"), Some(true), Some(true))
        );
        let (s, _, body) = get_path(r.clone(), "/n/lab/api/files/roots?x=1").await;
        assert_eq!((s, body.as_str()), (StatusCode::OK, "[]"));
        let (s, _, body) = get_path(r.clone(), "/n/lab/files/").await;
        assert_eq!(s, StatusCode::OK);
        assert!(
            body.contains("<html") || body.contains("<!doctype") || body.contains("<!DOCTYPE"),
            "{body}"
        );

        // the bare prefix goes to its slash form, for the pages' relative links
        let (s, h, _) = get_path(r.clone(), "/n/lab").await;
        assert_eq!(s, StatusCode::PERMANENT_REDIRECT);
        assert_eq!(h.get(header::LOCATION).unwrap(), "/n/lab/");

        for missing in ["/n/nope/api/info", "/api/info", "/files/"] {
            assert_eq!(
                get_path(r.clone(), missing).await.0,
                StatusCode::NOT_FOUND,
                "{missing}"
            );
        }
    }

    #[tokio::test]
    async fn worktrees_listed_per_notebook_and_served_under_the_namespace() {
        let dir = std::env::temp_dir().join(format!("yajna-serve-many-wt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let git = |at: &std::path::Path, args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(at)
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_AUTHOR_NAME", "a")
                .env("GIT_AUTHOR_EMAIL", "a@x")
                .env("GIT_COMMITTER_NAME", "a")
                .env("GIT_COMMITTER_EMAIL", "a@x")
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        let main = dir.join("main");
        std::fs::create_dir_all(&main).unwrap();
        git(&main, &["init", "-q", "-b", "main"]);
        std::fs::write(main.join("yajna.toml"), "").unwrap();
        git(&main, &["add", "."]);
        git(&main, &["commit", "-q", "-m", "x"]);
        git(
            &main,
            &[
                "worktree",
                "add",
                "-q",
                "-b",
                "g2a/main",
                dir.join("g2a").to_str().unwrap(),
            ],
        );
        std::fs::write(dir.join("g2a/new.md"), "x").unwrap();

        let mut nbs = notebooks();
        // the opened worktree is named after its directory, to tell it apart
        nbs[0].config.worktrees = Some(worktrees::WorktreesConfig {
            root: main.clone(),
            open: Arc::new(|root: &std::path::Path, _project: Option<&str>| {
                Ok(config(&root.file_name().unwrap().to_string_lossy()))
            }),
        });
        let r = many(nbs, None, String::new());
        let (_, _, body) = get_path(r.clone(), "/api/notebooks").await;
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        let wts = v["notebooks"][0]["worktrees"].as_array().unwrap();
        let names: Vec<_> = wts
            .iter()
            .map(|w| {
                (
                    w["name"].as_str().unwrap(),
                    w["untracked"].as_u64().unwrap(),
                )
            })
            .collect();
        assert_eq!(names, [("main", 0), ("g2a/main", 1)]);
        assert!(
            v["notebooks"][1].get("worktrees").is_none(),
            "proj serves its checkout only"
        );

        let (s, _, body) = get_path(r.clone(), "/n/lab/w/g2a%2Fmain/api/info").await;
        assert_eq!(s, StatusCode::OK, "{body}");
        let info: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            (info["namespace"].as_str(), info["local"].as_bool()),
            (Some("g2a"), Some(true))
        );
        let (s, h, _) = get_path(r.clone(), "/n/lab/w/main").await;
        assert_eq!(
            (s, h.get(header::LOCATION).unwrap().to_str().unwrap()),
            (StatusCode::PERMANENT_REDIRECT, "main/")
        );
        assert_eq!(
            get_path(r.clone(), "/n/proj/w/main/api/info").await.0,
            StatusCode::NOT_FOUND
        );
    }

    /// A socket server on its own thread: `Ok` once it accepts connections, or why it stopped.
    #[cfg(unix)]
    fn serve_in_thread(socket: PathBuf) -> std::sync::mpsc::Receiver<Result<(), String>> {
        let (tx, rx) = std::sync::mpsc::channel();
        let ready = tx.clone();
        std::thread::spawn(move || {
            if let Err(e) = run_socket(&socket, notebooks(), move || ready.send(Ok(())).unwrap()) {
                let _ = tx.send(Err(format!("{}: {e}", socket.display())));
            }
        });
        rx
    }

    #[test]
    #[cfg(unix)]
    fn the_socket_is_the_owners_and_not_taken_twice() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("yajna-serve-sock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let socket = dir.join("run/serve.sock");
        let rx = serve_in_thread(socket.clone());
        rx.recv_timeout(std::time::Duration::from_secs(10))
            .unwrap()
            .unwrap();
        let mode = |p: &std::path::Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&socket), 0o600);
        assert_eq!(mode(socket.parent().unwrap()), 0o700);
        let again = run_socket(&socket, notebooks(), || {});
        assert!(again.unwrap_err().contains("already answers"));

        // a socket file nothing answers on is replaced
        let stale = dir.join("stale.sock");
        drop(std::os::unix::net::UnixListener::bind(&stale).unwrap());
        // a process another test forks just then holds the listener until it execs, and a
        // connect still succeeds; wait until nothing answers, as after a server's death
        let t0 = std::time::Instant::now();
        while std::os::unix::net::UnixStream::connect(&stale).is_ok()
            && t0.elapsed() < std::time::Duration::from_secs(5)
        {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        let rx = serve_in_thread(stale.clone());
        rx.recv_timeout(std::time::Duration::from_secs(10))
            .unwrap()
            .unwrap();
    }

    fn with_host(h: &str) -> HeaderMap {
        let mut m = HeaderMap::new();
        m.insert(header::HOST, HeaderValue::from_str(h).unwrap());
        m
    }

    #[test]
    fn host_check() {
        let extra = vec!["box.tail1234.ts.net".to_string()];
        for ok in [
            "localhost",
            "localhost:8765",
            "127.0.0.1:8765",
            "[::1]:8765",
            "LOCALHOST",
            "box.tail1234.ts.net",
        ] {
            assert!(host_allowed(&with_host(ok), &extra), "{ok}");
        }
        for bad in [
            "evil.example",
            "evil.example:8765",
            "localhost.evil.example",
            "127.0.0.2",
        ] {
            assert!(!host_allowed(&with_host(bad), &extra), "{bad}");
        }
        assert!(!host_allowed(&HeaderMap::new(), &extra), "no Host");
    }

    #[tokio::test]
    async fn a_directory_served_alone_with_its_changes() {
        let dir = std::env::temp_dir().join(format!("yajna-serve-dir-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let out = std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_AUTHOR_NAME", "a")
                .env("GIT_AUTHOR_EMAIL", "a@x")
                .env("GIT_COMMITTER_NAME", "a")
                .env("GIT_COMMITTER_EMAIL", "a@x")
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(dir.join("a.md"), "one\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "first"]);
        std::fs::write(dir.join("a.md"), "two\n").unwrap();

        let root = files::Root::new("work", dir.clone(), &[], files::Watch::Off).unwrap();
        let render: Render = Arc::new(|p: &std::path::Path| {
            Ok(Rendered {
                html: format!("<p>{}</p>", p.file_name().unwrap().to_string_lossy()),
                id: None,
                title: None,
            })
        });
        let r = dir_router(vec![root], render, "9.9.9");

        // the changes page and the files view, with the root and its git state
        let (s, _, body) = get_path(r.clone(), "/files/changes").await;
        assert_eq!(s, StatusCode::OK);
        assert!(body.to_lowercase().contains("<!doctype"), "{body}");
        let (s, _, body) = get_path(r.clone(), "/api/files/roots").await;
        assert_eq!(s, StatusCode::OK);
        assert!(body.contains("\"work\""), "{body}");
        let (s, _, body) = get_path(r.clone(), "/api/git/status?path=work").await;
        assert_eq!(s, StatusCode::OK);
        assert!(body.contains("a.md"), "{body}");
        let (s, _, body) =
            get_path(r.clone(), "/api/git/diff?path=work/a.md&from=HEAD&to=WORK").await;
        assert_eq!(s, StatusCode::OK);
        assert!(body.contains("+two"), "{body}");
        let (s, _, body) = get_path(r.clone(), "/api/files/render?path=work/a.md").await;
        assert_eq!(
            (s, body.contains("<p>a.md</p>")),
            (StatusCode::OK, true),
            "{body}"
        );

        // read-only, and nothing of a notebook: no reviews, no worktree list, no site
        let (_, _, body) = get_path(r.clone(), "/api/info").await;
        let info: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(
            (
                info["namespace"].as_str(),
                info["version"].as_str(),
                info["review"].as_bool()
            ),
            (Some("work"), Some("9.9.9"), Some(false))
        );
        for missing in [
            "/api/worktrees",
            "/",
            "/index.html",
            "/api/reviews/x/approve",
        ] {
            assert!(
                get_path(r.clone(), missing).await.0.is_client_error(),
                "{missing}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The routes the server answers with the app are those the app knows.
    #[test]
    fn the_server_and_the_app_have_the_same_routes() {
        let app = include_str!("../web/src/router.tsx");
        let known: std::collections::BTreeSet<&str> = app
            .split("case '")
            .skip(1)
            .filter_map(|c| c.split('\'').next())
            .filter(|c| !c.is_empty())
            .collect();
        assert_eq!(known, SCREENS.iter().copied().collect());
    }

    /// The page is told which part of its address is the app's, so a notebook may have the name of
    /// a route, and an address nobody knows shows the app's own not-found.
    #[tokio::test]
    async fn the_app_knows_its_base_under_any_name() {
        let named = |name: &str| Notebook {
            namespace: name.to_string(),
            path: PathBuf::from(name),
            shape: "lab".to_string(),
            config: config(name),
        };
        let r = many(vec![named("files"), named("p")], None, String::new());
        for (path, status, below) in [
            ("/n/files/log", 200, "/log"),
            ("/n/p/p/EXP-1", 200, "/p/EXP-1"),
            ("/n/files/files/code/a%20b.py", 200, "/files/code/a%20b.py"),
            ("/n/files/nowhere/at/all", 404, "/nowhere/at/all"),
            ("/n/nobody/log", 404, "/n/nobody/log"),
        ] {
            let (s, _, body) = get_path(r.clone(), path).await;
            assert_eq!(s.as_u16(), status, "{path}");
            assert!(
                body.contains(&format!("data-below=\"{below}\"")),
                "{path}: {body}"
            );
        }
        // an address with nothing says so: `/log` of a node reads as a route of the app
        let missing = |body: &str| body.contains("data-missing");
        for (path, is) in [("/log", true), ("/n/nobody/log", true), ("/n/p/log", false)] {
            let (_, _, body) = get_path(r.clone(), path).await;
            assert_eq!(missing(&body), is, "{path}");
        }
        let (s, h, body) = get_path(r, "/n/nobody/api/info").await;
        assert_eq!(s, StatusCode::NOT_FOUND);
        assert_eq!(h[header::CONTENT_TYPE], "application/json");
        assert_eq!(body, r#"{"error":"no notebook named nobody"}"#);
    }
}
