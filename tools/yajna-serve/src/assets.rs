//! The web app (ADR-0041), built into `web/dist` by `nix run .#web` and embedded here.

use axum::body::{Body, Bytes};
use axum::extract::Path;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use sha2::{Digest, Sha256};

use crate::auth::header_of;
use crate::files::mime;
use crate::response::not_found;

/// The web app (ADR-0041), built into `web/dist` by `nix run .#web`.
#[derive(rust_embed::RustEmbed)]
#[folder = "web/dist"]
pub(crate) struct Web;

/// The web app's page, for every route of it: the app reads the route from the address.
pub(crate) async fn web_index(uri: Uri, headers: HeaderMap) -> Response {
    unless_kept(&headers, shell(uri.path()))
}

/// The app's page for the address `path` below the notebook. The page is told `path`, so that it
/// knows where in its own address the notebook begins: at the root, or under any prefix
/// (`/n/<namespace>/`, `/w/<branch>/`, a relay's path).
pub(crate) fn shell(path: &str) -> Response {
    index(path, "")
}

/// The app's page at an address that has nothing, `path` as for `shell`. The page is told that too:
/// `/log` on a node's port reads as a route of the app, and there is no notebook there to show.
pub(crate) fn shell_of_nothing(path: &str) -> Response {
    index(path, " data-missing")
}

fn index(path: &str, and: &str) -> Response {
    let page = Web::get("index.html").map(|f| f.data).unwrap_or_default();
    let below = path.replace('&', "&amp;").replace('"', "&quot;");
    let page = String::from_utf8_lossy(&page);
    let page = page.replacen(
        r#"data-below="/""#,
        &format!("data-below=\"{below}\"{and}"),
        1,
    );
    let hash = Sha256::digest(page.as_bytes()).into();
    answer(page.into(), "index.html", hash)
}

/// A file of the app. All but one (`index.html`) have a hash of what they hold in their name
/// (`web/build.sh`), so a browser asks for each once.
pub(crate) async fn web_asset(Path(name): Path<String>, headers: HeaderMap) -> Response {
    let Some(f) = Web::get(&format!("assets/{name}")) else {
        return not_found(format!("no file {name} in the app")).into_response();
    };
    let mut res = answer(f.data.into_owned().into(), &name, f.metadata.sha256_hash());
    let kept = "public, max-age=31536000, immutable";
    res.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(kept));
    unless_kept(&headers, res)
}

/// One of the app's files, its hash as its `ETag`.
fn answer(body: Bytes, name: &str, hash: [u8; 32]) -> Response {
    let mut res = Response::new(Body::from(body));
    let kind = mime(name).unwrap_or("application/octet-stream");
    let tag: String = hash[..16].iter().map(|b| format!("{b:02x}")).collect();
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    if let Ok(tag) = HeaderValue::from_str(&format!("\"{tag}\"")) {
        h.insert(header::ETAG, tag);
    }
    res
}

/// `res`, or that nothing changed when the browser holds the same file already.
pub(crate) fn unless_kept(asked: &HeaderMap, mut res: Response) -> Response {
    let held = header_of(asked, header::IF_NONE_MATCH);
    let tag = header_of(res.headers(), header::ETAG);
    if !tag.is_empty() && held.split(',').any(|t| t.trim() == tag) {
        *res.status_mut() = StatusCode::NOT_MODIFIED;
        *res.body_mut() = Body::empty();
    }
    res
}
