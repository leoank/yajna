//! The JSON API of the notebook's pages that the web app reads (ADR-0041): the overview,
//! pages by type or project, one page with its fields, rendered body, children and
//! backlinks, the log, the tasks, and search across them.
//!
//! The crate does not know what a page is: the CLI hands it a [`Pages`] that answers from
//! the notebook's index, and this module does HTTP. Everything here is read-only.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::Deserialize;
use serde_json::Value;

use crate::App;

/// A project's own worktree, read by the views of *All projects* so they show its current
/// state rather than the served checkout's copy (ADR-0043).
#[derive(Clone, Debug)]
pub struct Elsewhere {
    /// the worktree's notebook root
    pub root: std::path::PathBuf,
    /// the project's ID and slug
    pub project: String,
    pub slug: String,
    /// the worktree's name, its branch
    pub worktree: String,
}

/// A window of a list (ADR-0053): at most `limit` items after the item `cursor` names. Every
/// list answers `{items, next, total}`, `next` the cursor of the window after this one or
/// null.
#[derive(Clone, Debug)]
pub struct Window {
    pub limit: usize,
    pub cursor: Option<String>,
}

/// How many items a list gives when not asked, and at most.
pub const DEFAULT_LIMIT: usize = 100;
pub const MAX_LIMIT: usize = 500;

impl Window {
    pub fn new(limit: Option<usize>, cursor: Option<String>) -> Window {
        Window {
            limit: limit.unwrap_or(DEFAULT_LIMIT).clamp(1, MAX_LIMIT),
            cursor: cursor.filter(|c| !c.is_empty()),
        }
    }
}

/// The notebook side of the pages, implemented by the CLI. Every method runs on a blocking
/// thread and answers JSON in the shapes `docs/files-viewer.md` 5.2 gives.
pub trait Pages: Send + Sync {
    /// the notebook: its name and shape, its projects with their progress, how many pages
    /// of each type it has, the latest log lines; each project in `elsewhere` counted, and
    /// its lines read, from its own worktree
    fn overview(&self, elsewhere: &[Elsewhere]) -> Result<Value, String>;
    /// pages of a type, of a project, of an experiment, or any of these together; newest
    /// first, a window of them
    fn list(
        &self,
        kind: Option<&str>,
        project: Option<&str>,
        experiment: Option<&str>,
        w: &Window,
    ) -> Result<Value, String>;
    /// one page, `None` when no page has that ID
    fn page(&self, id: &str) -> Result<Option<Value>, String>;
    /// log lines newest first, a window of them, with the lines of each project in
    /// `elsewhere` from its own worktree merged in
    fn log(&self, w: &Window, elsewhere: &[Elsewhere]) -> Result<Value, String>;
    /// the checkboxes of the notebook, open ones, or all with `done`; a window of them
    fn tasks(&self, done: bool, w: &Window) -> Result<Value, String>;
    /// the pages with every word of `q` in them (words begun count), newest first or, with
    /// `rank`, the best first, each with the passage of its text where the words are; with
    /// `log`, the log lines with them instead, newest first; a window of them
    fn search(&self, q: &str, log: bool, rank: bool, w: &Window) -> Result<Value, String>;
    /// a lab's projects: `[{id, slug, title, status, folders: [{label, path}]}]`, the
    /// folders as paths in the files view; empty in a `project` notebook (ADR-0043)
    fn projects(&self) -> Result<Value, String>;
}

fn error(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(serde_json::json!({ "error": msg.into() }))).into_response()
}

async fn answer(
    app: App,
    f: impl FnOnce(&dyn Pages) -> Result<Option<Value>, String> + Send + 'static,
) -> Response {
    let Some(p) = app.pages.clone() else {
        return error(StatusCode::NOT_FOUND, "this server has no notebook pages");
    };
    match tokio::task::spawn_blocking(move || f(p.as_ref())).await {
        Ok(Ok(Some(v))) => Json(v).into_response(),
        Ok(Ok(None)) => error(StatusCode::NOT_FOUND, "no such page"),
        Ok(Err(e)) => error(StatusCode::INTERNAL_SERVER_ERROR, e),
        Err(e) => error(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

pub(crate) async fn overview_handler(State(app): State<App>) -> Response {
    let wt = app.worktrees.clone();
    answer(app, move |p| {
        let elsewhere = wt.map(|w| w.elsewhere(p)).unwrap_or_default();
        p.overview(&elsewhere).map(Some)
    })
    .await
}

#[derive(Deserialize)]
pub(crate) struct ListQuery {
    #[serde(rename = "type")]
    kind: Option<String>,
    project: Option<String>,
    experiment: Option<String>,
    limit: Option<usize>,
    cursor: Option<String>,
}

pub(crate) async fn list_handler(State(app): State<App>, Query(q): Query<ListQuery>) -> Response {
    let w = Window::new(q.limit, q.cursor.clone());
    answer(app, move |p| {
        p.list(
            q.kind.as_deref(),
            q.project.as_deref(),
            q.experiment.as_deref(),
            &w,
        )
        .map(Some)
    })
    .await
}

pub(crate) async fn page_handler(State(app): State<App>, Path(id): Path<String>) -> Response {
    answer(app, move |p| p.page(&id)).await
}

#[derive(Deserialize)]
pub(crate) struct LogQuery {
    limit: Option<usize>,
    cursor: Option<String>,
}

pub(crate) async fn log_handler(State(app): State<App>, Query(q): Query<LogQuery>) -> Response {
    let w = Window::new(q.limit, q.cursor);
    let wt = app.worktrees.clone();
    answer(app, move |p| {
        let elsewhere = wt.map(|w| w.elsewhere(p)).unwrap_or_default();
        p.log(&w, &elsewhere).map(Some)
    })
    .await
}

#[derive(Deserialize)]
pub(crate) struct TasksQuery {
    done: Option<bool>,
    limit: Option<usize>,
    cursor: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct SearchQuery {
    q: Option<String>,
    limit: Option<usize>,
    cursor: Option<String>,
    /// `rank` for the best first; newest first otherwise (ank, ADR-0053)
    order: Option<String>,
    /// `log` for log lines; pages otherwise
    #[serde(rename = "in")]
    within: Option<String>,
}

pub(crate) async fn search_handler(
    State(app): State<App>,
    Query(q): Query<SearchQuery>,
) -> Response {
    let text = q.q.unwrap_or_default();
    let w = Window::new(q.limit, q.cursor);
    let (log, rank) = (
        q.within.as_deref() == Some("log"),
        q.order.as_deref() == Some("rank"),
    );
    answer(app, move |p| p.search(&text, log, rank, &w).map(Some)).await
}

pub(crate) async fn tasks_handler(State(app): State<App>, Query(q): Query<TasksQuery>) -> Response {
    let w = Window::new(q.limit, q.cursor);
    answer(app, move |p| p.tasks(q.done.unwrap_or(false), &w).map(Some)).await
}
