//! `yajna data drop` and `free`: data removed once enough copies are elsewhere.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use yajna_xet::shard::Shard;
use yajna_xet::Hash;

use crate::data::human;
use crate::data::pages::{expand, expand_all, targets, unique_hashes, Kind, Stored};
use crate::data::store::{named, stores, Holding, Staging, Store};
use crate::hash::sha256_file;
use crate::out::{note, warn};
use crate::vault::{plural, Res, Vault};

// --- drop and free ---------------------------------------------------------------------

fn copies_needed(vault: &Vault) -> usize {
    vault.cfg.data.copies.unwrap_or(1)
}

/// The other stores that hold each of `hashes` whole, among those that can be reached.
fn holders(
    all: &[Store],
    except: &str,
    hashes: &[Hash],
    staging: &Path,
) -> Res<HashMap<Hash, Vec<String>>> {
    let mut out: HashMap<Hash, Vec<String>> = hashes.iter().map(|h| (*h, Vec::new())).collect();
    for s in all.iter().filter(|s| s.name != except) {
        match s.is_store() {
            Ok(true) => {}
            Ok(false) => continue,
            Err(e) => {
                crate::out::warn(format!("{} not counted: {e}", s.name));
                continue;
            }
        }
        for (h, held) in s.holdings(hashes, staging)? {
            if matches!(held, Holding::Whole(_)) {
                out.get_mut(&h).unwrap().push(s.name.clone());
            }
        }
    }
    Ok(out)
}

/// The stores in `holders` that hold every file of `p`.
fn holding_page(p: &Stored, holders: &HashMap<Hash, Vec<String>>) -> Vec<String> {
    let hashes = p.hashes();
    let first = &holders[&hashes[0]];
    first
        .iter()
        .filter(|s| hashes.iter().all(|h| holders[h].contains(s)))
        .cloned()
        .collect()
}

pub(crate) fn drop_cmd(vault: &Vault, targets_: &[String], from: &str, dry_run: bool) -> Res<i32> {
    let all = stores()?;
    all[0].ensure()?;
    let staging = Staging::new(&all[0])?;
    let store = named(&all, from)?;
    if !store.is_store()? {
        return Err(format!("store {from} ({}) is not there", store.describe()));
    }
    let mut pages = targets(vault, targets_)?;
    expand_all(&all, &mut pages, &staging.0)?;
    let hashes = unique_hashes(&pages);
    let need = copies_needed(vault);
    let elsewhere = holders(&all, from, &hashes, &staging.0)?;
    let short: Vec<String> = pages
        .iter()
        .filter_map(|p| {
            let held = holding_page(p, &elsewhere);
            (held.len() < need).then(|| {
                format!(
                    "{}: {} it whole{}, {need} needed",
                    p.id,
                    plural(held.len(), "other store holds|other stores hold"),
                    if held.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", held.join(", "))
                    }
                )
            })
        })
        .collect();
    if !short.is_empty() {
        return Err(format!(
            "nothing dropped from {from}:\n{}",
            short.join("\n")
        ));
    }
    // a file another page of the notebook also names stays (a calibration frame in two
    // sessions, a run's output promoted to an ART, the same file added twice); a bundle
    // whose manifest cannot be read might name any of them, so it stops the drop
    let dropping_ids: HashSet<&str> = pages.iter().map(|p| p.id.as_str()).collect();
    let mut others: Vec<Stored> = targets(vault, &[])?
        .into_iter()
        .filter(|p| !dropping_ids.contains(p.id.as_str()))
        .collect();
    let lost = expand(&all, &mut others, &staging.0)?;
    if !lost.is_empty() {
        return Err(format!(
            "nothing dropped from {from}: cannot tell which files {} name, their manifests are in no store reached",
            lost.join(", ")
        ));
    }
    let kept: HashSet<Hash> = others.iter().flat_map(|p| p.hashes()).collect();
    let dropping: HashSet<Hash> = hashes.into_iter().filter(|h| !kept.contains(h)).collect();
    let (xorbs, bytes) = drop_files(store, &dropping, &staging.0, dry_run)?;
    println!(
        "{} {} from {from}: {}, {} no other file there uses, {}",
        if dry_run { "would drop" } else { "dropped" },
        plural(pages.len(), "page"),
        plural(dropping.len(), "file"),
        plural(xorbs, "xorb"),
        human(bytes)
    );
    Ok(0)
}

/// Remove `dropping` from a store: their index entries, then the xorbs no file still
/// indexed there uses, the shards that neither list such a file nor describe a kept xorb,
/// and the dedup entries pointing at those shards. Under the store's drop lock.
fn drop_files(
    store: &Store,
    dropping: &HashSet<Hash>,
    staging: &Path,
    dry_run: bool,
) -> Res<(usize, u64)> {
    let _lock = store.lock_drop()?;
    let file_rels = store.list("files")?;
    let lists = store.read(&file_rels, staging)?;
    let shard_rels = store.list("shards")?;
    let shards: HashMap<String, Shard> = store
        .read(&shard_rels, staging)?
        .into_iter()
        .map(|(rel, b)| {
            Shard::parse(&b)
                .map(|s| (rel.trim_start_matches("shards/").to_string(), s))
                .map_err(|e| format!("{rel}: {e}"))
        })
        .collect::<Res<_>>()?;
    // the files that stay, and the shards their index entries name
    let mut keep_xorbs: HashSet<Hash> = HashSet::new();
    let mut named_shards: HashSet<String> = HashSet::new();
    let mut gone_entries = Vec::new();
    for rel in &file_rels {
        let Some(h) = rel.rsplit('/').next().and_then(Hash::from_hex) else {
            continue;
        };
        if dropping.contains(&h) {
            gone_entries.push(rel.clone());
            continue;
        }
        let listed =
            String::from_utf8_lossy(lists.get(rel).map(|b| &b[..]).unwrap_or(&[])).into_owned();
        for hex in listed.lines().filter(|l| !l.is_empty()) {
            named_shards.insert(hex.to_string());
            if let Some(f) = shards.get(hex).and_then(|s| s.files.get(&h)) {
                keep_xorbs.extend(f.terms.iter().map(|t| t.xorb));
            }
        }
    }
    let xorb_rels = store.list("xorbs")?;
    let gone_xorbs: Vec<String> = xorb_rels
        .into_iter()
        .filter(|r| {
            r.rsplit('/')
                .next()
                .and_then(Hash::from_hex)
                .is_some_and(|h| !keep_xorbs.contains(&h))
        })
        .collect();
    let gone_shards: HashSet<String> = shards
        .iter()
        .filter(|(hex, s)| {
            !named_shards.contains(*hex) && !s.xorbs.keys().any(|x| keep_xorbs.contains(x))
        })
        .map(|(hex, _)| hex.clone())
        .collect();
    let chunk_rels = store.list("chunks")?;
    let chunk_entries = store.read(&chunk_rels, staging)?;
    let gone_chunks: Vec<String> = chunk_rels
        .into_iter()
        .filter(|r| {
            chunk_entries
                .get(r)
                .is_some_and(|b| gone_shards.contains(String::from_utf8_lossy(b).trim()))
        })
        .collect();
    let bytes: u64 = gone_xorbs
        .iter()
        .filter_map(|r| r.rsplit('/').next().and_then(Hash::from_hex))
        .filter_map(|h| {
            shards
                .values()
                .find_map(|s| s.xorbs.get(&h))
                .map(|x| x.serialized_bytes as u64)
        })
        .sum();
    if dry_run {
        return Ok((gone_xorbs.len(), bytes));
    }
    // what readers look at first goes first: a dropped file is absent before its xorbs are
    store.remove(&gone_entries)?;
    store.remove(&gone_xorbs)?;
    store.remove(
        &gone_shards
            .iter()
            .map(|h| format!("shards/{h}"))
            .collect::<Vec<_>>(),
    )?;
    store.remove(&gone_chunks)?;
    Ok((gone_xorbs.len(), bytes))
}

pub(crate) fn free(vault: &Vault, targets_: &[String], dry_run: bool) -> Res<i32> {
    let freed_ = if dry_run { "would be freed" } else { "freed" };
    let all = stores()?;
    all[0].ensure()?;
    let staging = Staging::new(&all[0])?;
    let mut pages = targets(vault, targets_)?;
    expand_all(&all, &mut pages, &staging.0)?;
    let held = holders(&all, "", &unique_hashes(&pages), &staging.0)?;
    let mut refused = 0;
    for p in &pages {
        let mut freed = 0;
        for m in &p.files {
            let dest = vault.root.join(&m.path);
            if !dest.is_file() {
                if p.kind == Kind::File {
                    note(format!("{}: {} is not here", p.id, m.path));
                }
                continue;
            }
            if sha256_file(&dest).ok().as_deref() != Some(m.sha256.as_str()) {
                warn(format!(
                    "{}: {} differs from what the page names; kept",
                    p.id, m.path
                ));
                refused += 1;
                continue;
            }
            if held[&m.xet].is_empty() {
                warn(format!("{}: no store holds {} whole; kept", p.id, m.path));
                refused += 1;
                continue;
            }
            if !dry_run {
                fs::remove_file(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
            }
            freed += 1;
            if p.kind == Kind::File {
                println!(
                    "{}: {} {freed_} ({} holds it)",
                    p.id,
                    m.path,
                    held[&m.xet].join(", ")
                );
            }
        }
        if p.kind != Kind::Run && !dry_run {
            // the folders left empty: a bundle's own, and the per-artifact one `data add` made
            let top = vault.root.join(&p.path);
            let mut dirs: Vec<PathBuf> = p
                .files
                .iter()
                .filter_map(|m| vault.root.join(&m.path).parent().map(Path::to_path_buf))
                .collect();
            dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
            dirs.dedup();
            for d in dirs {
                let mut d = d.as_path();
                while d.starts_with(&top) {
                    if fs::remove_dir(d).is_err() {
                        break;
                    }
                    d = d.parent().unwrap();
                }
            }
            if let Some(parent) = top.parent().filter(|d| d.ends_with(&p.id)) {
                let _ = fs::remove_dir(parent);
            }
        }
        if p.kind != Kind::File && freed > 0 {
            println!("{}: {} {freed_}", p.id, p.count(freed));
        }
    }
    Ok(if refused > 0 { 1 } else { 0 })
}
