//! `yajna serve` (ADR-0027): the static site, re-rendered when a page changed, served by
//! the `yajna-serve` crate on 127.0.0.1.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use yajna_serve::files::{Root, Watch};

use crate::site::{render_page, site_dir, FileLinks};
use crate::vault::{Res, Vault, CONFIG_NAME};

/// `~` at the start and `$VAR` or `${VAR}` anywhere, from the environment. An unset
/// variable stays as written, so the root shows as missing rather than pointing elsewhere.
pub(crate) fn expand(path: &str) -> String {
    let path = match (path.strip_prefix('~'), std::env::var("HOME")) {
        (Some(rest), Ok(home)) if rest.is_empty() || rest.starts_with('/') => {
            format!("{home}{rest}")
        }
        _ => path.to_string(),
    };
    let re = regex::Regex::new(r"\$(?:\{([A-Za-z_][A-Za-z0-9_]*)\}|([A-Za-z_][A-Za-z0-9_]*))")
        .expect("valid");
    re.replace_all(&path, |c: &regex::Captures| {
        let name = c.get(1).or_else(|| c.get(2)).map_or("", |m| m.as_str());
        std::env::var(name).unwrap_or_else(|_| c[0].to_string())
    })
    .into_owned()
}

/// The roots the files viewer shows: `[[files.roots]]`, or by default the vault and `code/`
/// (in a `project` repo, the repository itself with the vault left out).
pub(crate) fn roots(vault: &Vault) -> Res<Vec<Root>> {
    let files = &vault.cfg.files;
    let mut problems = Vec::new();
    let mut out: Vec<Root> = Vec::new();
    let mut add = |name: &str, path: PathBuf, extra: &[String], watch: Option<&str>| {
        let watch = match watch.map(str::parse::<Watch>).transpose() {
            Ok(w) => w.unwrap_or(Watch::Auto),
            Err(e) => return problems.push(format!("[files] root {name}: {e}")),
        };
        if out.iter().any(|r| r.name == name) {
            return problems.push(format!("[files] two roots named {name}"));
        }
        let exclude: Vec<String> = files.exclude.iter().chain(extra).cloned().collect();
        match Root::new(name, path, &exclude, watch) {
            Ok(r) => out.push(r),
            Err(e) => problems.push(format!("[files] {e}")),
        }
    };
    if files.roots.is_empty() {
        let vault_dir = vault.cfg.vault.as_deref().unwrap_or("notes");
        add("notes", vault.notes.clone(), &[], None);
        if vault.is_project() {
            let name = vault.namespace().unwrap_or("repo");
            add(name, vault.root.clone(), &[format!("/{vault_dir}")], None);
        } else {
            add("code", vault.root.join("code"), &[], None);
        }
    }
    for r in &files.roots {
        add(
            &r.name,
            vault.root.join(expand(&r.path)),
            &r.exclude,
            r.watch.as_deref(),
        );
    }
    if problems.is_empty() {
        Ok(out)
    } else {
        Err(problems.join("\n"))
    }
}

/// What `yajna validate` reports about `[files]`; paths are not checked, they differ per
/// machine.
pub fn files_problems(vault: &Vault) -> Vec<String> {
    let mut out: Vec<String> = match roots(vault) {
        Ok(_) => Vec::new(),
        Err(e) => e.lines().map(|l| format!("{CONFIG_NAME}: {l}")).collect(),
    };
    if let Err(e) = all_worktrees(vault) {
        out.push(format!("{CONFIG_NAME}: {e}"));
    }
    out
}

/// Whether `yajna serve` serves every worktree (ADR-0039): `[serve] worktrees`, `all` by
/// default.
fn all_worktrees(vault: &Vault) -> Res<bool> {
    match vault.cfg.serve.worktrees.as_deref() {
        None | Some("all") => Ok(true),
        Some("this") => Ok(false),
        Some(other) => Err(format!(
            "[serve] worktrees = {other:?}: \"all\" or \"this\""
        )),
    }
}

/// Open `url` in the default browser, without waiting; nothing happens when that fails.
pub(crate) fn open_url(url: &str) {
    use std::process::Command;
    // rundll32 takes the URL as one argument; `cmd /c start` would split it at `&`
    let _ = if cfg!(windows) {
        Command::new("rundll32")
            .args(["url.dll,FileProtocolHandler", url])
            .spawn()
    } else if cfg!(target_os = "macos") {
        Command::new("open").arg(url).spawn()
    } else {
        Command::new("xdg-open").arg(url).spawn()
    };
}

/// `n` bytes from the system's random source (getrandom on Linux, the platform's secure
/// source on macOS and Windows), in hex: a token for writing to reviews, a login's secrets.
pub(crate) fn random_hex(n: usize) -> Res<String> {
    let mut bytes = vec![0u8; n];
    getrandom::fill(&mut bytes).map_err(|e| format!("no random source: {e}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// What the server needs for one notebook: its classic site's pages, each rendered when
/// asked for (ADR-0054), the files viewer's roots, the preview's renderer and its reviews;
/// its pages scoped to `project` when one is given (ADR-0043). `out` holds any other file
/// served beside the pages.
fn notebook_config(vault: &Vault, out: PathBuf, project: Option<&str>) -> Res<yajna_serve::Config> {
    // its index kept current by a watcher, so a request does not walk the vault (ADR-0055);
    // set up off the start's path (registering watches takes a while on a busy machine), and
    // until it is, and without one, a request walks, as a CLI command does
    let kept = vault.root.clone();
    std::thread::spawn(move || {
        let watched = Vault::open(kept).and_then(|v| crate::keeper::keep(&v));
        if let Err(e) = watched {
            crate::out::note(format!("{e}; each request walks the notebook instead"));
        }
    });
    let roots = roots(vault)?;
    let links = Arc::new(FileLinks {
        repo: vault.root.clone(),
        roots: roots
            .iter()
            .map(|r| (r.name.clone(), r.path.clone()))
            .collect(),
    });
    let pages_links = links.clone();
    // each page of the classic site rendered when it is asked for, and kept until the
    // worktree's index changes (ADR-0054); the callback opens its own vault
    let owned = Vault::open(vault.root.clone())?;
    let site = out.clone();
    let kept: Mutex<(i64, std::collections::HashMap<String, Vec<u8>>)> =
        Mutex::new((-1, Default::default()));
    let site_page = move |name: &str| -> Result<Option<Vec<u8>>, String> {
        if !name.ends_with(".html") {
            return Ok(None);
        }
        let ix = crate::index::Index::open(&owned, false)?;
        let generation = ix.generation();
        {
            let k = kept.lock().map_err(|e| e.to_string())?;
            if k.0 == generation {
                if let Some(b) = k.1.get(name) {
                    return Ok(Some(b.clone()));
                }
            }
        }
        let Some(html) = render_page(&owned, &ix, &site, &links, name) else {
            return Ok(None);
        };
        let bytes = html.into_bytes();
        let mut k = kept.lock().map_err(|e| e.to_string())?;
        if k.0 != generation {
            *k = (generation, Default::default());
        }
        k.1.insert(name.to_string(), bytes.clone());
        Ok(Some(bytes))
    };
    // the preview renders markdown as the site does: links and citations resolved from the
    // index when it can be built, plain otherwise
    let for_render = Vault::open(vault.root.clone())?;
    let render = move |path: &Path| -> Result<yajna_serve::Rendered, String> {
        let page = for_render.read(path)?;
        let ix = crate::index::Index::open(&for_render, false).ok();
        Ok(yajna_serve::Rendered {
            html: crate::site::markdown_for_viewer(ix.as_ref(), &page.body),
            id: page.id().map(str::to_string),
            title: page.field("title").map(str::to_string),
        })
    };
    Ok(yajna_serve::Config {
        site: out,
        site_page: Arc::new(site_page),
        port: 0,
        hosts: Vec::new(),
        roots,
        render: Arc::new(render),
        notebook: vault.namespace().unwrap_or("notebook").to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        reviews: Some(Arc::new(crate::review::served::Served::new(
            vault.root.clone(),
        ))),
        pages: Some(Arc::new(crate::pages_api::ServedPages::new(
            vault.root.clone(),
            pages_links,
            project.map(str::to_string),
        ))),
        writes: Some(Arc::new(crate::writes::Served::new(
            vault.root.clone(),
            project.map(str::to_string),
        ))),
        token: None,
        // every worktree, each opened on its first request, its site rendered then
        worktrees: all_worktrees(vault)?.then(|| yajna_serve::worktrees::WorktreesConfig {
            root: vault.root.clone(),
            open: Arc::new(|root: &Path, project: Option<&str>| {
                let v = Vault::open(root.to_path_buf())?;
                notebook_config(&v, site_dir(&v), project)
            }),
        }),
    })
}

pub fn cmd_serve(
    vault: &Vault,
    out: Option<&Path>,
    port: u16,
    open: bool,
    hosts: &[String],
    review: bool,
) -> Res<i32> {
    let out = out
        .map(Path::to_path_buf)
        .unwrap_or_else(|| site_dir(vault));
    let mut cfg = notebook_config(vault, out, None)?;
    for r in &cfg.roots {
        let missing = if r.path.is_dir() { "" } else { " (missing)" };
        println!("files: {} -> {}{missing}", r.name, r.path.display());
    }
    cfg.port = port;
    cfg.hosts = hosts.to_vec();
    cfg.token = review.then(|| random_hex(16)).transpose()?;
    let written = cfg.token.clone();
    yajna_serve::run(cfg, |addr| {
        let url = format!("http://{addr}/");
        println!("serving {url} (Ctrl-C stops)");
        if let Some(t) = &written {
            // anyone with this URL can comment as the notebook's author until the server stops
            println!("reviews, writable: {url}?token={t}");
        }
        if open {
            // with --review, the page that can write
            match &written {
                Some(t) => open_url(&format!("{url}?token={t}")),
                None => open_url(&url),
            }
        }
    })?;
    Ok(0)
}

/// `yajna serve --socket` (ADR-0036): every notebook in the registry on one unix socket,
/// each under `/n/<namespace>/`. A notebook that cannot be opened is left out with a note,
/// so one broken checkout does not keep the others from being served.
#[cfg(not(unix))]
pub fn cmd_serve_socket(_socket: &Path) -> Res<i32> {
    Err(
        "yajna serve --socket needs unix sockets, which this system does not have; use --port"
            .to_string(),
    )
}

/// Every notebook in the registry, ready to serve, and their namespaces and checkouts; one
/// that cannot be opened is left out with a note.
pub(crate) fn registered_notebooks() -> (Vec<yajna_serve::Notebook>, Vec<(String, PathBuf)>) {
    let mut notebooks = Vec::new();
    let mut served = Vec::new();
    for (namespace, path) in crate::user::registered().unwrap_or_default() {
        let opened = Vault::open(path.clone()).and_then(|v| {
            let cfg = notebook_config(&v, site_dir(&v), None)?;
            Ok((v.shape().to_string(), cfg))
        });
        match opened {
            Ok((shape, config)) => {
                println!("notebook: {namespace} -> {}", path.display());
                served.push((namespace.clone(), path.clone()));
                notebooks.push(yajna_serve::Notebook {
                    namespace,
                    path,
                    shape,
                    config,
                });
            }
            Err(e) => crate::out::note(format!("{namespace} left out ({}): {e}", path.display())),
        }
    }
    (notebooks, served)
}

#[cfg(unix)]
pub fn cmd_serve_socket(socket: &Path) -> Res<i32> {
    let socket = PathBuf::from(expand(&socket.to_string_lossy()));
    let mut notebooks = Vec::new();
    for (namespace, path) in crate::user::registered()? {
        let opened = Vault::open(path.clone()).and_then(|v| {
            let cfg = notebook_config(&v, site_dir(&v), None)?;
            Ok((v.shape().to_string(), cfg))
        });
        match opened {
            Ok((shape, config)) => {
                println!("notebook: {namespace} -> {}", path.display());
                notebooks.push(yajna_serve::Notebook {
                    namespace,
                    path,
                    shape,
                    config,
                });
            }
            Err(e) => crate::out::note(format!("{namespace} left out ({}): {e}", path.display())),
        }
    }
    let at = socket.clone();
    yajna_serve::run_socket(&socket, notebooks, move || {
        println!("serving on {} (Ctrl-C stops)", at.display());
    })?;
    Ok(0)
}
