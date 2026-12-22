//! What yajna knows about its user and machine, outside any notebook (ADR-0032): the user's
//! config, the directories it lives in, and the registry of notebooks.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::git::git;
use crate::vault::{Res, Vault, CONFIG_NAME};

// --- the registry ----------------------------------------------------------------------

/// `~/.config/yajna/config.toml`: written by hand or by neusis, never by yajna.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserConfig {
    /// the human handle when a notebook does not name one
    pub author: Option<String>,
    /// the target outside any notebook
    pub default: Option<String>,
    /// after $VISUAL and $EDITOR
    pub editor: Option<String>,
    /// pinned notebooks, `name = "path"` or `name = { path = "..." }`; they win over the state
    #[serde(default)]
    pub repos: BTreeMap<String, UserRepo>,
    /// data stores on this machine (docs/data.md), `name = "path"` or `name = { path = "..." }`,
    /// `{ ssh = "host", path = "..." }` for another machine's; `local` is always there
    #[serde(default)]
    pub stores: BTreeMap<String, UserStore>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum UserStore {
    Path(String),
    Table { path: String, ssh: Option<String> },
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
pub enum UserRepo {
    Path(String),
    Table { path: String },
}

impl UserRepo {
    pub(crate) fn path(&self) -> PathBuf {
        let p = match self {
            UserRepo::Path(p) | UserRepo::Table { path: p } => p,
        };
        PathBuf::from(crate::serve::expand(p))
    }
}

/// `~/.local/state/yajna/repos.toml`: every notebook yajna has run in, by namespace.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct State {
    #[serde(default)]
    pub(crate) repos: BTreeMap<String, Seen>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Seen {
    pub(crate) path: String,
    #[serde(default)]
    pub(crate) shape: String,
    #[serde(default)]
    pub(crate) seen: String,
    /// other checkouts with the same namespace; the first one recorded is used
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) others: Vec<String>,
}

/// `$HOME`, else the platform's home (Windows sets `USERPROFILE`, not `HOME`), so the state
/// and config never land in whatever directory yajna was run from.
pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .filter(|h| !h.is_empty())
        .map(PathBuf::from)
        .or_else(std::env::home_dir)
        .unwrap_or_default()
}

pub(crate) fn xdg(var: &str, fallback: &str) -> PathBuf {
    std::env::var(var)
        .ok()
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home().join(fallback))
}

/// A path with the platform's separators: git prints `C:/Users/…` on Windows where the
/// notebook's root is `C:\Users\…`, and the two must compare equal.
fn native(p: &Path) -> PathBuf {
    p.components().collect()
}

pub fn config_path() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config")
        .join("yajna")
        .join("config.toml")
}

pub(crate) fn state_dir() -> PathBuf {
    xdg("XDG_STATE_HOME", ".local/state").join("yajna")
}

pub(crate) fn user_config() -> Res<UserConfig> {
    let path = config_path();
    match fs::read_to_string(&path) {
        Ok(text) => toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display())),
        Err(_) => Ok(UserConfig::default()),
    }
}

pub(crate) fn load_state() -> State {
    fs::read_to_string(state_dir().join("repos.toml"))
        .ok()
        .and_then(|t| toml::from_str(&t).ok())
        .unwrap_or_default()
}

pub(crate) fn save_state(state: &State) -> Res<()> {
    let dir = state_dir();
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let text = toml::to_string(state).map_err(|e| e.to_string())?;
    fs::write(
        dir.join("repos.toml"),
        format!("# written by yajna: the notebooks it has run in (ADR-0032)\n{text}"),
    )
    .map_err(|e| e.to_string())
}

pub(crate) fn is_notebook(p: &Path) -> bool {
    p.join(CONFIG_NAME).is_file()
}

/// Under the system's temporary directory: a scratch notebook (a test's, an agent's), which
/// is not remembered; its entry would outlive it, and `yajna serve --socket` would offer it
/// as a notebook meanwhile. `YAJNA_REMEMBER_TEMP` set lets yajna's own tests, whose
/// notebooks are all temporary, check the registry.
fn temporary(root: &Path) -> bool {
    if std::env::var_os("YAJNA_REMEMBER_TEMP").is_some() {
        return false;
    }
    let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
    let root = real(root);
    [
        std::env::temp_dir(),
        PathBuf::from("/tmp"),
        PathBuf::from("/var/folders"),
    ]
    .iter()
    .any(|t| root.starts_with(real(t)))
}

/// Record the notebook yajna runs in under its namespace, by its main checkout. Nothing is
/// written when it is known already; failures (a read-only home, a sandbox) are ignored.
pub fn remember(vault: &Vault) {
    let Some(ns) = vault.cfg.namespace.clone() else {
        return;
    };
    if temporary(&vault.root) {
        return;
    }
    let mut state = load_state();
    let known = |s: &Seen, p: &Path| {
        std::iter::once(&s.path)
            .chain(&s.others)
            .any(|q| native(Path::new(q)) == native(p))
    };
    if let Some(s) = state.repos.get(&ns) {
        if known(s, &vault.root) {
            return;
        }
    }
    let main = main_checkout(&vault.root).unwrap_or_else(|_| vault.root.clone());
    match state.repos.get_mut(&ns) {
        Some(s) if known(s, &main) => return,
        Some(s) if is_notebook(Path::new(&s.path)) => {
            crate::out::note(format!(
                "{ns} is also at {}; yajna uses {} (pin one under [repos] in {})",
                main.display(),
                s.path,
                config_path().display()
            ));
            s.others.push(main.to_string_lossy().into_owned());
        }
        _ => {
            state.repos.insert(
                ns,
                Seen {
                    path: main.to_string_lossy().into_owned(),
                    shape: vault.shape().to_string(),
                    seen: jiff::Timestamp::now().to_string(),
                    others: Vec::new(),
                },
            );
        }
    }
    let _ = save_state(&state);
}

/// The checkout of the repo's default branch that holds this notebook: entries from
/// elsewhere land there, never on a branch that might not merge. Outside git, the root.
pub fn main_checkout(root: &Path) -> Res<PathBuf> {
    let Ok(prefix) = git(root, &["rev-parse", "--show-prefix"]) else {
        return Ok(root.to_path_buf());
    };
    let branch = default_branch(root);
    let list = git(root, &["worktree", "list", "--porcelain"])?;
    let checkout = list.split("\n\n").find_map(|block| {
        let on = block
            .lines()
            .find_map(|l| l.strip_prefix("branch refs/heads/"));
        (on == Some(branch.as_str()))
            .then(|| block.lines().find_map(|l| l.strip_prefix("worktree ")))
            .flatten()
    });
    let checkout = native(Path::new(checkout.ok_or_else(|| {
        format!(
            "{}: no checkout of {branch} on disk; add one with git worktree add",
            root.display()
        )
    })?));
    let prefix = prefix.trim_end_matches('/');
    Ok(if prefix.is_empty() {
        checkout
    } else {
        checkout.join(prefix)
    })
}

fn default_branch(root: &Path) -> String {
    if let Ok(r) = git(
        root,
        &["symbolic-ref", "-q", "--short", "refs/remotes/origin/HEAD"],
    ) {
        if let Some(b) = r.strip_prefix("origin/") {
            return b.to_string();
        }
    }
    for b in ["main", "master"] {
        if git(
            root,
            &["rev-parse", "--verify", "-q", &format!("refs/heads/{b}")],
        )
        .is_ok()
        {
            return b.to_string();
        }
    }
    git(root, &["branch", "--show-current"]).unwrap_or_else(|_| "main".to_string())
}

pub(crate) struct Known {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
    pub(crate) source: &'static str,
}

/// Config entries first, then recorded ones the config does not name.
pub(crate) fn known(cfg: &UserConfig) -> Vec<Known> {
    let mut out: Vec<Known> = cfg
        .repos
        .iter()
        .map(|(name, r)| Known {
            name: name.clone(),
            path: r.path(),
            source: "config",
        })
        .collect();
    for (name, s) in load_state().repos {
        if !cfg.repos.contains_key(&name) {
            out.push(Known {
                name,
                path: PathBuf::from(s.path),
                source: "seen",
            });
        }
    }
    out
}

/// Every notebook the registry knows that is still there, by namespace: the config's, then
/// the recorded ones the config does not name (ADR-0032), for `yajna serve --socket`.
pub fn registered() -> Res<Vec<(String, PathBuf)>> {
    let cfg = user_config()?;
    Ok(known(&cfg)
        .into_iter()
        .filter(|k| is_notebook(&k.path))
        .map(|k| (k.name, k.path))
        .collect())
}

/// Where the notebook called `name` is: the config's entry, else the recorded one. A
/// recorded path without a notebook is forgotten.
pub(crate) fn lookup(name: &str, cfg: &UserConfig) -> Option<PathBuf> {
    if let Some(r) = cfg.repos.get(name) {
        return Some(r.path()).filter(|p| is_notebook(p));
    }
    let mut state = load_state();
    let s = state.repos.get_mut(name)?;
    if !is_notebook(Path::new(&s.path)) {
        crate::out::note(format!(
            "forgot {name}: no {CONFIG_NAME} at {} any more",
            s.path
        ));
        state.repos.remove(name);
        let _ = save_state(&state);
        return None;
    }
    let before = s.others.len();
    s.others.retain(|o| is_notebook(Path::new(o)));
    for o in &s.others {
        crate::out::note(format!(
            "{name} is also at {o}; using {} (pin one under [repos] in {})",
            s.path,
            config_path().display()
        ));
    }
    let path = PathBuf::from(&s.path);
    if s.others.len() != before {
        let _ = save_state(&state);
    }
    Some(path)
}
