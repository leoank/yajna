//! `yajna new`: a page from its template, with an ID of its own, where its type lives.

use std::fs;
use std::path::{Path, PathBuf};

use crate::commands::PROJECTS_MARK;
use crate::vault::{
    canonical_type, date_of, entity, iso_minutes, lives, rel, slugify, At, Home, Res, Vault,
};
use crate::yamlfmt::title_scalar;

// --- new -----------------------------------------------------------------------------

/// Allocate an ID, fill the template, write the page. `code` scaffolds `code/<slug>/`;
/// `script` (runs) is recorded and stubbed when the file is missing.
#[allow(clippy::too_many_arguments)]
pub fn create(
    vault: &Vault,
    etype: &str,
    title: Option<&str>,
    project: Option<&str>,
    experiment: Option<&str>,
    kind: Option<&str>,
    code: bool,
    script: Option<&str>,
    dir: Option<&str>,
) -> Res<PathBuf> {
    let etype = canonical_type(etype);
    if etype == "review" {
        return Err(crate::out::usage(
            "a review is opened with yajna review open <branch | A..B | ID>",
        ));
    }
    let Some(ent) = entity(&etype) else {
        return Err(crate::out::usage(format!(
            "unknown page type {etype:?}; one of {}",
            crate::vault::new_types().join(", ")
        )));
    };
    let title: String = match title {
        Some(t) => t.to_string(),
        None if etype == "run" => String::new(),
        None if etype == "agent_session" => "Agent session".to_string(),
        None => {
            return Err(crate::out::usage(format!(
                "a title is required for {}",
                crate::vault::a(&etype)
            )))
        }
    };

    if vault.is_project() {
        // One project per repo; shared entities live in a lab and are linked by namespace.
        if etype == "project" {
            return Err("a project notebook holds one project, notes/README.md".to_string());
        }
        if lives(&etype, Home::Lab) {
            return Err(format!(
                "{etype}s live in the lab; link them as [[<namespace>/{}-xxxx]]",
                ent.prefix
            ));
        }
    }
    // a flag the page type has no field for is an error, not silently dropped
    if let Some(k) = kind {
        if crate::vault::enum_values(&etype, "kind").is_empty() {
            return Err(crate::out::usage(if etype == "project" {
                "--kind does not apply to a project; --code makes one with code/<slug>/".to_string()
            } else {
                format!("--kind does not apply to {etype} pages; runs, materials, protocols and docs have one")
            }));
        }
        crate::vault::check_enum(&etype, "kind", k, "--kind")?;
    }
    if project.is_some()
        && !lives(&etype, Home::Project)
        && !["build", "doc"].contains(&etype.as_str())
    {
        return Err(crate::out::usage(format!(
            "--project does not apply to {etype} pages"
        )));
    }
    // an ID from before `yajna migrate-ids` is written as the page's current ID
    // another notebook's, `lab/EXP-…`, is written as it is; `validate` checks its namespace
    let elsewhere = experiment.filter(|e| e.contains('/'));
    let asked = experiment
        .filter(|_| elsewhere.is_none())
        .map(|e| vault.find_a("experiment", e))
        .transpose()?;
    let experiment = elsewhere.or(asked.as_ref().and_then(|e| e.id()));
    let mut project = project.map(|p| vault.canonical_id(p));
    if let (Some(exp), None) = (&asked, &project) {
        project = exp.field("project").map(str::to_string);
    }
    if vault.is_project() && lives(&etype, Home::Project) && project.is_none() {
        project = Some(vault.single_project()?);
    }
    if lives(&etype, Home::Project) && project.is_none() {
        return Err(crate::out::usage(format!(
            "{} needs its project: --project PRJ-…",
            crate::vault::a(&etype)
        )));
    }
    if let Some(p) = &project {
        vault.find_a("project", p)?; // must exist
    }
    if code && etype != "project" {
        return Err(crate::out::usage("--code only applies to projects"));
    }
    if script.is_some() && etype != "run" {
        return Err(crate::out::usage("--script only applies to runs"));
    }
    let author = vault.default_author();
    if etype == "agent_session" && !author.starts_with("agent:") {
        return Err(crate::out::usage(format!(
            "a session page is an agent's, and you are {author}: --author agent:<name>, or YAJNA_AUTHOR"
        )));
    }
    if !matches!(etype.as_str(), "run" | "agent_session") {
        let same = "WHERE type = ?1 AND title = ?2 COLLATE NOCASE AND project IS ?3";
        let ix = crate::index::Index::open(vault, false)?;
        if let Some(e) = ix.entities(same, &[&etype, &title, &project]).first() {
            crate::out::warn(format!("{} has this title too", e.id));
        }
    }

    let kind = kind
        .map(str::to_string)
        .unwrap_or_else(|| match etype.as_str() {
            "run" | "protocol" => "bench".to_string(),
            "material" => "reagent".to_string(),
            "doc" => "note".to_string(),
            _ => String::new(),
        });
    let ident = vault.allocate(ent.prefix)?;
    let slug = if title.is_empty() {
        String::new()
    } else {
        slugify(&title)
    };
    let now = vault.now();
    let date = date_of(&now);
    let now_iso = iso_minutes(&now);
    let code_field = if code {
        format!("code/{slug}")
    } else {
        "null".to_string()
    };
    let title_field = title_scalar(&title);
    if dir.is_some() && etype != "doc" {
        return Err(crate::out::usage("--dir only applies to docs"));
    }
    // an agent's session page says where it can be found again: the harness, its id for
    // the session and this machine, so a review can be sent back to it
    let harness = if etype == "agent_session" {
        agent_harness()
    } else {
        Default::default()
    };
    let template = if etype == "project" && code {
        "project-code"
    } else if etype == "doc" && kind == "meeting" {
        "doc-meeting"
    } else {
        ent.name
    };
    let text = vault.render(
        template,
        &[
            ("id", &ident),
            ("title", &title_field),
            // an experiment asks its title's question until someone says it better
            ("asks", &title_field),
            ("created", &date),
            ("author", &author),
            ("project", project.as_deref().unwrap_or("null")),
            ("experiment", experiment.unwrap_or("null")),
            ("kind", &kind),
            ("slug", &slug),
            ("now", &now_iso),
            ("date", &date),
            ("code", &code_field),
            ("docs", &format!("code/{slug}/docs")),
            ("script", script.unwrap_or("null")),
            ("harness", &yaml_str(&harness.0)),
            ("session_id", &yaml_str(&harness.1)),
            ("host", &yaml_str(&harness.2)),
        ],
    )?;

    let path = if etype == "project" {
        vault
            .notes
            .join(ent.subdir)
            .join(format!("{ident}-{slug}"))
            .join("README.md")
    } else {
        let name = if slug.is_empty() {
            format!("{ident}.md")
        } else {
            format!("{ident}-{slug}.md")
        };
        if etype == "doc" {
            doc_dir(vault, dir.unwrap_or("notes/docs"))?.join(name)
        } else if lives(&etype, Home::Project) {
            vault
                .project_dir(project.as_deref().unwrap())?
                .join(ent.subdir)
                .join(name)
        } else {
            vault.notes.join(ent.subdir).join(name)
        }
    };
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).at(&parent)?;
    }
    fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    // a phase is listed under its project's Progress; experiments and runs say their own
    // line and are listed from the index (ADR-0056)
    if let ("phase", Some(p)) = (etype.as_str(), project.as_deref()) {
        list_on(vault, p, "Progress", &ident, &title)?;
        crate::out::note(format!("listed under {p}'s Progress"));
    }
    if code {
        scaffold_code(vault, &slug, &ident, &title)?;
    }
    if let Some(script) = script {
        stub_script(vault, script, &ident, experiment.unwrap_or(""))?;
    }
    Ok(path)
}

/// Append `- [[id]] what` to the `## <section>` of the page `parent`, adding the section
/// when it is missing.
pub(crate) fn list_on(vault: &Vault, parent: &str, section: &str, id: &str, what: &str) -> Res<()> {
    let page = vault.find(parent)?;
    let text = crate::vault::read_text(&page.path).at(&page.path)?;
    // a phase is a Progress item, ticked when it is done
    let tick = if section == "Progress" { "[ ] " } else { "" };
    let item = format!("- {tick}[[{id}]] {}", what.trim());
    let mut lines: Vec<&str> = text.lines().collect();
    let heading = format!("## {section}");
    let at = match lines.iter().position(|l| l.trim_end() == heading) {
        Some(h) => {
            let end = lines[h + 1..]
                .iter()
                .position(|l| l.starts_with("## "))
                .map_or(lines.len(), |i| h + 1 + i);
            // after the section's last non-blank line
            (h + 1..end)
                .rev()
                .find(|&i| !lines[i].trim().is_empty())
                .map_or(h + 1, |i| i + 1)
        }
        None => {
            lines.extend(["", heading.as_str()]);
            lines.len()
        }
    };
    lines.insert(at, &item);
    let mut out = lines.join("\n");
    out.push('\n');
    fs::write(&page.path, out).at(&page.path)
}

/// Write the run-script stub at `script` (relative to the root) unless it exists.
fn stub_script(vault: &Vault, script: &str, id: &str, experiment: &str) -> Res<()> {
    let path = vault.root.join(script);
    if path.exists() {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).at(&parent)?;
    }
    let text = vault.render(
        "run.sh",
        &[("id", id), ("experiment", experiment), ("script", script)],
    )?;
    fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&path, fs::Permissions::from_mode(0o755));
    }
    crate::out::next(format!(
        "fill in {script}, just written, so the run can be re-created"
    ));
    Ok(())
}

/// Where a doc goes: `dir` under the repo root. A directory outside the vault that no
/// `[docs] dirs` entry covers gets its top-level directory registered there, so validate,
/// sync, the index and the site see the page.
pub(crate) fn doc_dir(vault: &Vault, dir: &str) -> Res<PathBuf> {
    let rel_dir = Path::new(dir.trim_end_matches('/'));
    if rel_dir.is_absolute()
        || rel_dir
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(crate::out::usage(format!(
            "--dir {dir}: give a directory inside the notebook, from its root"
        )));
    }
    let full = vault.root.join(rel_dir);
    if full.starts_with(&vault.notes) {
        return Ok(full);
    }
    let covered = vault
        .cfg
        .docs
        .dirs
        .iter()
        .any(|d| full.starts_with(vault.root.join(d)));
    if !covered {
        let top = rel_dir
            .components()
            .next()
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .ok_or("--dir: empty directory")?;
        register_docs_dir(&vault.root, &top)?;
        crate::out::note(format!(
            "registered {top}/ under [docs] in yajna.toml: its doc pages are part of the notebook"
        ));
    }
    Ok(full)
}

/// Add `dir` to `[docs] dirs` in yajna.toml, creating the table when missing.
fn register_docs_dir(root: &Path, dir: &str) -> Res<()> {
    let path = root.join(crate::vault::CONFIG_NAME);
    let text = fs::read_to_string(&path).at(&path)?;
    let current: Vec<String> = toml::from_str::<toml::Table>(&text)
        .ok()
        .and_then(|t| t.get("docs")?.get("dirs")?.as_array().cloned())
        .map(|a| {
            a.iter()
                .filter_map(|v| v.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    let mut dirs = current.clone();
    dirs.push(dir.to_string());
    let line = format!(
        "dirs = [{}]   # directories outside notes/ that hold doc pages",
        dirs.iter()
            .map(|d| format!("{d:?}"))
            .collect::<Vec<_>>()
            .join(", ")
    );
    let out = match text.lines().position(|l| l.trim() == "[docs]") {
        Some(i) => {
            let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
            match lines[i + 1..]
                .iter()
                .position(|l| l.trim_start().starts_with("dirs"))
                .map(|j| i + 1 + j)
            {
                Some(j) => lines[j] = line,
                None => lines.insert(i + 1, line),
            }
            lines.join("\n") + "\n"
        }
        None => format!("{}\n\n[docs]\n{line}\n", text.trim_end()),
    };
    fs::write(&path, out).at(&path)
}

/// Create code/<slug>/ with a flake and README and register it in the root flake.
pub fn scaffold_code(vault: &Vault, slug: &str, id: &str, title: &str) -> Res<PathBuf> {
    let code_dir = vault.root.join("code").join(slug);
    if code_dir.exists() {
        return Err(format!("{} already exists", rel(&code_dir, &vault.root)));
    }
    fs::create_dir_all(&code_dir).at(&code_dir)?;
    // the flake, a README, and the design docs: an architecture and its decision records
    for name in [
        "flake.nix",
        "README.md",
        "docs/architecture.md",
        "docs/decisions/README.md",
    ] {
        let text = vault.render(
            &format!("code/{name}"),
            &[("slug", slug), ("id", id), ("title", title)],
        )?;
        let target = code_dir.join(name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).at(&parent)?;
        }
        fs::write(&target, text).at(&target)?;
        crate::out::note(format!("created {}", rel(&target, &vault.root)));
    }
    let root_flake = vault.root.join("flake.nix");
    if let Ok(flake) = fs::read_to_string(&root_flake) {
        if flake.contains(PROJECTS_MARK) {
            let line = format!("  inputs.{slug} = {{ url = \"path:./code/{slug}\"; inputs.nixpkgs.follows = \"nixpkgs\"; }};\n");
            fs::write(
                &root_flake,
                flake.replacen(PROJECTS_MARK, &format!("{PROJECTS_MARK}{line}"), 1),
            )
            .at(&root_flake)?;
            crate::out::note(format!("registered input {slug} in flake.nix"));
            crate::out::next(format!("git add code/{slug} && nix flake lock"));
        }
    }
    Ok(code_dir)
}

/// The harness an agent runs in, its id for the session and this machine, from the
/// environment the harness gives its commands: `$YAJNA_SESSION_ID` (and `$YAJNA_HARNESS`)
/// name them for any harness; Claude Code sets `CLAUDE_CODE_SESSION_ID`. Empty when unknown.
pub(crate) fn agent_harness() -> (String, String, String) {
    let var = |k: &str| {
        std::env::var(k)
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty())
    };
    let claude = var("CLAUDE_CODE_SESSION_ID");
    let harness = var("YAJNA_HARNESS").or_else(|| {
        (claude.is_some() || var("CLAUDECODE").is_some()).then(|| "claude-code".to_string())
    });
    let id = var("YAJNA_SESSION_ID").or(claude);
    let host = if id.is_some() {
        crate::run::record::host()
    } else {
        None
    };
    (
        harness.unwrap_or_default(),
        id.unwrap_or_default(),
        host.unwrap_or_default(),
    )
}

/// A YAML scalar for a string from the environment: plain when it is a simple word, else
/// double-quoted.
fn yaml_str(s: &str) -> String {
    if !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    {
        s.to_string()
    } else {
        serde_json::to_string(s).unwrap_or_default()
    }
}
