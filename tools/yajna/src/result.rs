//! `yajna result`: a `===RESULT===` line of a run's output becomes a RUN page and a row of its
//! experiment's `results.tsv`.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::frontmatter::{insert_after, set_field};
use crate::vault::{iso_minutes, rel, At, Res, Vault};
use crate::yamlfmt::dump_scalar;

pub const RESULT_MARK: &str = "===RESULT===";

// --- result --------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_result(
    vault: &Vault,
    experiment: &str,
    file: Option<&Path>,
    kind: &str,
    note: Option<&str>,
    script: Option<&str>,
    env: &[String],
    outputs: &[PathBuf],
) -> Res<i32> {
    // what the page will record is checked before the run's ID is allocated
    let env = crate::run::record::env_of(env)?;
    let outputs_given = outputs;
    let outputs = crate::run::record::outputs_of(vault, outputs, &env)?;
    let source = match file {
        Some(f) => fs::read_to_string(f).at(f)?,
        None => {
            let mut buf = String::new();
            std::io::stdin().read_to_string(&mut buf).at("stdin")?;
            buf
        }
    };
    crate::vault::check_enum("run", "kind", kind, "--kind")?;
    let mut lines = source.lines().filter(|l| l.starts_with(RESULT_MARK));
    let Some(line) = lines.next() else {
        return Err(format!("no line starting with {RESULT_MARK} in the output"));
    };
    if lines.next().is_some() {
        return Err(format!(
            "more than one {RESULT_MARK} line in the output; a run has one result"
        ));
    }
    let result: Value = serde_json::from_str(line[RESULT_MARK.len()..].trim())
        .map_err(|e| format!("bad JSON after {RESULT_MARK}: {e}"))?;
    let Value::Object(result) = result else {
        return Err("the result line must be a JSON object".to_string());
    };

    if let Some(script) = script {
        if !vault.root.join(script).is_file() {
            return Err(format!("script {script} does not exist"));
        }
    }

    let exp = vault.find_a("experiment", experiment)?;
    let experiment = exp.id().unwrap_or(experiment).to_string();
    let exp_id = Some(experiment.as_str());
    let path = crate::new::create(
        vault,
        "run",
        None,
        None,
        exp_id,
        Some(kind),
        false,
        script,
        None,
    )?;
    let ident = path.file_stem().unwrap_or_default().to_string_lossy();
    let ident = ident.into_owned();
    let finished = iso_minutes(&vault.now());
    // what it showed, its line in the experiment's runs (ADR-0056)
    let shown: Vec<String> = result
        .iter()
        .map(|(k, v)| match v {
            Value::String(s) => format!("{k} {s}"),
            other => format!("{k} {other}"),
        })
        .collect();
    let xet = if outputs.is_empty() {
        Default::default()
    } else {
        crate::run::record::store(vault, outputs_given, &outputs)?
    };
    let text = crate::vault::read_text(&path).at(&path)?;
    let text = crate::frontmatter::edit_frontmatter(&text, |fm| {
        set_field(fm, "status", "done");
        insert_after(
            fm,
            "created",
            &format!("finished: {}", dump_scalar(&finished)),
        );
        set_field(fm, "found", &shown.join(", "));
        if let Ok(commit) = crate::git::head(&vault.root) {
            set_field(fm, "commit", &commit);
        }
        let host = crate::run::record::host();
        crate::run::record::put_fields(fm, host.as_deref(), &env, &outputs, &xet);
    });
    fs::write(&path, with_result(&text, &result, note)).at(&path)?;

    let tsv = exp
        .path
        .parent()
        .unwrap()
        .join(&experiment)
        .join("results.tsv");
    let mut row: Vec<(String, Value)> = vec![
        ("run".into(), Value::String(ident)),
        ("finished".into(), Value::String(finished)),
    ];
    for (k, v) in &result {
        match row.iter_mut().find(|(rk, _)| rk == k) {
            Some((_, rv)) => *rv = v.clone(),
            None => row.push((k.clone(), v.clone())),
        }
    }
    append_tsv(&tsv, &row)?;
    crate::out::note(format!("a row in {}", rel(&tsv, &vault.root)));
    println!("{}", rel(&path, &vault.root));
    Ok(0)
}

/// The page with the numbers as a table before its *Notes*, and the note under that heading.
fn with_result(text: &str, result: &serde_json::Map<String, Value>, note: Option<&str>) -> String {
    let mut table = "## Result\n\n| Key | Value |\n|-----|-------|\n".to_string();
    for (k, v) in result {
        let v = match v {
            Value::String(s) => s.clone(),
            other => cell_json(other),
        };
        table.push_str(&format!("| {k} | {v} |\n"));
    }
    let notes = "\n## Notes\n";
    let said = note.map(|n| format!("{n}\n")).unwrap_or_default();
    match text.split_once(notes) {
        Some((head, rest)) => format!("{head}\n{table}{notes}{said}{rest}"),
        // a template of the notebook's own may have no such section
        None if said.is_empty() => format!("{}\n\n{table}", text.trim_end()),
        None => format!("{}\n\n{table}{notes}{said}", text.trim_end()),
    }
}

/// Append a row, adding columns as new keys appear, ending lines as the files there are do (CRLF).
pub(crate) fn append_tsv(tsv: &Path, row: &[(String, Value)]) -> Res<()> {
    let at = |e: csv::Error| format!("{}: {e}", tsv.display());
    if let Some(parent) = tsv.parent() {
        fs::create_dir_all(parent).at(&parent)?;
    }
    let mut columns: Vec<String> = Vec::new();
    let mut existing: Vec<Vec<String>> = Vec::new();
    if tsv.is_file() {
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(b'\t')
            .flexible(true)
            .from_path(tsv)
            .map_err(at)?;
        columns = reader
            .headers()
            .map_err(at)?
            .iter()
            .map(str::to_string)
            .collect();
        for rec in reader.records() {
            existing.push(rec.map_err(at)?.iter().map(str::to_string).collect());
        }
    }
    for (k, _) in row {
        if !columns.contains(k) {
            columns.push(k.clone());
        }
    }
    let mut w = csv::WriterBuilder::new()
        .delimiter(b'\t')
        .terminator(csv::Terminator::CRLF)
        .from_path(tsv)
        .map_err(at)?;
    w.write_record(&columns).map_err(at)?;
    for r in &existing {
        let mut padded = r.clone();
        padded.resize(columns.len(), String::new());
        w.write_record(&padded).map_err(at)?;
    }
    let cells: Vec<String> = columns
        .iter()
        .map(|c| match row.iter().find(|(k, _)| k == c) {
            Some((_, v)) => tsv_cell(v),
            None => String::new(),
        })
        .collect();
    w.write_record(&cells).map_err(at)?;
    w.flush().at(tsv)
}

/// A value as `results.tsv` holds it: `True` and `False` as the files there are have them, lists and
/// objects as JSON.
fn tsv_cell(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => cell_json(other),
    }
}

/// JSON on one line, a space after `,` and `:`, and ASCII only: what a results table holds.
pub fn cell_json(v: &Value) -> String {
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => {
            let mut out = String::from("\"");
            for c in s.chars() {
                match c {
                    '"' => out.push_str("\\\""),
                    '\\' => out.push_str("\\\\"),
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    c if (c as u32) < 0x20 || (c as u32) > 0x7e => {
                        let mut buf = [0u16; 2];
                        for unit in c.encode_utf16(&mut buf) {
                            out.push_str(&format!("\\u{unit:04x}"));
                        }
                    }
                    c => out.push(c),
                }
            }
            out.push('"');
            out
        }
        Value::Array(items) => format!(
            "[{}]",
            items.iter().map(cell_json).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(m) => format!(
            "{{{}}}",
            m.iter()
                .map(|(k, v)| format!("{}: {}", cell_json(&Value::String(k.clone())), cell_json(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_in_a_cell() {
        assert_eq!(
            cell_json(&serde_json::json!({"a": [1, 2.5, true, null], "b": "é"})),
            "{\"a\": [1, 2.5, true, null], \"b\": \"\\u00e9\"}"
        );
    }
}
