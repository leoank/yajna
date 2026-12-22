//! Large files in git: what `yajna data check` lists and `yajna validate` warns of.

use std::collections::HashSet;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use crate::data::{err, human, q, size_setting};
use crate::vault::{plural, Res, Vault};

// --- large files in git ----------------------------------------------------------------

/// Files git holds (in the index; with `staged`, only those staged against HEAD) larger
/// than `max`: path and size.
fn large_in_git(root: &Path, staged: bool, max: u64) -> Res<Vec<(String, u64)>> {
    let git = |args: &[&str]| -> Res<Vec<u8>> {
        let out = Command::new("git")
            .arg("-C")
            .arg(root)
            .args(args)
            .output()
            .map_err(|e| format!("git: {e}"))?;
        if !out.status.success() {
            return Err(format!(
                "git {}: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        Ok(out.stdout)
    };
    let only: Option<HashSet<String>> = if staged {
        let out = git(&[
            "diff",
            "--cached",
            "--name-only",
            "-z",
            "--diff-filter=ACMR",
            "--no-renames",
        ])?;
        Some(
            out.split(|b| *b == 0)
                .filter(|s| !s.is_empty())
                .map(|s| String::from_utf8_lossy(s).into_owned())
                .collect(),
        )
    } else {
        None
    };
    // `<mode> <object> <stage>\t<path>`, gitlinks left out
    let index = git(&["ls-files", "-s", "-z"])?;
    let entries: Vec<(String, String)> = index
        .split(|b| *b == 0)
        .filter_map(|e| {
            let e = String::from_utf8_lossy(e);
            let (meta, path) = e.split_once('\t')?;
            let mut f = meta.split(' ');
            let (mode, object) = (f.next()?, f.next()?);
            (mode != "160000" && only.as_ref().is_none_or(|o| o.contains(path)))
                .then(|| (path.to_string(), object.to_string()))
        })
        .collect();
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let mut child = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["cat-file", "--batch-check=%(objectsize)"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git: {e}"))?;
    let list: String = entries.iter().map(|(_, o)| format!("{o}\n")).collect();
    let mut stdin = child.stdin.take().unwrap();
    let writer = std::thread::spawn(move || stdin.write_all(list.as_bytes()));
    let out = child.wait_with_output().map_err(err)?;
    let _ = writer.join();
    let sizes: Vec<u64> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(|l| l.trim().parse().unwrap_or(0))
        .collect();
    Ok(entries
        .into_iter()
        .zip(sizes)
        .filter(|(_, s)| *s > max)
        .map(|((p, _), s)| (p, s))
        .collect())
}

fn git_max(vault: &Vault) -> Res<u64> {
    size_setting(vault.cfg.data.git_max.as_deref(), "git_max", 5_000_000)
}

/// `yajna data check [--staged]`: the files git would take that are over `git_max`.
pub(crate) fn check(vault: &Vault, staged: bool, json: bool) -> Res<i32> {
    let max = git_max(vault)?;
    let big = large_in_git(&vault.root, staged, max)?;
    let rows = big.iter().map(|(path, size)| {
        let p = q(path);
        let line = format!(
            "{path}  {}  git rm --cached {p} && yajna data add {p}",
            human(*size)
        );
        (serde_json::json!({ "path": path, "size": size }), line)
    });
    let where_ = if staged { "staged" } else { "in git" };
    let none = format!("nothing {where_} is over {}", human(max));
    crate::out::list(json, rows.collect(), &none);
    if big.is_empty() {
        return Ok(0);
    }
    crate::out::next(format!(
        "store {} {where_} over [data] git_max ({}) with the command beside each",
        plural(big.len(), "file"),
        human(max)
    ));
    Ok(1)
}

/// `yajna validate`'s warnings: tracked files over `git_max`. Nothing when this is not a git
/// checkout or the setting cannot be read (validate reports the config itself).
pub(crate) fn large_tracked(vault: &Vault) -> Vec<String> {
    let Ok(max) = git_max(vault) else {
        return Vec::new();
    };
    large_in_git(&vault.root, false, max)
        .unwrap_or_default()
        .into_iter()
        .map(|(p, s)| format!("{p} is {} in git, over [data] git_max ({}): `yajna data check` says how to store it instead", human(s), human(max)))
        .collect()
}
