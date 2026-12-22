//! `yajna review open`: a target (a branch, a range, a page, a run, an experiment, a phase) to
//! the commits and paths its review reads.

use std::fs;
use std::path::{Path, PathBuf};

use crate::git::{git, is_ancestor, rev, short};
use crate::history::History;
use crate::phase::{
    find_item, full_id, phase_commits, phase_name, progress, tick_commit, PHS_LINK_RE, SINCE_RE,
};
use crate::review::page::{about_of, all_reviews, find, shown, target_of};
use crate::review::show::{parent_of, EMPTY_TREE};
use crate::vault::{date_of, rel, slugify, At, Page, Res, Vault, ID_FULL_RE};
use crate::yamlfmt::title_scalar;

// --- open ------------------------------------------------------------------------------

pub(crate) struct Resolved {
    pub(crate) kind: &'static str,
    pub(crate) reference: String,
    pub(crate) base: String,
    pub(crate) head: String,
    pub(crate) paths: Vec<String>,
    pub(crate) project: Option<String>,
    pub(crate) title: String,
    /// where the page is written: the branch's worktree for a branch review
    pub(crate) home: PathBuf,
    /// the Progress item of a phase review
    pub(crate) phase: Option<String>,
    /// how the base was found, when it is a guess
    pub(crate) note: Option<String>,
}

/// The worktree that has `branch` checked out, at the notebook's root inside it.
fn branch_worktree(vault: &Vault, branch: &str) -> Option<PathBuf> {
    let prefix = git(&vault.root, &["rev-parse", "--show-prefix"]).ok()?;
    let list = git(&vault.root, &["worktree", "list", "--porcelain"]).ok()?;
    list.split("\n\n").find_map(|block| {
        let on = block
            .lines()
            .find_map(|l| l.strip_prefix("branch refs/heads/"));
        if on != Some(branch) {
            return None;
        }
        let wt = block.lines().find_map(|l| l.strip_prefix("worktree "))?;
        Some(Path::new(wt).join(prefix.trim_end_matches('/')))
    })
}

/// A project whose directory slug is `slug`, for a branch `<slug>/<topic>`.
fn project_by_slug(vault: &Vault, slug: &str) -> Option<String> {
    if vault.is_project() {
        return vault.single_project().ok();
    }
    vault.pages().ok()?.into_iter().find_map(|p| {
        let id = p.id()?;
        let dir = p.path.parent()?.file_name()?.to_string_lossy().to_string();
        (p.field("type") == Some("project") && dir == format!("{id}-{slug}"))
            .then(|| id.to_string())
    })
}

pub(crate) fn resolve(
    vault: &Vault,
    target: &str,
    phase: Option<&str>,
    base_branch: &str,
) -> Res<Resolved> {
    let root = &vault.root;
    if let Some(item) = phase {
        return resolve_phase(vault, target, item);
    }
    if let Some((a, b)) = target.split_once("..") {
        let (base, head) = (rev(root, a)?, rev(root, b)?);
        // the start is fixed: `HEAD..HEAD` is kept as `<sha>..HEAD`, whose head follows HEAD
        let reference = if a.chars().all(|c| c.is_ascii_hexdigit()) {
            target.to_string()
        } else {
            format!("{}..{b}", short(&base))
        };
        return Ok(Resolved {
            kind: "range",
            reference,
            title: format!("{}..{}", short(&base), short(&head)),
            base,
            head,
            paths: Vec::new(),
            project: None,
            home: vault.root.clone(),
            phase: None,
            note: None,
        });
    }
    if ID_FULL_RE.is_match(target) {
        let page = vault.find(target)?;
        let target = page.id().unwrap_or(target);
        match page.field("type") {
            Some("run") => return resolve_run(vault, &page),
            Some("experiment") => return resolve_experiment(vault, &page),
            Some("phase") => return resolve_phase_page(vault, &page),
            _ => {}
        }
        let id = page.id().unwrap_or(target).to_string();
        let file = rel(&page.path, root).to_string();
        let mut paths = vec![file.clone()];
        // the page's own directory: a project's, or the sidecar named by its ID
        let sidecar = if page.path.file_name().is_some_and(|n| n == "README.md") {
            page.path.parent().map(Path::to_path_buf)
        } else {
            page.path.parent().map(|d| d.join(&id))
        };
        if let Some(d) = sidecar.filter(|d| d.is_dir()) {
            paths = vec![rel(&d, root).to_string()];
        }
        // the last approved review of the page, else the commit that created it
        let approved = all_reviews(vault)
            .into_iter()
            .filter(|(_, p)| {
                p.field("status") == Some("approved")
                    && p.meta
                        .as_ref()
                        .and_then(|m| m.get("target"))
                        .and_then(|t| t.get("ref"))
                        .and_then(|r| r.as_str())
                        == Some(id.as_str())
            })
            // date IDs sort by time: the newest approved review
            .filter_map(|(_, p)| Some((p.id()?.to_string(), p.field("head")?.to_string())))
            .max()
            .map(|(_, head)| head);
        let base = match approved {
            Some(h) => h,
            None => before_creation(root, &file)?,
        };
        let project = page
            .field("project")
            .map(str::to_string)
            .or_else(|| (page.field("type") == Some("project")).then(|| id.clone()));
        return Ok(Resolved {
            kind: "page",
            reference: id.clone(),
            title: format!("{id} {}", page.field("title").unwrap_or(""))
                .trim()
                .to_string(),
            base,
            head: rev(root, "HEAD")?,
            paths,
            project,
            home: vault.root.clone(),
            phase: None,
            note: None,
        });
    }
    if git(
        root,
        &[
            "rev-parse",
            "--verify",
            "-q",
            &format!("refs/heads/{target}"),
        ],
    )
    .is_ok()
    {
        let head = rev(root, target)?;
        let base_tip = rev(root, base_branch)?;
        if target == base_branch {
            return Err(format!("{target} is the base a branch is reviewed against; review a range or a phase of it"));
        }
        // a branch with no commits of its own yet is reviewed too: its work is on disk, and
        // comments on it are anchored `@ work` until it is committed (ADR-0040)
        let base = git(root, &["merge-base", &base_tip, &head])?;
        let home = branch_worktree(vault, target).ok_or_else(|| {
            format!(
                "{target} is not checked out anywhere; a branch review is written on its branch, so check it out (git worktree add) first"
            )
        })?;
        let slug = target.split('/').next().unwrap_or(target);
        return Ok(Resolved {
            kind: "branch",
            reference: target.to_string(),
            title: format!("branch {target}"),
            base,
            head,
            paths: Vec::new(),
            project: project_by_slug(vault, slug),
            home,
            phase: None,
            note: None,
        });
    }
    Err(format!("{target}: not a branch, a range A..B or an ID"))
}

/// The commit before the one that added `file`, so that a diff from it shows the addition.
fn before_creation(root: &Path, file: &str) -> Res<String> {
    let created = git(root, &["log", "--diff-filter=A", "--format=%H", "--", file])?;
    let created = created
        .lines()
        .last()
        .ok_or_else(|| format!("{file}: not committed yet; commit it before reviewing it"))?;
    Ok(git(root, &["rev-parse", &format!("{created}^")]).unwrap_or_else(|_| created.to_string()))
}

/// A page and its sidecar directory (named by its ID, beside it), as paths for a diff.
fn page_paths(vault: &Vault, page: &Page) -> Vec<String> {
    let mut out = vec![rel(&page.path, &vault.root).to_string()];
    if let (Some(dir), Some(id)) = (page.path.parent(), page.id()) {
        if dir.join(id).is_dir() {
            out.push(rel(&dir.join(id), &vault.root).to_string());
        }
    }
    out
}

/// The project's code in this repo, from its page's `code` field: a path, or nothing when
/// the code lives elsewhere (`github:…`) or there is none. `.` (a project repo) is everything,
/// which `paths` says by being empty.
/// A project's code directory and the directory of its notes.
fn project_paths(vault: &Vault, project: &str) -> Vec<String> {
    let notes = vault
        .find(project)
        .ok()
        .and_then(|p| p.path.parent().map(|d| rel(d, &vault.root).to_string()))
        .filter(|d| !d.is_empty() && d != vault.cfg.vault.as_deref().unwrap_or("notes"));
    joined(
        code_paths(vault, Some(project)),
        notes.into_iter().collect(),
    )
}

fn code_paths(vault: &Vault, project: Option<&str>) -> Vec<String> {
    let code = project
        .and_then(|p| vault.find(p).ok())
        .and_then(|p| p.field("code").map(str::to_string));
    match code.as_deref() {
        Some(c) if !c.contains(':') && vault.root.join(c).exists() => vec![c.to_string()],
        _ => Vec::new(),
    }
}

fn joined(mut paths: Vec<String>, more: Vec<String>) -> Vec<String> {
    paths.extend(more);
    if paths.iter().any(|p| p == ".") {
        return Vec::new();
    }
    paths.dedup();
    paths
}

/// An experiment's runs in the order they ran: by `started`, then `created`, then ID.
fn runs_of(vault: &Vault, experiment: &str) -> Vec<Page> {
    let mut runs: Vec<Page> = vault
        .pages()
        .unwrap_or_default()
        .into_iter()
        .filter(|p| p.field("type") == Some("run") && p.field("experiment") == Some(experiment))
        .collect();
    let key = |p: &Page| {
        (
            p.field("started").unwrap_or("").to_string(),
            p.field("created").unwrap_or("").to_string(),
            p.id().unwrap_or("").to_string(),
        )
    };
    runs.sort_by_key(key);
    runs
}

/// The run before `run` in its experiment that records a commit.
pub(crate) fn previous_run(vault: &Vault, run: &Page) -> Option<Page> {
    let runs = runs_of(vault, run.field("experiment")?);
    let at = runs.iter().position(|p| p.id() == run.id())?;
    runs[..at]
        .iter()
        .rev()
        .find(|p| p.field("commit").is_some())
        .cloned()
}

fn resolve_run(vault: &Vault, run: &Page) -> Res<Resolved> {
    let root = &vault.root;
    let id = run.id().unwrap_or("").to_string();
    let commit = run
        .field("commit")
        .ok_or_else(|| format!("{id} records no commit; a run is reviewed at the commit it ran"))?;
    let head = rev(root, commit)?;
    let experiment = run.field("experiment").unwrap_or("").to_string();
    let (base, note) = match previous_run(vault, run) {
        Some(prev) => (
            rev(root, prev.field("commit").unwrap_or(""))?,
            format!(
                "Base: the commit of the previous run, [[{}]].",
                prev.id().unwrap_or("")
            ),
        ),
        None => {
            let exp = vault.find(&experiment)?;
            (
                before_creation(root, rel(&exp.path, root).as_ref())?,
                format!("Base: before [[{experiment}]] was created; it has no earlier run with a commit."),
            )
        }
    };
    let project = run.field("project").map(str::to_string);
    Ok(Resolved {
        kind: "run",
        reference: id.clone(),
        title: format!("{id} of {experiment}"),
        base,
        head,
        paths: joined(
            code_paths(vault, project.as_deref()),
            page_paths(vault, run),
        ),
        project,
        home: root.clone(),
        phase: None,
        note: Some(note),
    })
}

fn resolve_experiment(vault: &Vault, exp: &Page) -> Res<Resolved> {
    let root = &vault.root;
    let id = exp.id().unwrap_or("").to_string();
    let base = before_creation(root, rel(&exp.path, root).as_ref())?;
    let open = matches!(exp.field("status"), Some("planned" | "active") | None);
    let last = runs_of(vault, &id)
        .into_iter()
        .rev()
        .find_map(|r| Some((r.id()?.to_string(), r.field("commit")?.to_string())));
    let (head, note) = match last {
        Some((run, commit)) if !open => (
            rev(root, &commit)?,
            format!("Head: the commit of its last run, [[{run}]]."),
        ),
        _ if open => (
            rev(root, "HEAD")?,
            "Head: the current commit; the experiment is still open.".to_string(),
        ),
        _ => (
            rev(root, "HEAD")?,
            "Head: the current commit; no run records one.".to_string(),
        ),
    };
    let project = exp.field("project").map(str::to_string);
    Ok(Resolved {
        kind: "experiment",
        reference: id.clone(),
        title: format!("{id} {}", exp.field("title").unwrap_or(""))
            .trim()
            .to_string(),
        base,
        head,
        paths: joined(
            code_paths(vault, project.as_deref()),
            page_paths(vault, exp),
        ),
        project,
        home: root.clone(),
        phase: None,
        note: Some(note),
    })
}

fn resolve_phase(vault: &Vault, target: &str, words: &str) -> Res<Resolved> {
    let root = &vault.root;
    let page = vault.find(target)?;
    if page.field("type") != Some("project") {
        return Err(crate::out::usage(format!(
            "--phase takes a project ID, not {target}"
        )));
    }
    let id = page.id().unwrap_or(target).to_string();
    let file = rel(&page.path, root).to_string();
    let text = crate::vault::read_text(&page.path).at(&page.path)?;
    let lines: Vec<&str> = text.lines().collect();
    let items = progress(&text);
    let (k, item) = find_item(&items, words)?;
    // a migrated project lists its phases as pages: review the page
    if let Some(m) = PHS_LINK_RE.captures(&item.text) {
        return resolve_phase_page(vault, &vault.find(&m[1])?);
    }
    let (base, note) = match SINCE_RE.captures(&item.text) {
        Some(m) => (rev(root, &m[1])?, None),
        None => match k.checked_sub(1).map(|j| &items[j]).filter(|p| p.done) {
            Some(prev) => (
                tick_commit(root, &file, lines[prev.line])?,
                Some(format!(
                    "Base inferred: the commit that ticked the item before it, \"{}\"; with overlapping phases it is approximate. `yajna phase start` records the start.",
                    phase_name(prev)
                )),
            ),
            None => (
                before_creation(root, &file)?,
                Some("Base inferred: before the project page was created; no ticked item comes before it. `yajna phase start` records the start.".to_string()),
            ),
        },
    };
    let head = if item.done {
        tick_commit(root, &file, lines[item.line])?
    } else {
        rev(root, "HEAD")?
    };
    let notes = page.path.parent().map(|d| rel(d, root).to_string());
    let name = phase_name(item);
    Ok(Resolved {
        kind: "phase",
        reference: id.clone(),
        title: format!("{id} {name}"),
        base,
        head,
        paths: joined(code_paths(vault, Some(&id)), notes.into_iter().collect()),
        project: Some(id),
        home: root.clone(),
        phase: Some(name),
        note,
    })
}

/// A phase page: its commits (ADR-0047) not yet under an approved review of it, from the
/// parent of the oldest to the newest; a page without `commits:` from its `since` to its
/// `until`, or HEAD while it runs (ADR-0034). Over the project's code and notes.
fn resolve_phase_page(vault: &Vault, page: &Page) -> Res<Resolved> {
    let root = &vault.root;
    let id = page.id().unwrap_or("").to_string();
    let (base, head) = if let Some(all) = phase_commits(root, page) {
        let approved = all_reviews(vault)
            .into_iter()
            .filter(|(_, p)| {
                matches!(p.field("status"), Some("approved" | "merged"))
                    && target_of(p) == ("phase".to_string(), id.clone())
            })
            .filter_map(|(_, p)| Some((p.id()?.to_string(), p.field("head")?.to_string())))
            .max()
            .map(|(_, head)| head);
        // what the approved head already holds: one walk from it, bounded by the phase's
        // start, instead of a merge-base per commit (ADR-0051)
        let held: std::collections::HashSet<String> = match approved.as_deref() {
            Some(a) => {
                let h = History::open(root);
                let since = page.field("since").and_then(|s| full_id(&h, s));
                match full_id(&h, a) {
                    Some(a) => {
                        let walked = h.walk(&a, &since.iter().cloned().collect::<Vec<_>>());
                        let mut held: std::collections::HashSet<String> =
                            walked.into_iter().collect();
                        // claims from before the phase started are below the approved head too
                        // when it is past the start, as an approved head always is
                        let older: Vec<String> = all
                            .iter()
                            .filter(|c| !held.contains(*c) && is_ancestor(root, c, &a))
                            .cloned()
                            .collect();
                        held.extend(older);
                        held
                    }
                    None => Default::default(),
                }
            }
            None => Default::default(),
        };
        let fresh: Vec<&String> = all.iter().filter(|c| !held.contains(*c)).collect();
        match (fresh.first(), fresh.last()) {
            // a repository's first commit has no parent to start from: it is the base
            (Some(newest), Some(oldest)) => match parent_of(root, oldest) {
                p if p == EMPTY_TREE => (oldest.to_string(), newest.to_string()),
                p => (p, newest.to_string()),
            },
            _ => {
                let at = match approved {
                    Some(h) => h,
                    None => rev(root, "HEAD")?,
                };
                (at.clone(), at)
            }
        }
    } else {
        let base = match page.field("since") {
            Some(s) => rev(root, s)?,
            None => {
                return Err(format!(
                    "{id} has no `since`: start it with yajna phase start {id} (--at <commit> for one that began earlier), or name its work with yajna phase claim {id} <sha>…"
                ))
            }
        };
        let head = match page.field("until") {
            Some(u) => rev(root, u)?,
            None => rev(root, "HEAD")?,
        };
        (base, head)
    };
    let project = page.field("project").map(str::to_string);
    let notes = match &project {
        Some(p) => vault
            .find(p)?
            .path
            .parent()
            .map(|d| rel(d, root).to_string()),
        None => None,
    };
    Ok(Resolved {
        kind: "phase",
        reference: id.clone(),
        title: format!("{id} {}", page.field("title").unwrap_or(""))
            .trim()
            .to_string(),
        base,
        head,
        paths: joined(
            code_paths(vault, project.as_deref()),
            notes.into_iter().collect(),
        ),
        project,
        home: root.clone(),
        phase: None,
        note: None,
    })
}

/// Open a review: its ID, and the lines that say where it is and what it covers. The server
/// calls this, whose stdout nobody reads.
#[allow(clippy::too_many_arguments)]
pub(crate) fn open_said(
    vault: &Vault,
    target: &str,
    phase: Option<&str>,
    base_branch: &str,
    paths: &[String],
    title: Option<&str>,
    project: Option<&str>,
    about: &[String],
) -> Res<(String, String)> {
    let mut r = resolve(vault, target, phase, base_branch)?;
    let mut about = known(vault, about)?;
    // an agent says what its review serves: the page it reviews, a phase by itself, or --about
    if about.is_empty() && vault.default_author().starts_with("agent:") {
        match r.kind {
            "phase" => {}
            "page" | "run" | "experiment" => about.push(r.reference.clone()),
            _ => {
                return Err(crate::out::usage(
                    "an agent's review says what it is about: --about <EXP-…, RUN-… or PRJ-…>",
                ))
            }
        }
    }
    if !paths.is_empty() {
        r.paths = paths.to_vec();
    }
    if let Some(p) = project {
        r.project = Some(vault.canonical_id(p));
        // a range of a project's work is its code and notes, not everyone's commits
        if r.kind == "range" && r.paths.is_empty() {
            r.paths = project_paths(vault, r.project.as_deref().unwrap_or(""));
        }
    }
    let home = Vault::open(r.home.clone())?;
    let author = vault.default_author();
    let id = home.allocate("REV")?;
    let title = title.map(str::to_string).unwrap_or(r.title.clone());
    let paths_field = format!(
        "[{}]",
        r.paths
            .iter()
            .map(|p| serde_json::to_string(p).unwrap_or_default())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let mut text = home.render(
        "review",
        &[
            ("id", &id),
            ("title", &title_scalar(&title)),
            ("project", r.project.as_deref().unwrap_or("null")),
            ("kind", r.kind),
            ("ref", &title_scalar(&r.reference)),
            ("base", &r.base),
            ("head", &r.head),
            ("paths", &paths_field),
            ("about", &flow_list(&about)),
            ("created", &date_of(&vault.now())),
            ("author", &author),
        ],
    )?;
    let at_ref = format!("\n  ref: {}\n", title_scalar(&r.reference));
    if let Some(name) = &r.phase {
        let with = format!("{}  phase: {}\n", at_ref, title_scalar(name));
        text = text.replacen(&at_ref, &with, 1);
    }
    if let Some(note) = &r.note {
        text = text.replacen("## Summary\n", &format!("## Summary\n{note}\n"), 1);
    }
    let dir = match &r.project {
        Some(p) => home.project_dir(p)?.join("reviews"),
        None => home.notes.join("reviews"),
    };
    let slug = slugify(&title);
    let path = dir.join(format!("{id}-{slug}.md"));
    fs::create_dir_all(&dir).at(&dir)?;
    fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut said = shown(vault, &home, &path);
    let mut stat = vec!["diff", "--stat", "--format=", &r.base, &r.head, "--"];
    stat.extend(r.paths.iter().map(String::as_str));
    let files = git(&vault.root, &stat)
        .map(|s| s.lines().last().unwrap_or("").trim().to_string())
        .unwrap_or_default();
    said.push_str(&format!(
        "\n{} {}: {}..{}{}",
        r.kind,
        r.reference,
        short(&r.base),
        short(&r.head),
        if files.is_empty() {
            ", no changes in its paths".to_string()
        } else {
            format!(", {files}")
        }
    ));
    Ok((id, said))
}

/// `open`, saying what it opened.
#[allow(clippy::too_many_arguments)]
pub(crate) fn open(
    vault: &Vault,
    target: &str,
    phase: Option<&str>,
    base_branch: &str,
    paths: &[String],
    title: Option<&str>,
    project: Option<&str>,
    about: &[String],
) -> Res<String> {
    let (id, said) = open_said(
        vault,
        target,
        phase,
        base_branch,
        paths,
        title,
        project,
        about,
    )?;
    // the page it made is the result; what it spans is said beside it
    let (page, spans) = said.split_once('\n').unwrap_or((&said, ""));
    for line in spans.lines() {
        crate::out::note(line);
    }
    println!("{page}");
    Ok(id)
}

/// `[A, B]`, as a frontmatter list of IDs.
pub(crate) fn flow_list(ids: &[String]) -> String {
    format!("[{}]", ids.join(", "))
}

/// These IDs as the pages that have them now, refused when one is unknown.
fn known(vault: &Vault, ids: &[String]) -> Res<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    for id in ids {
        let page = vault.find(&vault.canonical_id(id))?;
        let id = page.id().unwrap_or(id).to_string();
        if !out.contains(&id) {
            out.push(id);
        }
    }
    Ok(out)
}

/// `yajna review about`: add pages to what a review is about.
pub(crate) fn add_about(vault: &Vault, id: &str, ids: &[String]) -> Res<String> {
    let (home, page) = find(vault, id)?;
    let mut about = about_of(&page);
    let before = about.len();
    for new in known(&home, ids)? {
        if !about.contains(&new) {
            about.push(new);
        }
    }
    if about.len() == before {
        return Ok(format!("{id} is about {} already", about.join(", ")));
    }
    let text = crate::vault::read_text(&page.path).at(&page.path)?;
    let line = format!("about: {}", flow_list(&about));
    let text = crate::frontmatter::edit_frontmatter(&text, |fm| {
        match fm.iter().position(|l| l.starts_with("about:")) {
            Some(i) => fm[i] = line,
            None => crate::frontmatter::insert_after(fm, "paths", &line),
        }
    });
    fs::write(&page.path, text).at(&page.path)?;
    Ok(format!("{id} is about {}", about.join(", ")))
}
