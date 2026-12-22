//! Who may reach a server and who may write to it: the `Host` a request names, the token it
//! brings (a header, a cookie, or `?token=` in the address it was opened by) and the `Origin` of a
//! write.

use std::sync::Arc;

use axum::extract::{FromRef, FromRequestParts, Request, State};
use axum::http::request::Parts;
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use crate::response::ApiError;
use crate::App;

/// Whether two tokens are the same, compared in full whatever the first difference, so that the
/// time taken says nothing.
pub(crate) fn same(a: &str, b: &str) -> bool {
    let differ = |acc: u8, (x, y): (u8, u8)| acc | (x ^ y);
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0, differ) == 0
}

/// A header's value, `""` without one.
pub(crate) fn header_of(headers: &HeaderMap, name: impl header::AsHeaderName) -> &str {
    headers
        .get(name)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
}

/// `n` bytes from the system's random source, in hex: a token, a login's secrets.
pub fn random_hex(n: usize) -> Result<String, String> {
    let mut bytes = vec![0u8; n];
    getrandom::fill(&mut bytes).map_err(|e| format!("no random source: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// The token the app sends with each request.
pub(crate) fn token_header(headers: &HeaderMap) -> &str {
    header_of(headers, "x-yajna-token")
}

/// The value of the cookie `name`, `""` without one.
pub(crate) fn cookie<'a>(headers: &'a HeaderMap, name: &str) -> &'a str {
    let all = headers.get_all(header::COOKIE).iter();
    all.filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|c| c.trim().split_once('='))
        .find_map(|(k, v)| (k == name).then_some(v))
        .unwrap_or("")
}

/// `name=token` for this server alone: no script reads it, no other site sends it.
pub(crate) fn set_cookie(res: &mut Response, name: &str, token: &str) {
    let set = format!("{name}={token}; Path=/; HttpOnly; SameSite=Strict");
    if let Ok(v) = HeaderValue::from_str(&set) {
        res.headers_mut().append(header::SET_COOKIE, v);
    }
}

/// The token in an address's query, `?token=`, `""` without one.
pub(crate) fn token_in(query: Option<&str>) -> &str {
    let mut pairs = query.unwrap_or("").split('&');
    pairs.find_map(|kv| kv.strip_prefix("token=")).unwrap_or("")
}

pub(crate) fn reads(method: &Method) -> bool {
    matches!(*method, Method::GET | Method::HEAD)
}

/// Whether a write comes from a page this server served: its `Origin` is the host it was sent to,
/// over http or, through a tunnel, https.
pub(crate) fn from_here(headers: &HeaderMap) -> bool {
    let (host, origin) = (
        header_of(headers, header::HOST),
        header_of(headers, header::ORIGIN),
    );
    let page = origin
        .strip_prefix("http://")
        .or(origin.strip_prefix("https://"));
    !host.is_empty() && page == Some(host)
}

/// Who may write to a server: anyone on the owner's unix socket (ADR-0036), else who brings the
/// token `yajna serve --review` printed, from the app it serves (ADR-0040).
#[derive(Clone)]
pub struct Writes {
    pub(crate) token: Arc<Option<String>>,
    pub(crate) local: bool,
}

/// A request that may write: an argument of every handler that does.
pub(crate) struct Owner;

impl<S> FromRequestParts<S> for Owner
where
    S: Send + Sync,
    Writes: FromRef<S>,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Owner, ApiError> {
        let w = Writes::from_ref(state);
        let refused = |why: &str| Err(ApiError(StatusCode::FORBIDDEN, why.to_string()));
        match &*w.token {
            _ if w.local => Ok(Owner),
            None => refused("this server is read-only"),
            Some(token) if !same(token_header(&parts.headers), token) => {
                refused("this page may only read: open the address yajna serve --review printed")
            }
            Some(_) if !from_here(&parts.headers) => {
                refused("a write must come from the app this server serves")
            }
            Some(_) => Ok(Owner),
        }
    }
}

/// Answer only requests addressed to a loopback name or a configured tunnel name, so a web
/// page in the same browser cannot reach the server through DNS rebinding.
pub(crate) async fn check_host(State(app): State<App>, req: Request, next: Next) -> Response {
    if host_allowed(req.headers(), &app.hosts) {
        next.run(req).await
    } else {
        let why = "yajna serve answers to localhost only; pass --host <name> for a tunnel";
        ApiError(StatusCode::FORBIDDEN, why.to_string()).into_response()
    }
}

pub(crate) fn host_allowed(headers: &HeaderMap, extra: &[String]) -> bool {
    let host = header_of(headers, header::HOST);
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
