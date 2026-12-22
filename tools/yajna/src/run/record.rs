//! `yajna run record`: the commit, the machine, the environment and the hashed outputs of a run,
//! as fields of its page.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};

use crate::frontmatter::{edit_frontmatter, set_field};
use crate::git::{git, rev};
use crate::vault::{Res, Vault};
use crate::yamlfmt::dump_scalar;

/// Words in a variable name that mark it as a credential, which never goes in a page.
const CREDENTIAL_WORDS: &[&str] = &["KEY", "TOKEN", "SECRET", "PASSWORD", "CREDENTIAL", "AUTH"];

pub(crate) fn credential_like(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    CREDENTIAL_WORDS.iter().any(|w| name.contains(w))
}

/// This machine's name, without its domain.
pub(crate) fn host() -> Option<String> {
    #[cfg(unix)]
    let name = {
        let mut buf = [0u8; 256];
        // SAFETY: the buffer is valid for its length; the name is NUL-terminated when it fits
        if unsafe { libc::gethostname(buf.as_mut_ptr().cast(), buf.len()) } != 0 {
            return None;
        }
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8_lossy(&buf[..end]).into_owned()
    };
    #[cfg(not(unix))]
    let name = std::env::var("COMPUTERNAME").ok()?;
    let name = name.split('.').next().unwrap_or("").to_string();
    (!name.is_empty()).then_some(name)
}

/// The full SHA of HEAD.
pub(crate) fn head(root: &Path) -> Option<String> {
    git(root, &["rev-parse", "HEAD"]).ok()
}

/// The named variables with their values here, or as given (`NAME=VALUE`, for a run on
/// another machine), refusing credentials and unset names.
pub(crate) fn env_of(names: &[String]) -> Res<Vec<(String, String)>> {
    names
        .iter()
        .map(|arg| {
            let (name, given) = match arg.split_once('=') {
                Some((n, v)) => (n, Some(v.to_string())),
                None => (arg.as_str(), None),
            };
            if credential_like(name) {
                return Err(format!(
                    "--env {name}: looks like a credential, which never goes in a page"
                ));
            }
            let value = match given {
                Some(v) => v,
                None => std::env::var(name).map_err(|_| format!("--env {name}: not set"))?,
            };
            Ok((name.to_string(), value))
        })
        .collect()
}

/// Each file as the page names it, relative to the repo root or as `$VAR/…` under the value
/// of a recorded variable, with its sha256.
pub(crate) fn outputs_of(
    vault: &Vault,
    paths: &[PathBuf],
    env: &[(String, String)],
) -> Res<Vec<(String, String)>> {
    let root = vault.root.canonicalize().map_err(|e| e.to_string())?;
    let roots: Vec<(&str, PathBuf)> = env
        .iter()
        .filter_map(|(k, v)| Some((k.as_str(), Path::new(v).canonicalize().ok()?)))
        .collect();
    paths
        .iter()
        .map(|p| {
            let shown = p.display();
            let abs = p
                .canonicalize()
                .map_err(|e| format!("--outputs {shown}: {e}"))?;
            if !abs.is_file() {
                return Err(format!("--outputs {shown}: not a file"));
            }
            let name = if let Ok(r) = abs.strip_prefix(&root) {
                slashed(r)
            } else if let Some((var, r)) = roots
                .iter()
                .find_map(|(var, base)| Some((var, abs.strip_prefix(base).ok()?)))
            {
                format!("${var}/{}", slashed(r))
            } else {
                return Err(format!(
                    "--outputs {shown}: outside the repo and under no variable given to --env"
                ));
            };
            let mut f = fs::File::open(&abs).map_err(|e| format!("--outputs {shown}: {e}"))?;
            let mut sha = Sha256::new();
            std::io::copy(&mut f, &mut sha).map_err(|e| format!("--outputs {shown}: {e}"))?;
            Ok((name, format!("{:x}", sha.finalize())))
        })
        .collect()
}

fn slashed(p: &Path) -> String {
    p.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// Replace `key` and the indented lines under it, in place, or add it at the end.
fn put_block(lines: &mut Vec<String>, key: &str, block: Vec<String>) {
    let head = format!("{key}:");
    match lines.iter().position(|l| l.starts_with(&head)) {
        Some(i) => {
            let end = (i + 1..lines.len())
                .find(|&j| !(lines[j].starts_with(' ') || lines[j].starts_with("- ")))
                .unwrap_or(lines.len());
            lines.splice(i..end, block);
        }
        None => lines.extend(block),
    }
}

/// Store in `local` the outputs at least `[data] outputs_min` large (docs/data.md section
/// 9): their Xet hashes by recorded path. `paths` are as given, `outputs` what
/// `outputs_of` made of them.
pub(crate) fn store(
    vault: &Vault,
    paths: &[PathBuf],
    outputs: &[(String, String)],
) -> Res<HashMap<String, String>> {
    let files: Vec<(String, PathBuf)> = outputs
        .iter()
        .zip(paths)
        .map(|((name, _), p)| (name.clone(), p.clone()))
        .collect();
    crate::data::add::store_outputs(vault, &files)
}

/// Write `host`, `env` and `outputs` (with the Xet hash of those stored) into a page's
/// frontmatter; empty ones are left alone.
pub(crate) fn put_fields(
    lines: &mut Vec<String>,
    host: Option<&str>,
    env: &[(String, String)],
    outputs: &[(String, String)],
    xet: &HashMap<String, String>,
) {
    if let Some(h) = host {
        set_field(lines, "host", h);
    }
    if !env.is_empty() {
        let mut block = vec!["env:".to_string()];
        block.extend(
            env.iter()
                .map(|(k, v)| format!("  {k}: {}", dump_scalar(v))),
        );
        put_block(lines, "env", block);
    }
    if !outputs.is_empty() {
        let mut block = vec!["outputs:".to_string()];
        for (path, sha) in outputs {
            block.push(format!("  - path: {}", dump_scalar(path)));
            block.push(format!("    sha256: {sha}"));
            if let Some(x) = xet.get(path) {
                block.push(format!("    xet: {x}"));
            }
        }
        put_block(lines, "outputs", block);
    }
}

pub(crate) fn record(
    vault: &Vault,
    id: &str,
    commit: Option<&str>,
    on: Option<&str>,
    env: &[String],
    outputs: &[PathBuf],
) -> Res<i32> {
    let page = vault.find(&vault.canonical_id(id))?;
    let id = page.id().unwrap_or(id).to_string();
    if page.field("type") != Some("run") {
        return Err(format!("{id} is not a run"));
    }
    let commit = match commit {
        Some("unknown") => Some("unknown".to_string()),
        Some(r) => Some(rev(&vault.root, r)?),
        None if page.field("commit").is_none() => Some(
            head(&vault.root).ok_or("no commit to record: not a git checkout; pass --commit")?,
        ),
        None => None,
    };
    // the machine it ran on: as given, else this one when the page names none
    let host = match on {
        Some(h) => Some(h.to_string()),
        None if page.field("host").is_none() => host(),
        None => None,
    };
    let env = env_of(env)?;
    let given = outputs;
    let outputs = outputs_of(vault, given, &env)?;
    let xet = store(vault, given, &outputs)?;

    let text = crate::vault::read_text(&page.path).map_err(|e| e.to_string())?;
    let text = edit_frontmatter(&text, |fm| {
        if let Some(c) = &commit {
            set_field(fm, "commit", c);
        }
        put_fields(fm, host.as_deref(), &env, &outputs, &xet);
    });
    fs::write(&page.path, text).map_err(|e| e.to_string())?;

    let mut done = Vec::new();
    if let Some(c) = &commit {
        done.push(format!("commit {c}"));
    }
    if let Some(h) = &host {
        done.push(format!("host {h}"));
    }
    if !env.is_empty() {
        done.push(format!("env {}", env.len()));
    }
    if !outputs.is_empty() {
        done.push(format!("outputs {}", outputs.len()));
    }
    if done.is_empty() {
        eprintln!("{id}: nothing to record");
    } else {
        println!("{id}: {}", done.join(", "));
    }
    if commit.as_deref() == Some("unknown") {
        crate::out::next("say why under Notes: validate asks for the reason");
    }
    Ok(0)
}
