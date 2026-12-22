//! `yajna data add`: a file or a folder chunked, stored in `local` and described by its ART page.

use std::collections::HashMap;
use std::fs;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use yajna_xet::compress::Scheme;
use yajna_xet::file::Packer;
use yajna_xet::shard::{FileInfo, Shard, XorbInfo};
use yajna_xet::xorb::{Compression, Xorb};
use yajna_xet::Hash;

use crate::data::pages::{sha256_of, MANIFEST_HEADER};
use crate::data::progress::{Counted, Progress};
use crate::data::store::{
    copy, fanned, named, shard_of, shard_ops, stores, write_atomic, Staging, Store,
};
use crate::data::{err, human, size_setting, xet_err};
use crate::frontmatter::{edit_frontmatter, insert_after, set_field};
use crate::vault::{rel, Res, Vault};

// --- add -------------------------------------------------------------------------------

fn compression(vault: &Vault) -> Res<Compression> {
    match vault.cfg.data.compression.as_deref() {
        None | Some("lz4") => Ok(Compression::Auto),
        Some("zstd") => Ok(Compression::Fixed(Scheme::Zstd)),
        Some(other) => Err(format!(
            "[data] compression = {other:?} in yajna.toml: lz4 or zstd"
        )),
    }
}

/// What `add` was given: a file, or a folder and the files under it (relative paths, sorted).
struct Source {
    path: PathBuf,
    members: Option<Vec<String>>,
}

impl Source {
    fn of(p: &Path) -> Res<Source> {
        let meta = fs::metadata(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let path = fs::canonicalize(p).map_err(|e| format!("{}: {e}", p.display()))?;
        let members = if meta.is_dir() {
            Some(walk_bundle(&path)?)
        } else {
            None
        };
        Ok(Source { path, members })
    }
}

/// The files under `dir`, as sorted relative paths with `/`; symlinks and names a manifest
/// line cannot hold are refused.
fn walk_bundle(dir: &Path) -> Res<Vec<String>> {
    fn walk(base: &Path, p: &Path, out: &mut Vec<String>) -> Res<()> {
        for e in fs::read_dir(p).map_err(|e| format!("{}: {e}", p.display()))? {
            let e = e.map_err(err)?;
            let path = e.path();
            let t = e.file_type().map_err(err)?;
            if t.is_symlink() {
                return Err(format!(
                    "{} is a symlink: a bundle holds files and folders only",
                    path.display()
                ));
            }
            if t.is_dir() {
                walk(base, &path, out)?;
                continue;
            }
            let rel = path
                .strip_prefix(base)
                .unwrap()
                .to_string_lossy()
                .replace('\\', "/");
            if rel.contains(['\t', '\n', '\r']) {
                return Err(format!(
                    "{}: a name with a tab or newline cannot go in a bundle's manifest",
                    path.display()
                ));
            }
            out.push(rel);
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out)?;
    if out.is_empty() {
        return Err(format!("{} has no files", dir.display()));
    }
    out.sort();
    Ok(out)
}

/// A reader that also takes the sha256 of what passes through.
struct ShaReader<R> {
    inner: R,
    sha: Sha256,
}

impl<R: Read> Read for ShaReader<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.sha.update(&buf[..n]);
        Ok(n)
    }
}

/// One source's worth of what was packed: the file, or the bundle's manifest.
struct Packed {
    xet: Hash,
    sha256: String,
    /// the file's size, or the sum of a bundle's files
    size: u64,
    deduped: u64,
    /// a bundle's file count
    files: Option<usize>,
}

/// Store `sources` in `local`, deduplicated against what it holds, under its write lock:
/// what each became, and the recipes of every file stored (for a push after).
fn pack_local(
    local: &Store,
    compression: Compression,
    sources: &[Source],
) -> Res<(Vec<Packed>, Vec<FileInfo>)> {
    local.ensure()?;
    let staging = Staging::new(local)?;
    let root = local.dir().unwrap().to_path_buf();
    // a drop must not delete a xorb this add has just deduplicated against
    let _lock = local.lock_write()?;
    // bundles' manifests go in xorbs of their own, so reading one fetches kilobytes, not
    // the last 64 MB of a session
    let new_xorbs: std::cell::RefCell<Vec<XorbInfo>> = Default::default();
    let mut packed = Vec::new();
    let mut total = 0u64;
    for src in sources {
        match &src.members {
            None => total += fs::metadata(&src.path).map(|m| m.len()).unwrap_or(0),
            Some(members) => {
                total += members
                    .iter()
                    .map(|r| fs::metadata(src.path.join(r)).map(|m| m.len()).unwrap_or(0))
                    .sum::<u64>()
            }
        }
    }
    let bar = Progress::new("storing", Some(total));
    let files = {
        let sink = |x: Xorb| {
            let rel = fanned("xorbs", &x.footer.hash);
            if !root.join(&rel).is_file() {
                write_atomic(&root.join(&rel), &x.bytes).map_err(xet_err)?;
            }
            new_xorbs
                .borrow_mut()
                .push(XorbInfo::from_footer(&x.footer, x.bytes.len() as u32));
            Ok(())
        };
        let mut packer = Packer::new(compression, sink);
        let mut manifests = Packer::new(compression, sink);
        let lookup = |h: &Hash| -> Res<Vec<XorbInfo>> {
            let Ok(hex) = fs::read_to_string(root.join(fanned("chunks", h))) else {
                return Ok(Vec::new());
            };
            let path = root.join("shards").join(hex.trim());
            let bytes = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            Ok(Shard::parse(&bytes)
                .map_err(|e| format!("{}: {e}", path.display()))?
                .xorbs
                .into_values()
                .collect())
        };
        let pack = |packer: &mut Packer,
                    path: &Path,
                    reader: &mut dyn Read|
         -> Res<(yajna_xet::file::Added, String)> {
            let mut r = ShaReader {
                inner: BufReader::new(reader),
                sha: Sha256::new(),
            };
            let a = packer
                .add_with(&mut r, &mut |h| lookup(h).map_err(xet_err))
                .map_err(|e| format!("{}: {e}", path.display()))?;
            Ok((a, format!("{:x}", r.sha.finalize())))
        };
        for src in sources {
            let open = |p: &Path| {
                fs::File::open(p)
                    .map(|f| Counted {
                        inner: f,
                        bar: &bar,
                    })
                    .map_err(|e| format!("{}: {e}", p.display()))
            };
            match &src.members {
                None => {
                    let (a, sha256) = pack(&mut packer, &src.path, &mut open(&src.path)?)?;
                    packed.push(Packed {
                        xet: a.hash,
                        sha256,
                        size: a.bytes,
                        deduped: a.deduped,
                        files: None,
                    });
                }
                Some(members) => {
                    // every file, then the manifest naming them
                    let mut manifest = String::from(MANIFEST_HEADER);
                    let (mut size, mut deduped) = (0, 0);
                    for rel in members {
                        let path = src.path.join(rel);
                        let (a, sha256) = pack(&mut packer, &path, &mut open(&path)?)?;
                        manifest.push_str(&format!(
                            "{rel}\t{}\t{sha256}\t{}\n",
                            a.bytes,
                            a.hash.hex()
                        ));
                        size += a.bytes;
                        deduped += a.deduped;
                    }
                    let (a, sha256) = pack(&mut manifests, &src.path, &mut manifest.as_bytes())?;
                    packed.push(Packed {
                        xet: a.hash,
                        sha256,
                        size,
                        deduped,
                        files: Some(members.len()),
                    });
                }
            }
        }
        let mut files = packer.finish().map_err(err)?;
        files.extend(manifests.finish().map_err(err)?);
        files
    };
    local.apply(
        shard_ops(&shard_of(&files, new_xorbs.into_inner())),
        &staging.0,
    )?;
    Ok((packed, files))
}

/// Where a stored file is written out: its own path when inside the notebook (then kept out
/// of git), else `data/<ART id>/<name>`.
fn home_of(vault: &Vault, src: &Path, id: &str) -> Res<String> {
    let name = src
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    let vroot = fs::canonicalize(&vault.root).map_err(err)?;
    let path = match src.strip_prefix(&vroot) {
        Ok(inside) => inside.to_string_lossy().replace('\\', "/"),
        Err(_) => format!("data/{id}/{name}"),
    };
    ignore(vault, &path)?;
    Ok(path)
}

/// The fields of a stored page, set where the page has them and added after `hash`
/// otherwise.
fn put_stored(fm: &mut Vec<String>, path: &str, p: &Packed) {
    set_field(fm, "store", "xet");
    set_field(fm, "path", path);
    set_field(fm, "hash", &format!("sha256:{}", p.sha256));
    let mut fields = vec![("xet", p.xet.hex()), ("size", p.size.to_string())];
    match p.files {
        None => fields.push(("kind", "file".into())),
        Some(n) => fields.extend([("kind", "bundle".into()), ("files", n.to_string())]),
    }
    let mut after = "hash";
    for (k, v) in fields {
        if fm.iter().any(|l| l.starts_with(&format!("{k}:"))) {
            set_field(fm, k, &v);
        } else {
            insert_after(fm, after, &format!("{k}: {v}"));
        }
        after = k;
    }
}

fn stored_msg(id: &str, name: &str, store: &str, p: &Packed) -> String {
    match p.files {
        None => format!(
            "{id}: {name} stored in {store} ({}, {} of it already there)",
            human(p.size),
            human(p.deduped)
        ),
        Some(n) => format!(
            "{id}: {name}/ stored in {store} as a bundle of {} ({}, {} of it already there)",
            crate::vault::plural(n, "file"),
            human(p.size),
            human(p.deduped)
        ),
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn add(
    vault: &Vault,
    paths: &[PathBuf],
    art: Option<&str>,
    project: Option<&str>,
    run: Option<&str>,
    title: Option<&str>,
    to: Option<&str>,
) -> Res<i32> {
    if let Some(art) = art {
        return convert(vault, art, paths, to);
    }
    if title.is_some() && paths.len() > 1 {
        return Err(crate::out::usage(
            "--title names one file's page; leave it out for several",
        ));
    }
    let run_page = run.map(|r| vault.find_a("run", r)).transpose()?;
    let project = project.map(str::to_string).or_else(|| {
        run_page
            .as_ref()
            .and_then(|p| p.field("project").map(str::to_string))
    });
    // what the page needs is checked before anything is stored
    if project.is_none() && !vault.is_project() {
        return Err(crate::out::usage(
            "an artifact needs --project PRJ-… (or --run RUN-…)",
        ));
    }
    if let Some(p) = &project {
        vault.find(p)?;
    }
    let compression = compression(vault)?;
    let all = stores()?;
    if let Some(t) = to {
        named(&all, t)?;
    }
    let sources = paths
        .iter()
        .map(|p| Source::of(p))
        .collect::<Res<Vec<_>>>()?;
    let local = &all[0];
    let (packed, files) = pack_local(local, compression, &sources)?;

    for (src, p) in sources.iter().zip(&packed) {
        let name = src
            .path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let page = crate::new::create(
            vault,
            "artifact",
            Some(title.unwrap_or(&name)),
            project.as_deref(),
            None,
            None,
            false,
            None,
            None,
        )?;
        let id = page.file_name().unwrap().to_string_lossy()[..19].to_string();
        let path = home_of(vault, &src.path, &id)?;
        let text = crate::vault::read_text(&page).map_err(err)?;
        let text = edit_frontmatter(&text, |fm| {
            if let Some(r) = run_page.as_ref().and_then(|p| p.id()) {
                set_field(fm, "run", r);
            }
            put_stored(fm, &path, p);
        });
        fs::write(&page, text).map_err(err)?;
        crate::out::note(stored_msg(&id, &name, &local.name, p));
        println!("{}", rel(&page, &vault.root));
    }
    push_after(&all, to, &files)
}

/// `add --to`: push what was just stored.
fn push_after(all: &[Store], to: Option<&str>, files: &[FileInfo]) -> Res<i32> {
    if let Some(t) = to {
        let store = named(all, t)?;
        store.ensure()?;
        let staging = Staging::new(&all[0])?;
        let (n, bytes) = copy(&all[0], store, files, &staging.0)?;
        println!(
            "pushed {} to {}: {}, {}",
            crate::vault::plural(files.len(), "file"),
            store.name,
            crate::vault::plural(n, "xorb"),
            human(bytes)
        );
    }
    Ok(0)
}

/// `add --art`: store the data of a `store: path` page and rewrite the page to name it.
fn convert(vault: &Vault, art: &str, paths: &[PathBuf], to: Option<&str>) -> Res<i32> {
    let page = vault.find(art)?;
    let id = page.id().unwrap_or(art).to_string();
    if page.field("type") != Some("artifact") {
        return Err(format!("{id} is not an artifact"));
    }
    if page.field("store") == Some("xet") {
        return Err(format!("{id} is in a data store already"));
    }
    let recorded = page.field("path").unwrap_or("").to_string();
    let from = match paths {
        [] if recorded.trim().is_empty() => {
            return Err(format!(
                "{id} records no path: give where its data is: yajna data add --art {id} <path>"
            ))
        }
        [] => vault.root.join(&recorded),
        [one] => one.clone(),
        _ => {
            return Err(crate::out::usage(
                "--art converts one page: give at most one path, where its data is",
            ))
        }
    };
    if !from.exists() {
        return Err(format!(
            "{id}: its data is not at {} here; give where it is: yajna data add --art {id} <path>",
            if paths.is_empty() {
                recorded.clone()
            } else {
                from.display().to_string()
            }
        ));
    }
    let src = Source::of(&from)?;
    let old = page.field("hash").map(str::to_string);
    let all = stores()?;
    if let Some(t) = to {
        named(&all, t)?;
    }
    if src.members.is_none() {
        // a file's recorded sha256 is checked before anything is stored
        if let Some(h) = old.as_deref().and_then(|h| h.strip_prefix("sha256:")) {
            if sha256_of(&src.path).as_deref() != Some(h) {
                return Err(format!(
                    "{id}: {} does not match the page's hash; nothing stored",
                    src.path.display()
                ));
            }
        }
    }
    let (packed, files) = pack_local(&all[0], compression(vault)?, std::slice::from_ref(&src))?;
    let p = &packed[0];
    let path = home_of(vault, &src.path, &id)?;
    let text = crate::vault::read_text(&page.path).map_err(err)?;
    fs::write(
        &page.path,
        edit_frontmatter(&text, |fm| put_stored(fm, &path, p)),
    )
    .map_err(err)?;
    let name = src
        .path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_default();
    crate::out::note(stored_msg(&id, &name, &all[0].name, p));
    if src.members.is_some()
        && old
            .as_ref()
            .is_some_and(|h| *h != format!("sha256:{}", p.sha256))
    {
        crate::out::note(format!("{id}: hash is now the manifest's sha256 (it was {}); the old one means what the page says it does", old.unwrap()));
    }
    if path != recorded {
        eprintln!(
            "{id}: path is now {path} (it was {recorded:?}); `yajna data get {id}` writes it there"
        );
    }
    println!("{}", rel(&page.path, &vault.root));
    push_after(&all, to, &files)
}

/// The run outputs among `files` (as recorded, and where they are) at least `[data]
/// outputs_min` large, stored in `local`: their Xet hashes by recorded path. Those inside
/// the notebook are kept out of git.
pub(crate) fn store_outputs(
    vault: &Vault,
    files: &[(String, PathBuf)],
) -> Res<HashMap<String, String>> {
    let min = size_setting(
        vault.cfg.data.outputs_min.as_deref(),
        "outputs_min",
        1_000_000,
    )?;
    let big: Vec<&(String, PathBuf)> = files
        .iter()
        .filter(|(_, p)| fs::metadata(p).is_ok_and(|m| m.len() >= min))
        .collect();
    if big.is_empty() {
        return Ok(HashMap::new());
    }
    let sources = big
        .iter()
        .map(|(_, p)| Source::of(p))
        .collect::<Res<Vec<_>>>()?;
    let all = stores()?;
    let (packed, _) = pack_local(&all[0], compression(vault)?, &sources)?;
    let mut out = HashMap::new();
    let (mut size, mut deduped) = (0, 0);
    for ((name, _), p) in big.iter().zip(&packed) {
        if !name.starts_with('$') {
            ignore(vault, name)?;
        }
        size += p.size;
        deduped += p.deduped;
        out.insert(name.clone(), p.xet.hex());
    }
    crate::out::note(format!(
        "stored {} in {} ({}, {} of it already there)",
        crate::vault::plural(out.len(), "output"),
        all[0].name,
        human(size),
        human(deduped)
    ));
    Ok(out)
}

/// Keep a materialized file out of git: `data/` as a whole, or the file's own path.
fn ignore(vault: &Vault, path: &str) -> Res<()> {
    let line = if path.starts_with("data/") {
        "/data/".to_string()
    } else {
        format!("/{path}")
    };
    let gi = vault.root.join(".gitignore");
    let have = fs::read_to_string(&gi).unwrap_or_default();
    if have.lines().any(|l| l.trim() == line) {
        return Ok(());
    }
    let sep = if have.is_empty() || have.ends_with('\n') {
        ""
    } else {
        "\n"
    };
    fs::write(&gi, format!("{have}{sep}{line}\n")).map_err(err)?;
    crate::out::note(format!("added {line} to .gitignore"));
    Ok(())
}
