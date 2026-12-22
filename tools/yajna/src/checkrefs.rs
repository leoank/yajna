//! `yajna checkrefs`: are the references real? Each cited bibtex entry with a DOI is
//! resolved at doi.org and its title and year compared with what the entry says; one
//! without a DOI is searched for on Crossref by its title, so an invented or garbled title
//! shows as a low match instead of passing. Ported from g2a's `checkrefs` (manthan).
//!
//! Targets are pages or directories of pages (every key they cite, in the bibliographies
//! the page's citations resolve in, as `yajna validate` reads them), or a `.bib` file,
//! checked whole; none means every page of the notebook. A web page or a repository cited
//! by URL with no DOI and no Crossref match is skipped, not failed.
//!
//! The requests carry a generic user agent; `--mailto` adds an address for Crossref's
//! polite pool, which it asks heavy users for. `YAJNA_DOI_URL` and `YAJNA_CROSSREF_URL`
//! point them elsewhere (the tests' stub).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::{json, Value};

use crate::refs;
use crate::vault::{rel, without_code, Res, Vault};

pub const THRESHOLD: f64 = 0.75;
/// Entry types cited by URL: nothing to resolve when they have no DOI.
const WEB_TYPES: &[&str] = &["misc", "online", "electronic", "software", "www"];

pub struct Options<'a> {
    pub targets: &'a [PathBuf],
    pub threshold: f64,
    pub update: bool,
    pub json: bool,
    pub mailto: Option<&'a str>,
}

/// Letters and digits lowercased, every other run of characters one space.
fn norm(s: &str) -> Vec<char> {
    let mapped: String = s
        .chars()
        .map(|c| {
            if c.is_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                ' '
            }
        })
        .collect();
    mapped
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .collect()
}

/// How alike two titles are, 0 to 1: twice the longest common subsequence of their
/// normalized characters over their total length. The threshold of 0.75 was set with a measure
/// close to it, the longest matching blocks.
pub fn similarity(a: &str, b: &str) -> f64 {
    let (a, b) = (norm(a), norm(b));
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let mut prev = vec![0usize; b.len() + 1];
    for x in &a {
        let mut cur = vec![0usize; b.len() + 1];
        for (j, y) in b.iter().enumerate() {
            cur[j + 1] = if x == y {
                prev[j] + 1
            } else {
                prev[j + 1].max(cur[j])
            };
        }
        prev = cur;
    }
    2.0 * prev[b.len()] as f64 / (a.len() + b.len()) as f64
}

struct Client {
    agent: ureq::Agent,
    ua: String,
    doi: String,
    crossref: String,
    mailto: Option<String>,
}

impl Client {
    fn new(mailto: Option<&str>) -> Self {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(30)))
            .build()
            .into();
        let mut ua = format!(
            "yajna-checkrefs/{} (https://github.com/leoank/yajna)",
            env!("CARGO_PKG_VERSION")
        );
        if let Some(m) = mailto {
            ua = format!("{ua} mailto:{m}");
        }
        let base = |k: &str, d: &str| {
            std::env::var(k)
                .ok()
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| d.to_string())
        };
        Client {
            agent,
            ua,
            doi: base("YAJNA_DOI_URL", "https://doi.org"),
            crossref: base("YAJNA_CROSSREF_URL", "https://api.crossref.org"),
            mailto: mailto.map(str::to_string),
        }
    }

    fn get(&self, url: &str, accept: &str) -> Result<String, String> {
        let mut resp = self
            .agent
            .get(url)
            .header("User-Agent", &self.ua)
            .header("Accept", accept)
            .call()
            .map_err(|e| e.to_string())?;
        let status = resp.status().as_u16();
        if status != 200 {
            return Err(format!("HTTP {status}"));
        }
        resp.body_mut().read_to_string().map_err(|e| e.to_string())
    }

    /// The DOI's metadata as CSL JSON, and its bibtex.
    fn doi(&self, doi: &str) -> Result<(Value, String), String> {
        let url = format!("{}/{}", self.doi, doi.trim());
        let csl = self.get(&url, "application/vnd.citationstyles.csl+json")?;
        let csl: Value = serde_json::from_str(&csl).map_err(|e| format!("not CSL JSON: {e}"))?;
        let bib = self.get(&url, "application/x-bibtex")?;
        Ok((csl, bib.trim().to_string()))
    }

    /// Crossref's three best matches for a title.
    fn search(&self, title: &str) -> Result<Vec<Value>, String> {
        let mut url = format!(
            "{}/works?rows=3&query.bibliographic={}",
            self.crossref,
            encode(title)
        );
        if let Some(m) = &self.mailto {
            url.push_str(&format!("&mailto={}", encode(m)));
        }
        let body: Value = serde_json::from_str(&self.get(&url, "application/json")?)
            .map_err(|e| e.to_string())?;
        Ok(body["message"]["items"]
            .as_array()
            .cloned()
            .unwrap_or_default())
    }
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn csl_title(m: &Value) -> String {
    match &m["title"] {
        Value::Array(a) => a.first().and_then(Value::as_str).unwrap_or("").to_string(),
        Value::String(s) => s.clone(),
        _ => String::new(),
    }
}

fn csl_container(m: &Value) -> String {
    match &m["container-title"] {
        Value::Array(a) => a.first().and_then(Value::as_str).unwrap_or("").to_string(),
        Value::String(s) if !s.is_empty() => s.clone(),
        _ => m["publisher"].as_str().unwrap_or("").to_string(),
    }
}

fn csl_year(m: &Value) -> Option<i64> {
    ["issued", "published", "published-online", "published-print"]
        .iter()
        .find_map(|f| m[f]["date-parts"][0][0].as_i64())
}

/// One entry checked: what it claims, what was found, and the verdict.
fn check(fields: &BTreeMap<String, String>, client: &Client, threshold: f64) -> Value {
    let get = |k: &str| fields.get(k).cloned().unwrap_or_default();
    let (key, title, year, doi) = (get("key"), get("title"), get("year"), get("doi"));
    let web = WEB_TYPES.contains(&get("type").as_str())
        && (fields.contains_key("url") || fields.contains_key("howpublished"));
    let mut row = json!({ "key": key, "doi": doi, "claimed_title": title, "claimed_year": year });
    let found = if !doi.is_empty() {
        client.doi(&doi).map(|(m, bib)| {
            row["bibtex"] = bib.into();
            (m, "resolved")
        })
    } else if title.is_empty() {
        Err("no DOI and no title".to_string())
    } else {
        client.search(&title).map(|items| {
            let best = items.into_iter().max_by(|a, b| {
                similarity(&title, &csl_title(a)).total_cmp(&similarity(&title, &csl_title(b)))
            });
            match best {
                Some(b) => {
                    row["doi"] = b["DOI"].clone();
                    (b, "searched")
                }
                None => (Value::Null, "no match"),
            }
        })
    };
    let (meta, how) = match found {
        Ok(f) => f,
        Err(e) => {
            row["status"] = e.into();
            row["verdict"] = "fail".into();
            return row;
        }
    };
    let found_title = csl_title(&meta);
    let score = (similarity(&title, &found_title) * 1000.0).round() / 1000.0;
    row["found_title"] = found_title.into();
    row["found_year"] = csl_year(&meta).into();
    row["container"] = csl_container(&meta).into();
    row["title_match"] = score.into();
    if let (Ok(y), Some(f)) = (year.parse::<i64>(), csl_year(&meta)) {
        row["year_delta"] = (y - f).abs().into();
    }
    // no DOI, and Crossref's best is another paper: nothing found at all
    let unmatched = how != "resolved" && (how == "no match" || score < threshold);
    if unmatched {
        row["doi"] = "".into();
        row["status"] = "no DOI, no Crossref match".into();
        row["verdict"] = if web { "skip" } else { "fail" }.into();
    } else {
        row["status"] = how.into();
        row["verdict"] = if score < threshold { "fail" } else { "ok" }.into();
    }
    row
}

/// The bibtex doi.org gave, with the entry's own key in place of doi.org's, so citations of
/// it still resolve.
pub fn with_key(bibtex: &str, key: &str) -> String {
    match (bibtex.find('{'), bibtex.find(',')) {
        (Some(open), Some(comma)) if open < comma => {
            format!("{}{{{key}{}", &bibtex[..open], &bibtex[comma..])
        }
        _ => bibtex.to_string(),
    }
}

/// The keys to check and where each resolves: every key cited by the pages under `targets`
/// (the notebook when none), each in the first bibliography of its page that has it.
fn cited(vault: &Vault, targets: &[PathBuf]) -> Res<(BTreeMap<String, Option<PathBuf>>, usize)> {
    let pages = vault.pages()?;
    let under = |p: &Path| {
        targets.is_empty()
            || targets.iter().any(|t| {
                let t = t.canonicalize().unwrap_or_else(|_| t.clone());
                p.canonicalize().map(|p| p.starts_with(&t)).unwrap_or(false)
            })
    };
    let mut keys: BTreeMap<String, Option<PathBuf>> = BTreeMap::new();
    let mut n = 0;
    for page in pages.iter().filter(|p| under(&p.path)) {
        n += 1;
        let bibs = refs::page_bibliographies(vault, page);
        for key in refs::citations(&without_code(&page.body)) {
            let at = bibs
                .iter()
                .find(|b| refs::keys_in(b).contains(&key))
                .cloned();
            let slot = keys.entry(key).or_insert(None);
            if slot.is_none() {
                *slot = at;
            }
        }
    }
    Ok((keys, n))
}

pub fn cmd_checkrefs(vault: &Vault, o: &Options) -> Res<i32> {
    // a relative path from here, else from the notebook's root (`--root`)
    let targets: Vec<PathBuf> = o
        .targets
        .iter()
        .map(|t| {
            if t.is_relative() && !t.exists() && vault.root.join(t).exists() {
                vault.root.join(t)
            } else if let (false, Ok(page)) = (t.exists(), vault.find(&t.to_string_lossy())) {
                page.path
            } else {
                t.clone()
            }
        })
        .collect();
    let o = &Options {
        targets: &targets,
        ..*o
    };
    let whole: Option<&PathBuf> = match o.targets {
        [t] if t.extension().is_some_and(|e| e == "bib") => Some(t),
        _ => None,
    };
    if o.update && whole.is_none() {
        return Err(crate::out::usage(
            "--update rewrites a bibtex file: give it one as the target",
        ));
    }
    for t in o.targets {
        if !t.exists() {
            return Err(format!("{}: no such file or directory", t.display()));
        }
    }
    // (key, the .bib it is in) for every entry to check
    let mut todo: Vec<(String, Option<PathBuf>)> = Vec::new();
    match whole {
        Some(bib) => {
            let text = fs::read_to_string(bib).map_err(|e| format!("{}: {e}", bib.display()))?;
            todo.extend(
                refs::keys_in(bib)
                    .into_iter()
                    .filter(|k| refs::entry_in(&text, k).is_some())
                    .map(|k| (k, Some(bib.clone()))),
            );
            if !o.json {
                println!("{} entries in {}\n", todo.len(), bib.display());
            }
        }
        None => {
            let (keys, pages) = cited(vault, o.targets)?;
            if keys.is_empty() {
                eprintln!("no citations in {}", crate::vault::plural(pages, "page"));
                if o.json {
                    crate::out::json(&serde_json::json!([]));
                }
                return Ok(0);
            }
            if !o.json {
                println!(
                    "{} cited by {}\n",
                    crate::vault::plural(keys.len(), "key"),
                    crate::vault::plural(pages, "page")
                );
            }
            todo.extend(keys);
        }
    }

    let client = Client::new(o.mailto);
    let (mut rows, mut failed, mut skipped) = (Vec::new(), 0, 0);
    let mut texts: BTreeMap<PathBuf, String> = BTreeMap::new();
    for (i, (key, bib)) in todo.iter().enumerate() {
        let Some(bib) = bib else {
            failed += 1;
            let row =
                json!({ "key": key, "status": "cited but in no bibliography", "verdict": "fail" });
            if !o.json {
                println!("FAIL {key}\n       cited but in no bibliography");
            }
            rows.push(row);
            continue;
        };
        let text = texts
            .entry(bib.clone())
            .or_insert_with(|| fs::read_to_string(bib).unwrap_or_default());
        let Some(fields) = refs::entry_in(text, key) else {
            continue;
        };
        if i > 0 {
            // polite to doi.org and Crossref
            std::thread::sleep(Duration::from_millis(300));
        }
        let mut row = check(&fields, &client, o.threshold);
        row["bib"] = rel(bib, &vault.root).to_string().into();
        let verdict = row["verdict"].as_str().unwrap_or("fail").to_string();
        failed += (verdict == "fail") as usize;
        skipped += (verdict == "skip") as usize;
        if !o.json {
            let mark = match verdict.as_str() {
                "ok" => "ok  ",
                "skip" => "skip",
                _ => "FAIL",
            };
            println!("{mark} {key}");
            let status = row["status"].as_str().unwrap_or("");
            if status != "resolved" && status != "searched" {
                println!(
                    "       {status} (doi={})",
                    row["doi"]
                        .as_str()
                        .filter(|d| !d.is_empty())
                        .unwrap_or("none")
                );
            } else {
                println!(
                    "       doi={} {} ({}) match={}",
                    row["doi"].as_str().unwrap_or(""),
                    row["container"].as_str().unwrap_or(""),
                    row["found_year"],
                    row["title_match"]
                );
                if verdict == "fail" {
                    println!(
                        "       claimed: {:?}",
                        row["claimed_title"].as_str().unwrap_or("")
                    );
                    println!(
                        "       found:   {:?}",
                        row["found_title"].as_str().unwrap_or("")
                    );
                } else if row["year_delta"].as_i64().unwrap_or(0) > 0 {
                    println!(
                        "       note: the entry says {}, the DOI {}",
                        row["claimed_year"].as_str().unwrap_or(""),
                        row["found_year"]
                    );
                }
            }
        }
        rows.push(row);
    }

    if o.update {
        let bib = whole.expect("checked above");
        let mut text = fs::read_to_string(bib).map_err(|e| format!("{}: {e}", bib.display()))?;
        let mut n = 0;
        let mut seen = BTreeSet::new();
        for row in &rows {
            let (Some(key), Some(new)) = (row["key"].as_str(), row["bibtex"].as_str()) else {
                continue;
            };
            if row["verdict"] != "ok" || !seen.insert(key.to_string()) {
                continue;
            }
            if let Some(old) = refs::raw_entry(&text, key).map(str::to_string) {
                text = text.replacen(&old, &with_key(new, key), 1);
                n += 1;
            }
        }
        fs::write(bib, text).map_err(|e| format!("{}: {e}", bib.display()))?;
        if !o.json {
            println!(
                "\nrewrote {} of {} from their DOI, keys kept",
                crate::vault::plural(n, "entry|entries"),
                bib.display()
            );
        }
    }

    if o.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&rows).unwrap_or_default()
        );
    } else {
        let checked = rows.len() - skipped;
        let tail = if skipped > 0 {
            format!(", {skipped} skipped (cited by URL, no DOI)")
        } else {
            String::new()
        };
        println!(
            "\n{}/{checked} references check out{tail}",
            checked - failed
        );
    }
    Ok(if failed > 0 { 1 } else { 0 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn titles_compare_by_their_letters() {
        assert_eq!(similarity("Cloning on a Chip", "cloning on a chip."), 1.0);
        assert!(similarity("Cloning on a {Chip}", "Cloning-on-a-chip") > 0.9);
        assert!(
            similarity(
                "Cloning on a Chip",
                "Deep residual learning for image recognition"
            ) < THRESHOLD
        );
    }

    #[test]
    fn an_updated_entry_keeps_its_key() {
        let fetched =
            "@article{Shih_2015, title={Cloning on a Chip}, DOI={10.1021/acs.analchem.5b01905}}";
        assert_eq!(
            with_key(fetched, "shih2015cloning"),
            "@article{shih2015cloning, title={Cloning on a Chip}, DOI={10.1021/acs.analchem.5b01905}}"
        );
    }
}
