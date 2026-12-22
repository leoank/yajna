//! The review routes of the files viewer (ADR-0030, `docs/review.md` 7.2): reading REV
//! pages and their diffs always, writing to them only when `yajna serve --review` gave the
//! server a token.
//!
//! The crate does not know what a review is: the CLI hands it a [`Reviews`] that reads and
//! writes the pages, and this module does HTTP and the checks on who may write. A write
//! must carry the token in `X-Yajna-Token` and an `Origin` naming the host it was sent to,
//! so neither another page in the browser nor a request without the printed URL can
//! write; the rest of the server stays read-only (ADR-0028).

use axum::extract::{Path, Query, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::Value;

use crate::App;

/// What a write can fail with.
#[derive(Debug)]
pub enum WriteError {
    /// the page changed since the version the viewer last read
    Conflict(String),
    /// the write itself is refused (an agent resolving, a thread that does not exist)
    Refused(String),
}

/// The notebook side of reviews, implemented by the CLI. Every method runs on a blocking
/// thread.
pub trait Reviews: Send + Sync {
    /// the reviews of every worktree, unfinished first, then the newest: a window of them,
    /// `{items, next, total}` (ADR-0053)
    fn list(&self, w: &crate::pages::Window) -> Result<Value, String>;
    /// one review with its threads, changed files and `version`
    fn get(&self, id: &str) -> Result<Value, String>;
    /// a changed file at the review's base (`old`, when renamed) and head, or `between` two
    /// commits the review names (a round, a fix); with `work`, a file not in the review
    /// yet, at the head and as it is in the working tree
    fn file(
        &self,
        id: &str,
        path: &str,
        old: Option<&str>,
        work: bool,
        between: Option<(&str, &str)>,
    ) -> Result<Value, String>;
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
    /// sign pages waiting for review (`yajna approve`), by the person at the viewer; the inbox
    /// afterwards
    fn approve_pages(&self, _ids: &[String]) -> Result<Value, WriteError> {
        Err(WriteError::Refused(
            "this server does not approve pages".to_string(),
        ))
    }
    /// accept proposed decision records (`yajna adr accept`), by the person at the viewer; the
    /// inbox afterwards
    fn accept_decisions(&self, _paths: &[String]) -> Result<Value, WriteError> {
        Err(WriteError::Refused(
            "this server does not accept decisions".to_string(),
        ))
    }
}

/// Who may write: the token the server printed, and the server itself as the origin.
pub(crate) fn may_write(
    token: Option<&str>,
    headers: &HeaderMap,
) -> Result<(), (StatusCode, String)> {
    let forbidden = |m: &str| Err((StatusCode::FORBIDDEN, m.to_string()));
    let Some(token) = token else {
        return forbidden(
            "this server is read-only; start it with yajna serve --review to comment",
        );
    };
    let given = headers
        .get("x-yajna-token")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    // compared in full whatever the first difference, so the time taken says nothing
    let same = given.len() == token.len()
        && given
            .bytes()
            .zip(token.bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0;
    if !same {
        return forbidden("no valid token: open the URL yajna serve --review printed");
    }
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok());
    let origin = headers.get(header::ORIGIN).and_then(|h| h.to_str().ok());
    match (host, origin) {
        (Some(h), Some(o)) if o == format!("http://{h}") || o == format!("https://{h}") => Ok(()),
        _ => forbidden("a write must come from the viewer this server serves"),
    }
}

fn error(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(serde_json::json!({ "error": msg.into() }))).into_response()
}

fn no_reviews() -> Response {
    error(StatusCode::NOT_FOUND, "reviews are not served here")
}

/// Run `f` on a blocking thread and answer with its JSON.
async fn blocking(f: impl FnOnce() -> Result<Value, String> + Send + 'static) -> Response {
    match tokio::task::spawn_blocking(f).await {
        Ok(Ok(v)) => Json(v).into_response(),
        Ok(Err(e)) => error(StatusCode::NOT_FOUND, e),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct ListQuery {
    limit: Option<usize>,
    cursor: Option<String>,
}

pub(crate) async fn list_handler(State(app): State<App>, Query(q): Query<ListQuery>) -> Response {
    let Some(r) = app.reviews.clone() else {
        return no_reviews();
    };
    let w = crate::pages::Window::new(q.limit, q.cursor);
    blocking(move || r.list(&w)).await
}

pub(crate) async fn inbox_handler(State(app): State<App>) -> Response {
    let Some(r) = app.reviews.clone() else {
        return no_reviews();
    };
    blocking(move || r.inbox()).await
}

pub(crate) async fn get_handler(State(app): State<App>, Path(id): Path<String>) -> Response {
    let Some(r) = app.reviews.clone() else {
        return no_reviews();
    };
    blocking(move || r.get(&id)).await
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
) -> Response {
    let Some(r) = app.reviews.clone() else {
        return no_reviews();
    };
    blocking(move || {
        let between = q.from.as_deref().zip(q.to.as_deref());
        r.file(&id, &q.path, q.old.as_deref(), q.work, between)
    })
    .await
}

/// A write's answer: its JSON, or the refusal with its status.
async fn written(f: impl FnOnce() -> Result<Value, WriteError> + Send + 'static) -> Response {
    match tokio::task::spawn_blocking(f).await {
        Ok(Ok(v)) => Json(v).into_response(),
        Ok(Err(WriteError::Conflict(m))) => error(StatusCode::CONFLICT, m),
        Ok(Err(WriteError::Refused(m))) => error(StatusCode::UNPROCESSABLE_ENTITY, m),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

/// `POST /api/reviews` `{branch}`: open a review of a branch, the one already open if there
/// is one (ADR-0040); `{target, title?}`: open a review of anything `review open` takes.
pub(crate) async fn open_handler(
    State(app): State<App>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if !app.local {
        if let Err((status, msg)) = may_write(app.token.as_deref(), &headers) {
            return error(status, msg);
        }
    }
    let Some(r) = app.reviews.clone() else {
        return no_reviews();
    };
    let field = |k: &str| {
        body[k]
            .as_str()
            .map(str::trim)
            .filter(|b| !b.is_empty())
            .map(str::to_string)
    };
    if let Some(branch) = field("branch") {
        return written(move || r.open_branch(&branch)).await;
    }
    let Some(target) = field("target") else {
        return error(
            StatusCode::BAD_REQUEST,
            "what is reviewed? a phase, a page, A..B or a branch",
        );
    };
    let title = field("title");
    written(move || r.open(&target, title.as_deref())).await
}

/// The strings of `body[key]`, an array.
fn strings(body: &Value, key: &str) -> Vec<String> {
    body[key]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// `POST /api/approve` `{ids}`: sign pages waiting for review.
pub(crate) async fn approve_handler(
    State(app): State<App>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if !app.local {
        if let Err((status, msg)) = may_write(app.token.as_deref(), &headers) {
            return error(status, msg);
        }
    }
    let Some(r) = app.reviews.clone() else {
        return no_reviews();
    };
    let ids = strings(&body, "ids");
    if ids.is_empty() {
        return error(StatusCode::BAD_REQUEST, "which pages?");
    }
    written(move || r.approve_pages(&ids)).await
}

/// `POST /api/decisions/accept` `{paths}`: accept proposed decision records.
pub(crate) async fn accept_handler(
    State(app): State<App>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    if !app.local {
        if let Err((status, msg)) = may_write(app.token.as_deref(), &headers) {
            return error(status, msg);
        }
    }
    let Some(r) = app.reviews.clone() else {
        return no_reviews();
    };
    let paths = strings(&body, "paths");
    if paths.is_empty() {
        return error(StatusCode::BAD_REQUEST, "which decisions?");
    }
    written(move || r.accept_decisions(&paths)).await
}

pub(crate) async fn write_handler(
    State(app): State<App>,
    Path((id, action)): Path<(String, String)>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    // on the owner's socket the socket's permissions decide (ADR-0036)
    if !app.local {
        if let Err((status, msg)) = may_write(app.token.as_deref(), &headers) {
            return error(status, msg);
        }
    }
    let Some(r) = app.reviews.clone() else {
        return no_reviews();
    };
    match tokio::task::spawn_blocking(move || r.write(&id, &action, &body)).await {
        Ok(Ok(v)) => Json(v).into_response(),
        Ok(Err(WriteError::Conflict(m))) => error(StatusCode::CONFLICT, m),
        Ok(Err(WriteError::Refused(m))) => error(StatusCode::UNPROCESSABLE_ENTITY, m),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::HeaderValue;
    use std::sync::Arc;

    /// A review store whose page is at version `v1`.
    struct Fake;

    impl Reviews for Fake {
        fn list(&self, _: &crate::pages::Window) -> Result<Value, String> {
            Ok(serde_json::json!([]))
        }
        fn get(&self, id: &str) -> Result<Value, String> {
            Ok(serde_json::json!({ "id": id, "version": "v1" }))
        }
        fn file(
            &self,
            _: &str,
            _: &str,
            _: Option<&str>,
            _: bool,
            _: Option<(&str, &str)>,
        ) -> Result<Value, String> {
            Ok(Value::Null)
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
            site: Arc::default(),
            site_page: Arc::new(|_| Ok(None)),
            hosts: Arc::default(),
            roots: Arc::default(),
            cache: Arc::default(),
            render: Arc::new(|_| Err(String::new())),
            notebook: Arc::default(),
            version: Arc::default(),
            reviews: Some(Arc::new(Fake)),
            pages: None,
            writes: None,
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

    async fn post(app: App, h: HeaderMap, version: &str) -> StatusCode {
        write_handler(
            State(app),
            Path(("REV-1".to_string(), "reply".to_string())),
            h,
            Json(serde_json::json!({ "version": version, "thread": "T1", "text": "x" })),
        )
        .await
        .status()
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
        let res = get_handler(State(app(None)), Path("REV-1".to_string())).await;
        assert_eq!(res.status(), StatusCode::OK);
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
