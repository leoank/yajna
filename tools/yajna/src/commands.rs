//! The dispatch: every command the CLI or the menu parses is run from here. Those too small
//! for a module of their own (`ref`, `validate`, `skill`, `agent`, `adr`) are here too.

use std::fs;
use std::path::{Path, PathBuf};

use crate::cli::{Cmd, InitShape};
use crate::new::create;
use crate::refs;
use crate::result::cmd_result;
use crate::tui::{self, Prompter};
use crate::validate;
use crate::vault::{canonical_type, find_root, plural, rel, At, Res, Vault};

pub const PROJECTS_MARK: &str = "# projects: registered by yajna new project --code\n";

/// Where a command was started and by whom: the directory `--root` gave, the notebook around it
/// and the handle `--author` gave. Some commands do without a notebook (`init` makes one, `log --in` names one, a node serves them all).
pub struct Place {
    given: Option<PathBuf>,
    root: Option<PathBuf>,
    vault: Option<Vault>,
    author: Option<String>,
}

impl Place {
    /// The notebook at `given`, else the one around the current directory. One found is
    /// remembered in the user's registry.
    pub fn find(given: Option<PathBuf>, author: Option<String>) -> Res<Place> {
        let root = match &given {
            Some(r) => Some(
                r.canonicalize()
                    .map_err(|e| format!("{}: {e}", r.display()))?,
            ),
            None => find_root().ok(),
        };
        let mut vault = root.clone().and_then(|r| Vault::open(r).ok());
        if let Some(v) = &mut vault {
            crate::user::remember(v);
            v.given_author = author.clone();
        }
        Ok(Place {
            given,
            root,
            vault,
            author,
        })
    }

    /// Where `init` runs: nothing is looked for around it.
    pub fn new_notebook(given: Option<PathBuf>) -> Place {
        Place {
            given,
            root: None,
            vault: None,
            author: None,
        }
    }

    /// Where a line of the menu runs: here, unless it names another notebook or author.
    pub fn for_line(&self, root: Option<PathBuf>, author: Option<String>, cmd: &Cmd) -> Res<Place> {
        Place::of(
            root.or_else(|| self.given.clone()),
            author.or_else(|| self.author.clone()),
            cmd,
        )
    }

    /// Where a command runs: a notebook, but for `init`, which makes one.
    pub fn of(root: Option<PathBuf>, author: Option<String>, cmd: &Cmd) -> Res<Place> {
        match cmd {
            Cmd::Init { .. } | Cmd::CommandTree => Ok(Place::new_notebook(root)),
            _ => Place::find(root, author),
        }
    }

    /// The notebook, for a command that needs one; else why there is none.
    pub fn vault(&self) -> Res<&Vault> {
        match (&self.vault, &self.root) {
            (Some(v), _) => Ok(v),
            (None, Some(root)) => Err(Vault::open(root.clone())
                .err()
                .unwrap_or_else(|| format!("{}: could not be opened", root.display()))),
            (None, None) => Err(find_root()
                .err()
                .unwrap_or_else(|| "not in a notebook".to_string())),
        }
    }
}

/// Run one parsed command, the only place a command is matched. Returns the exit code.
pub fn run(at: &Place, cmd: &Cmd, prompter: &mut dyn Prompter) -> Res<i32> {
    let vault = || at.vault();
    match cmd {
        Cmd::New {
            etype,
            title,
            project,
            experiment,
            kind,
            code,
            script,
            dir,
        } => {
            // a doc asks where it goes unless --dir says (ADR-0023)
            let doc_dir = match (etype.as_deref().map(canonical_type).as_deref(), dir) {
                (Some("doc"), None) => Some(tui::doc_dir(vault()?, prompter)?),
                (_, d) => d.clone(),
            };
            let path = match etype {
                None => tui::new(vault()?, prompter)?,
                Some(t) => create(
                    vault()?,
                    t,
                    title.as_deref(),
                    project.as_deref(),
                    experiment.as_deref(),
                    kind.as_deref(),
                    *code,
                    script.as_deref(),
                    doc_dir.as_deref(),
                )?,
            };
            println!("{}", rel(&path, &vault()?.root));
            // a new session is the moment to close the ones left open (ADR-0057)
            if etype.as_deref().map(canonical_type).as_deref() == Some("agent_session") {
                crate::session::note_stale(vault()?);
            }
            Ok(0)
        }
        Cmd::Adopt {
            file,
            etype,
            title,
            kind,
            project,
            experiment,
            dry_run,
        } => crate::adopt::cmd_adopt(
            vault()?,
            file,
            &crate::adopt::Options {
                etype,
                title: title.as_deref(),
                kind: kind.as_deref(),
                project: project.as_deref(),
                experiment: experiment.as_deref(),
                dry_run: *dry_run,
            },
        ),
        // in any notebook, from anywhere (ADR-0032)
        Cmd::Log { .. } | Cmd::Todo { .. } | Cmd::Tasks { .. } | Cmd::Repos { .. } => {
            crate::anywhere::run(at.root.as_deref(), at.author.as_deref(), cmd, prompter)
        }
        Cmd::ResultCmd {
            experiment,
            file,
            kind,
            note,
            script,
            env,
            outputs,
        } => cmd_result(
            vault()?,
            experiment,
            file.as_deref(),
            kind,
            note.as_deref(),
            script.as_deref(),
            env,
            outputs,
        ),
        Cmd::Run { action } => crate::run::run(vault()?, action, prompter),
        Cmd::Ref { key, note } => cmd_ref(vault()?, key, *note),
        Cmd::Checkrefs {
            targets,
            threshold,
            update,
            json,
            mailto,
        } => crate::checkrefs::cmd_checkrefs(
            vault()?,
            &crate::checkrefs::Options {
                targets,
                threshold: *threshold,
                update: *update,
                json: *json,
                mailto: mailto.as_deref(),
            },
        ),
        Cmd::Validate {
            against,
            since,
            json,
        } => cmd_validate(vault()?, against.as_deref(), since.as_deref(), *json),
        Cmd::Approve { ids } => crate::review::verdict::approve_pages(vault()?, ids),
        Cmd::Adr { action } => adr(vault()?, action),
        Cmd::Agent { action } => agent(vault()?, action),
        Cmd::Node { action } => crate::node::run(action),
        Cmd::Hub { action } => crate::node::hub(action),
        Cmd::Export {
            ids,
            all,
            since,
            out,
            dry_run,
            allow_dirty,
        } => crate::export::cmd_export(
            vault()?,
            ids,
            *all,
            since.as_deref(),
            out.as_deref(),
            *dry_run,
            *allow_dirty,
        ),
        Cmd::Import {
            source:
                crate::cli::ImportSource::Benchling {
                    paths,
                    project,
                    kind,
                    status,
                    dry_run,
                },
        } => crate::import::cmd_import_benchling(
            vault()?,
            paths,
            &crate::import::Options {
                project: project.as_deref(),
                kind,
                status,
                dry_run: *dry_run,
            },
        ),
        Cmd::Sync {
            action: Some(crate::cli::SyncAction::Login { client }),
            ..
        } => crate::sync::oauth::login(client),
        Cmd::Sync {
            action: Some(crate::cli::SyncAction::Pull { ids }),
            ..
        } => crate::sync::cmd_pull(vault()?, ids),
        Cmd::Sync {
            action: None,
            ids,
            dry_run,
            no_comments,
            overwrite,
        } => crate::sync::cmd_sync(vault()?, ids, *dry_run, *no_comments, *overwrite),
        Cmd::MigrateLines { dry_run } => crate::migrate::cmd_migrate_lines(vault()?, *dry_run),
        Cmd::MigrateIds { dry_run } => crate::parallel::migrate_ids(vault()?, *dry_run),
        Cmd::Renumber { old, new, dry_run } => {
            crate::parallel::renumber(vault()?, old, new.as_deref(), *dry_run)
        }
        Cmd::Worktree {
            project,
            topic,
            agent,
            from,
            path,
        } => crate::parallel::worktree(vault()?, project, topic, agent, from, path.as_deref()),
        Cmd::Review { action } => crate::review::run(vault()?, action),
        Cmd::Learn { action } => crate::learn::run(vault()?, action),
        Cmd::Phase { action } => crate::phase::run(vault()?, action, prompter),
        Cmd::Data { action } => crate::data::run(vault()?, action),
        Cmd::Index => crate::query::cmd_index(vault()?),
        Cmd::Show { id, json } => crate::query::cmd_show(
            vault()?,
            &crate::complete::given_or_picked(vault()?, id.as_deref(), &[], "page", prompter)?,
            *json,
        ),
        Cmd::Timeline { id, json } => crate::query::cmd_timeline(
            vault()?,
            &crate::complete::given_or_picked(vault()?, id.as_deref(), &[], "page", prompter)?,
            *json,
        ),
        Cmd::Tree { project, json } => {
            let v = vault()?;
            let project = match project.as_deref() {
                None if v.is_project() => v.single_project()?,
                p => crate::complete::given_or_picked(v, p, &["project"], "project", prompter)?,
            };
            crate::query::cmd_tree(v, &project, *json)
        }
        Cmd::Runs {
            experiment,
            by,
            desc,
            json,
        } => {
            let given = experiment.as_deref();
            let types = &["experiment"];
            let exp =
                crate::complete::given_or_picked(vault()?, given, types, "experiment", prompter)?;
            crate::query::cmd_runs(vault()?, &exp, by.as_deref(), *desc, *json)
        }
        Cmd::Site {
            out, serve: false, ..
        } => crate::site::cmd_site(vault()?, out.as_deref()),
        Cmd::Site {
            out, port, open, ..
        } => crate::serve::cmd_serve(vault()?, out.as_deref(), *port, *open, &[], false),
        Cmd::Serve {
            socket: Some(socket),
            ..
        } => crate::serve::cmd_serve_socket(socket),
        Cmd::Serve {
            out,
            port,
            open,
            hosts,
            review,
            socket: None,
        } => crate::serve::cmd_serve(vault()?, out.as_deref(), *port, *open, hosts, *review),
        Cmd::Skill { print } => cmd_skill(vault()?, *print),
        Cmd::Graduate {
            project,
            to: _,
            into,
            namespace,
            commits_only: true,
            dry_run,
        } => crate::init::graduate_commits(
            vault()?,
            project,
            into.as_deref(),
            namespace.as_deref(),
            *dry_run,
        ),
        Cmd::Graduate {
            project,
            to,
            into,
            namespace,
            commits_only: false,
            dry_run,
        } => crate::init::graduate(
            vault()?,
            project,
            to.as_deref().unwrap_or_default(),
            into.as_deref(),
            namespace.as_deref(),
            *dry_run,
        ),
        // no notebook yet: in --root as given, or here
        Cmd::Init { shape } => {
            let here = match &at.given {
                Some(r) => r.clone(),
                None => std::env::current_dir().map_err(|e| e.to_string())?,
            };
            let code = crate::init::run(&here, shape, prompter)?;
            let made = match shape {
                InitShape::Lab {
                    path: Some(path), ..
                } => here.join(path),
                _ => here,
            };
            if let Ok(vault) = Vault::open(made) {
                crate::user::remember(&vault);
            }
            Ok(code)
        }
        Cmd::CommandTree => {
            crate::tree::print();
            Ok(0)
        }
    }
}

/// Write the embedded agent skills into the repo, `.claude/skills/`, the notebook's core last.
fn cmd_skill(vault: &Vault, print: bool) -> Res<i32> {
    if print {
        print!("{}", skill_file("yajna/SKILL.md")?);
        return Ok(0);
    }
    for path in write_skill(&vault.root)? {
        println!("{path}");
    }
    Ok(0)
}

fn skill_file(name: &str) -> Res<String> {
    crate::vault::Skills::get(name)
        .map(|f| String::from_utf8_lossy(&f.data).replace("\r\n", "\n"))
        .ok_or_else(|| "the skill is not embedded in this binary".to_string())
}

/// The skill's files under `.claude/skills/`, each relative to `root`: its references that changed,
/// then its core. A reference an older yajna wrote (its first line says so) and this one does not
/// have is removed; a file someone put beside them stays.
pub fn write_skill(root: &Path) -> Res<Vec<String>> {
    const CORE: &str = "yajna/SKILL.md";
    let skills = root.join(".claude").join("skills");
    // how a lesson is taught is what `yajna learn brief` prints, not files to go stale here
    let mut names: Vec<String> = crate::vault::Skills::iter()
        .map(|n| n.to_string())
        .filter(|n| !n.starts_with("learn/method/"))
        .collect();
    names.sort_by_key(|n| (n == CORE, n.clone()));
    let mut said = Vec::new();
    for old in fs::read_dir(skills.join("yajna/references"))
        .into_iter()
        .flatten()
        .flatten()
    {
        let name = format!("yajna/references/{}", old.file_name().to_string_lossy());
        let ours = fs::read_to_string(old.path())
            .is_ok_and(|t| t.starts_with("<!-- part of the yajna skill"));
        if ours && !names.contains(&name) {
            fs::remove_file(old.path()).at(&old.path())?;
            crate::out::note(format!(
                "removed .claude/skills/{name}: no longer part of the skill"
            ));
        }
    }
    for name in &names {
        let (path, text) = (skills.join(name), skill_file(name)?);
        if name != CORE && fs::read_to_string(&path).is_ok_and(|t| t == text) {
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).at(&parent)?;
        }
        fs::write(&path, text).at(&path)?;
        said.push(format!(".claude/skills/{name}"));
    }
    Ok(said)
}

// --- ref -----------------------------------------------------------------------------

fn cmd_ref(vault: &Vault, key: &str, note: bool) -> Res<i32> {
    let Some(fields) = refs::entry(vault, key) else {
        return Err(format!(
            "{key}: not in {}",
            rel(&refs::bib_path(vault), &vault.root)
        ));
    };
    for k in [
        "key", "type", "title", "author", "year", "journal", "doi", "url",
    ] {
        if let Some(v) = fields.get(k).filter(|v| !v.is_empty()) {
            println!("{k:<8} {v}");
        }
    }
    let path = refs::note_path(vault, key);
    if !note {
        let hint = if path.exists() {
            ""
        } else {
            " (none; --note creates it)"
        };
        println!("note     {}{hint}", rel(&path, &vault.root));
    }
    for page in vault.pages()? {
        if refs::citations(&page.body).contains(key) {
            println!("cited    {}", rel(&page.path, &vault.root));
        }
    }
    if note {
        let created = refs::create_note(vault, key, &fields)?;
        println!("{}", rel(&created, &vault.root));
    }
    Ok(0)
}

// --- validate ------------------------------------------------------------------------

fn cmd_validate(vault: &Vault, against: Option<&str>, since: Option<&str>, json: bool) -> Res<i32> {
    let (mut problems, counted) = validate::validate(vault)?;
    problems.extend(crate::conventions::check(vault, since)?);
    problems.extend(crate::adr::problems(vault));
    let (lessons, odd) = crate::learn::check::problems(vault);
    problems.extend(lessons);
    odd.iter().for_each(crate::out::note);
    for n in validate::unclosed(vault)? {
        crate::out::note(n);
    }
    for w in crate::large::large_tracked(vault) {
        crate::out::warn(w);
    }
    if let Some(reference) = against {
        let (collisions, mut notes) = crate::parallel::against(vault, reference)?;
        problems.extend(collisions);
        notes.extend(crate::review::inbox::unfinished(vault));
        for n in notes {
            crate::out::note(n);
        }
    }
    let found = validate::placed(vault, problems);
    let code = if found.is_empty() { 0 } else { 1 };
    if json {
        let rows = found.iter().map(|p| {
            let row = serde_json::json!({ "path": p.path, "line": p.line, "message": p.message });
            (row, String::new())
        });
        crate::out::list(true, rows.collect(), "");
        return Ok(code);
    }
    // as a compiler says it, `path:line: what`, so an editor can go there
    for p in &found {
        println!("{p}");
    }
    let pages = plural(counted, "page");
    if found.is_empty() {
        println!("ok: {pages} valid");
        return Ok(code);
    }
    let mut files: Vec<&str> = found.iter().filter_map(|p| p.path.as_deref()).collect();
    files.dedup();
    println!(
        "{} in {}, {pages} checked",
        plural(found.len(), "problem"),
        plural(files.len().max(1), "file")
    );
    Ok(code)
}

/// `yajna agent`: close a session, list the stale ones (ADR-0057).
fn agent(vault: &Vault, action: &crate::cli::AgentAction) -> Res<i32> {
    use crate::cli::AgentAction;
    match action {
        AgentAction::Finish {
            session,
            outcome,
            at,
            text,
        } => {
            let author = vault.default_author();
            crate::session::finish(
                vault,
                session.as_deref(),
                outcome,
                at.as_deref(),
                text,
                &author,
            )
        }
        AgentAction::Stale { json } => {
            crate::session::list_stale(vault, *json);
            Ok(0)
        }
    }
}

fn adr(vault: &Vault, action: &crate::cli::AdrAction) -> Res<i32> {
    use crate::cli::AdrAction;
    match action {
        AdrAction::List { json } => {
            let all = crate::adr::proposed(vault);
            if *json {
                let v: Vec<serde_json::Value> = all
                    .iter()
                    .map(|a| serde_json::json!({ "path": a.path, "number": a.number, "title": a.title, "project": a.project, "date": a.date }))
                    .collect();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?
                );
            } else if all.is_empty() {
                eprintln!("no proposed decisions");
            } else {
                for a in &all {
                    println!(
                        "{}  {}  {}",
                        a.path,
                        a.project.as_deref().unwrap_or("-"),
                        a.title
                    );
                }
            }
            Ok(0)
        }
        AdrAction::Accept { paths } => {
            let who = vault.default_author();
            for p in paths {
                println!(
                    "{}",
                    crate::adr::settle(vault, p, &who, crate::adr::Answer::Accept)?
                );
            }
            Ok(0)
        }
        AdrAction::Reject { path, why } => {
            let why = why.join(" ");
            let answer = crate::adr::Answer::Reject(&why);
            println!(
                "{}",
                crate::adr::settle(vault, path, &vault.default_author(), answer)?
            );
            Ok(0)
        }
    }
}
