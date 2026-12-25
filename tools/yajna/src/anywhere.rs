//! Todos and log lines from anywhere (ADR-0032): the per-user registry of the notebooks on
//! this machine, `--in` targets, `yajna log`, `yajna todo` and `yajna tasks` against any of
//! them, `-e`, and the one-file commit into a repo other than the one you are in.

use std::fs;
use std::io::{IsTerminal, Read, Seek, Write};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::LazyLock;

use jiff::civil::{Date, Weekday};
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::cli::{Cmd, ReposAction, TodoAction};
use crate::git::git;
use crate::sections::{in_code, section_range};
use crate::tui::{self, Check, Prompter};
use crate::user::{
    change_state, config_path, is_notebook, known, lookup, state_dir, user_config, written_at,
    Known, UserConfig,
};
use crate::vault::{date_of, rel, task, At, Res, Vault, AUTHOR_RE};

static DUE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|\s)due:(\S+)").unwrap());

static PRIO_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?:^|\s)p:(\S+)").unwrap());

static PRJ_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^PRJ-\d{4,}$").unwrap());

static HEADING_PRJ_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^## (PRJ-\d{4,})(?:\s|$)").unwrap());

static COMMENT_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<!--.*?-->").unwrap());

/// Run `log`, `todo`, `tasks` or `repos`, with or without a notebook around the current
/// directory. `here` is the notebook the command was started in (or `--root`), if any.
pub fn run(here: Option<&Path>, author: Option<&str>, cmd: &Cmd, p: &mut dyn Prompter) -> Res<i32> {
    if let (Some(root), Cmd::Repos { .. } | Cmd::Tasks { all: true, .. }) = (here, cmd) {
        if crate::user::temporary(root) {
            crate::out::note(format!(
                "{} is in a temporary directory, so it is not kept in the list of notebooks",
                root.display()
            ));
        }
    }
    match cmd {
        Cmd::Log {
            text,
            date,
            time,
            target,
            pick,
            edit,
        } => {
            let t = resolve(here, target.as_deref(), *pick, p)?;
            let author = author.unwrap_or(&t.author).to_string();
            log(
                &t,
                text,
                date.as_deref(),
                time.as_deref(),
                &author,
                *edit,
                p,
            )
        }
        Cmd::Todo {
            action: Some(TodoAction::Done { what, target }),
            ..
        } => done(here, what, target.as_deref(), p),
        Cmd::Todo {
            action: None,
            text,
            target,
            pick,
            edit,
            due,
            priority,
        } => {
            let mut t = resolve(here, target.as_deref(), *pick, p)?;
            if let Some(a) = author {
                t.author = a.to_string();
            }
            todo(&t, text, *edit, due.as_deref(), *priority, p)
        }
        Cmd::Tasks {
            done,
            target,
            all,
            json,
        } => tasks(here, *done, target.as_deref(), *all, *json, p),
        Cmd::Repos { action, json } => repos(action.as_ref(), *json),
        _ => unreachable!("not one of ours: {cmd:?}"),
    }
}

fn repos(action: Option<&ReposAction>, json: bool) -> Res<i32> {
    match action {
        Some(ReposAction::Forget { name }) => {
            if change_state(|s| {
                let had = s.repos.remove(name).is_some();
                (had, had)
            })? {
                println!("forgot {name}");
                return Ok(0);
            }
            if user_config()?.repos.contains_key(name) {
                return Err(format!(
                    "{name} is pinned in {}; remove it there",
                    config_path().display()
                ));
            }
            Err(format!("{name}: not recorded"))
        }
        Some(ReposAction::Use { path }) => {
            let (name, path) = crate::user::choose_checkout(path)?;
            println!("{name}  {}", path.display());
            Ok(0)
        }
        Some(ReposAction::Prune) => {
            let gone = crate::user::prune()?;
            for name in &gone {
                println!("forgot {name}");
            }
            if gone.is_empty() {
                eprintln!("every notebook is where it was");
            }
            Ok(0)
        }
        None => {
            let cfg = user_config()?;
            let all = known(&cfg);
            let (mut rows, mut more) = (Vec::new(), Vec::new());
            for k in all {
                let shape = Vault::open(k.path.clone())
                    .map(|v| v.shape().to_string())
                    .unwrap_or_else(|_| "missing".to_string());
                let default = if cfg.default.as_deref() == Some(k.name.as_str()) {
                    ", default"
                } else {
                    ""
                };
                // why nothing can be written to it from elsewhere
                let shut = (shape != "missing")
                    .then(|| written_at(&k.path).err())
                    .flatten();
                let source = format!("({}{default})", k.source);
                let line = vec![
                    k.name.clone(),
                    shape.clone(),
                    k.path.display().to_string(),
                    source,
                ];
                let row = serde_json::json!({
                    "namespace": k.name, "path": k.path, "shape": shape,
                    "source": k.source, "default": !default.is_empty(), "others": k.others, "shut": shut,
                });
                rows.push((row, line));
                more.extend(k.others.iter().map(|o| {
                    format!(
                        "{} is at {o} too, which is not used: yajna repos use <path> chooses",
                        k.name
                    )
                }));
                more.extend(
                    shut.map(|why| {
                        format!("{} cannot be written to from elsewhere: {why}", k.name)
                    }),
                );
                if shape == "missing" {
                    more.push(match k.source {
                        "config" => {
                            format!("{} is not where {} says", k.name, config_path().display())
                        }
                        _ => format!("{} is not there any more: yajna repos prune", k.name),
                    });
                }
            }
            let none = format!(
                "no notebooks known yet: run yajna in one, or list them under [repos] in {}",
                config_path().display()
            );
            crate::out::list_columns(json, rows, &none);
            for m in more.iter().filter(|_| !json) {
                crate::out::note(m);
            }
            Ok(0)
        }
    }
}

// --- targets ---------------------------------------------------------------------------

/// A notebook to write into, and the project in it when it is a lab.
struct Target {
    vault: Vault,
    /// (ID, title) of a project inside a lab
    project: Option<(String, String)>,
    label: String,
    /// written from outside its checkout: the touched file is committed there
    away: bool,
    author: String,
}

pub(crate) fn interactive() -> bool {
    std::io::stdin().is_terminal() || std::env::var_os("YAJNA_ANSWERS").is_some()
}

fn resolve(
    here: Option<&Path>,
    spec: Option<&str>,
    pick: bool,
    p: &mut dyn Prompter,
) -> Res<Target> {
    let cfg = user_config()?;
    if pick {
        return pick_target(&cfg, p);
    }
    if let Some(spec) = spec {
        return from_spec(here, spec, &cfg);
    }
    if let Some(root) = here {
        let vault = Vault::open(root.to_path_buf())?;
        let label = vault
            .cfg
            .namespace
            .clone()
            .unwrap_or_else(|| root.display().to_string());
        return Ok(Target {
            author: vault.default_author(),
            vault,
            project: None,
            label,
            away: false,
        });
    }
    if let Some(d) = cfg.default.as_deref() {
        return from_spec(None, d, &cfg);
    }
    if interactive() {
        return pick_target(&cfg, p);
    }
    Err(format!(
        "not in a notebook: pass --in, or set `default` in {}",
        config_path().display()
    ))
}

/// `repo`, `repo/project`, or a project of the notebook you are in (else of `default`).
fn from_spec(here: Option<&Path>, spec: &str, cfg: &UserConfig) -> Res<Target> {
    let (repo, project) = match spec.split_once('/') {
        Some((r, p)) => (Some(r), Some(p)),
        None => (None, None),
    };
    if let Some(repo) = repo {
        let path = lookup(repo, cfg)
            .ok_or_else(|| format!("{repo}: no such notebook here (see yajna repos)"))?;
        return in_project(away(&path, cfg)?, project.unwrap_or(""), cfg);
    }
    if let Some(path) = lookup(spec, cfg) {
        return away(&path, cfg);
    }
    let base = match (here, cfg.default.as_deref()) {
        (Some(h), _) => h.to_path_buf(),
        (None, Some(d)) => lookup(d, cfg).ok_or_else(|| format!("{d}: no such notebook here"))?,
        (None, None) => return Err(format!("{spec}: no such notebook here (see yajna repos)")),
    };
    in_project(away(&base, cfg)?, spec, cfg)
}

/// The notebook at `path`, opened in its main checkout.
fn away(path: &Path, cfg: &UserConfig) -> Res<Target> {
    let root = written_at(path)?;
    let root = root.canonicalize().unwrap_or(root);
    let vault = Vault::open(root)?;
    let cwd = std::env::current_dir()
        .and_then(|d| d.canonicalize())
        .unwrap_or_default();
    let author = std::env::var("YAJNA_AUTHOR")
        .ok()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| vault.cfg.author.clone())
        .or_else(|| cfg.author.clone())
        .unwrap_or_else(|| "unknown".to_string());
    Ok(Target {
        label: vault
            .cfg
            .namespace
            .clone()
            .unwrap_or_else(|| vault.root.display().to_string()),
        away: !cwd.starts_with(&vault.root),
        author,
        vault,
        project: None,
    })
}

/// Narrow a notebook target to one of its projects: an ID or a slug prefix. A moved project
/// is followed to the notebook it continues in.
fn in_project(mut t: Target, ident: &str, cfg: &UserConfig) -> Res<Target> {
    if ident.is_empty() {
        return Ok(t);
    }
    if t.vault.is_project() {
        let ns = t.vault.namespace()?.to_string();
        if ident == t.vault.single_project()? || ident == ns {
            return Ok(t);
        }
        return Err(format!(
            "{ident}: {ns} is a project notebook, which is its one project"
        ));
    }
    let projects: Vec<(String, String, String, crate::vault::Page)> = t
        .vault
        .pages()?
        .into_iter()
        .filter(|pg| pg.field("type") == Some("project"))
        .filter_map(|pg| {
            let id = pg.id()?.to_string();
            let dir = pg.path.parent()?.file_name()?.to_string_lossy().to_string();
            let slug = dir
                .strip_prefix(&format!("{id}-"))
                .unwrap_or(&dir)
                .to_string();
            Some((id, slug, pg.field("title").unwrap_or("").to_string(), pg))
        })
        .collect();
    let found: Vec<_> = if PRJ_RE.is_match(ident) {
        projects.iter().filter(|p| p.0 == ident).collect()
    } else {
        let exact: Vec<_> = projects.iter().filter(|p| p.1 == ident).collect();
        if exact.len() == 1 {
            exact
        } else {
            projects.iter().filter(|p| p.1.starts_with(ident)).collect()
        }
    };
    let (id, _, title, page) = match found.as_slice() {
        [one] => *one,
        [] => return Err(format!("{ident}: no such project in {}", t.label)),
        many => {
            return Err(format!(
                "{ident} is ambiguous in {}: {}",
                t.label,
                many.iter()
                    .map(|p| format!("{} ({})", p.0, p.1))
                    .collect::<Vec<_>>()
                    .join(", ")
            ))
        }
    };
    if page.field("status") == Some("moved") {
        let next = page.field("continued_in").unwrap_or("");
        let ns = next.split('/').next().unwrap_or("");
        let path = lookup(ns, cfg).ok_or_else(|| {
            format!("{id} moved to {next}, and {ns} is not a notebook here (see yajna repos)")
        })?;
        crate::out::note(format!("{id} moved; writing to {next}"));
        return away(&path, cfg);
    }
    t.label = format!("{}/{id}", t.label);
    t.project = Some((id.clone(), title.clone()));
    Ok(t)
}

/// Print a numbered list and ask for a number.
fn choose(p: &mut dyn Prompter, what: &str, items: &[String]) -> Res<usize> {
    for (i, it) in items.iter().enumerate() {
        eprintln!("{:>3}  {it}", i + 1);
    }
    let n = items.len();
    let check: Check = Rc::new(move |s: &str| match s.parse::<usize>() {
        Ok(k) if (1..=n).contains(&k) => Ok(()),
        _ => Err(format!("a number from 1 to {n}")),
    });
    let answer = p.ask(what, None, Some(check), "")?;
    Ok(answer.parse::<usize>().map_err(|e| e.to_string())? - 1)
}

/// A notebook from the registry, then for a lab the lab itself or one of its active projects.
fn pick_target(cfg: &UserConfig, p: &mut dyn Prompter) -> Res<Target> {
    if !interactive() {
        return Err(crate::out::usage("--pick needs a terminal"));
    }
    let all: Vec<Known> = known(cfg)
        .into_iter()
        .filter(|k| is_notebook(&k.path))
        .collect();
    if all.is_empty() {
        return Err(format!(
            "no notebooks known yet: run yajna in one, or list them under [repos] in {}",
            config_path().display()
        ));
    }
    let shown = |k: &Known| vec![k.name.clone(), k.path.display().to_string()];
    let names = crate::out::columns(&all.iter().map(shown).collect::<Vec<_>>());
    let k = &all[choose(p, "Which notebook?", &names)?];
    let t = away(&k.path, cfg)?;
    if t.vault.is_project() {
        return Ok(t);
    }
    let projects: Vec<(String, String)> = t
        .vault
        .pages()?
        .into_iter()
        .filter(|pg| pg.field("type") == Some("project") && pg.field("status") == Some("active"))
        .filter_map(|pg| Some((pg.id()?.to_string(), pg.field("title")?.to_string())))
        .collect();
    if projects.is_empty() {
        return Ok(t);
    }
    let mut items = vec![format!("{} (the lab itself)", t.label)];
    items.extend(projects.iter().map(|(id, title)| format!("{id} {title}")));
    match choose(p, "Which project?", &items)? {
        0 => Ok(t),
        i => in_project(t, &projects[i - 1].0, cfg),
    }
}

// --- writing ---------------------------------------------------------------------------

/// The entries to write: the words given, else `-e`, else a prompt or stdin.
fn entries(
    words: &[String],
    edit: bool,
    kind: &str,
    t: &Target,
    author: &str,
    p: &mut dyn Prompter,
) -> Res<(Vec<String>, Option<PathBuf>)> {
    if edit {
        return edit_entries(kind, t, author);
    }
    let mut text = words.join(" ").trim().to_string();
    if text.is_empty() {
        if std::io::stdin().is_terminal() {
            text = if kind == "log" {
                tui::log_entry(&t.vault, p)?
            } else {
                p.ask("Todo", None, None, "")?
            };
        } else {
            let mut buf = String::new();
            std::io::stdin()
                .read_to_string(&mut buf)
                .map_err(|e| e.to_string())?;
            text = buf.trim().to_string();
        }
    }
    Ok((
        Some(text).filter(|s| !s.is_empty()).into_iter().collect(),
        None,
    ))
}

fn log(
    t: &Target,
    words: &[String],
    date: Option<&str>,
    time: Option<&str>,
    author: &str,
    edit: bool,
    p: &mut dyn Prompter,
) -> Res<i32> {
    let vault = &t.vault;
    // one from the environment or the config; --author was checked when it was read
    if !AUTHOR_RE.is_match(author) {
        return Err(format!("{author:?}: not an author handle"));
    }
    crate::learn::refuse_teacher(vault)?;
    let now = vault.now();
    let date = date.map(str::to_string).unwrap_or_else(|| date_of(&now));
    let time = time
        .map(str::to_string)
        .unwrap_or_else(|| now.strftime("%H:%M").to_string());
    let (lines, scratch) = entries(words, edit, "log", t, author, p)?;
    if lines.is_empty() {
        if edit {
            eprintln!("nothing added");
            return Ok(0);
        }
        return Err(crate::out::usage("nothing to log"));
    }
    let path = vault.log_path(&date, Some(author));
    let before = dirty(&vault.root, &path);
    let tag = t
        .project
        .as_ref()
        .map(|(id, _)| format!("[[{id}]] "))
        .unwrap_or_default();
    append_log(vault, &date, &time, author, &tag, &lines)?;
    // the caller's own session was active now (ADR-0057); a log written into another
    // notebook leaves this one's sessions alone
    if !t.away {
        let at = jiff::civil::DateTime::strptime("%Y-%m-%d %H:%M", format!("{date} {time}"))
            .ok()
            .and_then(|d| d.to_zoned(vault.tz.clone()).ok());
        if let Some(at) = at {
            crate::session::touch(vault, author, &crate::vault::iso_minutes(&at));
        }
    }
    let at = if t.away {
        format!("{}: ", t.label)
    } else {
        String::new()
    };
    for line in &lines {
        println!("{at}{}: {time} {tag}{line}", rel(&path, &vault.root));
    }
    if let Some(s) = scratch {
        let _ = fs::remove_file(s);
    }
    if t.away {
        commit(&vault.root, &path, "docs(notes): log", before);
    }
    Ok(0)
}

fn todo(
    t: &Target,
    words: &[String],
    edit: bool,
    due: Option<&str>,
    priority: Option<u8>,
    p: &mut dyn Prompter,
) -> Res<i32> {
    let vault = &t.vault;
    let today = vault.now().date();
    let due = due.map(|d| parse_due(d, today)).transpose()?;
    let (items, scratch) = entries(words, edit, "todo", t, &t.author, p)?;
    if items.is_empty() {
        if edit {
            eprintln!("nothing added");
            return Ok(0);
        }
        return Err(crate::out::usage("nothing to add"));
    }
    let items: Vec<String> = items
        .iter()
        .map(|i| with_tokens(i, due, priority).map(|i| format!("- [ ] {i}")))
        .collect::<Res<_>>()?;
    let path = vault.notes.join("tasks.md");
    let before = dirty(&vault.root, &path);
    let section = t
        .project
        .as_ref()
        .map(|(id, title)| (id.as_str(), title.as_str()));
    add_todos(vault, section, &items)?;
    let at = if t.away {
        format!("{}: ", t.label)
    } else {
        String::new()
    };
    for item in &items {
        println!("{at}{}: {item}", rel(&path, &vault.root));
    }
    if let Some(s) = scratch {
        let _ = fs::remove_file(s);
    }
    if t.away {
        commit(&vault.root, &path, "docs(notes): todo", before);
    }
    Ok(0)
}

/// Append `lines` to `author`'s log for `date`, each as `- <time> <tag><line>`, creating the
/// file from its template first. Appended in one write to a file opened for appending, so
/// the CLI and `yajna serve` writing to the same day's log at once lose no line.
pub(crate) fn append_log(
    vault: &Vault,
    date: &str,
    time: &str,
    author: &str,
    tag: &str,
    lines: &[String],
) -> Res<PathBuf> {
    let path = vault.log_path(date, Some(author));
    let err = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(err)?;
    }
    // the header once, by whichever writer creates the file
    match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
    {
        Ok(mut f) => f
            .write_all(
                vault
                    .render("log", &[("date", date), ("author", author)])?
                    .as_bytes(),
            )
            .map_err(err)?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(err(e)),
    }
    let text: String = lines
        .iter()
        .map(|l| format!("- {time} {tag}{l}\n"))
        .collect();
    let mut f = fs::OpenOptions::new()
        .append(true)
        .open(&path)
        .map_err(err)?;
    f.write_all(text.as_bytes()).map_err(err)?;
    Ok(path)
}

/// Add checklist `items` (`- [ ] …`) to `notes/tasks.md`, under the project's section when
/// one is given, holding a lock on the file from the read to the write (as counters.yaml,
/// ADR-0044) so the CLI and `yajna serve` adding at once lose no item.
pub(crate) fn add_todos(
    vault: &Vault,
    section: Option<(&str, &str)>,
    items: &[String],
) -> Res<PathBuf> {
    let path = vault.notes.join("tasks.md");
    let err = |e: std::io::Error| format!("{}: {e}", path.display());
    let mut f = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(err)?;
    f.lock().map_err(err)?;
    let mut text = String::new();
    f.read_to_string(&mut text).map_err(err)?;
    if text.is_empty() {
        text = vault.template("init/tasks.md")?;
    }
    for item in items {
        text = insert_item(&text, section, item);
    }
    f.seek(std::io::SeekFrom::Start(0)).map_err(err)?;
    f.write_all(text.as_bytes()).map_err(err)?;
    f.set_len(text.len() as u64).map_err(err)?;
    Ok(path)
}

/// Whether `file` has uncommitted changes; None outside git.
fn dirty(root: &Path, file: &Path) -> Option<bool> {
    let f = rel(file, root).to_string();
    git(root, &["status", "--porcelain", "--", &f])
        .ok()
        .map(|s| !s.trim().is_empty())
}

/// Commit only `file`, and only when it was clean before the write.
fn commit(root: &Path, file: &Path, msg: &str, before: Option<bool>) {
    let f = rel(file, root).to_string();
    match before {
        None => crate::out::note(format!(
            "{} is not a git checkout; nothing committed",
            root.display()
        )),
        Some(true) => crate::out::note(format!(
            "{f} already had uncommitted changes; left uncommitted"
        )),
        Some(false) => {
            let done = git(root, &["add", "--", &f])
                .and_then(|_| git(root, &["commit", "-q", "-m", msg, "--", &f]))
                .and_then(|_| git(root, &["rev-parse", "--short", "HEAD"]));
            match done {
                Ok(sha) => crate::out::note(format!("committed {f} in {} ({sha})", root.display())),
                Err(e) => crate::out::note(format!("written but not committed: {e}")),
            }
        }
    }
}

/// Add `item` to tasks.md: at the end of the list before the first `##` heading, or at the
/// end of the project's `## PRJ-… <title>` section, created when missing. An empty `- [ ]`
/// placeholder is replaced.
fn insert_item(text: &str, section: Option<(&str, &str)>, item: &str) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let (start, end) = match section {
        None => (
            0,
            lines
                .iter()
                .position(|l| l.starts_with("## "))
                .unwrap_or(lines.len()),
        ),
        Some((id, title)) => match todos_of(&lines, id) {
            Some(todos) => (todos.start + 1, todos.end),
            None => {
                while lines.last().is_some_and(|l| l.trim().is_empty()) {
                    lines.pop();
                }
                let heading = format!("## {id} {title}");
                lines.extend([String::new(), heading.trim_end().to_string(), String::new()]);
                lines.push(item.to_string());
                return lines.join("\n") + "\n";
            }
        },
    };
    if let Some(i) = (start..end).find(|&i| lines[i].trim() == "- [ ]") {
        lines[i] = item.to_string();
    } else {
        let last = (start..end).rev().find(|&i| !lines[i].trim().is_empty());
        let at = last.map_or(start, |i| i + 1);
        let mut new = Vec::new();
        if !last.is_some_and(|i| lines[i].trim_start().starts_with("- ")) {
            new.push(String::new());
        }
        new.push(item.to_string());
        if at < lines.len() && !lines[at].trim().is_empty() {
            new.push(String::new());
        }
        lines.splice(at..at, new);
    }
    lines.join("\n") + "\n"
}

/// The section of tasks.md that is `prj`'s.
fn todos_of(lines: &[impl AsRef<str>], prj: &str) -> Option<Range<usize>> {
    let named = |l: &str| HEADING_PRJ_RE.captures(l).is_some_and(|m| &m[1] == prj);
    section_range(lines, named)
}

// --- tokens ----------------------------------------------------------------------------

/// `due:` and `p:` in a todo's text.
fn tokens(text: &str) -> Res<(Option<Date>, Option<u8>)> {
    let due = DUE_RE
        .captures(text)
        .map(|m| {
            m[1].parse::<Date>()
                .map_err(|_| format!("due:{}: not a YYYY-MM-DD date", &m[1]))
        })
        .transpose()?;
    let prio = PRIO_RE
        .captures(text)
        .map(|m| match m[1].parse::<u8>() {
            Ok(n @ 1..=3) => Ok(n),
            _ => Err(format!("p:{}: priority is 1, 2 or 3", &m[1])),
        })
        .transpose()?;
    Ok((due, prio))
}

/// The todo with `--due` and `-p` as tokens at its end, replacing any typed in the text.
pub(crate) fn with_tokens(text: &str, due: Option<Date>, prio: Option<u8>) -> Res<String> {
    let mut t = text.trim().to_string();
    if due.is_some() {
        t = DUE_RE.replace_all(&t, "").trim().to_string();
    }
    if prio.is_some() {
        t = PRIO_RE.replace_all(&t, "").trim().to_string();
    }
    tokens(&t)?;
    if let Some(d) = due {
        t.push_str(&format!(" due:{d}"));
    }
    if let Some(p) = prio {
        t.push_str(&format!(" p:{p}"));
    }
    Ok(t)
}

/// A date, `today`, `tomorrow`, a weekday (the next one after today), `+3d` or `+2w`.
pub(crate) fn parse_due(s: &str, today: Date) -> Res<Date> {
    let s = s.trim().to_lowercase();
    let bad = |e: jiff::Error| e.to_string();
    let weekday = match s.as_str() {
        "today" => return Ok(today),
        "tomorrow" => return today.tomorrow().map_err(bad),
        "mon" | "monday" => Some(Weekday::Monday),
        "tue" | "tuesday" => Some(Weekday::Tuesday),
        "wed" | "wednesday" => Some(Weekday::Wednesday),
        "thu" | "thursday" => Some(Weekday::Thursday),
        "fri" | "friday" => Some(Weekday::Friday),
        "sat" | "saturday" => Some(Weekday::Saturday),
        "sun" | "sunday" => Some(Weekday::Sunday),
        _ => None,
    };
    if let Some(w) = weekday {
        return today.nth_weekday(1, w).map_err(bad);
    }
    if let Some(n) = s.strip_prefix('+') {
        let (num, unit) = n.split_at(n.len().saturating_sub(1));
        if let Ok(k) = num.parse::<i64>() {
            let days = match unit {
                "d" => Some(k),
                "w" => Some(k * 7),
                _ => None,
            };
            if let Some(d) = days {
                return today.checked_add(jiff::Span::new().days(d)).map_err(bad);
            }
        }
    }
    s.parse::<Date>()
        .map_err(|_| "a date (YYYY-MM-DD), today, tomorrow, a weekday, +3d or +2w".to_string())
}

// --- the editor ------------------------------------------------------------------------

fn on_path(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|p| std::env::split_paths(&p).any(|d| d.join(name).is_file()))
        .unwrap_or(false)
}

/// Open the editor on a scratch file; each paragraph written becomes one entry. The scratch
/// file is returned for the caller to remove once the entries are written.
fn edit_entries(kind: &str, t: &Target, author: &str) -> Res<(Vec<String>, Option<PathBuf>)> {
    let cfg = user_config()?;
    let editor = ["VISUAL", "EDITOR"]
        .iter()
        .find_map(|v| std::env::var(v).ok().filter(|s| !s.trim().is_empty()))
        .or(cfg.editor)
        .unwrap_or_else(|| if on_path("nvim") { "nvim" } else { "vi" }.to_string());
    let dir = state_dir().join("scratch");
    fs::create_dir_all(&dir).at(&dir)?;
    let path = dir.join(format!("{kind}-{}.md", std::process::id()));
    let what = match &t.project {
        Some((_, title)) => format!("{} ({title})", t.label),
        None => t.label.clone(),
    };
    let hint = if kind == "todo" {
        "One todo per paragraph; due:YYYY-MM-DD and p:1-3 work in the text."
    } else {
        "One log line per paragraph."
    };
    fs::write(
        &path,
        format!(
            "<!-- yajna {kind} → {what}, {}, {author}\n     {hint}\n     Link with [[ID]]. Save and quit to add; leave it empty to cancel. -->\n\n",
            t.vault.today()
        ),
    ).at(&path)?;
    let parts = shlex::split(&editor).unwrap_or_else(|| vec![editor.clone()]);
    let (prog, args) = parts.split_first().ok_or("empty editor")?;
    let status = Command::new(prog)
        .args(args)
        .arg(&path)
        .status()
        .map_err(|e| format!("{editor}: {e}"))?;
    let text = fs::read_to_string(&path).unwrap_or_default();
    if !status.success() {
        let _ = fs::remove_file(&path);
        return Ok((Vec::new(), None));
    }
    let entries = paragraphs(&text);
    if entries.is_empty() {
        let _ = fs::remove_file(&path);
        return Ok((entries, None));
    }
    Ok((entries, Some(path)))
}

/// Paragraphs of `text` without its HTML comments, each joined into one line.
fn paragraphs(text: &str) -> Vec<String> {
    let text = COMMENT_RE.replace_all(text, "");
    let mut out = Vec::new();
    let mut cur: Vec<&str> = Vec::new();
    for line in text.lines().chain(std::iter::once("")) {
        if line.trim().is_empty() {
            if !cur.is_empty() {
                out.push(cur.join(" "));
                cur.clear();
            }
        } else {
            cur.push(line.trim());
        }
    }
    out
}

// --- tasks -----------------------------------------------------------------------------

/// One checkbox as listed.
struct Item {
    ns: String,
    root: PathBuf,
    file: PathBuf,
    line: usize,
    raw: String,
    done: bool,
    text: String,
    label: String,
    section: String,
    project: Option<String>,
    due: Option<Date>,
    /// before today, where its notebook is
    overdue: bool,
    prio: Option<u8>,
}

/// What `yajna tasks` showed, for `yajna todo done <n>`.
#[derive(Serialize, Deserialize)]
struct Listed {
    root: PathBuf,
    file: PathBuf,
    line: usize,
    raw: String,
}

/// The open todos of the last `yajna tasks`, by the number it gave them.
pub(crate) fn listed_open() -> Vec<(usize, String)> {
    let listed: Vec<Listed> = fs::read_to_string(state_dir().join("tasks.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    listed
        .iter()
        .enumerate()
        .filter_map(|(i, l)| {
            let (done, text) = task(&l.raw)?;
            (!done).then(|| (i + 1, text.to_string()))
        })
        .collect()
}

/// Every checkbox in a notebook's pages, its log and tasks.md, with the project it belongs
/// to: a page's `project` (or its own ID), or the `## PRJ-…` heading it sits under.
fn collect(vault: &Vault, ns: &str, out: &mut Vec<Item>) -> Res<()> {
    let today = vault.now().date();
    for page in vault.pages()? {
        let text = crate::vault::read_text(&page.path).at(&page.path)?;
        let page_project = page
            .field("project")
            .map(|p| p.rsplit('/').next().unwrap_or(p).to_string())
            .or_else(|| {
                (page.field("type") == Some("project"))
                    .then(|| page.id().map(str::to_string))
                    .flatten()
            });
        let mut section = String::new();
        let mut heading_project: Option<String> = None;
        let lines: Vec<&str> = text.lines().collect();
        let code = in_code(&lines);
        for (i, line) in lines.into_iter().enumerate() {
            if line.starts_with('#') && !code[i] {
                section = line.trim_start_matches('#').trim().to_string();
                if line.starts_with("## ") || line.starts_with("# ") {
                    heading_project = HEADING_PRJ_RE.captures(line).map(|m| m[1].to_string());
                }
                continue;
            }
            let Some((done, text)) = task(line) else {
                continue;
            };
            let (due, prio) = tokens(text).unwrap_or((None, None));
            out.push(Item {
                ns: ns.to_string(),
                root: vault.root.clone(),
                file: page.path.clone(),
                line: i + 1,
                raw: line.to_string(),
                done,
                text: text.to_string(),
                label: page.id().map(|id| format!("[{id}] ")).unwrap_or_default(),
                section: section.clone(),
                project: page_project.clone().or_else(|| heading_project.clone()),
                overdue: !done && due.is_some_and(|d| d < today),
                due,
                prio,
            });
        }
    }
    Ok(())
}

/// The checkboxes of a target: all of a notebook's, or a project's in a lab.
fn target_items(t: &Target, out: &mut Vec<Item>) -> Res<()> {
    let mut items = Vec::new();
    collect(&t.vault, &t.label, &mut items)?;
    if let Some((id, _)) = &t.project {
        items.retain(|i| i.project.as_deref() == Some(id.as_str()));
    }
    out.extend(items);
    Ok(())
}

fn tasks(
    here: Option<&Path>,
    done: bool,
    spec: Option<&str>,
    all: bool,
    json: bool,
    p: &mut dyn Prompter,
) -> Res<i32> {
    let mut items = Vec::new();
    if all {
        let cfg = user_config()?;
        for k in known(&cfg) {
            if !is_notebook(&k.path) {
                continue;
            }
            match away(&k.path, &cfg) {
                Ok(mut t) => {
                    t.label = k.name.clone();
                    target_items(&t, &mut items)?;
                }
                Err(e) => crate::out::note(format!("{}: {e}", k.name)),
            }
        }
    } else {
        let t = resolve(here, spec, false, p)?;
        target_items(&t, &mut items)?;
    }
    items.retain(|i| done || !i.done);
    let overdue = |i: &Item| i.overdue;
    // stable: items without tokens keep their file order
    items.sort_by_key(|i| (!overdue(i), i.prio.unwrap_or(9), i.due.unwrap_or(Date::MAX)));
    let colour = std::io::stdout().is_terminal();
    let place = |i: &Item| {
        let file = rel(&i.file, &i.root);
        if all {
            format!("{}:{file}:{}", i.ns, i.line)
        } else {
            format!("{file}:{}", i.line)
        }
    };
    let width = items.iter().map(|i| place(i).chars().count()).max();
    let width = width.unwrap_or(0);
    let mut listed = Vec::new();
    let mut rows = Vec::new();
    for (n, i) in items.iter().enumerate() {
        let file = rel(&i.file, &i.root);
        let where_ = place(i);
        let sect = if i.section.is_empty() {
            String::new()
        } else {
            format!("{}: ", i.section)
        };
        let mark = match i.done {
            true => 'x',
            false if overdue(i) => '!',
            false => ' ',
        };
        let line = format!(
            "{:>3}{mark} {where_:<width$} {}{sect}{}",
            n + 1,
            i.label,
            i.text
        );
        let line = if colour && overdue(i) {
            format!("\x1b[31m{line}\x1b[0m")
        } else {
            line
        };
        let section = Some(&i.section).filter(|s| !s.is_empty());
        let row = serde_json::json!({
            "number": n + 1, "namespace": i.ns, "path": file, "line": i.line, "section": section,
            "done": i.done, "text": i.text, "due": i.due.map(|d| d.to_string()),
            "priority": i.prio, "overdue": overdue(i),
        });
        rows.push((row, line));
        listed.push(Listed {
            root: i.root.clone(),
            file: i.file.clone(),
            line: i.line,
            raw: i.raw.clone(),
        });
    }
    crate::out::list(json, rows, if done { "no tasks" } else { "no open tasks" });
    if let Ok(json) = serde_json::to_string(&listed) {
        let _ = fs::create_dir_all(state_dir())
            .and_then(|_| fs::write(state_dir().join("tasks.json"), json));
    }
    Ok(0)
}

fn done(
    here: Option<&Path>,
    what: &[String],
    spec: Option<&str>,
    p: &mut dyn Prompter,
) -> Res<i32> {
    if let ([n], None) = (what, spec) {
        if let Ok(n) = n.parse::<usize>() {
            let text = fs::read_to_string(state_dir().join("tasks.json"))
                .map_err(|_| "no listing to pick from: run yajna tasks first".to_string())?;
            let listed: Vec<Listed> = serde_json::from_str(&text).map_err(|e| e.to_string())?;
            let item = n
                .checked_sub(1)
                .and_then(|i| listed.get(i))
                .ok_or_else(|| format!("{n}: the last yajna tasks listed {}", listed.len()))?;
            let cwd = std::env::current_dir()
                .and_then(|d| d.canonicalize())
                .unwrap_or_default();
            let away = !cwd.starts_with(item.root.canonicalize().unwrap_or(item.root.clone()));
            return tick(&item.root, &item.file, item.line, &item.raw, away);
        }
    }
    let t = resolve(here, spec, false, p)?;
    let mut items = Vec::new();
    target_items(&t, &mut items)?;
    items.retain(|i| !i.done);
    let words: Vec<String> = what.iter().map(|w| w.to_lowercase()).collect();
    items.retain(|i| {
        let text = i.text.to_lowercase();
        words.iter().all(|w| text.contains(w.as_str()))
    });
    let item = match items.len() {
        0 if words.is_empty() => return Err(format!("no open todos in {}", t.label)),
        0 => {
            return Err(format!(
                "no open todo in {} matches {:?}",
                t.label,
                what.join(" ")
            ))
        }
        1 if !words.is_empty() => &items[0],
        _ => {
            if !interactive() {
                return Err(format!(
                    "{} open todos match; name it more closely or pass its number from yajna tasks",
                    items.len()
                ));
            }
            let names: Vec<String> = items
                .iter()
                .map(|i| format!("{}:{}  {}", rel(&i.file, &i.root), i.line, i.text))
                .collect();
            &items[choose(p, "Which todo is done?", &names)?]
        }
    };
    tick(&item.root, &item.file, item.line, &item.raw, t.away)
}

/// Tick the checkbox at `file:line` if the line is still `raw`, adding `done:<date>`.
fn tick(root: &Path, file: &Path, line: usize, raw: &str, away: bool) -> Res<i32> {
    let vault = Vault::open(root.to_path_buf())?;
    let f = rel(file, root).to_string();
    let text = fs::read_to_string(file).map_err(|e| format!("{f}: {e}"))?;
    let mut lines: Vec<&str> = text.split_inclusive('\n').collect();
    let current = line
        .checked_sub(1)
        .and_then(|i| lines.get(i))
        .map(|l| l.trim_end_matches(['\n', '\r']));
    if current != Some(raw) {
        return Err(format!(
            "{f}:{line} changed since it was listed; run yajna tasks again"
        ));
    }
    let before = dirty(root, file);
    let ticked = format!("{} done:{}\n", raw.replacen("[ ]", "[x]", 1), vault.today());
    lines[line - 1] = &ticked;
    fs::write(file, lines.concat()).at(&file)?;
    println!("ticked {f}:{line}: {}", ticked.trim_end());
    if away {
        commit(root, file, "docs(notes): todo done", before);
    }
    Ok(0)
}

// --- validation and graduation ---------------------------------------------------------

/// tasks.md: a `## PRJ-…` heading names a project of this notebook, and tokens parse.
pub fn tasks_problems(vault: &Vault) -> Vec<String> {
    let path = vault.notes.join("tasks.md");
    let Ok(text) = fs::read_to_string(&path) else {
        return Vec::new();
    };
    let projects: Vec<String> = match crate::index::Index::open(vault, false) {
        Ok(ix) => ix
            .entities("WHERE type = 'project'", &[])
            .into_iter()
            .map(|e| e.id)
            .collect(),
        Err(_) => vault
            .pages()
            .unwrap_or_default()
            .iter()
            .filter(|p| p.field("type") == Some("project"))
            .filter_map(|p| p.id().map(str::to_string))
            .collect(),
    };
    let f = rel(&path, &vault.root);
    let mut out = Vec::new();
    let lines: Vec<&str> = text.lines().collect();
    let code = in_code(&lines);
    for (i, line) in lines.into_iter().enumerate() {
        if let Some(m) = HEADING_PRJ_RE.captures(line).filter(|_| !code[i]) {
            if !projects.iter().any(|p| p == &m[1]) {
                out.push(format!("{f}:{}: {} is not a project here", i + 1, &m[1]));
            }
        }
        if let Some((_, text)) = task(line) {
            if let Err(e) = tokens(text) {
                out.push(format!("{f}:{}: {e}", i + 1));
            }
        }
    }
    out
}

/// Graduation: the project's section of the lab's tasks.md moves to the new repo's, and
/// the lab keeps a line saying where it went.
pub fn move_todos(lab: &Vault, prj: &str, into: &Path, continued: &str) -> Res<()> {
    let lab_file = lab.notes.join("tasks.md");
    let Ok(text) = fs::read_to_string(&lab_file) else {
        return Ok(());
    };
    let lines: Vec<&str> = text.lines().collect();
    let Some(Range { start: h, end }) = todos_of(&lines, prj) else {
        return Ok(());
    };
    let items: Vec<&str> = lines[h + 1..end]
        .iter()
        .filter(|l| task(l).is_some())
        .map(|l| l.trim())
        .collect();
    if items.is_empty() {
        return Ok(());
    }
    let new = Vault::open(into.to_path_buf())?;
    let new_file = new.notes.join("tasks.md");
    let mut new_text = match fs::read_to_string(&new_file) {
        Ok(t) => t,
        Err(_) => new.template("init/tasks.md")?,
    };
    for item in &items {
        new_text = insert_item(&new_text, None, item);
    }
    fs::write(&new_file, new_text).at(&new_file)?;
    let mut out: Vec<String> = lines[..=h].iter().map(|l| l.to_string()).collect();
    out.push(String::new());
    out.push(format!(
        "Moved to `notes/tasks.md` in [[{continued}]] with the project."
    ));
    if end < lines.len() {
        out.push(String::new());
    }
    out.extend(lines[end..].iter().map(|l| l.to_string()));
    fs::write(&lab_file, out.join("\n") + "\n").at(&lab_file)?;
    println!(
        "todos: {} moved from {} to {}",
        items.len(),
        rel(&lab_file, &lab.root),
        rel(&new_file, into)
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_go_where_they_belong() {
        let base = "# Tasks\n\nLoose todos.\n\n- [ ] \n";
        let t = insert_item(base, None, "- [ ] one");
        assert_eq!(t, "# Tasks\n\nLoose todos.\n\n- [ ] one\n");
        let t = insert_item(&t, None, "- [ ] two");
        assert_eq!(t, "# Tasks\n\nLoose todos.\n\n- [ ] one\n- [ ] two\n");
        let t = insert_item(&t, Some(("PRJ-0005", "Vesicles")), "- [ ] image");
        assert_eq!(
            t,
            "# Tasks\n\nLoose todos.\n\n- [ ] one\n- [ ] two\n\n## PRJ-0005 Vesicles\n\n- [ ] image\n"
        );
        let t = insert_item(&t, None, "- [ ] three");
        assert!(t.contains("- [ ] two\n- [ ] three\n\n## PRJ-0005"), "{t}");
        let t = insert_item(&t, Some(("PRJ-0005", "Vesicles")), "- [ ] again");
        assert!(t.ends_with("- [ ] image\n- [ ] again\n"), "{t}");
        // a heading in a code block of the project's section does not end it
        let fenced =
            "# Tasks\n\n## PRJ-0005 Vesicles\n\n- [ ] image\n```\n## a comment\n```\n- [ ] fit\n";
        let t = insert_item(fenced, Some(("PRJ-0005", "Vesicles")), "- [ ] again");
        assert!(t.ends_with("```\n- [ ] fit\n- [ ] again\n"), "{t}");
        // a list that has only prose before it gets a blank line
        let t = insert_item("# Tasks\n\nLoose todos.\n", None, "- [ ] x");
        assert_eq!(t, "# Tasks\n\nLoose todos.\n\n- [ ] x\n");
    }

    #[test]
    fn due_dates_and_tokens() {
        let today: Date = "2026-10-27".parse().unwrap(); // a Tuesday
        let d = |s: &str| parse_due(s, today).unwrap().to_string();
        assert_eq!(d("today"), "2026-10-27");
        assert_eq!(d("tomorrow"), "2026-10-28");
        assert_eq!(d("fri"), "2026-10-30");
        assert_eq!(d("tue"), "2026-11-03");
        assert_eq!(d("+3d"), "2026-10-30");
        assert_eq!(d("+2w"), "2026-11-10");
        assert_eq!(d("2026-12-01"), "2026-12-01");
        assert!(parse_due("someday", today).is_err());
        assert_eq!(
            with_tokens("order agarose due:2026-11-01 p:3", Some(today), Some(1)).unwrap(),
            "order agarose due:2026-10-27 p:1"
        );
        assert_eq!(
            with_tokens("order agarose p:2", None, None).unwrap(),
            "order agarose p:2"
        );
        assert!(with_tokens("x p:7", None, None).is_err());
        assert!(with_tokens("x due:soon", None, None).is_err());
    }

    #[test]
    fn paragraphs_are_entries() {
        let text = "<!-- yajna todo → x\n  hint -->\n\nfirst line\ncontinued\n\n\nsecond\n";
        assert_eq!(paragraphs(text), vec!["first line continued", "second"]);
        assert!(paragraphs("<!-- only -->\n\n").is_empty());
    }
}
