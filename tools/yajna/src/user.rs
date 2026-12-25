//! What yajna knows about its user and machine, outside any notebook (ADR-0032): the user's
//! config, the directories it lives in, and the registry of notebooks.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::git::{git, show_prefix, worktrees};
use crate::vault::{At, Res, Vault, CONFIG_NAME};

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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub(crate) struct Seen {
    pub(crate) path: String,
    #[serde(default)]
    pub(crate) shape: String,
    #[serde(default)]
    pub(crate) seen: String,
    /// other checkouts with the same namespace
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(crate) others: Vec<String>,
    /// `path` was chosen with `yajna repos use`: written to as it is, whatever branch it has
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) chosen: bool,
}

impl Seen {
    /// Use `path` from now on, the one before it kept among the others.
    fn turn_to(&mut self, path: String) {
        let before = std::mem::replace(&mut self.path, path);
        self.others.retain(|o| *o != self.path && *o != before);
        if is_notebook(Path::new(&before)) {
            self.others.insert(0, before);
        }
        self.chosen = false;
    }

    /// Take the first of the others that is still a notebook when `path` is none any more; whether `path` is
    /// one now.
    fn settle(&mut self) -> bool {
        self.others.retain(|o| is_notebook(Path::new(o)));
        if !is_notebook(Path::new(&self.path)) {
            match self.others.first().cloned() {
                Some(next) => self.turn_to(next),
                None => return false,
            }
        }
        true
    }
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

pub(crate) fn config_dir() -> PathBuf {
    xdg("XDG_CONFIG_HOME", ".config").join("yajna")
}

pub fn config_path() -> PathBuf {
    config_dir().join("config.toml")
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

fn state_path() -> PathBuf {
    state_dir().join("repos.toml")
}

fn read_state() -> Res<State> {
    let path = state_path();
    match fs::read_to_string(&path) {
        Ok(text) => toml::from_str(&text).map_err(|e| {
            format!(
                "{}: {e}; mend it, or remove it and run yajna in each notebook",
                path.display()
            )
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// What is recorded. A file that does not parse is said and taken for empty, and never written over.
pub(crate) fn load_state() -> State {
    read_state().unwrap_or_else(|why| {
        crate::out::warn(why);
        State::default()
    })
}

/// Change what is recorded: read, changed and written under a lock, since several yajna run at once, and
/// put in place whole. `change` says whether there is something to write.
pub(crate) fn change_state<T>(change: impl FnOnce(&mut State) -> (bool, T)) -> Res<T> {
    let dir = state_dir();
    fs::create_dir_all(&dir).at(&dir)?;
    let lock = dir.join("repos.lock");
    let held = fs::File::create(&lock).at(&lock)?;
    held.lock().at(&lock)?;
    let mut state = read_state()?;
    let (changed, out) = change(&mut state);
    if changed {
        let text = toml::to_string(&state).map_err(|e| e.to_string())?;
        let new = dir.join("repos.toml.new");
        fs::write(
            &new,
            format!("# written by yajna: the notebooks it has run in (ADR-0032)\n{text}"),
        )
        .at(&new)?;
        fs::rename(&new, state_path()).at(&state_path())?;
    }
    Ok(out)
}

pub(crate) fn is_notebook(p: &Path) -> bool {
    p.join(CONFIG_NAME).is_file()
}

/// Under the system's temporary directory: a scratch notebook (a test's, an agent's), which
/// is not remembered; its entry would outlive it, and `yajna serve --socket` would offer it
/// as a notebook meanwhile. `YAJNA_REMEMBER_TEMP` set lets yajna's own tests, whose
/// notebooks are all temporary, check the registry.
pub(crate) fn temporary(root: &Path) -> bool {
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
    let known = |s: &Seen, p: &Path| {
        std::iter::once(&s.path)
            .chain(&s.others)
            .any(|q| native(Path::new(q)) == native(p))
    };
    let Ok(state) = read_state() else { return };
    if state.repos.get(&ns).is_some_and(|s| known(s, &vault.root)) {
        return;
    }
    let found = main_checkout(&vault.root);
    let writable = found.is_ok();
    let main = found.unwrap_or_else(|_| vault.root.clone());
    let path = main.to_string_lossy().into_owned();
    let _ = change_state(|state| {
        match state
            .repos
            .get_mut(&ns)
            .and_then(|s| s.settle().then_some(s))
        {
            Some(s) if known(s, &main) => (false, ()),
            Some(s) => {
                // one that can be written to from elsewhere before one that cannot
                let better = writable && !s.chosen && main_checkout(Path::new(&s.path)).is_err();
                s.others.push(path.clone());
                if better {
                    s.turn_to(path);
                }
                crate::out::note(format!(
                    "{ns} is at {} too; yajna uses {} (yajna repos use <path> chooses)",
                    s.others.join(" and "),
                    s.path,
                ));
                (true, ())
            }
            _ => {
                let seen = Seen {
                    path,
                    shape: vault.shape().to_string(),
                    seen: crate::vault::clock().to_string(),
                    others: Vec::new(),
                    chosen: false,
                };
                state.repos.insert(ns, seen);
                (true, ())
            }
        }
    });
}

/// `yajna repos use <path>`: the checkout its namespace is from now on, written to as it is.
pub(crate) fn choose_checkout(path: &Path) -> Res<(String, PathBuf)> {
    let root = path.canonicalize().at(path)?;
    let vault = Vault::open(root)?;
    let ns = vault.namespace()?.to_string();
    if user_config()?.repos.contains_key(&ns) {
        return Err(format!(
            "{ns} is pinned in {}, which wins; change it there",
            config_path().display()
        ));
    }
    let path = native(&vault.root).to_string_lossy().into_owned();
    change_state(|state| {
        let seen = state.repos.entry(ns.clone()).or_insert_with(|| Seen {
            path: path.clone(),
            shape: vault.shape().to_string(),
            seen: crate::vault::clock().to_string(),
            others: Vec::new(),
            chosen: true,
        });
        if seen.path != path {
            seen.turn_to(path.clone());
        }
        seen.chosen = true;
        (true, ())
    })?;
    Ok((ns, vault.root.clone()))
}

/// Forget the notebooks that are gone from where they were, and the checkouts; the names forgotten.
pub(crate) fn prune() -> Res<Vec<String>> {
    change_state(|state| {
        let mut gone = Vec::new();
        state.repos.retain(|name, s| {
            let there = s.settle();
            if !there {
                gone.push(name.clone());
            }
            there
        });
        (true, gone)
    })
}

/// Where an entry from elsewhere is written for the notebook at `path`: there when it was chosen, else in
/// its main checkout. One that the config pins is a choice too, and is written to where it is when it has no
/// main checkout.
pub(crate) fn written_at(path: &Path) -> Res<PathBuf> {
    let chosen = load_state().repos.into_values();
    if chosen
        .into_iter()
        .any(|s| s.chosen && Path::new(&s.path) == path)
    {
        return Ok(path.to_path_buf());
    }
    main_checkout(path).or_else(|why| {
        let pinned = user_config().unwrap_or_default().repos;
        let pinned = pinned.values().any(|r| native(&r.path()) == native(path));
        pinned.then(|| path.to_path_buf()).ok_or(why)
    })
}

/// The checkout of the repo's default branch that holds this notebook: entries from
/// elsewhere land there, never on a branch that might not merge. Outside git, the root.
pub fn main_checkout(root: &Path) -> Res<PathBuf> {
    let Ok(prefix) = show_prefix(root) else {
        return Ok(root.to_path_buf());
    };
    let branch = default_branch(root)?;
    let checkout = worktrees(root)?
        .into_iter()
        .find(|w| w.branch.as_ref() == Some(&branch));
    let checkout = checkout.ok_or_else(|| {
        format!(
            "{}: no checkout of {branch} on disk; add one with git worktree add, or choose one there is with \
             yajna repos use <path>",
            root.display()
        )
    })?;
    let checkout = native(&checkout.path);
    let prefix = prefix.trim_end_matches('/');
    Ok(if prefix.is_empty() {
        checkout
    } else {
        checkout.join(prefix)
    })
}

/// The branch that others are merged into: what the remote says, else `main` or `master`, else the only one
/// there is. Nothing says it of a clone with some other branch, and a guess would commit to that.
fn default_branch(root: &Path) -> Res<String> {
    if let Ok(r) = git(
        root,
        &["symbolic-ref", "-q", "--short", "refs/remotes/origin/HEAD"],
    ) {
        if let Some(b) = r.strip_prefix("origin/") {
            return Ok(b.to_string());
        }
    }
    for b in ["main", "master"] {
        if git(
            root,
            &["rev-parse", "--verify", "-q", &format!("refs/heads/{b}")],
        )
        .is_ok()
        {
            return Ok(b.to_string());
        }
    }
    let current = git(root, &["branch", "--show-current"]).unwrap_or_else(|_| "main".to_string());
    let count = |args: &[&str]| git(root, args).map_or(0, |s| s.lines().count());
    if count(&["remote"]) > 0 || count(&["branch", "--format=%(refname)"]) > 1 {
        return Err(format!(
            "{}: nothing says which branch is its default, and it is on {current}: git remote set-head origin \
             --auto, or yajna repos use <path>",
            root.display()
        ));
    }
    Ok(current)
}

pub(crate) struct Known {
    pub(crate) name: String,
    pub(crate) path: PathBuf,
    pub(crate) source: &'static str,
    /// other checkouts of it, which are not used
    pub(crate) others: Vec<String>,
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
            others: Vec::new(),
        })
        .collect();
    for (name, s) in load_state().repos {
        if !cfg.repos.contains_key(&name) {
            out.push(Known {
                name,
                path: PathBuf::from(s.path),
                source: if s.chosen { "chosen" } else { "seen" },
                others: s.others,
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
/// recorded path without a notebook gives way to another checkout, or is forgotten.
pub(crate) fn lookup(name: &str, cfg: &UserConfig) -> Option<PathBuf> {
    if let Some(r) = cfg.repos.get(name) {
        return Some(r.path()).filter(|p| is_notebook(p));
    }
    // decided on a copy, since git is asked, and written only if nobody changed it meanwhile
    let before = load_state().repos.remove(name)?;
    let mut now = before.clone();
    let there = now.settle();
    if there
        && !now.chosen
        && !now.others.is_empty()
        && main_checkout(Path::new(&now.path)).is_err()
    {
        // one that cannot be written to from elsewhere, as after another branch was checked out in it
        let other = now
            .others
            .iter()
            .find(|o| main_checkout(Path::new(o)).is_ok());
        if let Some(other) = other.cloned() {
            now.turn_to(other);
        }
    }
    let put = |to: Option<Seen>| {
        let _ = change_state(|state| {
            if state.repos.get(name) != Some(&before) {
                return (false, ());
            }
            match to {
                Some(s) => state.repos.insert(name.to_string(), s),
                None => state.repos.remove(name),
            };
            (true, ())
        });
    };
    if !there {
        crate::out::note(format!(
            "forgot {name}: no {CONFIG_NAME} at {} any more",
            now.path
        ));
        put(None);
        return None;
    }
    if now.path != before.path {
        crate::out::note(format!(
            "{name} {} {}; using {}",
            if is_notebook(Path::new(&before.path)) {
                "cannot be written to at"
            } else {
                "is no longer at"
            },
            before.path,
            now.path
        ));
    } else if !now.chosen {
        for o in &now.others {
            crate::out::note(format!(
                "{name} is also at {o}; using {} (yajna repos use <path> chooses)",
                now.path
            ));
        }
    }
    let path = PathBuf::from(&now.path);
    if now != before {
        put(Some(now));
    }
    Some(path)
}
