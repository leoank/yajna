//! Asking git, by running it. What git says of a notebook's history is asked in batches and
//! remembered by `history`.

use std::path::Path;
use std::process::Command;

use crate::vault::Res;

pub(crate) fn git(dir: &Path, args: &[&str]) -> Res<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

/// `git` with `input` on its standard input: one process for a question about many
/// objects (`diff-tree --stdin`, `cat-file --batch`).
pub(crate) fn git_with_input(dir: &Path, args: &[&str], input: &str) -> Res<String> {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git: {e}"))?;
    // written from a thread, so a large answer cannot block git while it still reads
    let mut stdin = child.stdin.take().expect("piped");
    let input = input.to_string();
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let out = child.wait_with_output().map_err(|e| format!("git: {e}"))?;
    let _ = writer.join();
    if !out.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim_end().to_string())
}

pub(crate) fn rev(root: &Path, r: &str) -> Res<String> {
    git(
        root,
        &["rev-parse", "--verify", "-q", &format!("{r}^{{commit}}")],
    )
    .map_err(|_| {
        // a short SHA that names several commits
        let candidates = git(root, &["rev-parse", &format!("--disambiguate={r}")])
            .unwrap_or_default()
            .lines()
            .map(short)
            .collect::<Vec<_>>()
            .join(", ");
        if candidates.contains(", ") {
            format!("{r}: names several commits ({candidates}); give more of it")
        } else {
            format!("{r}: not a commit here")
        }
    })
}

/// A commit as every answer gives it: `{sha, short, time, subject}`, `time` in seconds since the
/// epoch.
pub(crate) fn commit_json(sha: &str, time: &str, subject: &str) -> serde_json::Value {
    let time: i64 = time.parse().unwrap_or(0);
    serde_json::json!({ "sha": sha, "short": short(sha), "time": time, "subject": subject })
}

/// The commit `sha` of the repository at `root`, as `commit_json`; null when it is not there.
pub(crate) fn commit_of(root: &Path, sha: &str) -> serde_json::Value {
    let said = git(root, &["log", "-1", "--format=%H%x1f%at%x1f%s", sha]).unwrap_or_default();
    match said.splitn(3, '\u{1f}').collect::<Vec<_>>().as_slice() {
        [sha, time, subject] => commit_json(sha, time, subject),
        _ => serde_json::Value::Null,
    }
}

pub(crate) fn short(sha: &str) -> &str {
    &sha[..sha.len().min(7)]
}

// --- a phase's commits (ADR-0047) ------------------------------------------------------

pub(crate) fn is_ancestor(root: &Path, a: &str, b: &str) -> bool {
    git(root, &["merge-base", "--is-ancestor", a, b]).is_ok()
}
