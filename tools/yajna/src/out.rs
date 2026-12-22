//! What a command says and where it says it (ADR-0058): its result on stdout, with `println!`
//! or as a list from here, and what it has to say about it on stderr, so that
//! `f=$(yajna … | tail -1)` gets a path and nothing else.

use std::fmt::Display;

use serde_json::{json, Value};
use yajna_serve::pages::Listed;

/// Marks an error as a mistake on the command line, for `main` to exit with 2 as the parser
/// does: every error here is a `String`, and few of them need more than their words.
pub const USAGE: &str = "\u{1}";

/// An error for a command line that cannot be right, whatever the notebook holds.
pub fn usage(said: impl Display) -> String {
    format!("{USAGE}{said}")
}

/// Say what stopped a command; the exit code that goes with it.
pub fn error(said: &str) -> i32 {
    eprintln!("error: {}", said.replace(USAGE, ""));
    if said.contains(USAGE) {
        2
    } else {
        1
    }
}

/// Something the reader may want to know.
pub fn note(said: impl Display) {
    eprintln!("note: {said}");
}

/// What to do now.
pub fn next(said: impl Display) {
    eprintln!("next: {said}");
}

/// Something wrong that did not stop the command.
pub fn warn(said: impl Display) {
    eprintln!("warning: {said}");
}

/// A command's result as JSON.
pub fn json(value: &Value) {
    println!("{value:#}");
}

/// A list: each row as JSON and as its line. As JSON it is the window the app's API answers
/// for a list (ADR-0053), with all of it in one. An empty one says so to the reader, not to
/// the pipe.
pub fn list(as_json: bool, rows: Vec<(Value, String)>, none: &str) {
    if as_json {
        let total = Some(rows.len());
        let items = rows.into_iter().map(|(v, _)| v).collect();
        let next = None;
        json(&json!(Listed { items, next, total }));
    } else if rows.is_empty() {
        eprintln!("{none}");
    } else {
        for (_, line) in rows {
            println!("{line}");
        }
    }
}

/// Each row as a line of columns as wide as their widest cell, two spaces apart.
pub fn columns(rows: &[Vec<String>]) -> Vec<String> {
    let mut widths: Vec<usize> = Vec::new();
    for row in rows {
        widths.resize(widths.len().max(row.len()), 0);
        for (w, cell) in widths.iter_mut().zip(row) {
            *w = (*w).max(cell.chars().count());
        }
    }
    let line = |row: &Vec<String>| {
        let cells = row.iter().zip(&widths);
        let line: String = cells.map(|(cell, w)| format!("{cell:<w$}  ")).collect();
        line.trim_end().to_string()
    };
    rows.iter().map(line).collect()
}

/// `list`, a row's line given as its columns.
pub fn list_columns(as_json: bool, rows: Vec<(Value, Vec<String>)>, none: &str) {
    let (values, cells): (Vec<Value>, Vec<Vec<String>>) = rows.into_iter().unzip();
    let lines = columns(&cells);
    list(as_json, values.into_iter().zip(lines).collect(), none);
}
