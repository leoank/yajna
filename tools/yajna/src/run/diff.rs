//! `yajna run diff`: what differs between two runs, their code, environment, metrics and outputs.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::git::{git, rev};
use crate::run::shell::{env_of_page, outputs_of_page, repo_of, run_page};
use crate::vault::{rel, Page, Res, Vault};

// --- run diff ----------------------------------------------------------------------------

/// The row of `results.tsv` for a run, without `run` and `finished`.
pub(crate) fn metrics(vault: &Vault, page: &Page) -> Vec<(String, String)> {
    let id = page.id().unwrap_or("");
    let Some(tsv) = results_tsv(vault, page) else {
        return Vec::new();
    };
    let Ok(mut reader) = csv::ReaderBuilder::new()
        .delimiter(b'\t')
        .flexible(true)
        .from_path(&tsv)
    else {
        return Vec::new();
    };
    let Ok(headers) = reader.headers().cloned() else {
        return Vec::new();
    };
    for rec in reader.records().flatten() {
        if rec.get(0) == Some(id) {
            return headers
                .iter()
                .zip(rec.iter())
                .filter(|(h, v)| !["run", "finished"].contains(h) && !v.is_empty())
                .map(|(h, v)| (h.to_string(), v.to_string()))
                .collect();
        }
    }
    Vec::new()
}

pub(crate) fn results_tsv(vault: &Vault, page: &Page) -> Option<PathBuf> {
    let exp = vault.find(page.field("experiment")?).ok()?;
    Some(exp.path.parent()?.join(exp.id()?).join("results.tsv"))
}

/// The project's code, as pathspecs relative to the repository's top level.
fn code_paths(vault: &Vault, page: &Page, prefix: &str) -> Vec<String> {
    if vault.is_project() {
        let notes = rel(&vault.notes, &vault.root).replace('\\', "/");
        return vec![
            if prefix.is_empty() {
                ".".into()
            } else {
                prefix.to_string()
            },
            format!(":(exclude){prefix}{notes}"),
        ];
    }
    match page
        .field("project")
        .and_then(|p| vault.find(p).ok())
        .and_then(|p| p.field("code").map(str::to_string))
        .filter(|c| !c.contains(':'))
    {
        Some(code) => vec![format!("{prefix}{}", code.trim_end_matches('/'))],
        None => vec![if prefix.is_empty() {
            ".".into()
        } else {
            prefix.to_string()
        }],
    }
}

pub(crate) fn diff(vault: &Vault, a: &str, b: &str) -> Res<i32> {
    let (pa, pb) = (run_page(vault, a)?, run_page(vault, b)?);
    let (ia, ib) = (pa.id().unwrap_or(a), pb.id().unwrap_or(b));
    let (top, prefix) = repo_of(vault)?;
    let mut rows: Vec<(String, String, String)> = Vec::new();
    let full = |p: &Page| p.field("commit").and_then(|c| rev(&vault.root, c).ok());
    let (ca, cb) = (full(&pa), full(&pb));
    let shown = |p: &Page, c: &Option<String>| match c {
        Some(c) => git(&top, &["log", "-1", "--format=%h %cs", c]).unwrap_or_default(),
        None => p.field("commit").unwrap_or("-").to_string(),
    };
    rows.push(("commit".into(), shown(&pa, &ca), shown(&pb, &cb)));
    for key in ["host", "script", "status", "verdict"] {
        let (x, y) = (pa.field(key), pb.field(key));
        // a long path the two share says nothing
        if key == "script" && x == y {
            continue;
        }
        if x.is_some() || y.is_some() {
            rows.push((key.into(), x.unwrap_or("-").into(), y.unwrap_or("-").into()));
        }
    }
    let side =
        |list: Vec<(String, String)>| -> BTreeMap<String, String> { list.into_iter().collect() };
    let (ea, eb) = (side(env_of_page(&pa)), side(env_of_page(&pb)));
    for k in ea.keys().chain(eb.keys()).collect::<BTreeSet<_>>() {
        rows.push((
            format!("env {k}"),
            ea.get(k).cloned().unwrap_or("-".into()),
            eb.get(k).cloned().unwrap_or("-".into()),
        ));
    }
    // an output in a run's own directory is compared with the same file in the other's
    let norm = |id: &str, list: Vec<(String, String)>| -> BTreeMap<String, String> {
        list.into_iter()
            .map(|(p, s)| (p.replace(id, "RUN-…"), s))
            .collect()
    };
    let (oa, ob) = (
        norm(ia, outputs_of_page(&pa)),
        norm(ib, outputs_of_page(&pb)),
    );
    for k in oa.keys().chain(ob.keys()).collect::<BTreeSet<_>>() {
        let short = |s: Option<&String>| {
            s.map(|s| s[..12.min(s.len())].to_string())
                .unwrap_or("-".into())
        };
        rows.push((format!("output {k}"), short(oa.get(k)), short(ob.get(k))));
    }
    let (ma, mb) = (side(metrics(vault, &pa)), side(metrics(vault, &pb)));
    for k in ma.keys().chain(mb.keys()).collect::<BTreeSet<_>>() {
        rows.push((
            format!("metric {k}"),
            ma.get(k).cloned().unwrap_or("-".into()),
            mb.get(k).cloned().unwrap_or("-".into()),
        ));
    }
    let w0 = rows.iter().map(|r| r.0.len()).max().unwrap_or(0).max(6);
    let w1 = rows
        .iter()
        .map(|r| r.1.len())
        .max()
        .unwrap_or(0)
        .max(ia.len());
    println!("{:w0$}  {ia:w1$}  {ib}", "");
    for (k, x, y) in &rows {
        let mark = if x == y { " " } else { "*" };
        println!("{}", format!("{k:w0$}  {x:w1$}  {y} {mark}").trim_end());
    }

    if let (Some(ca), Some(cb)) = (&ca, &cb) {
        if ca != cb {
            let paths = code_paths(vault, &pa, &prefix);
            let mut args = vec!["diff", "--stat", ca.as_str(), cb.as_str(), "--"];
            args.extend(paths.iter().map(String::as_str));
            let stat = git(&top, &args).unwrap_or_default();
            println!(
                "\ncode, {}..{} ({}):\n{}",
                &ca[..7],
                &cb[..7],
                paths.join(" "),
                if stat.is_empty() {
                    "  no change".to_string()
                } else {
                    stat
                }
            );
        }
    }
    let file = |p: &Page| p.field("script").map(|s| vault.root.join(s));
    if let (Some(sa), Some(sb)) = (file(&pa), file(&pb)) {
        if sa != sb {
            print_no_index(&vault.root, "scripts", &sa, &sb);
        }
    }
    print_no_index(&vault.root, "pages", &pa.path, &pb.path);
    Ok(0)
}

fn print_no_index(root: &Path, what: &str, a: &Path, b: &Path) {
    let out = Command::new("git")
        .current_dir(root)
        .args(["diff", "--no-index", "--no-color", "--"])
        .arg(a.strip_prefix(root).unwrap_or(a))
        .arg(b.strip_prefix(root).unwrap_or(b))
        .output();
    if let Ok(out) = out {
        let text = String::from_utf8_lossy(&out.stdout);
        if !text.trim().is_empty() {
            println!("\n{what}:\n{}", text.trim_end());
        }
    }
}
