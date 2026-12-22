//! Who may reach a server and who may write to it: the `Host` a request names, the token and the
//! `Origin` of a write.

use axum::extract::{Request, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::App;

pub(crate) fn same(a: &str, b: &str) -> bool {
    // compared in full whatever the first difference, so the time taken says nothing
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |acc, (x, y)| acc | (x ^ y))
            == 0
}

/// Answer only requests addressed to a loopback name or a configured tunnel name, so a web
/// page in the same browser cannot reach the server through DNS rebinding.
pub(crate) async fn check_host(State(app): State<App>, req: Request, next: Next) -> Response {
    if host_allowed(req.headers(), &app.hosts) {
        next.run(req).await
    } else {
        (
            StatusCode::FORBIDDEN,
            "yajna serve answers to localhost only; pass --host <name> for a tunnel\n",
        )
            .into_response()
    }
}

pub(crate) fn host_allowed(headers: &HeaderMap, extra: &[String]) -> bool {
    let Some(host) = headers.get(header::HOST).and_then(|h| h.to_str().ok()) else {
        return false;
    };
    // strip the port: `[::1]:8765`, `localhost:8765`
    let name = match host.strip_prefix('[') {
        Some(rest) => rest.split(']').next().unwrap_or(""),
        None => host.split(':').next().unwrap_or(""),
    };
    ["localhost", "127.0.0.1", "::1"]
        .iter()
        .any(|n| name.eq_ignore_ascii_case(n))
        || extra.iter().any(|n| name.eq_ignore_ascii_case(n))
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
