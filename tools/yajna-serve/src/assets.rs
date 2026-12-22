//! The web app (ADR-0041), built into `web/dist` by `nix run .#web` and embedded here.

use axum::body::Body;
use axum::extract::Path;
use axum::http::{header, HeaderValue};
use axum::response::Response;

use crate::not_found;

/// The web app (ADR-0041), built into `web/dist` by `nix run .#web`.
#[derive(rust_embed::RustEmbed)]
#[folder = "web/dist"]
pub(crate) struct Web;

/// The web app's page, for every route of it: the app reads the route from the address.
pub(crate) async fn web_index() -> Response {
    embedded(Web::get("index.html"), "index.html")
}

pub(crate) async fn web_asset(Path(name): Path<String>) -> Response {
    embedded(Web::get(&format!("assets/{name}")), &name)
}

pub(crate) fn embedded(f: Option<rust_embed::EmbeddedFile>, name: &str) -> Response {
    match f {
        Some(f) => {
            let mut res = Response::new(Body::from(f.data.into_owned()));
            res.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static(content_type(name)),
            );
            res.headers_mut()
                .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
            res
        }
        None => not_found(name),
    }
}

pub(crate) fn content_type(name: &str) -> &'static str {
    match name.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("svg") => "image/svg+xml",
        Some("css") => "text/css; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("png") => "image/png",
        _ => "application/octet-stream",
    }
}
