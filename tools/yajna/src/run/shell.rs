//! A worktree at a run's commit with the run's directory copied in, here or on another machine:
//! `yajna run shell` opens the project's dev shell in it, `yajna run clean` removes it.

use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

use crate::git::{git, rev};
use crate::run::record::host;
use crate::run::remote::{clone_sh, host_of, q, q_home, remote_of, remote_sh, Remote};
use crate::vault::{Page, Res, Vault};

/// The worktree of one run, here or on a remote, ready to run something in.
pub(crate) struct Tree {
    pub(crate) remote: Option<Remote>,
    /// the worktree's top level (a path on the remote when there is one)
    pub(crate) wt: PathBuf,
    /// the notebook's path inside the repository: `""` or `sub/dir/`
    pub(crate) prefix: String,
    /// the run's directory, relative to the top level, ending in `/`
    pub(crate) dir_rel: String,
    pub(crate) commit: String,
    /// the flake's directory, relative to the top level (`.` for the top level)
    pub(crate) flake: Option<String>,
    pub(crate) env: Vec<(String, String)>,
    pub(crate) banner: Vec<String>,
}

impl Tree {
    /// The notebook's root in the worktree: where everything runs.
    pub(crate) fn root(&self) -> PathBuf {
        if self.prefix.is_empty() {
            self.wt.clone()
        } else {
            self.wt.join(self.prefix.trim_end_matches('/'))
        }
    }

    pub(crate) fn run_dir(&self) -> PathBuf {
        self.wt.join(self.dir_rel.trim_end_matches('/'))
    }

    /// `argv` in `cwd` (default the notebook's root) in the worktree, in the flake's dev
    /// shell when there is one, with `env` exported: here, or over ssh. An empty `argv` is
    /// an interactive shell: here the user's `$SHELL`; there nix's own interactive bash in
    /// the dev shell (inside `nix develop -c`, `$SHELL` is the build's bash, which has no
    /// readline and prints the prompt's `\[ \]` as they are), else the login shell.
    pub(crate) fn command(
        &self,
        argv: &[String],
        env: &[(String, String)],
        cwd: Option<&Path>,
    ) -> Res<Command> {
        let flake = self.flake.as_ref().map(|f| self.wt.join(f));
        let cwd = cwd.map(Path::to_path_buf).unwrap_or_else(|| self.root());
        let Some(remote) = &self.remote else {
            let argv: Vec<String> = if argv.is_empty() {
                vec![std::env::var("SHELL").unwrap_or_else(|_| "sh".to_string())]
            } else {
                argv.to_vec()
            };
            let mut cmd = match &flake {
                Some(f) => {
                    let mut c = Command::new("nix");
                    c.arg("develop").arg(f).arg("-c").args(&argv);
                    c
                }
                None => {
                    let mut c = Command::new(&argv[0]);
                    c.args(&argv[1..]);
                    c
                }
            };
            cmd.current_dir(cwd)
                .envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())));
            return Ok(cmd);
        };
        let mut words = vec![
            "cd".to_string(),
            q(&cwd.to_string_lossy())?,
            "&&".into(),
            "exec".into(),
            "env".into(),
        ];
        for (k, v) in env {
            words.push(q(&format!("{k}={v}"))?);
        }
        match (&flake, argv.is_empty()) {
            (Some(f), true) => {
                words.extend(["nix".into(), "develop".into(), q(&f.to_string_lossy())?])
            }
            (None, true) => words.extend(["sh".into(), "-c".into(), q("exec \"${SHELL:-sh}\"")?]),
            (Some(f), false) => {
                words.extend([
                    "nix".into(),
                    "develop".into(),
                    q(&f.to_string_lossy())?,
                    "-c".into(),
                ]);
                for a in argv {
                    words.push(q(a)?);
                }
            }
            (None, false) => {
                for a in argv {
                    words.push(q(a)?);
                }
            }
        }
        let mut cmd = remote.ssh(argv.is_empty());
        cmd.arg(words.join(" "));
        Ok(cmd)
    }

    /// Run a script through `sh` on the remote and return its stdout; its stderr is shown.
    pub(crate) fn sh(&self, script: &str, stdin: Option<Stdio>) -> Res<String> {
        let remote = self.remote.as_ref().expect("a remote tree");
        remote_sh(remote, script, stdin)
    }
}

/// sh: `changes <worktree>` lists what changed in a remote worktree outside the files
/// copied in (named in `<worktree>.overlay`), as `changes()` does here.
const CHANGES_SH: &str = r#"changes() {
  git -C "$1" status --porcelain --untracked-files=all | cut -c4- | { if [ -s "$1.overlay" ]; then grep -v -F -f "$1.overlay"; else cat; fi; } || true
}
"#;

/// Section 3: a worktree at the run's commit, with the run's page and directory copied in
/// from HEAD (or the working tree) at their current paths, and section 5's flake and env;
/// here, or on `remote`.
pub(crate) fn open_tree(
    vault: &Vault,
    page: &Page,
    working_tree: bool,
    remote: Option<Remote>,
) -> Res<Tree> {
    let id = page.id().unwrap_or("").to_string();
    let commit = commit_of(vault, page)?;
    let (top, prefix) = repo_of(vault)?;
    let top = top.canonicalize().map_err(|e| e.to_string())?;
    let page_rel = page
        .path
        .canonicalize()
        .map_err(|e| e.to_string())?
        .strip_prefix(&top)
        .map_err(|_| format!("{id}: the page is outside the repository"))?
        .to_string_lossy()
        .replace('\\', "/");
    let dir_rel = format!("{}/", page_rel.trim_end_matches(".md"));
    let mut banner = Vec::new();

    // what lines up and what does not, from this repository's history
    let project_rel = Path::new(&page_rel)
        .parent()
        .and_then(Path::parent)
        .map(|p| p.to_string_lossy().replace('\\', "/"))
        .unwrap_or_default();
    if !project_rel.is_empty() && !exists_at(&top, &commit, &project_rel) {
        banner.push(format!(
            "{project_rel}/ is not at {} (renamed or added since); the run's directory is copied in at its current path",
            &commit[..7]
        ));
    }
    if let Some(s) = page.field("script") {
        if !exists_at(&top, &commit, &format!("{prefix}{s}")) {
            banner.push(format!("the script {s} did not exist at {}", &commit[..7]));
        }
    }

    // the files copied in: path from the top level, bytes, executable
    let mut overlay: Vec<(String, Vec<u8>, bool)> = Vec::new();
    if working_tree {
        let mut files = vec![page.path.clone()];
        files_under(&top.join(&dir_rel), &mut files);
        for f in files {
            let r = f
                .strip_prefix(&top)
                .unwrap_or(&f)
                .to_string_lossy()
                .replace('\\', "/");
            let bytes = fs::read(&f).map_err(|e| e.to_string())?;
            overlay.push((r, bytes, is_executable(&f)));
        }
    } else {
        let listing = git(
            &top,
            &[
                "ls-tree",
                "-r",
                "HEAD",
                "--",
                &page_rel,
                dir_rel.trim_end_matches('/'),
            ],
        )?;
        for line in listing.lines() {
            let Some((meta, path)) = line.split_once('\t') else {
                continue;
            };
            let bytes = blob(&top, &format!("HEAD:{path}"))?;
            overlay.push((path.to_string(), bytes, meta.starts_with("100755")));
        }
        if overlay.is_empty() {
            banner.push(format!(
                "{id} is not committed, so nothing was copied in; --working-tree copies it from the working tree"
            ));
        }
    }

    // the flake at the commit: the project's code directory, else the notebook's root, else
    // the repository's
    let mut candidates = Vec::new();
    if !vault.is_project() {
        if let Some(code) = page
            .field("project")
            .and_then(|p| vault.find(p).ok())
            .and_then(|p| p.field("code").map(str::to_string))
            .filter(|c| !c.contains(':'))
        {
            let code = code.trim_end_matches('/').to_string();
            candidates.push(format!("{prefix}{code}"));
            // the name before ADR-0020 renamed projects/ to code/
            if let Some(rest) = code.strip_prefix("code/") {
                candidates.push(format!("{prefix}projects/{rest}"));
            }
        }
    }
    candidates.push(prefix.trim_end_matches('/').to_string());
    candidates.push(String::new());
    let flake = candidates
        .into_iter()
        .find(|d| {
            let f = if d.is_empty() {
                "flake.nix".to_string()
            } else {
                format!("{d}/flake.nix")
            };
            exists_at(&top, &commit, &f)
        })
        .map(|d| if d.is_empty() { ".".to_string() } else { d });

    let env = env_of_page(page);
    let overlay_paths = [page_rel.clone(), dir_rel.clone()];
    let wt = match &remote {
        None => {
            let wt = trees_dir(vault).join(&id);
            if wt.join(".git").exists() {
                let at = git(&wt, &["rev-parse", "HEAD"]).unwrap_or_default();
                let changed = changes(&wt, &overlay_paths);
                if at != commit {
                    if !changed.is_empty() {
                        return Err(format!(
                            "{}: the worktree is at {} with changes ({}), and {id} now names {}; \
                             commit or drop them, or yajna run clean {id} --force",
                            wt.display(),
                            &at[..at.len().min(7)],
                            changed.join(", "),
                            &commit[..7]
                        ));
                    }
                    git(
                        &top,
                        &["worktree", "remove", "--force", &wt.to_string_lossy()],
                    )?;
                } else if !changed.is_empty() {
                    banner.push(format!("the worktree has changes: {}", changed.join(", ")));
                }
            }
            if !wt.join(".git").exists() {
                fs::create_dir_all(wt.parent().unwrap()).map_err(|e| e.to_string())?;
                let _ = git(&top, &["worktree", "prune"]);
                git(
                    &top,
                    &[
                        "worktree",
                        "add",
                        "-q",
                        "--detach",
                        &wt.to_string_lossy(),
                        &commit,
                    ],
                )?;
            }
            for (path, bytes, exec) in &overlay {
                write_file(&wt.join(path), bytes, *exec)?;
            }
            fs::write(
                trees_dir(vault).join(format!("{id}.overlay")),
                overlay_paths.join("\n"),
            )
            .map_err(|e| e.to_string())?;
            for (k, v) in &env {
                if (v.starts_with('/') || v.starts_with("~/")) && !Path::new(v).exists() {
                    banner.push(format!("env {k}={v}: no such path here"));
                }
            }
            if let (Some(then), Some(now)) = (page.field("host"), host()) {
                if then != now {
                    banner.push(format!("{id} ran on {then}; this is {now}"));
                }
            }
            wt
        }
        Some(r) => {
            // the overlay goes over as a tar stream, staged here
            let stage = trees_dir(vault).join(format!(".stage-{id}"));
            let _ = fs::remove_dir_all(&stage);
            fs::create_dir_all(&stage).map_err(|e| e.to_string())?;
            for (path, bytes, exec) in &overlay {
                write_file(&stage.join(path), bytes, *exec)?;
            }
            let mut checks = String::new();
            for (k, v) in &env {
                if v.starts_with('/') || v.starts_with("~/") {
                    checks.push_str(&format!(
                        "[ -e {p} ] || echo {msg} >&2\n",
                        p = q_home(v)?,
                        msg = q(&format!("yajna: env {k}={v}: no such path on {}", r.host))?
                    ));
                }
            }
            let script = format!(
                r#"set -e
{clone}cd {root}
git fetch -q || echo 'yajna: git fetch failed; using what is there' >&2
if ! git cat-file -e {commit}^{{commit}} 2>/dev/null; then
  echo {not_there} >&2; exit 3
fi
wt={trees}/{id}
{changes}if [ -e "$wt/.git" ] && [ "$(git -C "$wt" rev-parse HEAD)" != {commit} ]; then
  if [ -n "$(changes "$wt")" ]; then
    echo "yajna: $wt has changes at another commit; yajna run clean {id} --on {host} --force" >&2; exit 3
  fi
  git worktree remove --force "$wt"
fi
if [ ! -e "$wt/.git" ]; then
  mkdir -p "$(dirname "$wt")"; git worktree prune; git worktree add -q --detach "$wt" {commit}
fi
tar -xf - -C "$wt"
printf '%s\n' {page_q} {dir_q} > "$wt.overlay"
mkdir -p "$wt"/{dir_q}
{checks}cd "$wt" && pwd
"#,
                clone = clone_sh(&top, &prefix, r)?,
                root = q_home(&r.root)?,
                trees = r.trees,
                host = q(&r.host)?,
                changes = CHANGES_SH,
                not_there = q(&format!(
                    "yajna: {} is not in the checkout on {}; push it first",
                    &commit[..7],
                    r.host
                ))?,
                page_q = q(&page_rel)?,
                dir_q = q(&dir_rel)?,
            );
            let tar = Command::new("tar")
                .args(["-cf", "-", "-C"])
                .arg(&stage)
                .arg(".")
                .stdout(Stdio::piped())
                .spawn()
                .map_err(|e| format!("tar: {e}"))?;
            let out = remote_sh(r, &script, Some(Stdio::from(tar.stdout.unwrap())));
            let _ = fs::remove_dir_all(&stage);
            let wt = out?
                .lines()
                .last()
                .map(str::trim)
                .filter(|l| l.starts_with('/'))
                .map(PathBuf::from)
                .ok_or_else(|| format!("on {}: no worktree path came back", r.host))?;
            banner.push(format!("on {}, in the checkout at {}", r.host, r.root));
            wt
        }
    };
    if remote.is_none() {
        fs::create_dir_all(wt.join(dir_rel.trim_end_matches('/'))).map_err(|e| e.to_string())?;
    }

    let subject = git(&top, &["log", "-1", "--format=%h %cs %s", &commit]).unwrap_or_default();
    banner.insert(0, format!("{id} at {subject}"));
    banner.insert(
        1,
        format!(
            "{} with {} copied in from {}",
            wt.display(),
            dir_rel.trim_end_matches('/'),
            if working_tree {
                "the working tree"
            } else {
                "HEAD"
            }
        ),
    );
    match &flake {
        Some(f) => banner.push(format!("dev shell: nix develop {}", wt.join(f).display())),
        None => banner.push(format!(
            "no flake.nix at {}: a plain shell, not the project's environment",
            &commit[..7]
        )),
    }
    Ok(Tree {
        remote,
        wt,
        prefix,
        dir_rel,
        commit,
        flake,
        env,
        banner,
    })
}

fn is_executable(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::metadata(path).is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        let _ = path;
        false
    }
}

pub(crate) fn shell(
    vault: &Vault,
    id: &str,
    command: Option<&str>,
    working_tree: bool,
    on: Option<&str>,
    ssh: &[String],
) -> Res<i32> {
    let page = run_page(vault, id)?;
    let remote = on
        .map(|h| remote_of(vault, &host_of(&page, h)?, ssh))
        .transpose()?;
    let tree = open_tree(vault, &page, working_tree, remote)?;
    for line in &tree.banner {
        crate::out::note(line);
    }
    // a command runs from the notebook's root, as run scripts expect; a shell starts in the
    // run's directory
    let (argv, cwd): (Vec<String>, Option<PathBuf>) = match command {
        Some(c) => (vec!["sh".into(), "-c".into(), c.into()], None),
        None => (Vec::new(), Some(tree.run_dir())),
    };
    let mut env = tree.env.clone();
    env.extend([
        ("YAJNA_RUN".to_string(), page.id().unwrap_or(id).to_string()),
        (
            "YAJNA_RUN_DIR".to_string(),
            tree.run_dir().to_string_lossy().into_owned(),
        ),
        ("YAJNA_RUN_COMMIT".to_string(), tree.commit.clone()),
    ]);
    let status = tree
        .command(&argv, &env, cwd.as_deref())?
        .status()
        .map_err(|e| format!("the shell: {e}"))?;
    Ok(status.code().unwrap_or(1))
}

pub(crate) fn clean(
    vault: &Vault,
    id: Option<&str>,
    force: bool,
    on: Option<&str>,
    ssh: &[String],
    dry_run: bool,
) -> Res<i32> {
    if let Some(on) = on {
        if on.is_empty() {
            return Err("run clean --on needs the host's name".to_string());
        }
        let r = remote_of(vault, on, ssh)?;
        let pattern = match id {
            Some(i) => q(&vault.canonical_id(i))?,
            None => "RUN-*".to_string(),
        };
        let script = format!(
            r#"[ -e {root} ] || {{ echo {none}; exit 0; }}
cd {root} || exit 3
{changes}kept=0
for wt in {trees}/{pattern}; do
  [ -e "$wt/.git" ] || continue
  if [ -z {force} ] && [ -n "$(changes "$wt")" ]; then
    echo "yajna: kept $wt, with changes; --force removes it" >&2; kept=1; continue
  fi
  if [ -n {dry} ]; then echo "would remove $wt on {host}"; continue; fi
  git worktree remove --force "$wt" && rm -f "$wt.overlay" && echo "removed $wt on {host}"
done
exit $kept
"#,
            root = q_home(&r.root)?,
            none = q(&format!(
                "no checkout at {} on {}, so no worktrees",
                r.root, r.host
            ))?,
            trees = r.trees,
            force = if force { "yes" } else { "''" },
            dry = if dry_run { "yes" } else { "''" },
            changes = CHANGES_SH,
            host = r.host,
        );
        print!("{}", remote_sh(&r, &script, None)?);
        return Ok(0);
    }
    let dir = trees_dir(vault);
    let ids: Vec<String> = match id {
        Some(i) => vec![vault.canonical_id(i)],
        None => fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .filter(|e| e.path().join(".git").exists())
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default(),
    };
    let (top, _) = repo_of(vault)?;
    let mut kept = Vec::new();
    for id in &ids {
        let wt = dir.join(id);
        if !wt.join(".git").exists() {
            return Err(format!("{id} has no worktree"));
        }
        let sidecar = dir.join(format!("{id}.overlay"));
        let overlay: Vec<String> = fs::read_to_string(&sidecar)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect();
        let changed = changes(&wt, &overlay);
        if !changed.is_empty() && !force {
            kept.push(format!("{id} ({})", changed.join(", ")));
            continue;
        }
        if dry_run {
            println!("would remove {}", wt.display());
            continue;
        }
        git(
            &top,
            &["worktree", "remove", "--force", &wt.to_string_lossy()],
        )?;
        let _ = fs::remove_file(sidecar);
        println!("removed {}", wt.display());
    }
    if kept.is_empty() {
        Ok(0)
    } else {
        Err(format!(
            "kept, with changes outside the run's directory: {}; --force removes them",
            kept.join("; ")
        ))
    }
}

/// The repository's top level and the notebook's path inside it (`""` or `sub/dir/`).
pub(crate) fn repo_of(vault: &Vault) -> Res<(PathBuf, String)> {
    let top = git(&vault.root, &["rev-parse", "--show-toplevel"])
        .map_err(|_| "not a git checkout: a run is opened at a commit".to_string())?;
    let prefix = git(&vault.root, &["rev-parse", "--show-prefix"])?;
    Ok((PathBuf::from(top), prefix))
}

/// `<cache>/runs/<repo hash>/`, where this notebook's run worktrees live.
pub(crate) fn trees_dir(vault: &Vault) -> PathBuf {
    let mut h = DefaultHasher::new();
    vault.root.hash(&mut h);
    crate::index::cache_dir()
        .join("runs")
        .join(format!("{:016x}", h.finish()))
}

pub(crate) fn run_page(vault: &Vault, id: &str) -> Res<Page> {
    let page = vault.find(&vault.canonical_id(id))?;
    if page.field("type") != Some("run") {
        return Err(format!("{} is not a run", page.id().unwrap_or(id)));
    }
    Ok(page)
}

/// The run's commit in full; `unknown` or none cannot be opened.
fn commit_of(vault: &Vault, page: &Page) -> Res<String> {
    let id = page.id().unwrap_or("");
    match page.field("commit") {
        None => Err(format!(
            "{id} records no commit, so there is nothing to open"
        )),
        Some("unknown") => Err(format!(
            "{id} has commit: unknown, so there is nothing to open (see its Notes)"
        )),
        Some(c) => rev(&vault.root, c).map_err(|e| format!("{id}: commit {e}")),
    }
}

pub(crate) fn env_of_page(page: &Page) -> Vec<(String, String)> {
    let Some(Value::Object(env)) = page.meta.as_ref().and_then(|m| m.get("env")) else {
        return Vec::new();
    };
    env.iter()
        .map(|(k, v)| {
            let v = match v {
                Value::String(s) => s.clone(),
                other => other.to_string(),
            };
            (k.clone(), v)
        })
        .collect()
}

pub(crate) fn outputs_of_page(page: &Page) -> Vec<(String, String)> {
    let Some(Value::Array(list)) = page.meta.as_ref().and_then(|m| m.get("outputs")) else {
        return Vec::new();
    };
    list.iter()
        .filter_map(|o| {
            Some((
                o.get("path")?.as_str()?.to_string(),
                o.get("sha256")?.as_str()?.to_string(),
            ))
        })
        .collect()
}

/// Paths with changes in a worktree, outside the files `overlay` names (relative to its
/// top level, a directory ending in `/`).
fn changes(tree: &Path, overlay: &[String]) -> Vec<String> {
    git(tree, &["status", "--porcelain", "--untracked-files=all"])
        .unwrap_or_default()
        .lines()
        .filter_map(|l| l.get(3..))
        .filter(|p| !overlay.iter().any(|o| p == o || p.starts_with(o.as_str())))
        .map(str::to_string)
        .collect()
}

/// Bytes of a file at a revision.
fn blob(top: &Path, rev_path: &str) -> Res<Vec<u8>> {
    let out = Command::new("git")
        .arg("-C")
        .arg(top)
        .args(["cat-file", "blob", rev_path])
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(format!("git cat-file {rev_path} failed"));
    }
    Ok(out.stdout)
}

fn exists_at(top: &Path, commit: &str, path: &str) -> bool {
    git(
        top,
        &[
            "cat-file",
            "-e",
            &format!("{commit}:{}", path.trim_end_matches('/')),
        ],
    )
    .is_ok()
}

fn write_file(path: &Path, bytes: &[u8], executable: bool) -> Res<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    #[cfg(unix)]
    if executable {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o755));
    }
    #[cfg(not(unix))]
    let _ = executable;
    Ok(())
}

pub(crate) fn files_under(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            files_under(&p, out);
        } else {
            out.push(p);
        }
    }
}
