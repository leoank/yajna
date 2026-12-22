//! `yajna data`: large files in Xet-format stores (docs/data.md, ADR-0035). A store is a
//! directory of xorbs and shards with two indexes, `files/` (a file's recipe) and
//! `chunks/` (where a chunk eligible for dedup lookups lives), here or on another machine
//! over plain ssh (`sh`, `tar` and a disk there, nothing else); an ART page names a file by
//! its Xet hash. `add` writes to this machine's `local` store, `push` and `pull` copy
//! between stores, `get` writes files out, `status` says who holds what.

pub(crate) mod add;
pub(crate) mod free;
pub(crate) mod pages;
pub(crate) mod progress;
pub(crate) mod store;
pub(crate) mod transfer;

use crate::cli::DataAction;
use crate::data::add::add;
use crate::data::free::{drop_cmd, free};
use crate::data::transfer::{get, pull, push, status};
use crate::large::check;
use crate::vault::{Res, Vault};

pub fn run(vault: &Vault, action: &DataAction) -> Res<i32> {
    match action {
        DataAction::Add {
            paths,
            art,
            project,
            run,
            title,
            to,
        } => add(
            vault,
            paths,
            art.as_deref(),
            project.as_deref(),
            run.as_deref(),
            title.as_deref(),
            to.as_deref(),
        ),
        DataAction::Push { targets, to } => push(vault, targets, to.as_deref()),
        DataAction::Pull { targets, from } => pull(vault, targets, from.as_deref()),
        DataAction::Get {
            targets,
            from,
            only,
        } => get(vault, targets, from.as_deref(), only.as_deref()),
        DataAction::Status { targets, json } => status(vault, targets, *json),
        DataAction::Drop {
            targets,
            from,
            dry_run,
        } => drop_cmd(vault, targets, from, *dry_run),
        DataAction::Free { targets, dry_run } => free(vault, targets, *dry_run),
        DataAction::Check { staged, json } => check(vault, *staged, *json),
    }
}

pub(crate) fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

pub(crate) fn xet_err(e: impl std::fmt::Display) -> yajna_xet::Error {
    yajna_xet::Error::Io(std::io::Error::other(e.to_string()))
}

/// A size from `[data]` (`"5 MB"`, `"500 kB"`, `"1 GiB"`, `"1000"`) in bytes.
pub(crate) fn size_setting(given: Option<&str>, key: &str, default: u64) -> Res<u64> {
    let Some(s) = given else { return Ok(default) };
    let bad = || format!("[data] {key} = {s:?} in yajna.toml: a size such as \"5 MB\"");
    let t = s.trim();
    let split = t
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(t.len());
    let n: f64 = t[..split].parse().map_err(|_| bad())?;
    let unit = match t[split..].trim() {
        "" | "B" => 1.0,
        "kB" | "KB" | "k" => 1e3,
        "MB" | "M" => 1e6,
        "GB" | "G" => 1e9,
        "KiB" => 1024.0,
        "MiB" => 1024.0 * 1024.0,
        "GiB" => 1024.0 * 1024.0 * 1024.0,
        _ => return Err(bad()),
    };
    Ok((n * unit) as u64)
}

pub(crate) fn human(n: u64) -> String {
    match n {
        n if n >= 1 << 30 => format!("{:.1} GB", n as f64 / 1e9),
        n if n >= 1 << 20 => format!("{:.1} MB", n as f64 / 1e6),
        n if n >= 1 << 10 => format!("{:.1} kB", n as f64 / 1e3),
        n => format!("{n} B"),
    }
}

pub(crate) fn q(s: &str) -> String {
    shlex::try_quote(s)
        .map(|c| c.into_owned())
        .unwrap_or_else(|_| s.to_string())
}
