//! The commands behind the CLI: new, result, ref, validate. `log`, `todo` and `tasks` are
//! in `anywhere`.

use std::fs;
use std::path::{Path, PathBuf};

use crate::cli::Cmd;
use crate::new::create;
use crate::refs;
use crate::result::cmd_result;
use crate::tui::{self, Prompter};
use crate::validate;
use crate::vault::{canonical_type, rel, Res, Vault};

pub const PROJECTS_MARK: &str = "# projects: registered by yajna new project --code\n";

/// Run one parsed command. Returns the exit code.
pub fn run(vault: &Vault, cmd: &Cmd, prompter: &mut dyn Prompter) -> Res<i32> {
    match cmd {
        Cmd::New {
            etype,
            title,
            project,
            experiment,
            kind,
            code,
            author,
            script,
            dir,
        } => {
            // a doc asks where it goes unless --dir says (ADR-0023)
            let doc_dir = match (etype.as_deref().map(canonical_type).as_deref(), dir) {
                (Some("doc"), None) => Some(tui::doc_dir(vault, prompter)?),
                (_, d) => d.clone(),
            };
            let path = match etype {
                None => tui::new(vault, prompter, author.as_deref())?,
                Some(t) => create(
                    vault,
                    t,
                    title.as_deref(),
                    project.as_deref(),
                    experiment.as_deref(),
                    kind.as_deref(),
                    *code,
                    author.as_deref(),
                    script.as_deref(),
                    doc_dir.as_deref(),
                )?,
            };
            println!("{}", rel(&path, &vault.root));
            // a new session is the moment to close the ones left open (ADR-0057)
            if etype.as_deref().map(canonical_type).as_deref() == Some("agent_session") {
                crate::session::print_stale(vault, true);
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
            author,
            dry_run,
        } => crate::adopt::cmd_adopt(
            vault,
            file,
            &crate::adopt::Options {
                etype,
                title: title.as_deref(),
                kind: kind.as_deref(),
                project: project.as_deref(),
                experiment: experiment.as_deref(),
                author: author.as_deref(),
                dry_run: *dry_run,
            },
        ),
        Cmd::Log { .. } | Cmd::Todo { .. } | Cmd::Tasks { .. } | Cmd::Repos { .. } => {
            crate::anywhere::run(Some(&vault.root), cmd, prompter)
        }
        Cmd::ResultCmd {
            experiment,
            file,
            kind,
            author,
            note,
            script,
            env,
            outputs,
        } => cmd_result(
            vault,
            experiment,
            file.as_deref(),
            kind,
            author.as_deref(),
            note.as_deref(),
            script.as_deref(),
            env,
            outputs,
        ),
        Cmd::Run { action } => crate::run::run(vault, action, prompter),
        Cmd::Ref { key, note } => cmd_ref(vault, key, *note),
        Cmd::Checkrefs {
            targets,
            threshold,
            update,
            json,
            mailto,
        } => crate::checkrefs::cmd_checkrefs(
            vault,
            &crate::checkrefs::Options {
                targets,
                threshold: *threshold,
                update: *update,
                json: *json,
                mailto: mailto.as_deref(),
            },
        ),
        Cmd::Validate { against, since } => {
            cmd_validate(vault, against.as_deref(), since.as_deref())
        }
        Cmd::Approve { ids, author } => {
            crate::review::verdict::approve_pages(vault, ids, author.as_deref())
        }
        Cmd::Adr { action } => adr(vault, action),
        Cmd::Agent { action } => agent(vault, action),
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
            vault,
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
            vault,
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
        } => crate::sync::cmd_pull(vault, ids),
        Cmd::Sync {
            action: None,
            ids,
            dry_run,
            no_comments,
            overwrite,
        } => crate::sync::cmd_sync(vault, ids, *dry_run, *no_comments, *overwrite),
        Cmd::MigrateLines { dry_run } => crate::migrate::cmd_migrate_lines(vault, *dry_run),
        Cmd::MigrateIds { dry_run } => crate::parallel::migrate_ids(vault, *dry_run),
        Cmd::Renumber { old, new } => crate::parallel::renumber(vault, old, new.as_deref()),
        Cmd::Worktree {
            project,
            topic,
            agent,
            from,
            path,
        } => crate::parallel::worktree(vault, project, topic, agent, from, path.as_deref()),
        Cmd::Review { action } => crate::review::run(vault, action),
        Cmd::Phase { action } => crate::phase::run(vault, action, prompter),
        Cmd::Data { action } => crate::data::run(vault, action),
        Cmd::Index => crate::query::cmd_index(vault),
        Cmd::Show { id } => crate::query::cmd_show(
            vault,
            &crate::complete::given_or_picked(vault, id.as_deref(), &[], "page", prompter)?,
        ),
        Cmd::Timeline { id } => crate::query::cmd_timeline(
            vault,
            &crate::complete::given_or_picked(vault, id.as_deref(), &[], "page", prompter)?,
        ),
        Cmd::Tree { project } => crate::query::cmd_tree(vault, project.as_deref()),
        Cmd::Runs {
            experiment,
            by,
            desc,
        } => crate::query::cmd_runs(vault, experiment, by.as_deref(), *desc),
        Cmd::Site {
            out, serve: false, ..
        } => crate::site::cmd_site(vault, out.as_deref()),
        Cmd::Site {
            out, port, open, ..
        } => crate::serve::cmd_serve(vault, out.as_deref(), *port, *open, &[], false),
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
        } => crate::serve::cmd_serve(vault, out.as_deref(), *port, *open, hosts, *review),
        Cmd::Skill { print } => cmd_skill(vault, *print),
        Cmd::Graduate {
            project,
            to: _,
            into,
            namespace,
            commits_only: true,
        } => crate::init::graduate_commits(vault, project, into.as_deref(), namespace.as_deref()),
        Cmd::Graduate {
            project,
            to,
            into,
            namespace,
            commits_only: false,
        } => crate::init::graduate(
            vault,
            project,
            to.as_deref().unwrap_or_default(),
            into.as_deref(),
            namespace.as_deref(),
        ),
        Cmd::Init { .. } | Cmd::CommandTree => unreachable!("runs before a vault is opened"),
    }
}

/// Write the embedded agent skill into the repo (`.claude/skills/yajna/SKILL.md`).
fn cmd_skill(vault: &Vault, print: bool) -> Res<i32> {
    let text = skill_text()?;
    if print {
        print!("{text}");
        return Ok(0);
    }
    let path = write_skill(&vault.root)?;
    println!("{}", rel(&path, &vault.root));
    Ok(0)
}

pub fn skill_text() -> Res<String> {
    crate::vault::Skills::get("yajna/SKILL.md")
        .map(|f| String::from_utf8_lossy(&f.data).replace("\r\n", "\n"))
        .ok_or_else(|| "the skill is not embedded in this binary".to_string())
}

pub fn write_skill(root: &Path) -> Res<PathBuf> {
    let path = root
        .join(".claude")
        .join("skills")
        .join("yajna")
        .join("SKILL.md");
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    fs::write(&path, skill_text()?).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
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
    if note {
        let created = refs::create_note(vault, key, &fields)?;
        println!("note     {} (created)", rel(&created, &vault.root));
    } else {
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
    Ok(0)
}

// --- validate ------------------------------------------------------------------------

fn cmd_validate(vault: &Vault, against: Option<&str>, since: Option<&str>) -> Res<i32> {
    let (mut problems, counted) = validate::validate(vault)?;
    problems.extend(crate::conventions::check(vault, since)?);
    problems.extend(crate::adr::problems(vault));
    for n in validate::unclosed(vault)? {
        eprintln!("note: {n}");
    }
    for w in crate::large::large_tracked(vault) {
        eprintln!("warning: {w}");
    }
    if let Some(reference) = against {
        let (collisions, mut notes) = crate::parallel::against(vault, reference)?;
        problems.extend(collisions);
        notes.extend(crate::review::inbox::unfinished(vault));
        for n in notes {
            eprintln!("note: {n}");
        }
    }
    for p in &problems {
        println!("{p}");
    }
    if !problems.is_empty() {
        eprintln!("{} problem(s) in {counted} page(s)", problems.len());
        return Ok(1);
    }
    println!("ok: {counted} page(s) valid");
    Ok(0)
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
            author,
        } => {
            let author = author.clone().unwrap_or_else(|| vault.default_author());
            crate::session::finish(
                vault,
                session.as_deref(),
                outcome,
                at.as_deref(),
                text,
                &author,
            )
        }
        AgentAction::Stale => {
            crate::session::print_stale(vault, false);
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
                println!("no proposed decisions");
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
        AdrAction::Accept { paths, author } => {
            let who = author.clone().unwrap_or_else(|| vault.default_author());
            for p in paths {
                println!("{}", crate::adr::accept(vault, p, &who)?);
            }
            Ok(0)
        }
    }
}
