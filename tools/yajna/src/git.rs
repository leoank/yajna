//! Asking git, by running it. What git says of a notebook's history is asked in batches and
//! remembered by `history`.

use std::collections::HashMap;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use yajna_serve::worktrees::{listed, Listed};

use crate::vault::Res;

/// Run git in `dir`, `input` on its standard input: what it prints, byte for byte.
fn run(dir: &Path, args: &[&str], input: Option<&str>) -> Res<Vec<u8>> {
    let mut child = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .stdin(input.map_or(Stdio::null(), |_| Stdio::piped()))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("git: {e}"))?;
    // written from a thread, so a large answer cannot block git while it still reads
    let writer = input.map(|input| {
        let (mut stdin, input) = (child.stdin.take().expect("piped"), input.to_string());
        std::thread::spawn(move || stdin.write_all(input.as_bytes()))
    });
    let out = child.wait_with_output().map_err(|e| format!("git: {e}"))?;
    let _ = writer.map(|w| w.join());
    if !out.status.success() {
        return Err(format!(
            "git {} failed: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    Ok(out.stdout)
}

/// What git prints, without the newline at its end.
pub(crate) fn git(dir: &Path, args: &[&str]) -> Res<String> {
    let out = run(dir, args, None)?;
    Ok(String::from_utf8_lossy(&out).trim_end().to_string())
}

/// What git prints as it is: a file's bytes, names between NULs.
pub(crate) fn git_bytes(dir: &Path, args: &[&str]) -> Res<Vec<u8>> {
    run(dir, args, None)
}

/// `git` with `input` on its standard input: one process for a question about many
/// objects (`diff-tree --stdin`, `cat-file --batch`).
pub(crate) fn git_with_input(dir: &Path, args: &[&str], input: &str) -> Res<String> {
    let out = run(dir, args, Some(input))?;
    Ok(String::from_utf8_lossy(&out).trim_end().to_string())
}

/// Let git print to the terminal itself, in its colours; whether it said yes.
pub(crate) fn git_prints(dir: &Path, args: &[&str]) -> Res<bool> {
    let mut git = Command::new("git");
    let status = git.arg("-C").arg(dir).args(args).status();
    Ok(status.map_err(|e| format!("git: {e}"))?.success())
}

/// How two files differ, whether git has them or not; empty when they do not. A path is as it is
/// from `dir`.
pub(crate) fn no_index_diff(dir: &Path, a: &str, b: &str) -> String {
    let mut git = Command::new("git");
    let args = ["diff", "--no-index", "--no-color", "--", a, b];
    // it exits 1 when they differ
    let out = git.arg("-C").arg(dir).args(args).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// The commit checked out in `root`.
pub(crate) fn head(root: &Path) -> Res<String> {
    git(root, &["rev-parse", "HEAD"])
}

/// Where `root` is inside its checkout: empty, or `sub/dir/`.
pub(crate) fn show_prefix(root: &Path) -> Res<String> {
    git(root, &["rev-parse", "--show-prefix"])
}

/// Every worktree of the repository `root` is in.
pub(crate) fn worktrees(root: &Path) -> Res<Vec<Listed>> {
    Ok(listed(&git(root, &["worktree", "list", "--porcelain"])?))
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

/// What the log says of a commit.
pub(crate) struct Logged {
    /// when it was written, and when it was made, in seconds since the epoch
    pub(crate) authored: String,
    pub(crate) committed: i64,
    pub(crate) subject: String,
}

/// What the log says of each of `commits`, full IDs, by ID and in one process; one that is not there
/// is left out.
pub(crate) fn logged<'a>(
    root: &Path,
    commits: impl IntoIterator<Item = &'a str>,
) -> HashMap<String, Logged> {
    let input: String = commits.into_iter().map(|c| format!("{c}\n")).collect();
    if input.is_empty() {
        // with nothing on its standard input the log is HEAD's
        return HashMap::new();
    }
    let args = [
        "log",
        "--no-walk=unsorted",
        "--ignore-missing",
        "--format=%H%x1f%at%x1f%ct%x1f%s",
        "--stdin",
    ];
    git_with_input(root, &args, &input)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let mut said = l.splitn(4, '\u{1f}');
            let sha = said.next()?.to_string();
            let logged = Logged {
                authored: said.next()?.to_string(),
                committed: said.next()?.parse().unwrap_or(0),
                subject: said.next()?.to_string(),
            };
            Some((sha, logged))
        })
        .collect()
}

pub(crate) fn short(sha: &str) -> &str {
    &sha[..sha.len().min(7)]
}

// --- a phase's commits (ADR-0047) ------------------------------------------------------

pub(crate) fn is_ancestor(root: &Path, a: &str, b: &str) -> bool {
    git(root, &["merge-base", "--is-ancestor", a, b]).is_ok()
}
