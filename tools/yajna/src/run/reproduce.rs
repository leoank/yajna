//! `yajna run reproduce`: a run made again as a new run, its outputs and metrics compared with what
//! the first recorded.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::frontmatter::{edit_frontmatter, set_field};
use crate::result::RESULT_MARK;
use crate::run::diff::{metrics, results_tsv};
use crate::run::record::{host, put_fields};
use crate::run::remote::{host_of, q, remote_of};
use crate::run::shell::{files_under, open_tree, outputs_of_page, run_page};
use crate::vault::{iso_minutes, rel, Res, Vault};

// --- run reproduce -----------------------------------------------------------------------

fn sha_of(path: &Path) -> Option<String> {
    fs::read(path)
        .ok()
        .map(|b| format!("{:x}", Sha256::digest(&b)))
}

/// Run `cmd`, writing its stdout and stderr to files and echoing both to stderr; the
/// stdout as text, and whether it exited zero.
fn capture(mut cmd: Command, out: &Path, err: &Path) -> Res<(String, bool)> {
    let mut child = cmd
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let tee = |mut from: Box<dyn Read + Send>, to: PathBuf| {
        std::thread::spawn(move || {
            let mut all = Vec::new();
            let mut buf = [0u8; 8192];
            let mut file = fs::File::create(&to).ok();
            while let Ok(n) = from.read(&mut buf) {
                if n == 0 {
                    break;
                }
                all.extend_from_slice(&buf[..n]);
                if let Some(f) = file.as_mut() {
                    let _ = f.write_all(&buf[..n]);
                }
                let _ = std::io::stderr().write_all(&buf[..n]);
            }
            all
        })
    };
    let so = tee(Box::new(child.stdout.take().unwrap()), out.to_path_buf());
    let se = tee(Box::new(child.stderr.take().unwrap()), err.to_path_buf());
    let status = child.wait().map_err(|e| e.to_string())?;
    let stdout = so.join().unwrap_or_default();
    let _ = se.join();
    Ok((
        String::from_utf8_lossy(&stdout).into_owned(),
        status.success(),
    ))
}

fn agrees(original: &str, now: &str, tolerance: f64) -> bool {
    match (original.parse::<f64>(), now.parse::<f64>()) {
        (Ok(a), Ok(b)) => a == b || (a - b).abs() <= tolerance * a.abs().max(b.abs()),
        _ => original == now,
    }
}

fn cell(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Null => String::new(),
        other => crate::result::py_json(other),
    }
}

pub(crate) fn reproduce(
    vault: &Vault,
    id: &str,
    tolerance: Option<f64>,
    out_roots: &[String],
    on: Option<&str>,
    ssh: &[String],
) -> Res<i32> {
    let page = run_page(vault, id)?;
    let id = page.id().unwrap_or(id).to_string();
    if page.field("kind") != Some("compute") {
        return Err(format!(
            "{id} is not a compute run; a bench run's script is its protocol"
        ));
    }
    let script = page
        .field("script")
        .ok_or_else(|| format!("{id} has no script to run"))?
        .to_string();
    let experiment = page
        .field("experiment")
        .ok_or_else(|| format!("{id} belongs to no experiment"))?
        .to_string();
    let remote = on
        .map(|h| remote_of(vault, &host_of(&page, h)?, ssh))
        .transpose()?;
    // the scratch roots, on the machine that runs: made and resolved here, made there
    let mut roots: BTreeMap<String, String> = BTreeMap::new();
    for r in out_roots {
        let (var, dir) = r
            .split_once('=')
            .ok_or_else(|| format!("--out-root {r}: expected VAR=DIR"))?;
        let dir = if remote.is_some() {
            if !dir.starts_with('/') {
                return Err(format!("--out-root {r}: an absolute path on the remote"));
            }
            dir.to_string()
        } else {
            fs::create_dir_all(dir).map_err(|e| format!("--out-root {r}: {e}"))?;
            Path::new(dir)
                .canonicalize()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .into_owned()
        };
        roots.insert(var.to_string(), dir);
    }
    let outputs = outputs_of_page(&page);
    // a verdict needs something to compare, and the recorded outputs are the only way to
    // know where the script writes
    if outputs.is_empty() && metrics(vault, &page).is_empty() {
        return Err(format!(
            "{id} records no outputs and has no row in results.tsv: a reproduction would have \
             nothing to compare, and nothing says where its script writes, so it could write \
             over the original's results outside the repo. Record what the result rests on \
             first: yajna run record {id} --outputs <file>… [--env <VAR>…]"
        ));
    }
    // never over what the original wrote outside the repo
    let outside: Vec<&str> = outputs
        .iter()
        .filter_map(|(p, _)| {
            let var = p.strip_prefix('$')?.split('/').next()?;
            (!roots.contains_key(var)).then_some(var)
        })
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    if !outside.is_empty() {
        return Err(format!(
            "{id} recorded outputs under {}, outside the repo, which a reproduction would \
             write over; redirect each with --out-root VAR=<scratch dir>",
            outside
                .iter()
                .map(|v| format!("${v}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }

    let tree = open_tree(vault, &page, false, remote)?;
    for line in &tree.banner {
        eprintln!("yajna: {line}");
    }
    let script_in_tree = tree.root().join(&script);
    if tree.remote.is_none() && !script_in_tree.is_file() {
        return Err(format!(
            "{script}: not in the worktree, so there is nothing to run"
        ));
    }
    let orig_dir = rel(&page.path, &vault.root)
        .trim_end_matches(".md")
        .replace('\\', "/");
    // the original's results copied in with its directory are not this run's
    let stale: Vec<PathBuf> = outputs
        .iter()
        .filter_map(|(p, _)| p.strip_prefix(&format!("{orig_dir}/")))
        .map(|rest| tree.run_dir().join(rest))
        .collect();

    // the new run, written here
    let path = crate::new::create(
        vault,
        "run",
        None,
        None,
        Some(&experiment),
        Some("compute"),
        false,
        None,
        None,
        None,
    )?;
    let new_id = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default();
    let new_dir = path.with_extension("");
    fs::create_dir_all(&new_dir).map_err(|e| e.to_string())?;
    let new_rel = rel(&new_dir, &vault.root).replace('\\', "/");
    // where the script writes: beside the new page here, at the same path in a remote tree
    let out_dir = match &tree.remote {
        None => new_dir.clone(),
        Some(_) => tree.root().join(&new_rel),
    };
    let mut env = tree.env.clone();
    for (k, v) in env.iter_mut() {
        if let Some(r) = roots.get(k) {
            *v = r.clone();
        }
    }
    for (k, r) in &roots {
        if !env.iter().any(|(e, _)| e == k) {
            env.push((k.clone(), r.clone()));
        }
    }
    let started = iso_minutes(&vault.now());
    let runs_on = match &tree.remote {
        Some(r) => Some(r.host.clone()),
        None => host(),
    };
    let text = crate::vault::read_text(&path).map_err(|e| e.to_string())?;
    let text = edit_frontmatter(&text, |fm| {
        set_field(fm, "status", "in_progress");
        set_field(fm, "started", &started);
        set_field(fm, "commit", &tree.commit);
        set_field(fm, "script", &script);
        set_field(fm, "reproduces", &id);
        put_fields(fm, runs_on.as_deref(), &env, &[], &Default::default());
    });
    fs::write(&path, text).map_err(|e| e.to_string())?;
    match &tree.remote {
        None => {
            for f in &stale {
                let _ = fs::remove_file(f);
            }
        }
        Some(_) => {
            // the new run's directory there is reproduce's, so clean leaves it out of changes
            let mut prep = format!(
                "printf '%s\\n' {} >> {}\nmkdir -p {}",
                q(&format!("{}{new_rel}/", tree.prefix))?,
                q(&format!("{}.overlay", tree.wt.to_string_lossy()))?,
                q(&out_dir.to_string_lossy())?
            );
            for r in roots.values() {
                prep.push_str(&format!(" {}", q(r)?));
            }
            for f in &stale {
                prep.push_str(&format!("\nrm -f {}", q(&f.to_string_lossy())?));
            }
            tree.sh(&prep, None)?;
        }
    }
    eprintln!("yajna: {new_id} reproduces {id}; running {script}");

    let mut run_env = env.clone();
    run_env.extend([
        ("YAJNA_RUN".to_string(), new_id.clone()),
        (
            "YAJNA_RUN_DIR".to_string(),
            out_dir.to_string_lossy().into_owned(),
        ),
        ("YAJNA_RUN_COMMIT".to_string(), tree.commit.clone()),
    ]);
    let cmd = tree.command(
        &[script_in_tree.to_string_lossy().into_owned()],
        &run_env,
        None,
    )?;
    let (stdout, ok) = capture(
        cmd,
        &new_dir.join("stdout.log"),
        &new_dir.join("stderr.log"),
    )?;
    let finished = iso_minutes(&vault.now());

    // the outputs in the repo, gathered beside the new page: what the script wrote in the
    // new run's directory, else beside itself (older scripts), else at the recorded path
    let mut gathered: Vec<(String, String, String)> = Vec::new(); // (recorded, source, into)
    let mut elsewhere: Vec<(String, String)> = Vec::new(); // ($VAR path, where it is now)
    for (p, _) in &outputs {
        if let Some(rest) = p.strip_prefix('$') {
            let (var, rest) = rest.split_once('/').unwrap_or((rest, ""));
            elsewhere.push((p.clone(), format!("{}/{rest}", roots[var])));
        } else if let Some(rest) = p.strip_prefix(&format!("{orig_dir}/")) {
            gathered.push((
                p.clone(),
                tree.run_dir().join(rest).to_string_lossy().into_owned(),
                rest.to_string(),
            ));
        } else {
            let name = Path::new(p)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned();
            gathered.push((
                p.clone(),
                tree.root().join(p).to_string_lossy().into_owned(),
                name,
            ));
        }
    }
    let mut far: BTreeMap<String, String> = BTreeMap::new(); // path there -> sha256
    match &tree.remote {
        None => {
            for (_, src, into) in &gathered {
                let (src, to) = (Path::new(src), new_dir.join(into));
                if !to.is_file() && src.is_file() {
                    let _ = fs::create_dir_all(to.parent().unwrap());
                    let _ = fs::copy(src, &to);
                }
            }
            for (_, at) in &elsewhere {
                if let Some(s) = sha_of(Path::new(at)) {
                    far.insert(at.clone(), s);
                }
            }
        }
        Some(_) => {
            // copied into the new run's directory there, then streamed back here
            let mut s = format!("cd {} || exit 3\n", q(&out_dir.to_string_lossy())?);
            for (_, src, into) in &gathered {
                let (src, into) = (q(src)?, q(into)?);
                s.push_str(&format!(
                    "[ -f {into} ] || {{ [ -f {src} ] && mkdir -p \"$(dirname {into})\" && cp {src} {into}; }}\n"
                ));
            }
            s.push_str("tar -cf - .\n");
            let remote = tree.remote.as_ref().unwrap();
            let mut ssh = remote
                .ssh(false)
                .arg(&s)
                .stdout(Stdio::piped())
                .spawn()
                .map_err(|e| format!("ssh: {e}"))?;
            let untar = Command::new("tar")
                .args(["-xf", "-", "-C"])
                .arg(&new_dir)
                .stdin(Stdio::from(ssh.stdout.take().unwrap()))
                .status()
                .map_err(|e| format!("tar: {e}"))?;
            let _ = ssh.wait();
            if !untar.success() {
                return Err(format!(
                    "the outputs did not come back from {}",
                    remote.host
                ));
            }
            if !elsewhere.is_empty() {
                let mut s = String::new();
                for (_, at) in &elsewhere {
                    let at = q(at)?;
                    s.push_str(&format!(
                        "[ -f {at} ] && {{ sha256sum {at} 2>/dev/null || shasum -a 256 {at}; }}\n"
                    ));
                }
                s.push_str("true\n");
                for line in tree.sh(&s, None)?.lines() {
                    if let Some((sha, at)) = line.split_once("  ") {
                        far.insert(at.to_string(), sha.to_string());
                    }
                }
            }
        }
    }

    // compare
    let tol = tolerance.unwrap_or(0.0);
    let mut table: Vec<(String, String, String, bool)> = Vec::new();
    let mut own: Vec<(String, String)> = Vec::new();
    let mut matched: BTreeSet<PathBuf> = BTreeSet::new();
    let recorded: BTreeMap<&str, &str> = outputs
        .iter()
        .map(|(p, s)| (p.as_str(), s.as_str()))
        .collect();
    for (p, _, into) in &gathered {
        let f = new_dir.join(into);
        let now = sha_of(&f);
        matched.insert(f);
        if let Some(s) = &now {
            own.push((format!("{new_rel}/{into}"), s.clone()));
        }
        table.push(row(p, recorded[p.as_str()], now.as_deref()));
    }
    for (p, at) in &elsewhere {
        let now = far.get(at).cloned();
        if let Some(s) = &now {
            own.push((p.clone(), s.clone()));
        }
        table.push(row(p, recorded[p.as_str()], now.as_deref()));
    }
    let result: Option<serde_json::Map<String, Value>> = stdout
        .lines()
        .rfind(|l| l.starts_with(RESULT_MARK))
        .and_then(|l| serde_json::from_str(l[RESULT_MARK.len()..].trim()).ok());
    for (k, v) in &metrics(vault, &page) {
        let now = result.as_ref().and_then(|r| r.get(k)).map(cell);
        let ok = now.as_deref().is_some_and(|n| agrees(v, n, tol));
        table.push((k.clone(), v.clone(), now.unwrap_or("missing".into()), ok));
    }
    let mut unlisted = Vec::new();
    let mut written = Vec::new();
    files_under(&new_dir, &mut written);
    for f in written {
        let name = f.file_name().unwrap_or_default();
        if !matched.contains(&f) && name != "stdout.log" && name != "stderr.log" {
            unlisted.push(rel(&f, &new_dir).replace('\\', "/"));
        }
    }
    let verdict = if !ok {
        "failed"
    } else if table.iter().all(|r| r.3) {
        "reproduced"
    } else {
        "differs"
    };

    // the page, the experiment's list and results.tsv
    let mut body = format!(
        "\n## Reproduction\nReproduces [[{id}]] at {} on {}: **{verdict}**{}.\n\n",
        &tree.commit[..7],
        runs_on.as_deref().unwrap_or("this machine"),
        if tolerance.is_some() {
            format!(", metrics within {tol} relative")
        } else {
            String::new()
        }
    );
    body.push_str(
        "| What | Recorded | This run | Agrees |\n|------|----------|----------|--------|\n",
    );
    for (what, a, b, same) in &table {
        body.push_str(&format!(
            "| {what} | {a} | {b} | {} |\n",
            if *same { "yes" } else { "no" }
        ));
    }
    if !unlisted.is_empty() {
        body.push_str(&format!(
            "\nWritten but not listed in {id}'s outputs: {}.\n",
            unlisted.join(", ")
        ));
    }
    if !ok {
        body.push_str("\nThe script exited non-zero; see `stderr.log` beside this page.\n");
    }
    let text = crate::vault::read_text(&path).map_err(|e| e.to_string())?;
    let text = edit_frontmatter(&text, |fm| {
        set_field(fm, "status", "done");
        set_field(fm, "finished", &finished);
        set_field(fm, "verdict", verdict);
        // its line in the experiment's runs (ADR-0056)
        set_field(fm, "found", &format!("reproduces {id}: {verdict}"));
        put_fields(fm, None, &[], &own, &Default::default());
    });
    let (head, rest) = text.split_at(text.find("\n---\n").map(|i| i + 5).unwrap_or(text.len()));
    fs::write(&path, format!("{head}{body}{rest}")).map_err(|e| e.to_string())?;
    if let (Some(r), Some(tsv)) = (&result, results_tsv(vault, &page)) {
        let mut row: Vec<(String, Value)> = vec![
            ("run".into(), Value::String(new_id.clone())),
            ("finished".into(), Value::String(finished)),
        ];
        row.extend(r.iter().map(|(k, v)| (k.clone(), v.clone())));
        crate::result::append_tsv(&tsv, &row)?;
    }
    println!("{}", rel(&path, &vault.root));
    println!("{new_id}: {verdict}");
    for (what, a, b, same) in &table {
        if !same {
            println!("  {what}: recorded {a}, now {b}");
        }
    }
    if !unlisted.is_empty() {
        println!("  unlisted: {}", unlisted.join(", "));
    }
    Ok(if verdict == "reproduced" { 0 } else { 1 })
}

/// A row of the comparison for an output: its path, the recorded and the new hash.
fn row(path: &str, recorded: &str, now: Option<&str>) -> (String, String, String, bool) {
    (
        format!("`{path}`"),
        recorded[..12.min(recorded.len())].to_string(),
        now.map(|s| s[..12].to_string()).unwrap_or("missing".into()),
        now == Some(recorded),
    )
}
