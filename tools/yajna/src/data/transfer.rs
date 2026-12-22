//! `yajna data push`, `pull`, `get` and `status`.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io::Write;
use std::path::Path;

use yajna_xet::file::reconstruct;
use yajna_xet::shard::FileInfo;
use yajna_xet::Hash;

use crate::data::pages::{expand, expand_all, targets, unique_hashes, Kind, Member, Stored};
use crate::data::progress::{Counted, Progress};
use crate::data::store::{copy, fanned, named, stores, Holding, Holdings, Staging, Store};
use crate::data::{err, human, xet_err};
use crate::hash::sha256_file;
use crate::vault::{plural, Res, Vault};

// --- push, pull, get, status -----------------------------------------------------------

pub(crate) fn push(vault: &Vault, targets_: &[String], to: Option<&str>) -> Res<i32> {
    let all = stores()?;
    let names: Vec<String> =
        match to {
            Some(t) => vec![t.to_string()],
            None if vault.cfg.data.push.is_empty() => return Err(
                "which store? give --to <store>, or list stores under [data] push in yajna.toml"
                    .into(),
            ),
            None => vault.cfg.data.push.clone(),
        };
    let local = &all[0];
    local.ensure()?;
    let staging = Staging::new(local)?;
    let mut pages = targets(vault, targets_)?;
    let mut failed = 0;
    for id in expand(&all, &mut pages, &staging.0)? {
        crate::out::warn(format!("{id}: its manifest is in no store reached"));
        failed += 1;
    }
    let hashes = unique_hashes(&pages);
    let here = local.holdings(&hashes, &staging.0)?;
    for p in pages.iter().filter(|p| !p.whole_in(&here) && !p.unread()) {
        eprintln!(
            "{}: local does not hold {} whole; pull or add it first",
            p.id, p.path
        );
        failed += 1;
    }
    for name in names {
        let store = named(&all, &name)?;
        if store.name == "local" {
            return Err("push copies from local to another store".into());
        }
        store.ensure()?;
        let there = store.holdings(&hashes, &staging.0)?;
        let send: Vec<FileInfo> = hashes
            .iter()
            .filter(|h| !matches!(there[h], Holding::Whole(_)))
            .filter_map(|h| match &here[h] {
                Holding::Whole(f) => Some(f.clone()),
                _ => None,
            })
            .collect();
        if send.is_empty() {
            crate::out::note(format!("{}: holds them all already", store.name));
            continue;
        }
        let (n, bytes) = copy(local, store, &send, &staging.0)?;
        println!(
            "pushed {} to {}: {}, {}",
            crate::vault::plural(send.len(), "file"),
            store.name,
            crate::vault::plural(n, "xorb"),
            human(bytes)
        );
    }
    Ok(if failed > 0 { 1 } else { 0 })
}

/// Copy into `local` what it lacks of the files `hashes`, from `from` or the first store
/// holding each whole; returns those nothing could supply.
pub(crate) fn pull_hashes(
    all: &[Store],
    hashes: &[Hash],
    from: Option<&str>,
    staging: &Path,
) -> Res<Vec<Hash>> {
    let local = &all[0];
    let here = local.holdings(hashes, staging)?;
    let mut wanted: Vec<Hash> = hashes
        .iter()
        .copied()
        .filter(|h| !matches!(here[h], Holding::Whole(_)))
        .collect();
    let sources: Vec<&Store> = match from {
        Some(n) => vec![named(all, n)?],
        None => all[1..].iter().collect(),
    };
    for s in sources {
        if wanted.is_empty() {
            break;
        }
        match s.is_store() {
            Ok(true) => {}
            Ok(false) => continue,
            Err(e) if from.is_none() => {
                crate::out::warn(format!("{} skipped: {e}", s.name));
                continue;
            }
            Err(e) => return Err(e),
        }
        let there = s.holdings(&wanted, staging)?;
        let (take, rest): (Vec<Hash>, Vec<Hash>) = wanted
            .into_iter()
            .partition(|h| matches!(there[h], Holding::Whole(_)));
        if !take.is_empty() {
            let recipes: Vec<FileInfo> = take
                .iter()
                .map(|h| match &there[h] {
                    Holding::Whole(f) => f.clone(),
                    _ => unreachable!(),
                })
                .collect();
            let (n, bytes) = copy(s, local, &recipes, staging)?;
            println!(
                "pulled {} from {}: {}, {}",
                crate::vault::plural(take.len(), "file"),
                s.name,
                crate::vault::plural(n, "xorb"),
                human(bytes)
            );
        }
        wanted = rest;
    }
    Ok(wanted)
}

pub(crate) fn pull(vault: &Vault, targets_: &[String], from: Option<&str>) -> Res<i32> {
    let all = stores()?;
    all[0].ensure()?;
    let staging = Staging::new(&all[0])?;
    let mut pages = targets(vault, targets_)?;
    let mut failed = 0;
    for id in expand(&all, &mut pages, &staging.0)? {
        crate::out::warn(format!("{id}: its manifest is in no store reached"));
        failed += 1;
    }
    let missing: HashSet<Hash> = pull_hashes(&all, &unique_hashes(&pages), from, &staging.0)?
        .into_iter()
        .collect();
    for p in pages.iter().filter(|p| !p.unread()) {
        if p.hashes().iter().any(|h| missing.contains(h)) {
            crate::out::warn(format!("{}: no store reached holds it whole", p.id));
            failed += 1;
        }
    }
    Ok(if failed > 0 { 1 } else { 0 })
}

pub(crate) fn get(
    vault: &Vault,
    targets_: &[String],
    from: Option<&str>,
    only: Option<&str>,
) -> Res<i32> {
    let all = stores()?;
    all[0].ensure()?;
    let staging = Staging::new(&all[0])?;
    let only = only
        .map(|g| {
            globset::Glob::new(g)
                .map(|g| g.compile_matcher())
                .map_err(|e| format!("--only {g}: {e}"))
        })
        .transpose()?;
    let mut pages = targets(vault, targets_)?;
    expand_all(&all, &mut pages, &staging.0)?;
    let mut failed = 0;
    // (page, file) for every file to write out
    let mut todo: Vec<(&Stored, &Member)> = Vec::new();
    for p in &pages {
        let picked: Vec<&Member> = p
            .files
            .iter()
            .filter(|m| only.as_ref().is_none_or(|g| g.is_match(&m.name)))
            .collect();
        if picked.is_empty() {
            if only.is_some() && !targets_.is_empty() {
                crate::out::warn(format!("{}: no file matches --only", p.id));
            }
            continue;
        }
        let total = picked.len();
        let mut here = 0;
        for m in picked {
            let dest = vault.root.join(&m.path);
            if dest.is_file() && sha256_file(&dest).ok().as_deref() == Some(m.sha256.as_str()) {
                here += 1;
                if p.kind == Kind::File {
                    crate::out::note(format!("{}: {} is here already", p.id, p.path));
                }
            } else if dest.exists() && p.kind == Kind::Run {
                // a run's output may be a later run's result: never written over
                eprintln!(
                    "{}: {} differs from the recorded output; kept",
                    p.id, m.name
                );
                failed += 1;
            } else {
                todo.push((p, m));
            }
        }
        if p.kind != Kind::File && here > 0 {
            crate::out::note(format!(
                "{}: {here} of {} here already",
                p.id,
                p.count(total)
            ));
        }
    }
    // read from a directory store where the file is whole; anything else comes into local
    // first, so a remote store's xorbs cross the network once
    let direct: Option<&Store> = match from {
        Some(n) => Some(named(&all, n)?).filter(|s| s.dir().is_some()),
        None => None,
    };
    let hashes: Vec<Hash> = todo
        .iter()
        .map(|(_, m)| m.xet)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if direct.is_none() {
        pull_hashes(&all, &hashes, from, &staging.0)?;
    }
    let reader = direct.unwrap_or(&all[0]);
    let held = reader.holdings(&hashes, &staging.0)?;
    let root = reader.dir().unwrap();
    let mut written: BTreeMap<&str, usize> = BTreeMap::new();
    let total = todo
        .iter()
        .filter_map(|(_, m)| match &held[&m.xet] {
            Holding::Whole(f) => Some(f.terms.iter().map(|t| t.unpacked_bytes as u64).sum::<u64>()),
            _ => None,
        })
        .sum();
    let bar = Progress::new("writing", Some(total));
    for (p, m) in &todo {
        let Holding::Whole(file) = &held[&m.xet] else {
            bar.clear();
            crate::out::warn(format!("{}: no store reached holds {} whole", p.id, m.name));
            failed += 1;
            continue;
        };
        let dest = vault.root.join(&m.path);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(err)?;
        }
        let tmp = dest.with_file_name(format!(
            ".{}.yajna-get",
            dest.file_name().unwrap().to_string_lossy()
        ));
        let file_out = fs::File::create(&tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
        let mut out = std::io::BufWriter::new(Counted {
            inner: file_out,
            bar: &bar,
        });
        let result = reconstruct(
            file,
            |h| fs::read(root.join(fanned("xorbs", h))).map_err(xet_err),
            &mut out,
        );
        out.flush().map_err(err)?;
        drop(out);
        if let Err(e) = result {
            let _ = fs::remove_file(&tmp);
            return Err(format!("{}: {}: {e}", p.id, m.path));
        }
        if sha256_file(&tmp).ok().as_deref() != Some(m.sha256.as_str()) {
            let _ = fs::remove_file(&tmp);
            return Err(format!(
                "{}: {} rebuilt from store {} does not match its sha256",
                p.id, m.path, reader.name
            ));
        }
        fs::rename(&tmp, &dest).map_err(err)?;
        if p.kind == Kind::File {
            bar.clear();
            println!("{}: {} from {}", p.id, p.path, reader.name);
        } else {
            *written.entry(p.id.as_str()).or_default() += 1;
        }
    }
    drop(bar);
    for p in pages.iter().filter(|p| written.contains_key(p.id.as_str())) {
        println!(
            "{}: {} from {}",
            p.id,
            p.count(written[p.id.as_str()]),
            reader.name
        );
    }
    Ok(if failed > 0 { 1 } else { 0 })
}

/// How much of a page a store holds, as `status` says it.
fn held_state(p: &Stored, held: &Holdings) -> String {
    if p.kind == Kind::File {
        return match &held[&p.files[0].xet] {
            Holding::Whole(_) => "whole".to_string(),
            Holding::Partial(n) => format!("missing {}", crate::vault::plural(*n, "xorb")),
            Holding::Absent => "-".to_string(),
        };
    }
    let manifest = p
        .manifest
        .as_ref()
        .is_none_or(|m| matches!(held[&m.0], Holding::Whole(_)));
    let whole = p
        .files
        .iter()
        .filter(|m| matches!(held[&m.xet], Holding::Whole(_)))
        .count();
    match (manifest, whole) {
        (true, n) if n == p.files.len() => "whole".to_string(),
        (false, 0) => "-".to_string(),
        (true, 0) if p.kind == Kind::Run => "-".to_string(),
        (m, n) => format!(
            "{n} of {} files{}",
            p.files.len(),
            if m { "" } else { ", no manifest" }
        ),
    }
}

pub(crate) fn status(vault: &Vault, targets_: &[String], json: bool) -> Res<i32> {
    let all = stores()?;
    all[0].ensure()?;
    let staging = Staging::new(&all[0])?;
    let mut pages = targets(vault, targets_)?;
    let lost = expand(&all, &mut pages, &staging.0)?;
    let hashes = unique_hashes(&pages);
    let mut per_store: Vec<(String, Res<Holdings>)> = Vec::new();
    for s in &all {
        let held = match s.is_store() {
            Ok(true) => s.holdings(&hashes, &staging.0),
            Ok(false) => Ok(hashes.iter().map(|h| (*h, Holding::Absent)).collect()),
            Err(e) => Err(e),
        };
        if let Err(e) = &held {
            crate::out::warn(format!("{}: {e}", s.name));
        }
        per_store.push((s.name.clone(), held));
    }
    let mut rows = Vec::new();
    for t in &pages {
        let row = |here: Option<&str>, stores: serde_json::Value| {
            let size = t.size;
            serde_json::json!({ "id": t.id, "path": t.path, "size": size, "here": here, "stores": stores })
        };
        if lost.contains(&t.id) {
            let line = format!(
                "{}  {}  {}  manifest in no store reached",
                t.id,
                t.path,
                t.size.map(human).unwrap_or_default()
            );
            rows.push((row(None, serde_json::Value::Null), line));
            continue;
        }
        let (mut present, mut differs) = (0, false);
        for m in &t.files {
            if let Ok(meta) = fs::metadata(vault.root.join(&m.path)) {
                present += 1;
                differs |= m.size.is_some_and(|s| s != meta.len());
            }
        }
        let here = match present {
            _ if differs => "differs".to_string(),
            0 => "missing".to_string(),
            n if n == t.files.len() => "here".to_string(),
            n => format!("{n} of {} here", t.files.len()),
        };
        let held: Vec<String> = per_store
            .iter()
            .map(|(name, h)| {
                format!(
                    "{name}: {}",
                    h.as_ref()
                        .map(|h| held_state(t, h))
                        .unwrap_or_else(|_| "unreachable".to_string())
                )
            })
            .collect();
        let whole = per_store
            .iter()
            .filter(|(_, h)| h.as_ref().is_ok_and(|h| t.whole_in(h)))
            .count();
        let size = t
            .size
            .map(|s| format!("{}  ", human(s)))
            .unwrap_or_default();
        let line = format!(
            "{}  {}  {size}{here}  {}  ({})",
            t.id,
            t.path,
            held.join(", "),
            plural(whole, "copy|copies")
        );
        let stores = per_store.iter().map(|(name, h)| {
            let state = h.as_ref().map(|h| held_state(t, h));
            (name.clone(), serde_json::json!(state.ok()))
        });
        rows.push((row(Some(&here), stores.collect()), line));
    }
    crate::out::list(json, rows, "nothing is stored yet");
    Ok(0)
}
