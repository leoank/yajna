//! A data store: Xet-format objects in a directory here or over ssh, read and written whole or not
//! at all, and copied between stores (`docs/data.md` sections 3 and 4).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use yajna_xet::shard::{FileInfo, Layout, Shard, XorbInfo, GLOBAL_DEDUP};
use yajna_xet::xorb::Footer;
use yajna_xet::Hash;

use crate::data::err;
use crate::data::progress::{Counted, Progress};
use crate::user::{user_config, xdg, UserStore};
use crate::vault::Res;

const FORMAT: &str = "yajna-xet/1";

// --- where a store is ------------------------------------------------------------------

pub(crate) enum Backend {
    Dir(PathBuf),
    /// `host` as ssh takes it, `path` as written in the config (`~/` expanded there)
    Ssh {
        host: String,
        path: String,
    },
}

/// Something to write into a store: an object, created only when absent (it is named by
/// its content), or a line added to an index file unless it is there.
pub(crate) enum Op {
    Put { rel: String, src: Src },
    AddLine { rel: String, line: String },
}

pub(crate) enum Src {
    Bytes(Vec<u8>),
    File(PathBuf),
}

pub struct Store {
    pub name: String,
    pub(crate) backend: Backend,
}

impl Store {
    pub(crate) fn describe(&self) -> String {
        match &self.backend {
            Backend::Dir(p) => p.display().to_string(),
            Backend::Ssh { host, path } => format!("{host}:{path}"),
        }
    }

    pub(crate) fn is_ssh(&self) -> bool {
        matches!(self.backend, Backend::Ssh { .. })
    }

    /// `ssh -T host 'cd <path> && <script>'`, with `stdin` fed to it.
    pub(crate) fn ssh(&self, script: &str, stdin: Option<Stdio>) -> Res<std::process::Child> {
        let Backend::Ssh { host, path } = &self.backend else {
            unreachable!()
        };
        let cd = crate::run::remote::q_home(path)?;
        Command::new("ssh")
            .args(["-T", host])
            .arg(format!("cd {cd} && {script}"))
            .stdin(stdin.unwrap_or(Stdio::null()))
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| format!("ssh {host}: {e}"))
    }

    pub(crate) fn ssh_lines(&self, script: &str, input: &str) -> Res<String> {
        let mut child = self.ssh(script, Some(Stdio::piped()))?;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .map_err(err)?;
        let out = child.wait_with_output().map_err(err)?;
        if !out.status.success() {
            return Err(format!(
                "store {} ({}): {}",
                self.name,
                self.describe(),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Whether it is a store of this format; `Err` when it cannot be reached.
    pub(crate) fn is_store(&self) -> Res<bool> {
        let text = match &self.backend {
            Backend::Dir(root) => fs::read_to_string(root.join("store.toml")).unwrap_or_default(),
            Backend::Ssh { .. } => self.ssh_lines("cat store.toml 2>/dev/null; true", "")?,
        };
        Ok(text.contains(&format!("format = \"{FORMAT}\"")))
    }

    /// Make the store if it is not there yet.
    pub(crate) fn ensure(&self) -> Res<()> {
        let marker = format!("# a yajna data store (docs/data.md)\nformat = \"{FORMAT}\"\n");
        match &self.backend {
            Backend::Dir(root) => {
                if !self.is_store()? {
                    if root.join("store.toml").is_file() {
                        return Err(format!("{}: not a {FORMAT} store", root.display()));
                    }
                    for d in ["xorbs", "shards", "files", "chunks"] {
                        fs::create_dir_all(root.join(d))
                            .map_err(|e| format!("{}: {e}", root.display()))?;
                    }
                    write_atomic(&root.join("store.toml"), marker.as_bytes())?;
                }
            }
            Backend::Ssh { host, path } => {
                // `cd` needs the directory: made first, outside it
                let q = crate::run::remote::q_home(path)?;
                let out = Command::new("ssh")
                    .args(["-T", host])
                    .arg(format!(
                        "mkdir -p {q}/xorbs {q}/shards {q}/files {q}/chunks && cd {q} && \
                         {{ [ -f store.toml ] || printf '%s' {} > store.toml; }} && cat store.toml",
                        crate::run::remote::q_home(&marker).unwrap_or_default()
                    ))
                    .output()
                    .map_err(|e| format!("ssh {host}: {e}"))?;
                if !out.status.success() {
                    return Err(format!(
                        "store {} ({}): {}",
                        self.name,
                        self.describe(),
                        String::from_utf8_lossy(&out.stderr).trim()
                    ));
                }
                if !String::from_utf8_lossy(&out.stdout).contains(&format!("format = \"{FORMAT}\""))
                {
                    return Err(format!("{}: not a {FORMAT} store", self.describe()));
                }
            }
        }
        Ok(())
    }

    /// Which of `rels` exist.
    pub(crate) fn exists(&self, rels: &[String]) -> Res<HashSet<String>> {
        if rels.is_empty() {
            return Ok(HashSet::new());
        }
        match &self.backend {
            Backend::Dir(root) => Ok(rels
                .iter()
                .filter(|r| root.join(r).is_file())
                .cloned()
                .collect()),
            Backend::Ssh { .. } => {
                let out = self.ssh_lines(
                    "while IFS= read -r f; do [ -f \"$f\" ] && printf '%s\\n' \"$f\"; done; true",
                    &(rels.join("\n") + "\n"),
                )?;
                Ok(out.lines().map(str::to_string).collect())
            }
        }
    }

    /// Copy `rels` (which exist) into `dir`, at the same relative paths.
    pub(crate) fn fetch_into(&self, rels: &[String], dir: &Path) -> Res<()> {
        if rels.is_empty() {
            return Ok(());
        }
        match &self.backend {
            Backend::Dir(root) => {
                for r in rels {
                    let to = dir.join(r);
                    fs::create_dir_all(to.parent().unwrap()).map_err(err)?;
                    if fs::hard_link(root.join(r), &to).is_err() {
                        fs::copy(root.join(r), &to).map_err(|e| format!("{r}: {e}"))?;
                    }
                }
                Ok(())
            }
            Backend::Ssh { .. } => {
                fs::create_dir_all(dir).map_err(err)?;
                let mut child = self.ssh("tar -cf - -T -", Some(Stdio::piped()))?;
                let mut stdin = child.stdin.take().unwrap();
                let list = rels.join("\n") + "\n";
                let writer = std::thread::spawn(move || stdin.write_all(list.as_bytes()));
                let mut tar = Command::new("tar")
                    .arg("-xf")
                    .arg("-")
                    .arg("-C")
                    .arg(dir)
                    .stdin(Stdio::piped())
                    .spawn()
                    .map_err(|e| format!("tar: {e}"))?;
                {
                    // through here rather than a pipe between the two, to count it
                    let bar = Progress::new(format!("{} → here", self.name), None);
                    let mut into = tar.stdin.take().unwrap();
                    let _ = std::io::copy(
                        &mut Counted {
                            inner: child.stdout.take().unwrap(),
                            bar: &bar,
                        },
                        &mut into,
                    );
                }
                let status = tar.wait().map_err(|e| format!("tar: {e}"))?;
                let _ = writer.join();
                let out = child.wait_with_output().map_err(err)?;
                if !status.success() || !out.status.success() {
                    return Err(format!(
                        "store {} ({}): fetching {}: {}",
                        self.name,
                        self.describe(),
                        crate::vault::plural(rels.len(), "file"),
                        String::from_utf8_lossy(&out.stderr).trim()
                    ));
                }
                Ok(())
            }
        }
    }

    /// The contents of those of `rels` that exist.
    pub(crate) fn read(&self, rels: &[String], staging: &Path) -> Res<HashMap<String, Vec<u8>>> {
        match &self.backend {
            Backend::Dir(root) => Ok(rels
                .iter()
                .filter_map(|r| fs::read(root.join(r)).ok().map(|b| (r.clone(), b)))
                .collect()),
            Backend::Ssh { .. } => {
                let have: Vec<String> = self.exists(rels)?.into_iter().collect();
                let dir = staging.join("read");
                self.fetch_into(&have, &dir)?;
                let out = have
                    .iter()
                    .map(|r| fs::read(dir.join(r)).map(|b| (r.clone(), b)).map_err(err))
                    .collect();
                let _ = fs::remove_dir_all(&dir);
                out
            }
        }
    }

    /// Write `ops` in order: objects before the shard that names them, the shard before
    /// the index entries that point at it.
    pub(crate) fn apply(&self, ops: Vec<Op>, staging: &Path) -> Res<()> {
        self.apply_counted(ops, staging, None)
    }

    /// As `apply`, counting the bytes of the objects it copies on `bar`.
    pub(crate) fn apply_counted(
        &self,
        ops: Vec<Op>,
        staging: &Path,
        bar: Option<&Progress>,
    ) -> Res<()> {
        match &self.backend {
            Backend::Dir(root) => {
                for op in ops {
                    match op {
                        Op::Put { rel, src } => {
                            let to = root.join(&rel);
                            if to.is_file() {
                                continue;
                            }
                            match src {
                                Src::Bytes(b) => write_atomic(&to, &b)?,
                                Src::File(f) => {
                                    copy_atomic(&f, &to)?;
                                    if let Some(bar) = bar {
                                        bar.add(fs::metadata(&to).map(|m| m.len()).unwrap_or(0));
                                    }
                                }
                            }
                        }
                        Op::AddLine { rel, line } => {
                            let to = root.join(&rel);
                            let have = fs::read_to_string(&to).unwrap_or_default();
                            if !have.lines().any(|l| l == line) {
                                write_atomic(&to, format!("{have}{line}\n").as_bytes())?;
                            }
                        }
                    }
                }
                Ok(())
            }
            Backend::Ssh { .. } => {
                // stage the objects and a script that moves each into place unless present,
                // send them as one tar stream, run the script there
                let dir = staging.join("out");
                fs::create_dir_all(&dir).map_err(err)?;
                let mut script = String::from("set -e\nt=\"$1\"\n");
                for (i, op) in ops.into_iter().enumerate() {
                    match op {
                        Op::Put { rel, src } => {
                            let name = format!("o{i}");
                            match src {
                                Src::Bytes(b) => fs::write(dir.join(&name), b).map_err(err)?,
                                Src::File(f) => {
                                    if fs::hard_link(&f, dir.join(&name)).is_err() {
                                        fs::copy(&f, dir.join(&name))
                                            .map_err(|e| format!("{}: {e}", f.display()))?;
                                    }
                                }
                            }
                            let parent = rel.rsplit_once('/').map(|p| p.0).unwrap_or(".");
                            script.push_str(&format!("[ -f {rel} ] || {{ mkdir -p {parent} && mv \"$t/{name}\" {rel}; }}\n"));
                        }
                        Op::AddLine { rel, line } => {
                            let parent = rel.rsplit_once('/').map(|p| p.0).unwrap_or(".");
                            script.push_str(&format!("mkdir -p {parent}; grep -qxF {line} {rel} 2>/dev/null || printf '%s\\n' {line} >> {rel}\n"));
                        }
                    }
                }
                fs::write(dir.join("apply.sh"), script).map_err(err)?;
                let incoming = format!(".incoming/{}-{}", std::process::id(), unique());
                let mut child = self.ssh(
                    &format!("mkdir -p {incoming} && tar -xf - -C {incoming} && sh {incoming}/apply.sh {incoming} && rm -rf {incoming}"),
                    Some(Stdio::piped()),
                )?;
                let mut stdin = child.stdin.take().unwrap();
                let mut tar = Command::new("tar")
                    .arg("-cf")
                    .arg("-")
                    .arg("-C")
                    .arg(&dir)
                    .arg(".")
                    .stdout(Stdio::piped())
                    .spawn()
                    .map_err(|e| format!("tar: {e}"))?;
                {
                    let mut out = tar.stdout.take().unwrap();
                    let _ = match bar {
                        Some(bar) => std::io::copy(&mut Counted { inner: out, bar }, &mut stdin),
                        None => std::io::copy(&mut out, &mut stdin),
                    };
                    drop(stdin);
                }
                let status = tar.wait().map_err(|e| format!("tar: {e}"))?;
                let out = child.wait_with_output().map_err(err)?;
                let _ = fs::remove_dir_all(&dir);
                if !status.success() || !out.status.success() {
                    return Err(format!(
                        "store {} ({}): {}",
                        self.name,
                        self.describe(),
                        String::from_utf8_lossy(&out.stderr).trim()
                    ));
                }
                Ok(())
            }
        }
    }

    /// The recipes this store has of `hashes`, from the first shard each is listed in.
    pub(crate) fn recipes(&self, hashes: &[Hash], staging: &Path) -> Res<HashMap<Hash, FileInfo>> {
        let rels: Vec<String> = hashes.iter().map(|h| fanned("files", h)).collect();
        let lists = self.read(&rels, staging)?;
        let mut want: BTreeMap<String, Vec<Hash>> = BTreeMap::new();
        for h in hashes {
            if let Some(list) = lists.get(&fanned("files", h)) {
                if let Some(first) = String::from_utf8_lossy(list)
                    .lines()
                    .find(|l| !l.is_empty())
                {
                    want.entry(format!("shards/{first}")).or_default().push(*h);
                }
            }
        }
        let shards = self.read(&want.keys().cloned().collect::<Vec<_>>(), staging)?;
        let mut out = HashMap::new();
        for (rel, files) in want {
            let Some(bytes) = shards.get(&rel) else {
                continue;
            };
            let mut shard =
                Shard::parse(bytes).map_err(|e| format!("{rel} in store {}: {e}", self.name))?;
            for h in files {
                if let Some(f) = shard.files.remove(&h) {
                    out.insert(h, f);
                }
            }
        }
        Ok(out)
    }

    /// For each of `hashes`: whether this store can rebuild it.
    pub(crate) fn holdings(&self, hashes: &[Hash], staging: &Path) -> Res<Holdings> {
        let recipes = self.recipes(hashes, staging)?;
        let xorbs: BTreeSet<String> = recipes
            .values()
            .flat_map(|f| f.terms.iter().map(|t| fanned("xorbs", &t.xorb)))
            .collect();
        let have = self.exists(&xorbs.into_iter().collect::<Vec<_>>())?;
        let mut out = HashMap::new();
        for h in hashes {
            let state = match recipes.get(h) {
                None => Holding::Absent,
                Some(f) => {
                    let missing = f
                        .terms
                        .iter()
                        .map(|t| t.xorb)
                        .collect::<HashSet<_>>()
                        .into_iter()
                        .filter(|x| !have.contains(&fanned("xorbs", x)))
                        .count();
                    if missing == 0 {
                        Holding::Whole(f.clone())
                    } else {
                        Holding::Partial(missing)
                    }
                }
            };
            out.insert(*h, state);
        }
        Ok(out)
    }

    /// Every object under `dir` (`xorbs`, `shards`, `files`, `chunks`), as relative paths.
    pub(crate) fn list(&self, dir: &str) -> Res<Vec<String>> {
        match &self.backend {
            Backend::Dir(root) => {
                fn walk(base: &Path, p: &Path, out: &mut Vec<String>) {
                    for e in fs::read_dir(p).into_iter().flatten().flatten() {
                        let path = e.path();
                        let name = e.file_name().to_string_lossy().to_string();
                        if path.is_dir() {
                            walk(base, &path, out);
                        } else if !name.starts_with('.') {
                            out.push(
                                path.strip_prefix(base)
                                    .unwrap()
                                    .to_string_lossy()
                                    .replace('\\', "/"),
                            );
                        }
                    }
                }
                let mut out = Vec::new();
                walk(root, &root.join(dir), &mut out);
                Ok(out)
            }
            Backend::Ssh { .. } => {
                let out = self.ssh_lines(
                    &format!("[ ! -d {dir} ] || find {dir} -type f ! -name '.*'"),
                    "",
                )?;
                Ok(out.lines().map(str::to_string).collect())
            }
        }
    }

    /// Delete `rels`, in order.
    pub(crate) fn remove(&self, rels: &[String]) -> Res<()> {
        if rels.is_empty() {
            return Ok(());
        }
        match &self.backend {
            Backend::Dir(root) => {
                for r in rels {
                    match fs::remove_file(root.join(r)) {
                        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                            return Err(format!("{r}: {e}"))
                        }
                        _ => {}
                    }
                }
                Ok(())
            }
            Backend::Ssh { .. } => {
                self.ssh_lines(
                    "while IFS= read -r f; do rm -f \"$f\"; done",
                    &(rels.join("\n") + "\n"),
                )?;
                Ok(())
            }
        }
    }

    /// Hold off drops while this lives: a `locks/write-*` directory, made only when no
    /// drop runs (waiting up to `YAJNA_LOCK_WAIT` seconds, 600 by default, for one to end).
    pub(crate) fn lock_write(&self) -> Res<Lock<'_>> {
        let name = format!("locks/write-{}-{:x}", std::process::id(), fastrand::u64(..));
        let wait = lock_wait();
        match &self.backend {
            Backend::Dir(root) => {
                fs::create_dir_all(root.join("locks")).map_err(err)?;
                let start = std::time::Instant::now();
                loop {
                    fs::create_dir(root.join(&name)).map_err(|e| format!("{name}: {e}"))?;
                    if !root.join("locks/drop").exists() {
                        break;
                    }
                    let _ = fs::remove_dir(root.join(&name));
                    if start.elapsed().as_secs() >= wait {
                        return Err(format!(
                            "store {} is being dropped from (locks/drop); try again when that ends",
                            self.name
                        ));
                    }
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
            }
            Backend::Ssh { .. } => {
                self.ssh_lines(
                    &format!(
                        "mkdir -p locks; i=0; while :; do mkdir {name}; [ -d locks/drop ] || exit 0; rmdir {name}; \
                         i=$((i+1)); if [ $i -gt {wait} ]; then echo 'store {} is being dropped from (locks/drop); try again when that ends' >&2; exit 3; fi; sleep 1; done",
                        self.name
                    ),
                    "",
                )?;
            }
        }
        Ok(Lock {
            store: self,
            rel: name,
        })
    }

    /// The drop lock, `locks/drop`, taken once no write lock younger than six hours is held
    /// (an older one is a writer that died).
    pub(crate) fn lock_drop(&self) -> Res<Lock<'_>> {
        let wait = lock_wait();
        let busy = || {
            format!(
                "store {} is in use by another yajna (locks/write-*); try again when it ends",
                self.name
            )
        };
        match &self.backend {
            Backend::Dir(root) => {
                fs::create_dir_all(root.join("locks")).map_err(err)?;
                fs::create_dir(root.join("locks/drop")).map_err(|_| {
                    format!("another drop from store {} runs (locks/drop)", self.name)
                })?;
                let start = std::time::Instant::now();
                loop {
                    let fresh = fs::read_dir(root.join("locks"))
                        .map_err(err)?
                        .flatten()
                        .any(|e| {
                            e.file_name().to_string_lossy().starts_with("write-")
                                && e.metadata()
                                    .and_then(|m| m.modified())
                                    .ok()
                                    .and_then(|t| t.elapsed().ok())
                                    .is_some_and(|age| age.as_secs() < 6 * 3600)
                        });
                    if !fresh {
                        break;
                    }
                    if start.elapsed().as_secs() >= wait {
                        let _ = fs::remove_dir(root.join("locks/drop"));
                        return Err(busy());
                    }
                    std::thread::sleep(std::time::Duration::from_secs(1));
                }
            }
            Backend::Ssh { .. } => {
                self.ssh_lines(
                    &format!(
                        "mkdir -p locks; mkdir locks/drop 2>/dev/null || {{ echo 'another drop from store {} runs (locks/drop)' >&2; exit 3; }}; i=0; \
                         while [ -n \"$(find locks -name 'write-*' -mmin -360 | head -1)\" ]; do i=$((i+1)); \
                         if [ $i -gt {wait} ]; then rmdir locks/drop; echo {} >&2; exit 3; fi; sleep 1; done",
                        self.name,
                        crate::run::remote::q_home(&busy()).unwrap_or_default()
                    ),
                    "",
                )?;
            }
        }
        Ok(Lock {
            store: self,
            rel: "locks/drop".into(),
        })
    }

    /// The local directory of a directory store.
    pub(crate) fn dir(&self) -> Option<&Path> {
        match &self.backend {
            Backend::Dir(p) => Some(p),
            Backend::Ssh { .. } => None,
        }
    }
}

/// What a store holds of each file asked about.
pub(crate) type Holdings = HashMap<Hash, Holding>;

/// A lock directory in a store, removed when dropped.
pub(crate) struct Lock<'a> {
    pub(crate) store: &'a Store,
    pub(crate) rel: String,
}

impl Drop for Lock<'_> {
    fn drop(&mut self) {
        match &self.store.backend {
            Backend::Dir(root) => {
                let _ = fs::remove_dir(root.join(&self.rel));
            }
            Backend::Ssh { .. } => {
                let _ = self.store.ssh_lines(&format!("rmdir {}", self.rel), "");
            }
        }
    }
}

fn lock_wait() -> u64 {
    std::env::var("YAJNA_LOCK_WAIT")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(600)
}

#[derive(Clone)]
pub(crate) enum Holding {
    Whole(FileInfo),
    /// the recipe, missing this many xorbs
    Partial(usize),
    Absent,
}

pub(crate) fn fanned(dir: &str, h: &Hash) -> String {
    let hex = h.hex();
    format!("{dir}/{}/{hex}", &hex[..2])
}

fn unique() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    N.fetch_add(1, Ordering::Relaxed)
}

pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Res<()> {
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let tmp = dir.join(format!(
        ".{}.{}-{}.tmp",
        path.file_name().unwrap().to_string_lossy(),
        std::process::id(),
        unique()
    ));
    fs::write(&tmp, bytes).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("{}: {e}", path.display()))
}

fn copy_atomic(from: &Path, to: &Path) -> Res<()> {
    let dir = to.parent().unwrap();
    fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let tmp = dir.join(format!(
        ".{}.{}-{}.tmp",
        to.file_name().unwrap().to_string_lossy(),
        std::process::id(),
        unique()
    ));
    fs::copy(from, &tmp).map_err(|e| format!("{}: {e}", from.display()))?;
    fs::rename(&tmp, to).map_err(|e| format!("{}: {e}", to.display()))
}

/// The stores on this machine: `local` first, then the configured ones by name.
pub fn stores() -> Res<Vec<Store>> {
    let config = user_config()?;
    let local_default = xdg("XDG_DATA_HOME", ".local/share")
        .join("yajna")
        .join("store");
    let mut named: BTreeMap<String, Store> = BTreeMap::new();
    for (name, s) in &config.stores {
        let backend = match s {
            UserStore::Path(p) | UserStore::Table { path: p, ssh: None } => {
                Backend::Dir(PathBuf::from(crate::serve::expand(p)))
            }
            UserStore::Table {
                path,
                ssh: Some(host),
            } => Backend::Ssh {
                host: host.clone(),
                path: path.clone(),
            },
        };
        named.insert(
            name.clone(),
            Store {
                name: name.clone(),
                backend,
            },
        );
    }
    let local = named.remove("local").unwrap_or(Store {
        name: "local".into(),
        backend: Backend::Dir(local_default),
    });
    if local.is_ssh() {
        return Err("the store named local must be on this machine".into());
    }
    let mut out = vec![local];
    out.extend(named.into_values());
    Ok(out)
}

pub(crate) fn named<'a>(all: &'a [Store], name: &str) -> Res<&'a Store> {
    all.iter().find(|s| s.name == name).ok_or_else(|| {
        format!(
            "no store {name}: name it under [stores] in {}",
            crate::user::config_path().display()
        )
    })
}

/// A scratch directory inside `local` (so files hard-link into it), removed when dropped.
pub(crate) struct Staging(pub(crate) PathBuf);

impl Staging {
    pub(crate) fn new(local: &Store) -> Res<Staging> {
        let root = local.dir().unwrap().join(".staging").join(format!(
            "{}-{}",
            std::process::id(),
            unique()
        ));
        fs::create_dir_all(&root).map_err(err)?;
        Ok(Staging(root))
    }
}

impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The writes that store a shard and index it: its files' recipes, and the chunks a dedup
/// lookup may ask for (those eligible by hash and the flagged ones, a file's first).
pub(crate) fn shard_ops(shard: &Shard) -> Vec<Op> {
    let bytes = shard.to_bytes(Layout::Stored);
    let hex = yajna_xet::hash::chunk_hash(&bytes).hex();
    let mut ops = vec![Op::Put {
        rel: format!("shards/{hex}"),
        src: Src::Bytes(bytes),
    }];
    for f in shard.files.keys() {
        ops.push(Op::AddLine {
            rel: fanned("files", f),
            line: hex.clone(),
        });
    }
    for x in shard.xorbs.values() {
        for c in &x.chunks {
            if c.flags & GLOBAL_DEDUP != 0 || c.hash.global_dedup_eligible() {
                ops.push(Op::Put {
                    rel: fanned("chunks", &c.hash),
                    src: Src::Bytes(format!("{hex}\n").into_bytes()),
                });
            }
        }
    }
    ops
}

/// A shard of `files` and the new `xorbs`, a file's first chunk flagged where it lies in one.
pub(crate) fn shard_of(files: &[FileInfo], xorbs: Vec<XorbInfo>) -> Shard {
    let mut firsts: HashMap<Hash, Vec<u32>> = HashMap::new();
    for t in files.iter().filter_map(|f| f.terms.first()) {
        firsts.entry(t.xorb).or_default().push(t.start);
    }
    let mut shard = Shard::default();
    for mut x in xorbs {
        for &i in firsts.get(&x.hash).into_iter().flatten() {
            x.chunks[i as usize].flags |= GLOBAL_DEDUP;
        }
        shard.xorbs.insert(x.hash, x);
    }
    for f in files {
        shard.files.insert(f.hash, f.clone());
    }
    shard
}

/// The footer at the end of a serialized xorb on disk, without reading its chunks.
fn footer_of(path: &Path) -> Res<(Footer, u32)> {
    let mut f = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let len = f.metadata().map_err(err)?.len();
    let mut n = [0u8; 4];
    f.seek(SeekFrom::End(-4)).map_err(err)?;
    f.read_exact(&mut n).map_err(err)?;
    let info = u32::from_le_bytes(n) as u64 + 4;
    if info > len {
        return Err(format!("{}: not a xorb with a footer", path.display()));
    }
    let mut tail = vec![0u8; info as usize];
    f.seek(SeekFrom::End(-(info as i64))).map_err(err)?;
    f.read_exact(&mut tail).map_err(err)?;
    Ok((
        Footer::parse(&tail).map_err(|e| format!("{}: {e}", path.display()))?,
        len as u32,
    ))
}

/// Copy the files `recipes` describes from `from` to `to`: the xorbs `to` lacks, then a
/// shard of their recipes and the new xorbs, then its index entries. Returns the xorbs and
/// bytes sent.
pub(crate) fn copy(
    from: &Store,
    to: &Store,
    recipes: &[FileInfo],
    staging: &Path,
) -> Res<(usize, u64)> {
    let _lock = to.lock_write()?;
    let need: BTreeSet<String> = recipes
        .iter()
        .flat_map(|f| f.terms.iter().map(|t| fanned("xorbs", &t.xorb)))
        .collect();
    let have = to.exists(&need.iter().cloned().collect::<Vec<_>>())?;
    let missing: Vec<String> = need.into_iter().filter(|r| !have.contains(r)).collect();
    let src_dir = match from.dir() {
        Some(d) => d.to_path_buf(),
        None => {
            let d = staging.join("in");
            from.fetch_into(&missing, &d)?;
            d
        }
    };
    let mut ops = Vec::new();
    let mut infos = Vec::new();
    let mut bytes = 0u64;
    for r in &missing {
        let path = src_dir.join(r);
        let (footer, len) = footer_of(&path)?;
        if fanned("xorbs", &footer.hash) != *r {
            return Err(format!(
                "{r} in store {} holds xorb {}",
                from.name, footer.hash
            ));
        }
        bytes += len as u64;
        infos.push(XorbInfo::from_footer(&footer, len));
        ops.push(Op::Put {
            rel: r.clone(),
            src: Src::File(path),
        });
    }
    ops.extend(shard_ops(&shard_of(recipes, infos)));
    let bar = Progress::new(format!("{} → {}", from.name, to.name), Some(bytes));
    to.apply_counted(ops, staging, Some(&bar))?;
    Ok((missing.len(), bytes))
}
