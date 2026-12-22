//! The notebook side of `yajna serve`'s writes (ADR-0045): a log line, a todo or a new page,
//! written by the same code as `yajna log`, `yajna todo` and `yajna new`, and never
//! committed. They are the owner's: the author is the notebook's human (`author` in
//! yajna.toml, else the user's config), not `$YAJNA_AUTHOR` or `.yajna/author`, which name
//! an agent; a client may name another author.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use serde_json::{json, Value};
use yajna_serve::reviews::WriteError;

use crate::anywhere::{add_todos, append_log, parse_due, with_tokens};
use crate::user::{state_dir, user_config};
use crate::vault::{date_of, rel, Vault, AUTHOR_RE};

pub(crate) struct Served {
    root: PathBuf,
    /// the project a scope of the app is for (ADR-0043): its lines and todos are tagged
    /// with it, and its new pages belong to it, unless the write names another
    project: Option<String>,
}

impl Served {
    pub(crate) fn new(root: PathBuf, project: Option<String>) -> Self {
        Served { root, project }
    }
}

fn refused(e: impl Into<String>) -> WriteError {
    WriteError::Refused(e.into())
}

fn text<'a>(body: &'a Value, key: &str) -> Option<&'a str> {
    body[key].as_str().map(str::trim).filter(|s| !s.is_empty())
}

/// The lines of a multi-line text, each trimmed, the empty ones dropped.
fn lines(body: &Value) -> Result<Vec<String>, WriteError> {
    let ls: Vec<String> = text(body, "text")
        .unwrap_or("")
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(str::to_string)
        .collect();
    if ls.is_empty() {
        return Err(refused("nothing to write: text is empty"));
    }
    Ok(ls)
}

impl Served {
    fn author(&self, vault: &Vault, body: &Value) -> Result<String, WriteError> {
        if let Some(a) = text(body, "author") {
            return if AUTHOR_RE.is_match(a) {
                Ok(a.to_string())
            } else {
                Err(refused(format!("{a}: not an author handle")))
            };
        }
        Ok(vault
            .cfg
            .author
            .clone()
            .or_else(|| user_config().ok().and_then(|c| c.author))
            .unwrap_or_else(|| "unknown".to_string()))
    }

    /// The project the write names, else the scope's; checked to be a project page.
    fn project(&self, vault: &Vault, body: &Value) -> Result<Option<(String, String)>, WriteError> {
        let Some(id) = text(body, "project")
            .map(str::to_string)
            .or_else(|| self.project.clone())
        else {
            return Ok(None);
        };
        let id = vault.canonical_id(&id);
        let page = vault.find(&id).map_err(refused)?;
        if page.field("type") != Some("project") {
            return Err(refused(format!("{id} is not a project")));
        }
        Ok(Some((
            id,
            page.field("title").unwrap_or_default().to_string(),
        )))
    }
}

impl yajna_serve::writes::Writes for Served {
    fn ledger(&self) -> PathBuf {
        let mut h = DefaultHasher::new();
        self.root.hash(&mut h);
        state_dir()
            .join("writes")
            .join(format!("{:016x}.jsonl", h.finish()))
    }

    fn write(&self, what: &str, body: &Value) -> Result<Value, WriteError> {
        let mut vault = Vault::open(self.root.clone()).map_err(refused)?;
        let author = self.author(&vault, body)?;
        vault.given_author = Some(author.clone());
        match what {
            "log" => {
                let ls = lines(body)?;
                let tag = self
                    .project(&vault, body)?
                    .map(|(id, _)| format!("[[{id}]] "))
                    .unwrap_or_default();
                let now = vault.now();
                let (date, time) = (date_of(&now), now.strftime("%H:%M").to_string());
                let path = append_log(&vault, &date, &time, &author, &tag, &ls).map_err(refused)?;
                let written: Vec<String> =
                    ls.iter().map(|l| format!("- {time} {tag}{l}")).collect();
                Ok(
                    json!({ "path": rel(&path, &vault.root), "date": date, "time": time, "author": author, "lines": written }),
                )
            }
            "todo" => {
                let ls = lines(body)?;
                let due = text(body, "due")
                    .map(|d| parse_due(d, vault.now().date()))
                    .transpose()
                    .map_err(refused)?;
                let priority = match &body["priority"] {
                    Value::Null => None,
                    v => match v.as_u64() {
                        Some(p @ 1..=3) => Some(p as u8),
                        _ => return Err(refused(format!("priority {v}: 1, 2 or 3"))),
                    },
                };
                let items: Vec<String> = ls
                    .iter()
                    .map(|i| with_tokens(i, due, priority).map(|i| format!("- [ ] {i}")))
                    .collect::<Result<_, _>>()
                    .map_err(refused)?;
                // a project notebook's tasks have no project sections
                let project = if vault.is_project() {
                    None
                } else {
                    self.project(&vault, body)?
                };
                let section = project
                    .as_ref()
                    .map(|(id, title)| (id.as_str(), title.as_str()));
                let path = add_todos(&vault, section, &items).map_err(refused)?;
                Ok(
                    json!({ "path": rel(&path, &vault.root), "items": items, "project": project.map(|p| p.0) }),
                )
            }
            "page" => {
                let etype = text(body, "type").ok_or_else(|| refused("which type of page?"))?;
                let title = text(body, "title");
                let experiment = text(body, "experiment");
                // the scope's project for a page that belongs to one, when none is named
                let scoped = crate::vault::lives(etype, crate::vault::Home::Project)
                    && experiment.is_none()
                    && !vault.is_project();
                let project = match text(body, "project") {
                    Some(p) => Some(p.to_string()),
                    None if scoped => self.project.clone(),
                    None => None,
                };
                let path = crate::new::create(
                    &vault,
                    etype,
                    title,
                    project.as_deref(),
                    experiment,
                    text(body, "kind"),
                    false,
                    None,
                    None,
                )
                .map_err(refused)?;
                let page = vault.read(&path).map_err(refused)?;
                Ok(json!({
                    "id": page.id(),
                    "type": page.field("type"),
                    "title": page.field("title"),
                    "path": rel(&path, &vault.root),
                }))
            }
            other => Err(refused(format!("{other}: not a write"))),
        }
    }
}
