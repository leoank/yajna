//! An agent session's life (ADR-0057): when it was last active, when it is stale, and
//! closing it. A session page carries `active:`, which `yajna log` moves forward on the
//! caller's own session; a `pending` session idle for longer than [`STALE_DAYS`] is stale.

use std::fs;
use std::path::Path;
use std::str::FromStr;

use jiff::{Timestamp, ToSpan};
use serde_json::Value;

use crate::vault::{iso_minutes, At, Page, Res, Vault};

/// Days without activity after which a `pending` session is stale (EXP-20261221-dxqex6).
pub const STALE_DAYS: i64 = 3;

/// The first day the log-day check covers: earlier days were checked against sessions left
/// open, which hid their gaps, and cannot be repaired after the fact (ADR-0057).
pub const CHECKED_FROM: &str = "2026-12-21";

/// A session time (`2026-12-21T12:40+00:00`, seconds optional) as an instant.
pub fn instant(s: &str) -> Option<Timestamp> {
    let s = s.trim();
    Timestamp::from_str(s).ok().or_else(|| {
        // HH:MM without seconds: put them in before the offset
        let (date_time, rest) = s.split_at(s.find('T')? + 6);
        Timestamp::from_str(&format!("{date_time}:00{rest}")).ok()
    })
}

/// A field of a page's frontmatter, as given by the index (JSON) or a page.
pub trait Fields {
    fn get_str(&self, key: &str) -> Option<&str>;
}

impl Fields for Value {
    fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key)?.as_str().filter(|s| !s.is_empty())
    }
}

impl Fields for Page {
    fn get_str(&self, key: &str) -> Option<&str> {
        self.field(key).filter(|s| !s.is_empty())
    }
}

/// The latest of `started`, `active` and `finished`.
pub fn last_activity(f: &impl Fields) -> Option<Timestamp> {
    ["started", "active", "finished"]
        .iter()
        .filter_map(|k| f.get_str(k).and_then(instant))
        .max()
}

/// Whether the session is still open: `outcome` is `pending` or missing.
pub fn is_pending(f: &impl Fields) -> bool {
    f.get_str("outcome").is_none_or(|o| o == "pending")
}

/// Pending, and its last activity more than [`STALE_DAYS`] before `now`.
pub fn is_stale(f: &impl Fields, now: Timestamp) -> bool {
    is_pending(f)
        && last_activity(f).is_some_and(|t| {
            now.duration_since(t) > jiff::SignedDuration::from_hours(24 * STALE_DAYS)
        })
}

/// The outcome a list shows: `stale` for a stale session, else the page's own.
pub fn shown_outcome(
    etype: &str,
    meta: &Value,
    outcome: Option<&str>,
    now: Timestamp,
) -> Option<String> {
    if etype == "agent_session" && is_stale(meta, now) {
        return Some("stale".to_string());
    }
    outcome.map(str::to_string)
}

/// The last day a pending session counts as running for the log-day check: its last
/// activity plus [`STALE_DAYS`], no later than `today` (YYYY-MM-DD in the notebook's zone).
pub fn running_until(f: &impl Fields, vault: &Vault, today: &str) -> Option<String> {
    let last = last_activity(f)?;
    let end = last.checked_add((24 * STALE_DAYS).hours()).ok()?;
    let day = crate::vault::date_of(&end.to_zoned(vault.tz.clone()));
    Some(if day.as_str() < today {
        day
    } else {
        today.to_string()
    })
}

/// Every session page of the notebook, read from its sessions' directory alone.
pub fn sessions(vault: &Vault) -> Vec<Page> {
    let dir = vault.notes.join("agents");
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(&dir) else {
        return out;
    };
    let mut paths: Vec<_> = entries
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "md"))
        .collect();
    paths.sort();
    for p in paths {
        if let Ok(page) = vault.read(&p) {
            if page.field("type") == Some("agent_session") {
                out.push(page);
            }
        }
    }
    out
}

/// The caller's own session: the newest pending session of `author` whose `session_id` is
/// the harness's. None without a session ID from the harness.
pub fn own(vault: &Vault, author: &str) -> Option<Page> {
    let (_, sid, _) = crate::new::agent_harness();
    if sid.is_empty() {
        return None;
    }
    sessions(vault)
        .into_iter()
        .filter(|p| {
            is_pending(p)
                && p.field("author") == Some(author)
                && p.field("session_id") == Some(sid.as_str())
        })
        .max_by_key(|p| p.field("started").and_then(instant))
}

fn set_fields(path: &Path, fields: &[(&str, &str)]) -> Res<()> {
    let text = crate::vault::read_text(path).at(&path)?;
    let text = crate::frontmatter::edit_frontmatter(&text, |fm| {
        for (k, v) in fields {
            crate::frontmatter::set_field(fm, k, v);
        }
    });
    fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
}

/// `yajna log`: move the caller's own session's `active:` forward to `at`.
pub fn touch(vault: &Vault, author: &str, at: &str) {
    let Some(page) = own(vault, author) else {
        return;
    };
    let later = match (instant(at), page.field("active").and_then(instant)) {
        (Some(new), Some(old)) => new > old,
        (Some(_), None) => true,
        _ => false,
    };
    if later {
        let _ = set_fields(&page.path, &[("active", at)]);
    }
}

/// The time of the last commit that touched `path`, if it is in a git repository.
fn last_commit(root: &Path, path: &Path) -> Option<Timestamp> {
    let out = std::process::Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["log", "-1", "--format=%cI", "--"])
        .arg(path)
        .output()
        .ok()?;
    instant(String::from_utf8_lossy(&out.stdout).trim())
}

/// `yajna agent finish`: close a session.
pub fn finish(
    vault: &Vault,
    id: Option<&str>,
    outcome: &str,
    at: Option<&str>,
    text: &[String],
    author: &str,
) -> Res<i32> {
    if !["done", "failed", "aborted"].contains(&outcome) {
        return Err(format!(
            "--outcome is done, failed or aborted, not {outcome}"
        ));
    }
    let page = match id {
        Some(id) => {
            let page = vault.find_a("agent_session", id)?;
            if page.field("type") != Some("agent_session") {
                return Err(format!("{id} is not an agent session"));
            }
            page
        }
        None => own(vault, author).ok_or(
            "no session of yours to close: give its AGS-… ID (yours is found by the harness's session ID, \
             $YAJNA_SESSION_ID or $CLAUDE_CODE_SESSION_ID)",
        )?,
    };
    let sid = page.id().unwrap_or("").to_string();
    if !is_pending(&page) {
        return Err(format!(
            "{sid} is closed already: outcome {}",
            page.field("outcome").unwrap_or("")
        ));
    }
    let now = vault.now();
    let stale = is_stale(&page, now.timestamp());
    let finished = match at {
        Some(at) => {
            let t =
                instant(at).ok_or(format!("--at {at}: not a time like 2026-12-21T12:40+00:00"))?;
            iso_minutes(&t.to_zoned(vault.tz.clone()))
        }
        // a stale session ended where it was last seen: its own last activity, or the last
        // commit to its page when that is later (sessions from before `active:`)
        None if stale => {
            let last = last_activity(&page)
                .into_iter()
                .chain(last_commit(&vault.root, &page.path))
                .max()
                .unwrap_or(now.timestamp());
            iso_minutes(&last.to_zoned(vault.tz.clone()))
        }
        None => iso_minutes(&now),
    };
    set_fields(&page.path, &[("outcome", outcome), ("finished", &finished)])?;
    println!(
        "{sid}: {outcome}, finished {finished}{}",
        if stale && at.is_none() {
            " (its last activity)"
        } else {
            ""
        }
    );
    let line = text.join(" ");
    if !line.trim().is_empty() {
        let line = format!("[[{sid}]] {}", line.trim());
        crate::anywhere::append_log(
            vault,
            &crate::vault::date_of(&now),
            &now.strftime("%H:%M").to_string(),
            author,
            "",
            std::slice::from_ref(&line),
        )?;
        println!(
            "{}: {} {line}",
            crate::vault::rel(
                &vault.log_path(&crate::vault::date_of(&now), Some(author)),
                &vault.root
            ),
            now.strftime("%H:%M")
        );
    }
    Ok(0)
}

/// The stale sessions of a notebook, oldest activity first.
pub fn stale(vault: &Vault) -> Vec<(Page, Timestamp)> {
    let now = vault.now().timestamp();
    let mut out: Vec<(Page, Timestamp)> = sessions(vault)
        .into_iter()
        .filter(|p| is_stale(p, now))
        .filter_map(|p| last_activity(&p).map(|t| (p, t)))
        .collect();
    out.sort_by_key(|(_, t)| *t);
    out
}

fn stale_line(vault: &Vault, p: &Page, t: &Timestamp) -> String {
    format!(
        "{}  {}  last active {}  {}",
        p.id().unwrap_or(""),
        p.field("author").unwrap_or(""),
        crate::vault::date_of(&t.to_zoned(vault.tz.clone())),
        p.field("title").unwrap_or("")
    )
}

/// `yajna agent stale`: the sessions to close.
pub fn list_stale(vault: &Vault, json: bool) {
    let rows = stale(vault).into_iter().map(|(p, t)| {
        let at = crate::vault::iso_minutes(&t.to_zoned(vault.tz.clone()));
        let row = serde_json::json!({
            "id": p.id(), "title": p.field("title"), "author": p.field("author"), "active": at,
        });
        (row, stale_line(vault, &p, &t))
    });
    crate::out::list(json, rows.collect(), "no stale sessions");
}

/// The same, after a new session's page is made: the moment to close the others.
pub fn note_stale(vault: &Vault) {
    let list = stale(vault);
    if list.is_empty() {
        return;
    }
    crate::out::next(format!(
        "close {} left open with nothing for {STALE_DAYS} days, with `yajna agent finish --session <ID> --outcome done|aborted`:",
        crate::vault::plural(list.len(), "session")
    ));
    for (p, t) in &list {
        eprintln!("  {}", stale_line(vault, p, t));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn times_without_seconds_parse() {
        assert!(instant("2026-12-21T12:40+00:00").is_some());
        assert!(instant("2026-12-21T12:40:05+01:00").is_some());
        assert!(instant("2026-12-21T12:40Z").is_some());
        assert!(instant("null").is_none());
    }

    #[test]
    fn stale_after_three_quiet_days() {
        let now = instant("2026-12-21T12:00+00:00").unwrap();
        let s = json!({"type": "agent_session", "outcome": "pending", "started": "2026-12-10T09:00+00:00"});
        assert!(is_stale(&s, now));
        let s = json!({"type": "agent_session", "outcome": "pending", "started": "2026-12-10T09:00+00:00", "active": "2026-12-19T09:00+00:00"});
        assert!(!is_stale(&s, now));
        let s = json!({"type": "agent_session", "outcome": "done", "started": "2026-12-01T09:00+00:00", "finished": "2026-12-01T10:00+00:00"});
        assert!(!is_stale(&s, now));
        assert_eq!(
            shown_outcome(
                "agent_session",
                &json!({"outcome": "pending", "started": "2026-12-01T09:00+00:00"}),
                Some("pending"),
                now
            )
            .as_deref(),
            Some("stale")
        );
        assert_eq!(
            shown_outcome(
                "experiment",
                &json!({"started": "2026-12-01T09:00+00:00"}),
                Some("pending"),
                now
            )
            .as_deref(),
            Some("pending")
        );
    }
}
