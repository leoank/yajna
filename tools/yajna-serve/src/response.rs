//! One shape for what goes wrong: `{"error": "<what>"}` with its status under `/api/`, the app's
//! shell, which shows its not-found screen, under any other address.

use axum::extract::Request;
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum::Json;
use sha2::{Digest, Sha256};

use crate::assets::{shell_of_nothing, unless_kept};
use crate::reviews::WriteError;

/// A request that failed, and why.
#[derive(Debug)]
pub(crate) struct ApiError(pub(crate) StatusCode, pub(crate) String);

pub(crate) type Answer = Result<Response, ApiError>;

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (self.0, Json(serde_json::json!({ "error": self.1 }))).into_response()
    }
}

/// The notebook could not be read: the server's failure, not an address that names nothing.
impl From<String> for ApiError {
    fn from(why: String) -> ApiError {
        ApiError(StatusCode::INTERNAL_SERVER_ERROR, why)
    }
}

impl From<WriteError> for ApiError {
    fn from(e: WriteError) -> ApiError {
        match e {
            WriteError::Conflict(why) => ApiError(StatusCode::CONFLICT, why),
            WriteError::Refused(why) => ApiError(StatusCode::UNPROCESSABLE_ENTITY, why),
        }
    }
}

pub(crate) fn not_found(why: impl Into<String>) -> ApiError {
    ApiError(StatusCode::NOT_FOUND, why.into())
}

pub(crate) fn bad_request(why: impl Into<String>) -> ApiError {
    ApiError(StatusCode::BAD_REQUEST, why.into())
}

/// `f` on a blocking thread, as every read and write of files is.
pub(crate) async fn blocking<T, E>(
    f: impl FnOnce() -> Result<T, E> + Send + 'static,
) -> Result<T, ApiError>
where
    T: Send + 'static,
    E: Into<ApiError> + Send + 'static,
{
    match tokio::task::spawn_blocking(f).await {
        Ok(done) => done.map_err(Into::into),
        Err(e) => Err(e.to_string().into()),
    }
}

/// `f` on a blocking thread, and its JSON as the answer.
pub(crate) async fn json<T, E>(f: impl FnOnce() -> Result<T, E> + Send + 'static) -> Answer
where
    T: serde::Serialize + Send + 'static,
    E: Into<ApiError> + Send + 'static,
{
    blocking(f).await.map(|v| Json(v).into_response())
}

/// `json` for what the app asks for again and again: with its hash as its `ETag`, and only that nothing
/// changed when the client holds it already.
pub(crate) async fn json_unless_kept<T, E>(
    asked: &HeaderMap,
    f: impl FnOnce() -> Result<T, E> + Send + 'static,
) -> Answer
where
    T: serde::Serialize + Send + 'static,
    E: Into<ApiError> + Send + 'static,
{
    let (body, tag) = blocking(move || {
        let body = serde_json::to_vec(&f().map_err(Into::into)?).map_err(|e| e.to_string())?;
        let tag = format!("\"{:x}\"", Sha256::digest(&body));
        Ok::<_, ApiError>((body, tag))
    })
    .await?;
    let kind = [
        (header::CONTENT_TYPE, "application/json"),
        (header::CACHE_CONTROL, "no-cache"),
        (header::ETAG, tag.as_str()),
    ];
    Ok(unless_kept(asked, (kind, body).into_response()))
}

/// What answers at an address that has nothing: `path` is all of the address this router was
/// asked for, a prefix that names no notebook or worktree included, so that the app that shows
/// its not-found is the one that is there.
pub(crate) fn nothing_at(path: &str, e: ApiError) -> Response {
    if path.contains("/api/") || path.contains("/assets/") {
        e.into_response()
    } else {
        (e.0, shell_of_nothing(path)).into_response()
    }
}

/// The fallback of every router.
pub(crate) async fn nowhere(req: Request) -> Response {
    let path = req.uri().path();
    nothing_at(path, not_found(format!("nothing at {path}")))
}

/// A refusal that axum words itself (a query that does not parse, a method that is not there) in
/// the shape of the rest.
pub(crate) async fn errors_as_json(req: Request, next: Next) -> Response {
    let api = req.uri().path().starts_with("/api/");
    let res = next.run(req).await;
    let status = res.status();
    let ours = |t: &str| t.starts_with("application/json") || t.starts_with("text/html");
    let kind = res.headers().get(header::CONTENT_TYPE);
    let ours = kind.and_then(|t| t.to_str().ok()).is_some_and(ours);
    if !api || ours || !(status.is_client_error() || status.is_server_error()) {
        return res;
    }
    // a range past the end of a file says which bytes there are, in its headers
    if status == StatusCode::RANGE_NOT_SATISFIABLE {
        return res;
    }
    let (parts, body) = res.into_parts();
    let said = axum::body::to_bytes(body, 64 << 10).await;
    let said = String::from_utf8_lossy(&said.unwrap_or_default()).into_owned();
    let said = match said.trim() {
        "" => status.canonical_reason().unwrap_or("refused").to_string(),
        said => said.to_string(),
    };
    let mut res = ApiError(status, said).into_response();
    if let Some(allow) = parts.headers.get(header::ALLOW) {
        res.headers_mut().insert(header::ALLOW, allow.clone());
    }
    res
}
