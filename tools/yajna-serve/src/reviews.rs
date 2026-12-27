//! The review routes (ADR-0030, `docs/review.md` 7.2): reading REV
//! pages and their diffs always, writing to them only when `yajna serve --review` gave the
//! server a token.
//!
//! The crate does not know what a review is: the CLI hands it a [`Reviews`] that reads and
//! writes the pages, and this module does HTTP. Who may write is `auth`'s: a write carries the
//! token in `X-Yajna-Token` and an `Origin` naming the host it was sent to, so neither another
//! page in the browser nor a request without the printed address can write.

use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::Json;
use serde_json::Value;

use crate::auth::Owner;
use crate::pages::Window;
use crate::response::{bad_request, json, json_unless_kept, not_found, Answer, ApiError};
use crate::App;

/// What a write can fail with.
#[derive(Debug)]
pub enum WriteError {
    /// the page changed since the version last read
    Conflict(String),
    /// the write itself is refused (an agent resolving, a thread that does not exist)
    Refused(String),
}

/// The notebook side of reviews, implemented by the CLI. Every method runs on a blocking
/// thread.
pub trait Reviews: Send + Sync {
    /// the reviews of every worktree, unfinished first, then the newest: a window of them,
    /// `{items, next, total}` (ADR-0053); with `project`, an ID, those of its work
    fn list(&self, w: &Window, project: Option<&str>) -> Result<Value, String>;
    /// one review with its threads, changed files and `version`; `None` when no review has
    /// that ID
    fn get(&self, id: &str) -> Result<Option<Value>, String>;
    /// a changed file at the review's base (`old`, when renamed) and head, or `between` two
    /// commits the review names (a round, a fix); with `work`, a file not in the review
    /// yet, at the head and as it is in the working tree; `None` when it is no file of a review
    fn file(
        &self,
        id: &str,
        path: &str,
        old: Option<&str>,
        work: bool,
        between: Option<(&str, &str)>,
    ) -> Result<Option<Value>, String>;
    /// `action` (comment, reply, address, resolve, reopen, approve, request-changes) with
    /// its fields in `body`, refused unless `body.version` is the page's current version;
    /// the review as it is afterwards
    fn write(&self, id: &str, action: &str, body: &Value) -> Result<Value, WriteError>;
    /// open a review of `branch` against its base, written on the branch (ADR-0040), for a
    /// comment on a worktree that has none; the review as `get` gives it
    fn open_branch(&self, branch: &str) -> Result<Value, WriteError> {
        Err(WriteError::Refused(format!(
            "{branch}: this server does not open reviews"
        )))
    }
    /// every thread of every review, for following them (`/api/events?threads=1`): a JSON
    /// array of `{review, title, n, state, replies, path, last: {when, author, action,
    /// text}}`, `replies` counting the opening comment and `path` the file it is on
    fn threads(&self) -> Result<Value, String> {
        Err("this server does not follow threads".to_string())
    }
    /// what waits for the human (ADR-0046), as `yajna review inbox --json`: `{reviews,
    /// pages}`, each review with its group (merge, sign, read), what approving it signs,
    /// its threads, its pre-review and its `version`
    fn inbox(&self) -> Result<Value, String> {
        Err("this server has no inbox".to_string())
    }
    /// open a review of any target the CLI's `review open` takes (a phase, a page, a range,
    /// a branch), with an optional title; the review as `get` gives it
    fn open(&self, target: &str, _title: Option<&str>) -> Result<Value, WriteError> {
        Err(WriteError::Refused(format!(
            "{target}: this server does not open reviews"
        )))
    }
    /// sign pages waiting for review (`yajna approve`), by the person at the app; the inbox
    /// afterwards
    fn approve_pages(&self, _ids: &[String]) -> Result<Value, WriteError> {
        Err(WriteError::Refused(
            "this server does not approve pages".to_string(),
        ))
    }
    /// accept proposed decision records (`yajna adr accept`), by the person at the app; the
    /// inbox afterwards
    fn accept_decisions(&self, _paths: &[String]) -> Result<Value, WriteError> {
        Err(WriteError::Refused(
            "this server does not accept decisions".to_string(),
        ))
    }
    /// reject a proposed decision record (`yajna adr reject`), by the person at the app, with the
    /// reason; the inbox afterwards
    fn reject_decision(&self, _path: &str, _why: &str) -> Result<Value, WriteError> {
        Err(WriteError::Refused(
            "this server does not reject decisions".to_string(),
        ))
    }
}

fn reviews(app: &App) -> Result<Arc<dyn Reviews>, ApiError> {
    let served = app.reviews.clone();
    served.ok_or_else(|| not_found("reviews are not served here"))
}

#[derive(serde::Deserialize)]
pub(crate) struct ListQuery {
    project: Option<String>,
    limit: Option<usize>,
    cursor: Option<String>,
}

pub(crate) async fn list_handler(State(app): State<App>, Query(q): Query<ListQuery>) -> Answer {
    let r = reviews(&app)?;
    let w = Window::new(q.limit, q.cursor);
    json(move || r.list(&w, q.project.as_deref())).await
}

pub(crate) async fn inbox_handler(State(app): State<App>) -> Answer {
    let r = reviews(&app)?;
    json(move || r.inbox()).await
}

pub(crate) async fn get_handler(
    State(app): State<App>,
    Path(id): Path<String>,
    headers: HeaderMap,
) -> Answer {
    let r = reviews(&app)?;
    // the app asks an open review every few seconds, and a phase's can be megabytes
    json_unless_kept(&headers, move || {
        r.get(&id)?
            .ok_or_else(|| not_found(format!("no review {id}")))
    })
    .await
}

#[derive(serde::Deserialize)]
pub(crate) struct FileQuery {
    path: String,
    old: Option<String>,
    #[serde(default)]
    work: bool,
    from: Option<String>,
    to: Option<String>,
}

pub(crate) async fn file_handler(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(q): Query<FileQuery>,
) -> Answer {
    let r = reviews(&app)?;
    json(move || {
        let between = q.from.as_deref().zip(q.to.as_deref());
        r.file(&id, &q.path, q.old.as_deref(), q.work, between)?
            .ok_or_else(|| not_found(format!("{} is no file of {id}", q.path)))
    })
    .await
}

/// `POST /api/reviews` `{branch}`: open a review of a branch, the one already open if there
/// is one (ADR-0040); `{target, title?}`: open a review of anything `review open` takes.
pub(crate) async fn open_handler(
    State(app): State<App>,
    _: Owner,
    Json(body): Json<Value>,
) -> Answer {
    let r = reviews(&app)?;
    let field = |k: &str| {
        body[k]
            .as_str()
            .map(str::trim)
            .filter(|b| !b.is_empty())
            .map(str::to_string)
    };
    if let Some(branch) = field("branch") {
        return json(move || r.open_branch(&branch)).await;
    }
    let target = field("target")
        .ok_or_else(|| bad_request("what is reviewed? a phase, a page, A..B or a branch"))?;
    let title = field("title");
    json(move || r.open(&target, title.as_deref())).await
}

/// The strings of `body[key]`, an array; without any, the question in `none`.
fn strings(body: &Value, key: &str, none: &str) -> Result<Vec<String>, ApiError> {
    let given = body[key].as_array().into_iter().flatten();
    let given: Vec<String> = given
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    if given.is_empty() {
        return Err(bad_request(none));
    }
    Ok(given)
}

/// `POST /api/approve` `{ids}`: sign pages waiting for review.
pub(crate) async fn approve_handler(
    State(app): State<App>,
    _: Owner,
    Json(body): Json<Value>,
) -> Answer {
    let r = reviews(&app)?;
    let ids = strings(&body, "ids", "which pages?")?;
    json(move || r.approve_pages(&ids)).await
}

/// `POST /api/decisions/accept` `{paths}`: accept proposed decision records.
pub(crate) async fn accept_handler(
    State(app): State<App>,
    _: Owner,
    Json(body): Json<Value>,
) -> Answer {
    let r = reviews(&app)?;
    let paths = strings(&body, "paths", "which decisions?")?;
    json(move || r.accept_decisions(&paths)).await
}

/// `POST /api/decisions/reject` `{path, why}`: reject a proposed decision record.
pub(crate) async fn reject_handler(
    State(app): State<App>,
    _: Owner,
    Json(body): Json<Value>,
) -> Answer {
    let r = reviews(&app)?;
    let text = |k: &str| body[k].as_str().unwrap_or("").to_string();
    let (path, why) = (text("path"), text("why"));
    json(move || r.reject_decision(&path, &why)).await
}

pub(crate) async fn write_handler(
    State(app): State<App>,
    Path((id, action)): Path<(String, String)>,
    _: Owner,
    Json(body): Json<Value>,
) -> Answer {
    let r = reviews(&app)?;
    json(move || r.write(&id, &action, &body)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{header, HeaderMap, HeaderValue, Request, StatusCode};
    use tower::ServiceExt;

    /// A review store whose page is at version `v1`.
    struct Fake;

    impl Reviews for Fake {
        fn list(&self, _: &Window, _: Option<&str>) -> Result<Value, String> {
            Ok(serde_json::json!([]))
        }
        fn get(&self, id: &str) -> Result<Option<Value>, String> {
            match id {
                "REV-9" => Err("the notebook could not be read".to_string()),
                "REV-0" => Ok(None),
                _ => Ok(Some(serde_json::json!({ "id": id, "version": "v1" }))),
            }
        }
        fn file(
            &self,
            _: &str,
            _: &str,
            _: Option<&str>,
            _: bool,
            _: Option<(&str, &str)>,
        ) -> Result<Option<Value>, String> {
            Ok(None)
        }
        fn write(&self, id: &str, _: &str, body: &Value) -> Result<Value, WriteError> {
            if body["version"] != "v1" {
                return Err(WriteError::Conflict(format!("{id} changed meanwhile")));
            }
            Ok(serde_json::json!({ "id": id, "version": "v2" }))
        }
    }

    fn app(token: Option<&str>) -> App {
        App {
            hosts: Arc::default(),
            roots: Arc::default(),
            cache: Arc::default(),
            render: Arc::new(|_| Err(String::new())),
            notebook: Arc::default(),
            version: Arc::default(),
            reviews: Some(Arc::new(Fake)),
            pages: None,
            writes: None,
            lessons: None,
            token: Arc::new(token.map(str::to_string)),
            local: false,
            worktrees: None,
        }
    }

    fn headers(token: Option<&str>, origin: Option<&str>) -> HeaderMap {
        let mut h = HeaderMap::new();
        h.insert(header::HOST, HeaderValue::from_static("localhost:8765"));
        if let Some(t) = token {
            h.insert("x-yajna-token", HeaderValue::from_str(t).unwrap());
        }
        if let Some(o) = origin {
            h.insert(header::ORIGIN, HeaderValue::from_str(o).unwrap());
        }
        h
    }

    async fn answer(app: App, req: Request<Body>) -> (StatusCode, Value) {
        let res = crate::router(app).oneshot(req).await.unwrap();
        let status = res.status();
        let body = axum::body::to_bytes(res.into_body(), 1 << 20).await;
        (
            status,
            serde_json::from_slice(&body.unwrap()).unwrap_or_default(),
        )
    }

    async fn post(app: App, h: HeaderMap, version: &str) -> StatusCode {
        let body = serde_json::json!({ "version": version, "thread": "T1", "text": "x" });
        let mut req = Request::post("/api/reviews/REV-1/reply").body(Body::from(body.to_string()));
        *req.as_mut().unwrap().headers_mut() = h;
        let headers = req.as_mut().unwrap().headers_mut();
        headers.insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/json"),
        );
        answer(app, req.unwrap()).await.0
    }

    /// Every failure under `/api/` is `{"error"}` with the status that says whose it is.
    #[tokio::test]
    async fn a_failure_says_what_and_whose_in_one_shape() {
        for (path, status, said) in [
            ("/api/reviews/REV-1", StatusCode::OK, ""),
            (
                "/api/reviews/REV-0",
                StatusCode::NOT_FOUND,
                "no review REV-0",
            ),
            (
                "/api/reviews/REV-9",
                StatusCode::INTERNAL_SERVER_ERROR,
                "the notebook could not be read",
            ),
            (
                "/api/reviews/REV-1/file?path=a.md",
                StatusCode::NOT_FOUND,
                "a.md is no file of REV-1",
            ),
            // what axum refuses itself, in the same shape
            ("/api/reviews/REV-1/file", StatusCode::BAD_REQUEST, "path"),
            ("/api/approve", StatusCode::METHOD_NOT_ALLOWED, "Method"),
            ("/api/nosuch", StatusCode::NOT_FOUND, "nothing at"),
        ] {
            let req = Request::get(path).body(Body::empty()).unwrap();
            let (s, v) = answer(app(None), req).await;
            assert_eq!(s, status, "{path}: {v}");
            let error = v["error"].as_str().unwrap_or("");
            assert!(
                error.contains(said) && error.is_empty() == s.is_success(),
                "{path}: {v}"
            );
        }
    }

    #[tokio::test]
    async fn writes_need_the_token_the_origin_and_the_current_version() {
        let ok = Some("http://localhost:8765");
        // without --review nothing is written
        assert_eq!(
            post(app(None), headers(Some("t0k"), ok), "v1").await,
            StatusCode::FORBIDDEN
        );
        // a wrong or missing token, or another origin
        assert_eq!(
            post(app(Some("t0k")), headers(Some("t0x"), ok), "v1").await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            post(app(Some("t0k")), headers(None, ok), "v1").await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            post(
                app(Some("t0k")),
                headers(Some("t0k"), Some("http://evil.example")),
                "v1"
            )
            .await,
            StatusCode::FORBIDDEN
        );
        assert_eq!(
            post(app(Some("t0k")), headers(Some("t0k"), None), "v1").await,
            StatusCode::FORBIDDEN
        );
        // a page that changed since it was read is not written over
        assert_eq!(
            post(app(Some("t0k")), headers(Some("t0k"), ok), "v0").await,
            StatusCode::CONFLICT
        );
        assert_eq!(
            post(app(Some("t0k")), headers(Some("t0k"), ok), "v1").await,
            StatusCode::OK
        );
        // a tunnel's https origin for the same host
        assert_eq!(
            post(
                app(Some("t0k")),
                headers(Some("t0k"), Some("https://localhost:8765")),
                "v1"
            )
            .await,
            StatusCode::OK
        );
        // reading needs nothing
        let req = Request::get("/api/reviews/REV-1").body(Body::empty());
        let (status, _) = answer(app(None), req.unwrap()).await;
        assert_eq!(status, StatusCode::OK);
    }

    #[tokio::test]
    async fn on_the_owners_socket_writes_need_no_token() {
        let mut local = app(None);
        local.local = true;
        assert_eq!(
            post(local.clone(), headers(None, None), "v1").await,
            StatusCode::OK
        );
        // the version check still holds
        assert_eq!(
            post(local, headers(None, None), "v0").await,
            StatusCode::CONFLICT
        );
    }
}
