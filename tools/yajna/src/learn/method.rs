//! How to teach: fragments of markdown embedded in the binary, composed for a stage. A notebook changes
//! one with a file of the same name in `notes/lessons/method/`, takes it out with an empty one, and
//! adds one with a name of its own, which every stage then has.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use regex::Regex;

use super::stage::Stage;
use crate::vault::{read_text, rel, Res, Skills, Vault};

/// The fragments of each stage, besides those of every stage.
const STAGES: &[(Stage, &[&str])] = &[
    (Stage::Probing, &["10-probe", "40-questions"]),
    (Stage::Planning, &["20-plan"]),
    (Stage::Teaching, &["30-teach", "40-questions", "50-code"]),
    (Stage::Tangent, &["35-tangent", "50-code"]),
];
const EVERY: &[&str] = &["00-base"];

/// The stages with a method of their own, by name.
pub(crate) fn stages() -> Vec<&'static str> {
    STAGES.iter().map(|(s, _)| s.name()).collect()
}

pub(crate) struct Fragment {
    /// `10-probe`; the order of a method is that of its fragments' names
    pub name: String,
    pub text: String,
    /// the notebook's file, when it is not the binary's own
    pub file: Option<String>,
}

/// The method of a stage, by its name, or every fragment there is.
pub(crate) fn method(vault: &Vault, stage: Option<&str>) -> Res<Vec<Fragment>> {
    let mut out: BTreeMap<String, Fragment> = BTreeMap::new();
    let mut other = Vec::new();
    let of = stage.map(|s| STAGES.iter().find(|(x, _)| x.name() == s));
    for path in Skills::iter() {
        let Some(name) = path
            .strip_prefix("learn/method/")
            .and_then(|n| n.strip_suffix(".md"))
        else {
            continue;
        };
        let here = match of {
            None => true,
            Some(own) => {
                let own = own.map_or(&[][..], |(_, names)| names);
                EVERY.iter().chain(own).any(|n| *n == name)
            }
        };
        if !here {
            other.push(name.to_string());
            continue;
        }
        let bytes = Skills::get(&path).ok_or("the method is not in this binary")?;
        let fragment = Fragment {
            name: name.to_string(),
            text: String::from_utf8_lossy(&bytes.data).replace("\r\n", "\n"),
            file: None,
        };
        out.insert(name.to_string(), fragment);
    }
    let own = std::fs::read_dir(vault.notes.join("lessons/method"));
    for path in own.into_iter().flatten().flatten().map(|e| e.path()) {
        let name = path.file_stem().map(|n| n.to_string_lossy().to_string());
        let Some(name) = name.filter(|_| path.extension().is_some_and(|x| x == "md")) else {
            continue;
        };
        if other.contains(&name) {
            continue;
        }
        let text = read_text(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        if text.trim().is_empty() {
            out.remove(&name);
            continue;
        }
        let file = Some(rel(&path, &vault.root).to_string());
        out.insert(name.clone(), Fragment { name, text, file });
    }
    Ok(out.into_values().collect())
}

/// Text that names commands as the teacher types them: this binary by its path, since a session's
/// `yajna` may be another version, and this lesson by its ID.
pub(crate) fn named(text: &str, exe: &str, id: &str) -> String {
    static TYPED_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?m)(^|`|\()yajna ").unwrap());
    let text = TYPED_RE.replace_all(text, |m: &regex::Captures| format!("{}{exe} ", &m[1]));
    text.replace("LSN-…", id)
}
