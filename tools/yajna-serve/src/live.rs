//! Live updates for the files view (ADR-0028, `docs/files-viewer.md` 5.5).
//!
//! `GET /api/events?watch=<path>&watch=...` is a stream of server-sent events, one stream
//! per page, naming the open files and expanded directories. What changed is always
//! decided the same way: by comparing a file's existence, size and mtime, or a directory's
//! existence and mtime, with what was last sent. Filesystem events (notify) only say when
//! to look, debounced; on network filesystems, where events from other machines do not
//! arrive, and with `watch = "poll"`, a timer says so every two seconds instead. Open
//! files are also looked at every second, because macOS does not report each write to a
//! file that stays open. A missed or spurious event therefore costs a little latency,
//! never a wrong update.
//!
//! With `threads=1` the same stream has what happens in reviews, with `lessons=1` or
//! `lesson=<ID>` what happens in lessons.

use std::collections::BTreeSet;
use std::convert::Infallible;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use axum::extract::{RawQuery, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::IntoResponse;
use notify::{RecursiveMode, Watcher};
use serde::Serialize;
use tokio::sync::mpsc;
use tokio_stream::wrappers::UnboundedReceiverStream;
use tokio_stream::StreamExt;

use crate::files::{resolve, Root, Watch};
use crate::response::{bad_request, not_found, Answer};

/// The most paths one stream may watch.
const MAX_WATCH: usize = 1024;
/// How long events settle before the paths are looked at.
const DEBOUNCE: Duration = Duration::from_millis(250);
/// How often polled paths are looked at.
const POLL: Duration = Duration::from_secs(2);
/// How often open files are looked at whatever else happens: macOS reports writes to a
/// file a process keeps open (a run's log) only when it is closed (RUN-20261024-p44p6z).
const OPEN_FILES: Duration = Duration::from_secs(1);
/// How often watched paths are looked at anyway, in case an event was lost.
const SAFETY: Duration = Duration::from_secs(30);

/// How a path is kept current.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Live {
    Notify,
    Poll,
    Off,
}

impl Live {
    pub fn as_str(self) -> &'static str {
        match self {
            Live::Notify => "notify",
            Live::Poll => "poll",
            Live::Off => "off",
        }
    }

    /// The root's `watch` setting, with `auto` decided by the filesystem `path` is on.
    pub fn of(watch: Watch, path: &Path) -> Live {
        match watch {
            Watch::Off => Live::Off,
            Watch::Poll => Live::Poll,
            Watch::Auto if is_network(path) => Live::Poll,
            Watch::Auto => Live::Notify,
        }
    }
}

/// A filesystem whose changes made on other machines produce no events here: NFS, SMB,
/// Lustre, GPFS, BeeGFS, Ceph, AFS, 9p and FUSE (sshfs) on Linux; anything not local on
/// macOS.
#[cfg(target_os = "linux")]
pub fn is_network(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(c.as_ptr(), &mut s) } != 0 {
        return false;
    }
    matches!(
        s.f_type as u64,
        0x6969 // NFS
            | 0x517B // SMB
            | 0xFF53_4D42 // CIFS
            | 0xFE53_4D42 // SMB2
            | 0x0BD0_0BD0 // Lustre
            | 0x4750_4653 // GPFS
            | 0x1983_0326 // BeeGFS
            | 0x00C3_6400 // Ceph
            | 0x5346_414F // AFS
            | 0x6B41_4653 // kAFS
            | 0x0102_1997 // 9p
            | 0x6573_5546 // FUSE
    )
}

#[cfg(target_os = "macos")]
pub fn is_network(path: &Path) -> bool {
    use std::os::unix::ffi::OsStrExt;
    let Ok(c) = std::ffi::CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    let mut s: libc::statfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statfs(c.as_ptr(), &mut s) } != 0 {
        return false;
    }
    s.f_flags & libc::MNT_LOCAL as u32 == 0
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn is_network(_: &Path) -> bool {
    false
}

/// What a path looks like now, for comparison with what was last sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Snap {
    exists: bool,
    size: u64,
    mtime: u128,
}

fn snap(abs: &Path, dir: bool) -> Snap {
    match std::fs::metadata(abs) {
        Ok(m) => Snap {
            exists: true,
            size: if dir { 0 } else { m.len() },
            mtime: m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .map_or(0, |d| d.as_nanos()),
        },
        Err(_) => Snap {
            exists: false,
            size: 0,
            mtime: 0,
        },
    }
}

/// One `change` event: a watched file or directory as it is now.
#[derive(Serialize)]
struct Change<'a> {
    path: &'a str,
    kind: &'static str,
    exists: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    size: Option<u64>,
    /// milliseconds, as in listings
    #[serde(skip_serializing_if = "Option::is_none")]
    mtime: Option<u64>,
}

struct Item {
    path: String,
    abs: PathBuf,
    dir: bool,
    live: Live,
    last: Option<Snap>,
}

impl Item {
    fn event(&self, s: Snap) -> Event {
        let change = Change {
            path: &self.path,
            kind: if self.dir { "dir" } else { "file" },
            exists: s.exists,
            size: (s.exists && !self.dir).then_some(s.size),
            mtime: s.exists.then_some((s.mtime / 1_000_000) as u64),
        };
        Event::default()
            .event("change")
            .data(serde_json::to_string(&change).expect("serialisable"))
    }
}

pub(crate) async fn events_handler(
    State(app): State<crate::App>,
    RawQuery(query): RawQuery,
) -> Answer {
    let query = query.unwrap_or_default();
    let paths: BTreeSet<String> = form_urlencoded::parse(query.as_bytes())
        .filter(|(k, _)| k == "watch")
        .map(|(_, v)| v.into_owned())
        .collect();
    let threads = form_urlencoded::parse(query.as_bytes()).any(|(k, v)| k == "threads" && v != "0");
    let reviews = app.reviews.clone().filter(|_| threads);
    if threads && reviews.is_none() {
        return Err(not_found("reviews are not served here"));
    }
    let given = |key: &str| {
        let mut pairs = form_urlencoded::parse(query.as_bytes());
        pairs.find(|(k, _)| k == key).map(|(_, v)| v.into_owned())
    };
    let lesson = given("lesson");
    let every = given("lessons").is_some_and(|v| v != "0");
    let lessons = app.lessons.clone().filter(|_| every || lesson.is_some());
    if lessons.is_none() && (every || lesson.is_some()) {
        return Err(not_found("lessons are not served here"));
    }
    if paths.len() > MAX_WATCH {
        return Err(bad_request(format!("watch at most {MAX_WATCH} paths")));
    }
    let (tx, rx) = mpsc::unbounded_channel::<Event>();
    if let Some(r) = reviews {
        tokio::spawn(follow_threads(r, tx.clone()));
    }
    if let Some(l) = lessons {
        tokio::spawn(follow_lessons(l, lesson, tx.clone()));
    }
    tokio::spawn(watch(app.roots.clone(), paths, tx));
    let stream = UnboundedReceiverStream::new(rx).map(Ok::<_, Infallible>);
    Ok(Sse::new(stream)
        .keep_alive(KeepAlive::new().interval(Duration::from_secs(15)))
        .into_response())
}

/// Look at every item that can change and send what did. False when the stream is gone.
async fn check(items: &mut [Item], tx: &mpsc::UnboundedSender<Event>) -> bool {
    let probes: Vec<(PathBuf, bool)> = items.iter().map(|i| (i.abs.clone(), i.dir)).collect();
    let Ok(snaps) = tokio::task::spawn_blocking(move || {
        probes
            .iter()
            .map(|(abs, dir)| snap(abs, *dir))
            .collect::<Vec<_>>()
    })
    .await
    else {
        return true;
    };
    for (item, s) in items.iter_mut().zip(snaps) {
        if item.live == Live::Off && item.last.is_some() {
            continue;
        }
        if item.last != Some(s) {
            item.last = Some(s);
            if tx.send(item.event(s)).is_err() {
                return false;
            }
        }
    }
    true
}

async fn watch(roots: Arc<Vec<Root>>, paths: BTreeSet<String>, tx: mpsc::UnboundedSender<Event>) {
    let resolved = tokio::task::spawn_blocking(move || {
        paths
            .into_iter()
            .map(|path| match resolve(&roots, &path) {
                Ok(t) => {
                    let dir = t.meta.is_dir();
                    let live = Live::of(t.root.watch, &t.abs);
                    Item {
                        path,
                        abs: t.abs,
                        dir,
                        live,
                        last: None,
                    }
                }
                // gone already, or never there: reported once as not existing
                Err(_) => Item {
                    path,
                    abs: PathBuf::new(),
                    dir: false,
                    live: Live::Off,
                    last: None,
                },
            })
            .collect::<Vec<_>>()
    })
    .await;
    let Ok(mut items) = resolved else { return };

    // what each path is now, so a change between the page loading and subscribing is seen
    if !check(&mut items, &tx).await {
        return;
    }

    // filesystem events only say when to look
    let (ntx, mut nrx) = mpsc::unbounded_channel::<()>();
    let mut watcher = notify::recommended_watcher(move |_: notify::Result<notify::Event>| {
        let _ = ntx.send(());
    })
    .ok();
    let mut watched = BTreeSet::new();
    for item in items.iter_mut().filter(|i| i.live == Live::Notify) {
        let target = if item.dir {
            item.abs.clone()
        } else {
            item.abs.parent().map(Path::to_path_buf).unwrap_or_default()
        };
        if watched.contains(&target) {
            continue;
        }
        let ok = watcher
            .as_mut()
            .is_some_and(|w| w.watch(&target, RecursiveMode::NonRecursive).is_ok());
        if ok {
            watched.insert(target);
        } else {
            // out of watches, or the platform refused: poll this one
            item.live = Live::Poll;
        }
    }
    let polling = items.iter().any(|i| i.live == Live::Poll);
    let files = items.iter().any(|i| !i.dir && i.live != Live::Off);
    let period = if files {
        OPEN_FILES
    } else if polling {
        POLL
    } else {
        SAFETY
    };
    let mut tick = tokio::time::interval(period);
    tick.tick().await;
    loop {
        tokio::select! {
            got = nrx.recv() => {
                if got.is_none() {
                    // the watcher is gone; keep going on the timer
                    nrx = mpsc::unbounded_channel().1;
                    continue;
                }
                tokio::time::sleep(DEBOUNCE).await;
                while nrx.try_recv().is_ok() {}
            }
            _ = tick.tick() => {}
            _ = tx.closed() => break,
        }
        if !check(&mut items, &tx).await {
            break;
        }
    }
    drop(watcher);
}

/// How often the reviews are read for new threads, replies and changes of state.
const THREADS: Duration = Duration::from_secs(2);

/// A thread as it was last sent: its state and how many entries it has.
type Seen = std::collections::BTreeMap<(String, u64), (String, u64)>;

/// What changed in `now` since `seen`: one `thread` event per new thread, new reply or new
/// state, its `change` saying which (`new`, `reply`, `state`), and `seen` brought up to date.
fn thread_changes(seen: &mut Seen, now: &serde_json::Value) -> Vec<serde_json::Value> {
    let mut out = Vec::new();
    for t in now.as_array().into_iter().flatten() {
        let (Some(review), Some(n)) = (t["review"].as_str(), t["n"].as_u64()) else {
            continue;
        };
        let state = t["state"].as_str().unwrap_or("").to_string();
        let replies = t["replies"].as_u64().unwrap_or(0);
        let change = match seen.get(&(review.to_string(), n)) {
            None => "new",
            Some((_, r)) if *r < replies => "reply",
            Some((s, _)) if *s != state => "state",
            Some(_) => continue,
        };
        let mut e = t.clone();
        e["change"] = change.into();
        out.push(e);
        seen.insert((review.to_string(), n), (state, replies));
    }
    out
}

/// Follow every review's threads: first a `threads` event with each thread's `{review, n,
/// state, replies}` as it is now, for a client to compare with what it saw before it was
/// away; then a `thread` event for each thread that is new, has a new reply or a new state.
async fn follow_threads(
    reviews: Arc<dyn crate::reviews::Reviews>,
    tx: mpsc::UnboundedSender<Event>,
) {
    let read = || {
        let r = reviews.clone();
        tokio::task::spawn_blocking(move || r.threads())
    };
    let mut seen = Seen::new();
    if let Ok(Ok(now)) = read().await {
        thread_changes(&mut seen, &now);
        let brief: Vec<serde_json::Value> = now
            .as_array()
            .into_iter()
            .flatten()
            .map(|t| serde_json::json!({ "review": t["review"], "n": t["n"], "state": t["state"], "replies": t["replies"] }))
            .collect();
        let first = serde_json::json!({ "threads": brief });
        if tx
            .send(Event::default().event("threads").data(first.to_string()))
            .is_err()
        {
            return;
        }
    }
    let mut tick = tokio::time::interval(THREADS);
    tick.tick().await;
    loop {
        tokio::select! {
            _ = tick.tick() => {}
            _ = tx.closed() => break,
        }
        // a review that cannot be read now is looked at again next time
        let Ok(Ok(now)) = read().await else { continue };
        for e in thread_changes(&mut seen, &now) {
            if tx
                .send(Event::default().event("thread").data(e.to_string()))
                .is_err()
            {
                return;
            }
        }
    }
}

/// How often every lesson is looked at, and how often one that is on somebody's screen.
const LESSONS: Duration = Duration::from_secs(2);
const LESSON: Duration = Duration::from_millis(500);

/// The states in `now` that differ from the ones last sent, `seen` brought up to date.
fn lesson_changes(
    seen: &mut std::collections::BTreeMap<String, serde_json::Value>,
    now: &serde_json::Value,
) -> Vec<serde_json::Value> {
    let states = now.as_array().into_iter().flatten();
    let new = states.filter(|s| {
        let Some(id) = s["id"].as_str() else {
            return false;
        };
        seen.insert(id.to_string(), (*s).clone()).as_ref() != Some(*s)
    });
    new.cloned().collect()
}

/// Follow lessons, or the one named: a `lesson` event with where each stands, `{id, n, waits,
/// teacher}`, at first and whenever its last block or its teacher's state changes.
async fn follow_lessons(
    lessons: Arc<dyn crate::lessons::Lessons>,
    id: Option<String>,
    tx: mpsc::UnboundedSender<Event>,
) {
    let mut seen = std::collections::BTreeMap::new();
    let mut tick = tokio::time::interval(if id.is_some() { LESSON } else { LESSONS });
    loop {
        tokio::select! {
            _ = tick.tick() => {}
            _ = tx.closed() => return,
        }
        let (l, id) = (lessons.clone(), id.clone());
        // a lesson that cannot be read now is looked at again next time
        let now = tokio::task::spawn_blocking(move || l.states(id.as_deref())).await;
        let Ok(Ok(now)) = now else { continue };
        for s in lesson_changes(&mut seen, &now) {
            let event = Event::default().event("lesson").data(s.to_string());
            if tx.send(event).is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn threads_are_sent_when_new_replied_to_or_changed() {
        let t = |n: u64, state: &str, replies: u64| serde_json::json!({ "review": "REV-1", "n": n, "state": state, "replies": replies });
        let mut seen = Seen::new();
        assert_eq!(
            thread_changes(&mut seen, &serde_json::json!([t(1, "open", 1)]))[0]["change"],
            "new"
        );
        // nothing changed, nothing sent
        assert!(thread_changes(&mut seen, &serde_json::json!([t(1, "open", 1)])).is_empty());
        let got = thread_changes(
            &mut seen,
            &serde_json::json!([t(1, "addressed", 2), t(2, "open", 1)]),
        );
        let changes: Vec<_> = got
            .iter()
            .map(|e| (e["n"].as_u64().unwrap(), e["change"].as_str().unwrap()))
            .collect();
        assert_eq!(changes, [(1, "reply"), (2, "new")]);
        // resolved without a reply of its own is a change of state
        assert_eq!(
            thread_changes(&mut seen, &serde_json::json!([t(1, "resolved", 2)]))[0]["change"],
            "state"
        );
    }

    #[test]
    fn a_lesson_is_sent_when_its_blocks_or_its_teacher_change() {
        let l = |id: &str, n: u64, state: &str| serde_json::json!({ "id": id, "n": n, "teacher": { "state": state } });
        let mut seen = Default::default();
        let now = serde_json::json!([l("LSN-1", 3, "writing"), l("LSN-2", 0, "none")]);
        assert_eq!(lesson_changes(&mut seen, &now).len(), 2);
        assert!(lesson_changes(&mut seen, &now).is_empty());
        let now = serde_json::json!([l("LSN-1", 3, "waiting"), l("LSN-2", 0, "none")]);
        let sent = lesson_changes(&mut seen, &now);
        assert_eq!(sent, [l("LSN-1", 3, "waiting")]);
    }

    #[test]
    fn local_disk_is_not_network() {
        assert!(!is_network(&std::env::temp_dir()));
        assert_eq!(Live::of(Watch::Auto, &std::env::temp_dir()), Live::Notify);
        assert_eq!(Live::of(Watch::Poll, &std::env::temp_dir()), Live::Poll);
        assert_eq!(Live::of(Watch::Off, &std::env::temp_dir()), Live::Off);
    }

    #[test]
    fn snapshots_see_growth_and_removal() {
        let dir = std::env::temp_dir().join(format!("yajna-live-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("a.log");
        std::fs::write(&f, "one\n").unwrap();
        let a = snap(&f, false);
        assert!(a.exists && a.size == 4);
        std::fs::write(&f, "one\ntwo\n").unwrap();
        assert_ne!(snap(&f, false), a);
        std::fs::remove_file(&f).unwrap();
        assert!(!snap(&f, false).exists);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
