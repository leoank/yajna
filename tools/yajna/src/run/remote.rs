//! Another machine to run on (`--on <host>`, ADR-0033): reached over ssh, with a checkout of this
//! repository and git, tar and Nix, driven from here.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::git::git;
use crate::vault::{rel, Page, Res, Vault};

/// Another machine to run on (section 9, as amended by ADR-0033): reached over ssh, with a
/// checkout of this repository at `root`. It needs git, tar and Nix; yajna stays here.
pub(crate) struct Remote {
    pub(crate) host: String,
    /// the notebook's root there, as written in `.yajna/hosts.toml`
    pub(crate) root: String,
    /// `$HOME/.cache/yajna/runs/<hash>`, where its run worktrees live there
    pub(crate) trees: String,
    /// options for every ssh to it: `ssh` in `.yajna/hosts.toml`, then `--ssh`
    pub(crate) ssh: Vec<String>,
}

impl Remote {
    /// `ssh <options> -t|-T <host>`, a command line still to add.
    pub(crate) fn ssh(&self, tty: bool) -> Command {
        let mut cmd = Command::new("ssh");
        cmd.args(&self.ssh)
            .arg(if tty { "-t" } else { "-T" })
            .arg(&self.host);
        cmd
    }
}

/// `s` quoted for sh.
pub(crate) fn q(s: &str) -> Res<String> {
    shlex::try_quote(s)
        .map(|c| c.into_owned())
        .map_err(|e| format!("{s:?}: {e}"))
}

/// A path from `.yajna/hosts.toml` quoted for sh, `~/` left for the remote to expand.
pub(crate) fn q_home(path: &str) -> Res<String> {
    match path.strip_prefix("~/") {
        Some(rest) => Ok(format!("~/{}", q(rest)?)),
        None => q(path),
    }
}

pub(crate) fn remote_sh(remote: &Remote, script: &str, stdin: Option<Stdio>) -> Res<String> {
    let host = &remote.host;
    let out = remote
        .ssh(false)
        .arg(script)
        .stdin(stdin.unwrap_or(Stdio::null()))
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("ssh {host}: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "on {host}: the command failed (exit {}); see above",
            out.status.code().unwrap_or(-1)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// sh: when the host has no checkout at its root, clone this repository's `origin` there,
/// to the root less the notebook's path inside the repository.
pub(crate) fn clone_sh(top: &Path, prefix: &str, r: &Remote) -> Res<String> {
    let Ok(url) = git(top, &["remote", "get-url", "origin"]) else {
        // nothing to clone from: the cd that follows says the checkout is missing
        return Ok(String::new());
    };
    let inner = prefix.trim_end_matches('/');
    let repo = if inner.is_empty() {
        r.root.trim_end_matches('/').to_string()
    } else {
        match r
            .root
            .trim_end_matches('/')
            .strip_suffix(&format!("/{inner}"))
        {
            Some(repo) => repo.to_string(),
            None => return Ok(String::new()),
        }
    };
    Ok(format!(
        "if [ ! -e {root} ]; then\n  echo {say} >&2\n  mkdir -p \"$(dirname {repo})\"\n  git clone -q {url} {repo}\nfi\n",
        root = q_home(&r.root)?,
        repo = q_home(&repo)?,
        url = q(&url)?,
        say = q(&format!(
            "yajna: no checkout at {} on {}; cloning {url} there",
            r.root, r.host
        ))?,
    ))
}

/// The machine `--on` names; alone, the run's `host`.
pub(crate) fn host_of(page: &Page, on: &str) -> Res<String> {
    if !on.is_empty() {
        return Ok(on.to_string());
    }
    page.field("host").map(str::to_string).ok_or_else(|| {
        format!(
            "{} records no host; name one: --on <host>",
            page.id().unwrap_or("")
        )
    })
}

/// A machine and its checkout of this notebook, from `.yajna/hosts.toml`, with `--ssh`
/// options added to the ones the file gives it.
pub(crate) fn remote_of(vault: &Vault, host: &str, ssh: &[String]) -> Res<Remote> {
    let host = host.to_string();
    let file = vault.root.join(".yajna").join("hosts.toml");
    let hosts: toml::Table = fs::read_to_string(&file)
        .ok()
        .and_then(|t| t.parse().ok())
        .unwrap_or_default();
    let root = hosts
        .get(&host)
        .and_then(|h| h.get("root"))
        .and_then(|r| r.as_str())
        .ok_or_else(|| {
            format!(
                "{host} has no checkout in {}: add [{host}] root = \"<path to this notebook there>\"",
                rel(&file, &vault.root)
            )
        })?
        .to_string();
    let mut h = DefaultHasher::new();
    (&host, &root).hash(&mut h);
    let trees = format!("\"$HOME\"/.cache/yajna/runs/{:016x}", h.finish());
    let mut options: Vec<String> = Vec::new();
    let given = hosts
        .get(&host)
        .and_then(|h| h.get("ssh"))
        .and_then(|s| s.as_str())
        .into_iter()
        .map(str::to_string)
        .chain(ssh.iter().cloned());
    for g in given {
        options.extend(
            shlex::split(&g).ok_or_else(|| format!("ssh options {g:?}: unbalanced quotes"))?,
        );
    }
    Ok(Remote {
        host,
        root,
        trees,
        ssh: options,
    })
}
