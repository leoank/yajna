//! The web app (ADR-0041), built into `web/dist` by `nix run .#web` and embedded here.

use axum::body::Body;
use axum::extract::Path;
use axum::http::{header, HeaderValue, Uri};
use axum::response::{IntoResponse, Response};

use crate::files::mime;
use crate::response::not_found;

/// The web app (ADR-0041), built into `web/dist` by `nix run .#web`.
#[derive(rust_embed::RustEmbed)]
#[folder = "web/dist"]
pub(crate) struct Web;

/// The web app's page, for every route of it: the app reads the route from the address.
pub(crate) async fn web_index(uri: Uri) -> Response {
    shell(uri.path())
}

/// The app's page for the address `path` below the notebook, whatever the status it goes with. The
/// page is told `path`, so that it knows where in its own address the notebook begins: at the
/// root, or under any prefix (`/n/<namespace>/`, `/w/<branch>/`, a relay's path).
pub(crate) fn shell(path: &str) -> Response {
    let page = Web::get("index.html").map(|f| f.data).unwrap_or_default();
    let below = path.replace('&', "&amp;").replace('"', "&quot;");
    let page = String::from_utf8_lossy(&page);
    let page = page.replacen(r#"data-below="/""#, &format!("data-below=\"{below}\""), 1);
    answer(page.into(), "index.html")
}

pub(crate) async fn web_asset(Path(name): Path<String>) -> Response {
    match Web::get(&format!("assets/{name}")) {
        Some(f) => answer(f.data.into_owned().into(), &name),
        None => not_found(format!("no file {name} in the app")).into_response(),
    }
}

fn answer(body: Body, name: &str) -> Response {
    let mut res = Response::new(body);
    let kind = mime(name).unwrap_or("application/octet-stream");
    let h = res.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(kind));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
    res
}
