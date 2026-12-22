//! What keeps a served notebook's index current without a walk per request (D3, step 1;
//! ADR-0055): a file watcher on the vault records the paths that changed, and the next
//! `Index::open` in this process updates those alone. A walk reconciles at the start, at a
//! slow interval, and whenever the watcher cannot say what changed (a directory moved, its
//! queue overflowed, an error). The watcher is a hint; the arbiter of a change stays the
//! file's `stat` and bytes against the manifest. Only `yajna serve` and the node keep
//! notebooks; a CLI command keeps none and walks, as before.
//!
//! A request sees every change made before it (read your writes): it drops a cookie, a file
//! in a directory of yajna's cache the same watcher watches, and waits for the cookie's
//! event. Events come in order (one FSEvents stream, one inotify queue), so by then every
//! earlier change has been noted. Watchman does the same. No cookie within
//! [`COOKIE_WAIT`]: the request walks.

use std::collections::{BTreeSet, HashMap};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, LazyLock, Mutex};
use std::time::{Duration, Instant};

use notify::event::{MetadataKind, ModifyKind};
use notify::{Event, EventKind, RecursiveMode, Watcher};

use crate::vault::Vault;

/// How often a kept notebook is walked anyway: what a watcher can miss (FSEvents holds back
/// writes through a handle kept open, EXP-20261216-g2cy0z) is found within this.
fn interval() -> Duration {
    let secs = std::env::var("YAJNA_RECONCILE_SECS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(300);
    Duration::from_secs(secs)
}

/// How long a request waits for a walk under way before it reads the index as it is.
const WALK_WAIT: Duration = Duration::from_secs(120);

/// How long a request waits for its cookie before it walks instead.
const COOKIE_WAIT: Duration = Duration::from_millis(500);

static COOKIE: AtomicU64 = AtomicU64::new(0);

#[derive(Default)]
struct State {
    /// cookies whose events arrived
    cookies: BTreeSet<u64>,
    /// the next update walks
    walk: bool,
    /// a walk is under way: a request waits for it rather than read what it has not written
    walking: bool,
    /// paths relative to the vault root that changed since the last update
    paths: BTreeSet<String>,
}

/// What a notebook's watcher and its requests share. The watcher's callback holds its own
/// handle to it and never takes [`KEPT`]: registering a watch stops the FSEvents loop, which
/// would wait forever on a callback waiting for a lock the registering thread holds.
struct Shared {
    state: Mutex<State>,
    arrived: Condvar,
    cookies: PathBuf,
}

struct Keeper {
    shared: Arc<Shared>,
    _watcher: notify::RecommendedWatcher,
}

static KEPT: LazyLock<Mutex<HashMap<PathBuf, Arc<Keeper>>>> = LazyLock::new(Default::default);

fn key(root: &Path) -> PathBuf {
    root.canonicalize().unwrap_or_else(|_| root.to_path_buf())
}

/// What the next update of a kept notebook does.
pub(crate) enum Taken {
    Walk,
    Paths(BTreeSet<String>),
}

/// Keeps `vault`'s index current from its files' events, from now until the process ends;
/// once per notebook root. Its first update walks, in the background.
pub(crate) fn keep(vault: &Vault) -> Result<(), String> {
    let root = key(&vault.root);
    if KEPT.lock().map_err(|e| e.to_string())?.contains_key(&root) {
        return Ok(());
    }
    let cookies = {
        let mut h = DefaultHasher::new();
        root.hash(&mut h);
        crate::index::cache_dir().join("cookies").join(format!(
            "{:016x}-{}",
            h.finish(),
            std::process::id()
        ))
    };
    std::fs::create_dir_all(&cookies).map_err(|e| format!("{}: {e}", cookies.display()))?;
    let cookies = key(&cookies);
    let shared = Arc::new(Shared {
        state: Mutex::new(State {
            walk: true,
            ..Default::default()
        }),
        arrived: Condvar::new(),
        cookies: cookies.clone(),
    });
    let (at, mine) = (root.clone(), shared.clone());
    let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
        note(&mine, &at, res);
    })
    .map_err(|e| format!("watching {}: {e}", root.display()))?;
    // no lock held while watches are registered
    watcher
        .watch(&cookies, RecursiveMode::NonRecursive)
        .map_err(|e| format!("watching {}: {e}", cookies.display()))?;
    let mut dirs = vec![vault.notes.clone()];
    dirs.extend(
        vault
            .cfg
            .docs
            .dirs
            .iter()
            .map(|d| vault.root.join(d))
            .filter(|d| !d.starts_with(&vault.notes)),
    );
    for d in dirs.iter().filter(|d| d.is_dir()) {
        watcher
            .watch(d, RecursiveMode::Recursive)
            .map_err(|e| format!("watching {}: {e}", d.display()))?;
    }
    {
        let mut kept = KEPT.lock().map_err(|e| e.to_string())?;
        if kept.contains_key(&root) {
            // kept meanwhile by another thread: this watcher goes
            return Ok(());
        }
        kept.insert(
            root.clone(),
            Arc::new(Keeper {
                shared,
                _watcher: watcher,
            }),
        );
    }
    // the first walk at once, then one per interval, off the requests' path
    let given = vault.root.clone();
    std::thread::spawn(move || loop {
        if let Ok(v) = Vault::open(given.clone()) {
            if let Err(e) = crate::index::Index::open(&v, false) {
                eprintln!(
                    "note: {}: the index could not be brought up to date: {e}",
                    given.display()
                );
            }
        }
        std::thread::sleep(interval());
        walk_next(&given);
    });
    Ok(())
}

/// A watcher's event for the notebook at `root`: a page or results file that changed is
/// noted by path; anything it cannot place (a directory, a rescan, an error) asks for a walk.
fn note(k: &Shared, root: &Path, res: notify::Result<Event>) {
    let jar = k.cookies.as_path();
    let Ok(mut s) = k.state.lock() else { return };
    // a request's cookie: everything before it has been noted
    if let Ok(ev) = &res {
        let ours: Vec<u64> = ev
            .paths
            .iter()
            .filter(|p| p.parent().map(key).as_deref() == Some(jar))
            .filter_map(|p| p.file_name()?.to_str()?.strip_prefix("c-")?.parse().ok())
            .collect();
        if !ours.is_empty() {
            s.cookies.extend(ours);
            k.arrived.notify_all();
            return;
        }
    }
    let ev = match res {
        Ok(ev) => ev,
        Err(_) => {
            s.walk = true;
            return;
        }
    };
    // inotify reports reading too (opening a directory, reading a file): a walk would
    // otherwise ask for the next one, forever
    if matches!(
        ev.kind,
        EventKind::Access(_) | EventKind::Modify(ModifyKind::Metadata(MetadataKind::AccessTime))
    ) {
        return;
    }
    if ev.need_rescan() {
        s.walk = true;
        return;
    }
    for p in &ev.paths {
        let p = p.canonicalize().unwrap_or_else(|_| p.clone());
        let Ok(rel) = p.strip_prefix(root) else {
            continue;
        };
        let name = p
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        if name.ends_with(".md") || name == "results.tsv" {
            s.paths.insert(rel.to_string_lossy().to_string());
        } else if p.is_dir() || (!p.exists() && p.extension().is_none()) {
            // a directory made, moved or removed: its files are not named one by one
            s.walk = true;
        }
    }
}

/// What the next update of `root` does, taken: nothing when the notebook is not kept here.
pub(crate) fn take(root: &Path) -> Option<Taken> {
    let k = KEPT
        .lock()
        .ok()?
        .get(&key(root))
        .map(|k| k.shared.clone())?;
    // every change made before this request noted first
    let n = COOKIE.fetch_add(1, Ordering::Relaxed);
    let cookie = k.cookies.join(format!("c-{n}"));
    let dropped = std::fs::write(&cookie, b"").is_ok();
    let mut s = k.state.lock().ok()?;
    let until = Instant::now() + COOKIE_WAIT;
    while dropped && !s.cookies.remove(&n) {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            s.walk = true;
            break;
        }
        s = k.arrived.wait_timeout(s, left).ok()?.0;
    }
    if !dropped {
        s.walk = true;
    }
    let _ = std::fs::remove_file(&cookie);
    // a walk under way (the first, a reconcile) has the answer this request needs
    let until = Instant::now() + WALK_WAIT;
    while s.walking {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        s = k.arrived.wait_timeout(s, left).ok()?.0;
    }
    let paths = std::mem::take(&mut s.paths);
    if std::mem::take(&mut s.walk) {
        s.walking = true;
        return Some(Taken::Walk);
    }
    Some(Taken::Paths(paths))
}

/// Paths an update could not settle (being written): the next update looks at them again.
pub(crate) fn again(root: &Path, paths: Vec<String>) {
    if paths.is_empty() {
        return;
    }
    if let Some(k) = KEPT
        .lock()
        .ok()
        .and_then(|m| m.get(&key(root)).map(|k| k.shared.clone()))
    {
        if let Ok(mut s) = k.state.lock() {
            s.paths.extend(paths);
        }
    }
}

/// A walk `take` handed out is over, done or failed.
pub(crate) fn walked(root: &Path) {
    if let Some(k) = KEPT
        .lock()
        .ok()
        .and_then(|m| m.get(&key(root)).map(|k| k.shared.clone()))
    {
        if let Ok(mut s) = k.state.lock() {
            s.walking = false;
            k.arrived.notify_all();
        }
    }
}

/// The next update of `root` walks.
pub(crate) fn walk_next(root: &Path) {
    if let Some(k) = KEPT
        .lock()
        .ok()
        .and_then(|m| m.get(&key(root)).map(|k| k.shared.clone()))
    {
        if let Ok(mut s) = k.state.lock() {
            s.walk = true;
        }
    }
}
