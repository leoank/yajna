//! The routes of lessons (ADR-0062): the lessons of a notebook, one lesson with what was said in it,
//! and what the learner sends.
//!
//! The crate does not know what a lesson is: the CLI hands it a [`Lessons`] that reads and writes
//! the notebook, and this module does HTTP. Who may write is the reviews' rule (`auth`), and each write
//! carries an `id` of the client's and is applied once (`writes`).

use std::path::PathBuf;
use std::sync::Arc;

use axum::extract::{Path, Query, State};
use axum::http::HeaderValue;
use axum::response::IntoResponse;
use axum::Json;
use serde_json::Value;

use crate::auth::Owner;
use crate::pages::Window;
use crate::response::{blocking, json, not_found, Answer, ApiError};
use crate::reviews::WriteError;
use crate::writes::{once, taken_id};
use crate::App;

/// The notebook side of lessons, implemented by the CLI. Every method runs on a blocking thread.
pub trait Lessons: Send + Sync {
    /// the lessons, those that wait for the learner first; with `open`, those not over; with
    /// `project`, an ID, those of its work: a window of them, `{items, next, total}`
    fn list(&self, w: &Window, open: bool, project: Option<&str>) -> Result<Value, String>;
    /// one lesson: its page's fields, its plan, its stage, the state of its teacher, its `version`
    /// and its blocks: those after `after`, and those before it that show more now than they did;
    /// `None` when no lesson has that ID
    fn get(&self, id: &str, after: u64) -> Result<Option<Value>, String>;
    /// start a lesson: `{goal, about?, files?}`, `about` pages by ID and files from the notebook's
    /// root, `files` those by their path in the files view; the lesson, as `get` gives it
    fn start(&self, body: &Value) -> Result<Value, WriteError>;
    /// what the learner does in a lesson, `action` with its fields in `body`; the lesson's new blocks
    fn write(&self, id: &str, action: &str, body: &Value) -> Result<Value, WriteError>;
    /// start or wake a lesson's teacher, or with `{request, allow}` answer what it asks to be allowed; the
    /// lesson without its blocks. It may take as long as a hub does, and nothing else waits for it
    fn teacher(&self, id: &str, body: &Value) -> Result<Value, WriteError>;
    /// where each lesson stands, or the one named, for following them: a JSON array of `{id, n,
    /// waits, teacher}`, `n` the number of its last block
    fn states(&self, id: Option<&str>) -> Result<Value, String>;
    /// the file the ids of applied writes are kept in
    fn ledger(&self) -> PathBuf;
}

fn lessons(app: &App) -> Result<Arc<dyn Lessons>, ApiError> {
    let served = app.lessons.clone();
    served.ok_or_else(|| not_found("lessons are not served here"))
}

#[derive(serde::Deserialize)]
pub(crate) struct ListQuery {
    #[serde(default)]
    open: String,
    project: Option<String>,
    limit: Option<usize>,
    cursor: Option<String>,
}

pub(crate) async fn list_handler(State(app): State<App>, Query(q): Query<ListQuery>) -> Answer {
    let l = lessons(&app)?;
    let w = Window::new(q.limit, q.cursor);
    let open = matches!(q.open.as_str(), "1" | "true");
    json(move || l.list(&w, open, q.project.as_deref())).await
}

#[derive(serde::Deserialize)]
pub(crate) struct AfterQuery {
    #[serde(default)]
    after: u64,
}

pub(crate) async fn get_handler(
    State(app): State<App>,
    Path(id): Path<String>,
    Query(q): Query<AfterQuery>,
) -> Answer {
    let l = lessons(&app)?;
    json(move || {
        l.get(&id, q.after)?
            .ok_or_else(|| not_found(format!("no lesson {id}")))
    })
    .await
}

/// Apply a write once per the `id` in its body.
async fn write(
    l: Arc<dyn Lessons>,
    what: String,
    mut body: Value,
    f: impl FnOnce(&dyn Lessons, &Value) -> Result<Value, WriteError> + Send + 'static,
) -> Answer {
    let id = taken_id(&mut body)?;
    let done = blocking(move || once(&l.ledger(), &what, &id, &body, || f(l.as_ref(), &body)));
    let (v, replayed) = done.await?;
    let mut res = Json(v).into_response();
    if replayed {
        let yes = HeaderValue::from_static("true");
        res.headers_mut().insert("x-yajna-replayed", yes);
    }
    Ok(res)
}

/// `POST /api/lessons` `{id, goal, about?, files?}`.
pub(crate) async fn start_handler(
    State(app): State<App>,
    _: Owner,
    Json(body): Json<Value>,
) -> Answer {
    let l = lessons(&app)?;
    write(l, "lesson".to_string(), body, |l, body| l.start(body)).await
}

/// `POST /api/lessons/<ID>/<action>` `{id, …}`.
pub(crate) async fn write_handler(
    State(app): State<App>,
    Path((lesson, action)): Path<(String, String)>,
    _: Owner,
    Json(body): Json<Value>,
) -> Answer {
    let l = lessons(&app)?;
    if action == "teacher" {
        return json(move || l.teacher(&lesson, &body)).await;
    }
    let what = format!("{lesson}/{action}");
    write(l, what, body, move |l, body| {
        l.write(&lesson, &action, body)
    })
    .await
}
