//! Writes to the notebook over HTTP (ADR-0036, ADR-0045): a log line, a todo, a new page.
//! Appends and new pages only; nothing is rewritten and nothing is committed.
//!
//! `POST /api/log` `{id, text, project?, author?}`, `POST /api/tasks` `{id, text, project?,
//! due?, priority?}` and `POST /api/pages` `{id, type, title, project?, experiment?, kind?,
//! author?}`. They follow the reviews' rule for who may write: the owner's socket, or
//! `--review`'s token and origin over TCP.
//!
//! `id` is the client's name for the write. A write whose `id` was applied before is not
//! applied again: the answer it got the first time is given again, with
//! `X-Yajna-Replayed: true` (a phone that lost the answer retries). The ids applied are kept
//! in a ledger file the notebook side names, outside the repo, so a retry after the service
//! was stopped and started again is still recognised.
//!
//! The crate does not know what a log line or a page is: the CLI hands it a [`Writes`].

use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use axum::extract::State;
use axum::http::{HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::Value;

use crate::auth::may_write;
use crate::reviews::WriteError;
use crate::App;

/// The notebook side of the writes, implemented by the CLI. Every method runs on a
/// blocking thread.
pub trait Writes: Send + Sync {
    /// apply `what` (`log`, `todo` or `page`) with its fields in `body`; what was written
    fn write(&self, what: &str, body: &Value) -> Result<Value, WriteError>;
    /// the file the ids of applied writes are kept in, one per notebook checkout
    fn ledger(&self) -> PathBuf;
}

/// How long an applied id is remembered: far longer than any retry.
const KEEP_SECS: u64 = 30 * 24 * 3600;
/// The ledger is pruned of older ids when it grows past this.
const PRUNE_AT: u64 = 256 * 1024;

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// A client's write id: 1 to 128 letters, digits and `._:-`.
fn valid_id(id: &str) -> bool {
    (1..=128).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:-".contains(&b))
}

/// Apply `f` once per `id`: under an exclusive lock on the ledger, an id already there
/// gives its first answer back (`true`) unless it was used for a different write; else
/// `f` runs and its answer is recorded. A refused write is not recorded, so the client
/// can correct it and send it again under the same id.
pub(crate) fn once(
    ledger: &Path,
    what: &str,
    id: &str,
    body: &Value,
    f: impl FnOnce() -> Result<Value, WriteError>,
) -> Result<(Value, bool), WriteError> {
    let err = |e: std::io::Error| WriteError::Refused(format!("{}: {e}", ledger.display()));
    if let Some(dir) = ledger.parent() {
        fs::create_dir_all(dir).map_err(err)?;
    }
    let mut file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(ledger)
        .map_err(err)?;
    file.lock().map_err(err)?;
    let mut text = String::new();
    file.read_to_string(&mut text).map_err(err)?;
    let seen = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok());
    for e in seen {
        if e["id"] == id {
            if e["what"] != what || e["body"] != *body {
                return Err(WriteError::Conflict(format!(
                    "write id {id} was used for another write"
                )));
            }
            return Ok((e["result"].clone(), true));
        }
    }
    let result = f()?;
    let entry =
        serde_json::json!({ "id": id, "at": now(), "what": what, "body": body, "result": result });
    file.seek(SeekFrom::End(0)).map_err(err)?;
    file.write_all(format!("{entry}\n").as_bytes())
        .map_err(err)?;
    // the ledger keeps a month of ids
    if file.metadata().map(|m| m.len()).unwrap_or(0) > PRUNE_AT {
        let cut = now().saturating_sub(KEEP_SECS);
        let kept: String = text
            .lines()
            .filter(|l| {
                serde_json::from_str::<Value>(l)
                    .ok()
                    .and_then(|e| e["at"].as_u64())
                    .is_some_and(|at| at >= cut)
            })
            .map(|l| format!("{l}\n"))
            .chain(std::iter::once(format!("{entry}\n")))
            .collect();
        file.seek(SeekFrom::Start(0)).map_err(err)?;
        file.write_all(kept.as_bytes()).map_err(err)?;
        file.set_len(kept.len() as u64).map_err(err)?;
    }
    Ok((result, false))
}

fn error(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(serde_json::json!({ "error": msg.into() }))).into_response()
}

async fn handle(app: App, headers: HeaderMap, what: &'static str, body: Value) -> Response {
    // on the owner's socket the socket's permissions decide (ADR-0036)
    if !app.local {
        if let Err((status, msg)) = may_write(app.token.as_deref(), &headers) {
            return error(status, msg);
        }
    }
    let Some(w) = app.writes.clone() else {
        return error(
            StatusCode::NOT_FOUND,
            "this server does not write to a notebook",
        );
    };
    let Some(id) = body["id"]
        .as_str()
        .filter(|i| valid_id(i))
        .map(str::to_string)
    else {
        return error(
            StatusCode::BAD_REQUEST,
            "a write needs an id of its own: 1 to 128 letters, digits and ._:-",
        );
    };
    let done = tokio::task::spawn_blocking(move || {
        let mut fields = body.clone();
        if let Some(m) = fields.as_object_mut() {
            m.remove("id");
        }
        once(&w.ledger(), what, &id, &fields, || w.write(what, &fields))
    })
    .await;
    match done {
        Ok(Ok((v, replayed))) => {
            let mut res = Json(v).into_response();
            if replayed {
                res.headers_mut()
                    .insert("x-yajna-replayed", HeaderValue::from_static("true"));
            }
            res
        }
        Ok(Err(WriteError::Conflict(m))) => error(StatusCode::CONFLICT, m),
        Ok(Err(WriteError::Refused(m))) => error(StatusCode::UNPROCESSABLE_ENTITY, m),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

pub(crate) async fn log_handler(
    State(app): State<App>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    handle(app, headers, "log", body).await
}

pub(crate) async fn todo_handler(
    State(app): State<App>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    handle(app, headers, "todo", body).await
}

pub(crate) async fn page_handler(
    State(app): State<App>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Response {
    handle(app, headers, "page", body).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A fresh directory for one test's ledger.
    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("yajna-writes-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn a_write_is_applied_once_per_id() {
        let ledger = dir("once").join("state/writes.jsonl");
        let applied = AtomicUsize::new(0);
        let body = serde_json::json!({ "text": "fed the cells" });
        let apply = || {
            applied.fetch_add(1, Ordering::SeqCst);
            Ok(serde_json::json!({ "line": "- 10:00 fed the cells" }))
        };
        let (first, replayed) = once(&ledger, "log", "w1", &body, apply).unwrap();
        assert!(!replayed);
        // the retry gets the same answer and writes nothing
        let (again, replayed) = once(&ledger, "log", "w1", &body, apply).unwrap();
        assert!(replayed);
        assert_eq!(first, again);
        assert_eq!(applied.load(Ordering::SeqCst), 1);
        // the same id for something else is refused
        let other = serde_json::json!({ "text": "something else" });
        assert!(matches!(
            once(&ledger, "log", "w1", &other, apply),
            Err(WriteError::Conflict(_))
        ));
        // another id is another write
        once(&ledger, "log", "w2", &body, apply).unwrap();
        assert_eq!(applied.load(Ordering::SeqCst), 2);
        // a refused write is not remembered
        let refuse = || Err(WriteError::Refused("no text".into()));
        assert!(once(&ledger, "log", "w3", &body, refuse).is_err());
        once(&ledger, "log", "w3", &body, apply).unwrap();
        assert_eq!(applied.load(Ordering::SeqCst), 3);
    }

    #[test]
    fn retries_sent_at_once_apply_once() {
        let ledger = dir("at-once").join("writes.jsonl");
        let applied = AtomicUsize::new(0);
        let body = serde_json::json!({ "text": "x" });
        std::thread::scope(|s| {
            for _ in 0..8 {
                s.spawn(|| {
                    once(&ledger, "log", "same", &body, || {
                        applied.fetch_add(1, Ordering::SeqCst);
                        Ok(Value::Null)
                    })
                    .unwrap()
                });
            }
        });
        assert_eq!(applied.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn ids_are_short_and_plain() {
        assert!(valid_id("2f1c9a4e-7b1d-4c55-9a1e-2b9d6f0c1a3b"));
        assert!(valid_id("phone:42.1"));
        assert!(!valid_id(""));
        assert!(!valid_id("a/b"));
        assert!(!valid_id(&"x".repeat(129)));
    }
}
