//! `yajna result`: a `===RESULT===` line of a run's output becomes a RUN page and a row of its
//! experiment's `results.tsv`.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::vault::{date_of, iso_minutes, rel, Res, Vault};

pub const RESULT_MARK: &str = "===RESULT===";

// --- result --------------------------------------------------------------------------

#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_result(
    vault: &Vault,
    experiment: &str,
    file: Option<&Path>,
    kind: &str,
    author: Option<&str>,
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
        Some(f) => fs::read_to_string(f).map_err(|e| format!("{}: {e}", f.display()))?,
        None => {
            let mut buf = String::new();
            std::io::stdin()
                .read_to_string(&mut buf)
                .map_err(|e| e.to_string())?;
            buf
        }
    };
    crate::vault::check_enum("run", "kind", kind, "--kind")?;
    let Some(line) = source.lines().rfind(|l| l.starts_with(RESULT_MARK)) else {
        return Err(format!("no line starting with {RESULT_MARK} in input"));
    };
    let result: Value = serde_json::from_str(line[RESULT_MARK.len()..].trim())
        .map_err(|e| format!("bad JSON after {RESULT_MARK}: {e}"))?;
    let Value::Object(result) = result else {
        return Err("the result line must be a JSON object".to_string());
    };

    let experiment_id = vault.canonical_id(experiment);
    let experiment = experiment_id.as_str();
    let exp = vault.find(experiment)?;
    let project = exp.field("project").map(str::to_string);
    let ident = vault.allocate("RUN")?;
    let now = vault.now();
    let finished = iso_minutes(&now);
    let mut meta: Vec<(&str, Value)> = vec![
        ("id", Value::String(ident.clone())),
        ("type", "run".into()),
        ("schema_version", 1.into()),
        ("kind", kind.into()),
        (
            "project",
            project.clone().map(Value::String).unwrap_or(Value::Null),
        ),
        ("experiment", experiment.into()),
        ("status", "done".into()),
        ("created", Value::String(date_of(&now))),
        ("finished", Value::String(finished.clone())),
        (
            "author",
            author
                .map(str::to_string)
                .unwrap_or_else(|| vault.default_author())
                .into(),
        ),
    ];
    if let Some(commit) = crate::run::record::head(&vault.root) {
        meta.push(("commit", Value::String(commit)));
    }
    if let Some(host) = crate::run::record::host() {
        meta.push(("host", Value::String(host)));
    }
    if let Some(script) = script {
        if !vault.root.join(script).is_file() {
            return Err(format!("script {script} does not exist"));
        }
        meta.push(("script", Value::String(script.to_string())));
    }
    // what it showed, its line in the experiment's runs (ADR-0056)
    let shown: Vec<String> = result
        .iter()
        .map(|(k, v)| match v {
            Value::String(s) => format!("{k} {s}"),
            other => format!("{k} {other}"),
        })
        .collect();
    meta.push(("found", Value::String(shown.join(", "))));
    let rows: Vec<String> = result
        .iter()
        .map(|(k, v)| {
            format!(
                "| {k} | {} |",
                match v {
                    Value::String(s) => s.clone(),
                    other => py_json(other),
                }
            )
        })
        .collect();
    let mut body = format!(
        "\n## Result\n\n| Key | Value |\n|-----|-------|\n{}\n",
        rows.join("\n")
    );
    if let Some(note) = note {
        body.push_str(&format!("\n## Notes\n\n{note}\n"));
    }
    let Some(project) = project else {
        return Err(format!("{experiment}: no project in frontmatter"));
    };
    let path = vault
        .project_dir(&project)?
        .join("runs")
        .join(format!("{ident}.md"));
    vault.write_page(&path, &meta, &body)?;
    if !env.is_empty() || !outputs.is_empty() {
        let xet = crate::run::record::store(vault, outputs_given, &outputs)?;
        let text = crate::vault::read_text(&path).map_err(|e| e.to_string())?;
        let text = crate::frontmatter::edit_frontmatter(&text, |fm| {
            crate::run::record::put_fields(fm, None, &env, &outputs, &xet)
        });
        fs::write(&path, text).map_err(|e| e.to_string())?;
    }

    let tsv = exp
        .path
        .parent()
        .unwrap()
        .join(experiment)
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
    println!("{}\n{}", rel(&path, &vault.root), rel(&tsv, &vault.root));
    Ok(0)
}

/// Append a row, adding columns as new keys appear, the way Python's csv module writes it.
pub(crate) fn append_tsv(tsv: &Path, row: &[(String, Value)]) -> Res<()> {
    if let Some(parent) = tsv.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let mut columns: Vec<String> = Vec::new();
    let mut existing: Vec<Vec<String>> = Vec::new();
    if tsv.is_file() {
        let mut reader = csv::ReaderBuilder::new()
            .delimiter(b'\t')
            .flexible(true)
            .from_path(tsv)
            .map_err(|e| e.to_string())?;
        columns = reader
            .headers()
            .map_err(|e| e.to_string())?
            .iter()
            .map(str::to_string)
            .collect();
        for rec in reader.records() {
            existing.push(
                rec.map_err(|e| e.to_string())?
                    .iter()
                    .map(str::to_string)
                    .collect(),
            );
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
        .map_err(|e| e.to_string())?;
    w.write_record(&columns).map_err(|e| e.to_string())?;
    for r in &existing {
        let mut padded = r.clone();
        padded.resize(columns.len(), String::new());
        w.write_record(&padded).map_err(|e| e.to_string())?;
    }
    let cells: Vec<String> = columns
        .iter()
        .map(|c| match row.iter().find(|(k, _)| k == c) {
            Some((_, v)) => tsv_cell(v),
            None => String::new(),
        })
        .collect();
    w.write_record(&cells).map_err(|e| e.to_string())?;
    w.flush().map_err(|e| e.to_string())
}

/// A value as Python's csv module writes `str(value)`, with lists and dicts as JSON.
fn tsv_cell(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::Bool(true) => "True".into(),
        Value::Bool(false) => "False".into(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        other => py_json(other),
    }
}

/// `json.dumps(value)` with Python's default separators and ASCII escaping.
pub fn py_json(v: &Value) -> String {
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
            items.iter().map(py_json).collect::<Vec<_>>().join(", ")
        ),
        Value::Object(m) => format!(
            "{{{}}}",
            m.iter()
                .map(|(k, v)| format!("{}: {}", py_json(&Value::String(k.clone())), py_json(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_json() {
        assert_eq!(
            py_json(&serde_json::json!({"a": [1, 2.5, true, null], "b": "é"})),
            "{\"a\": [1, 2.5, true, null], \"b\": \"\\u00e9\"}"
        );
    }
}
