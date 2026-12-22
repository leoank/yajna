//! The classic site's pages, for links made before the app (`yajna site` writes them).

use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderValue};
use axum::response::Response;

use crate::files::mime;
use crate::response::{not_found, nothing_at};
use crate::App;

pub(crate) async fn page(State(app): State<App>, Path(name): Path<String>) -> Response {
    // only files directly under the site directory
    if name.contains(['/', '\\']) || name.contains("..") {
        return nothing_at("/", not_found(format!("nothing at /{name}")));
    }
    let site_page = app.site_page.clone();
    let asked = name.clone();
    let rendered = match tokio::task::spawn_blocking(move || site_page(&asked)).await {
        Ok(Ok(page)) => page,
        Ok(Err(e)) => {
            eprintln!("render {name}: {e}");
            None
        }
        Err(e) => {
            eprintln!("render {name}: {e}");
            None
        }
    };
    let bytes = match rendered {
        Some(b) => Ok(b),
        None => tokio::fs::read(app.site.join(&name)).await,
    };
    match bytes {
        Ok(bytes) => {
            let mut res = Response::new(Body::from(bytes));
            let h = res.headers_mut();
            h.insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static(mime(&name).unwrap_or("application/octet-stream")),
            );
            h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
            res
        }
        Err(_) => nothing_at("/", not_found(format!("nothing at /{name}"))),
    }
}
