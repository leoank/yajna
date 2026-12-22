//! What a page says is stored: an ART page's file or bundle, a run's outputs.

use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

use sha2::{Digest, Sha256};
use yajna_xet::file::reconstruct;
use yajna_xet::Hash;

use crate::data::store::{fanned, Holding, Holdings, Store};
use crate::data::transfer::pull_hashes;
use crate::data::xet_err;
use crate::vault::{Page, Res, Vault};

// --- the pages -------------------------------------------------------------------------

/// The first line of a bundle's manifest; each line after it is one file:
/// relative path, size, sha256 and Xet hash, tab-separated, sorted by path.
pub(crate) const MANIFEST_HEADER: &str = "path\tsize\tsha256\txet\n";

/// A file a page names: an artifact's own file, one of a bundle's, or a run's output.
#[derive(Clone)]
pub(crate) struct Member {
    /// where it is written out, relative to the notebook root (or absolute, for a run's
    /// output under a recorded variable)
    pub(crate) path: String,
    /// what `--only` matches: the path inside a bundle, a file's name, an output as recorded
    pub(crate) name: String,
    pub(crate) xet: Hash,
    pub(crate) sha256: String,
    pub(crate) size: Option<u64>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    File,
    Bundle,
    /// a run's stored outputs
    Run,
}

/// A page whose data is in stores: an artifact (a file or a bundle) or a run's outputs. A
/// bundle names its manifest; its files are known once `expand` has read it.
pub(crate) struct Stored {
    pub(crate) id: String,
    pub(crate) kind: Kind,
    /// an artifact's `path`; for a run, its stored outputs counted
    pub(crate) path: String,
    /// a bundle's manifest: its Xet hash and sha256
    pub(crate) manifest: Option<(Hash, String)>,
    pub(crate) size: Option<u64>,
    pub(crate) files: Vec<Member>,
}

impl Stored {
    /// Every Xet file the page needs in a store: a bundle's manifest, then its files.
    pub(crate) fn hashes(&self) -> Vec<Hash> {
        self.manifest
            .iter()
            .map(|m| m.0)
            .chain(self.files.iter().map(|m| m.xet))
            .collect()
    }

    pub(crate) fn whole_in(&self, held: &Holdings) -> bool {
        self.hashes()
            .iter()
            .all(|h| matches!(held.get(h), Some(Holding::Whole(_))))
    }

    /// A bundle whose manifest could not be read.
    pub(crate) fn unread(&self) -> bool {
        self.kind == Kind::Bundle && self.files.is_empty()
    }

    /// "3 file(s) under data/…/s1", "2 output(s)"
    pub(crate) fn count(&self, n: usize) -> String {
        match self.kind {
            Kind::Run => crate::vault::plural(n, "output"),
            _ => format!("{} under {}", crate::vault::plural(n, "file"), self.path),
        }
    }
}

/// A run's outputs recorded with a Xet hash: (path as recorded, sha256, Xet hash).
pub(crate) fn stored_outputs(page: &Page) -> impl Iterator<Item = (String, String, Hash)> + '_ {
    page.meta
        .as_ref()
        .and_then(|m| m.get("outputs"))
        .and_then(|o| o.as_array())
        .into_iter()
        .flatten()
        .filter_map(|o| {
            Some((
                o.get("path")?.as_str()?.to_string(),
                o.get("sha256")?.as_str()?.to_string(),
                Hash::from_hex(o.get("xet")?.as_str()?)?,
            ))
        })
}

fn stored(page: &Page) -> Res<Stored> {
    let id = page.id().unwrap_or("").to_string();
    if page.field("type") == Some("run") {
        let env = crate::run::shell::env_of_page(page);
        let files = stored_outputs(page)
            .map(|(name, sha256, xet)| {
                let path = match name.strip_prefix('$').and_then(|r| r.split_once('/')) {
                    None => name.clone(),
                    // this machine's value first: the recorded one is where the run's
                    // machine kept it, which may not exist here
                    Some((var, rest)) => {
                        let here = std::env::var(var).ok().filter(|v| !v.is_empty());
                        let base = here
                            .or_else(|| env.iter().find(|(k, _)| k == var).map(|(_, v)| v.clone()));
                        format!(
                            "{}/{rest}",
                            base.ok_or_else(|| format!(
                                "{id}: output {name}: ${var} is neither set here nor in its env"
                            ))?
                        )
                    }
                };
                Ok(Member {
                    path,
                    name,
                    xet,
                    sha256,
                    size: None,
                })
            })
            .collect::<Res<Vec<_>>>()?;
        if files.is_empty() {
            return Err(format!("{id} has no outputs in a data store (outputs at least [data] outputs_min large are stored when recorded)"));
        }
        let path = crate::vault::plural(files.len(), "output");
        return Ok(Stored {
            id,
            kind: Kind::Run,
            path,
            manifest: None,
            size: None,
            files,
        });
    }
    if page.field("store") != Some("xet") {
        return Err(format!(
            "{id} is not kept in a data store (store: {})",
            page.field("store").unwrap_or("none")
        ));
    }
    let xet = page
        .field("xet")
        .and_then(Hash::from_hex)
        .ok_or_else(|| format!("{id} has no xet hash"))?;
    let sha256 = page
        .field("hash")
        .unwrap_or("")
        .trim_start_matches("sha256:")
        .to_string();
    let size = page
        .meta
        .as_ref()
        .and_then(|m| m.get("size"))
        .and_then(|v| v.as_u64());
    let path = page.field("path").unwrap_or("").to_string();
    Ok(if page.field("kind") == Some("bundle") {
        Stored {
            id,
            kind: Kind::Bundle,
            path,
            manifest: Some((xet, sha256)),
            size,
            files: Vec::new(),
        }
    } else {
        let name = path.rsplit('/').next().unwrap_or(&path).to_string();
        let file = Member {
            path: path.clone(),
            name,
            xet,
            sha256,
            size,
        };
        Stored {
            id,
            kind: Kind::File,
            path,
            manifest: None,
            size,
            files: vec![file],
        }
    })
}

/// The pages named (IDs or paths), or every page with data in stores.
pub(crate) fn targets(vault: &Vault, targets: &[String]) -> Res<Vec<Stored>> {
    let pages = vault.pages()?;
    let all: Vec<&Page> = pages
        .iter()
        .filter(|p| match p.field("type") {
            Some("artifact") => p.field("store") == Some("xet"),
            Some("run") => stored_outputs(p).next().is_some(),
            _ => false,
        })
        .collect();
    if targets.is_empty() {
        return all.into_iter().map(stored).collect();
    }
    targets
        .iter()
        .map(|t| {
            let by_path = t.trim_start_matches("./").trim_end_matches('/');
            let found = all.iter().find(|p| {
                p.field("path") == Some(by_path) || stored_outputs(p).any(|o| o.0 == by_path)
            });
            match found {
                Some(p) => stored(p),
                None => stored(&vault.find(t)?),
            }
        })
        .collect()
}

/// Read the manifests of the bundles among `pages` from `local`, pulling those it lacks
/// from the first store holding them (a manifest is small; its files are not pulled).
/// Returns the bundles whose manifest no store reached holds.
pub(crate) fn expand(all: &[Store], pages: &mut [Stored], staging: &Path) -> Res<Vec<String>> {
    let want: Vec<Hash> = pages
        .iter()
        .filter(|p| p.files.is_empty())
        .filter_map(|p| p.manifest.as_ref().map(|m| m.0))
        .collect();
    if want.is_empty() {
        return Ok(Vec::new());
    }
    pull_hashes(all, &want, None, staging)?;
    let local = &all[0];
    let held = local.holdings(&want, staging)?;
    let root = local.dir().unwrap();
    let mut lost = Vec::new();
    for p in pages.iter_mut().filter(|p| p.files.is_empty()) {
        let Some((xet, sha256)) = &p.manifest else {
            continue;
        };
        let Some(Holding::Whole(f)) = held.get(xet) else {
            lost.push(p.id.clone());
            continue;
        };
        let mut bytes = Vec::new();
        reconstruct(
            f,
            |h| fs::read(root.join(fanned("xorbs", h))).map_err(xet_err),
            &mut bytes,
        )
        .map_err(|e| format!("{}: manifest: {e}", p.id))?;
        if format!("{:x}", Sha256::digest(&bytes)) != *sha256 {
            return Err(format!(
                "{}: the manifest in store local does not match the page's sha256",
                p.id
            ));
        }
        p.files = parse_manifest(&String::from_utf8_lossy(&bytes), &p.path)
            .map_err(|e| format!("{}: manifest: {e}", p.id))?;
    }
    Ok(lost)
}

fn parse_manifest(text: &str, under: &str) -> Res<Vec<Member>> {
    let mut lines = text.lines();
    if lines.next() != Some(MANIFEST_HEADER.trim_end()) {
        return Err("not a bundle manifest".into());
    }
    lines
        .map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            let [rel, size, sha256, xet] = f[..] else {
                return Err(format!("bad line {l:?}"));
            };
            if rel.is_empty()
                || rel.starts_with('/')
                || rel.split('/').any(|c| c == ".." || c.is_empty())
            {
                return Err(format!("path {rel:?} is not inside the bundle"));
            }
            Ok(Member {
                path: format!("{under}/{rel}"),
                name: rel.to_string(),
                xet: Hash::from_hex(xet).ok_or_else(|| format!("bad hash in {l:?}"))?,
                sha256: sha256.to_string(),
                size: Some(size.parse().map_err(|_| format!("bad size in {l:?}"))?),
            })
        })
        .collect()
}

/// `expand`, failing on a bundle whose manifest no store reached holds.
pub(crate) fn expand_all(all: &[Store], pages: &mut [Stored], staging: &Path) -> Res<()> {
    let lost = expand(all, pages, staging)?;
    if !lost.is_empty() {
        return Err(lost
            .iter()
            .map(|id| format!("{id}: its manifest is in no store reached"))
            .collect::<Vec<_>>()
            .join("\n"));
    }
    Ok(())
}

pub(crate) fn unique_hashes(pages: &[Stored]) -> Vec<Hash> {
    let set: BTreeSet<Hash> = pages.iter().flat_map(|p| p.hashes()).collect();
    set.into_iter().collect()
}

pub(crate) fn sha256_of(path: &Path) -> Option<String> {
    let mut f = fs::File::open(path).ok()?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h).ok()?;
    Some(format!("{:x}", h.finalize()))
}
