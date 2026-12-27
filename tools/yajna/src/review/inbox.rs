//! What waits: for the human (`yajna review inbox`), and for the agent (`yajna review todo`).

use std::path::PathBuf;
use std::sync::LazyLock;

use regex::Regex;

use crate::git::{git, short};
use crate::review::page::{about_of, all_reviews, parse, target_of, unsettled};
use crate::review::served::version;
use crate::review::verdict::{covered, lacks_overview, overview_of, say_overview};
use crate::sections::said_under;
use crate::site::Folders;
use crate::vault::{date_of, Page, Res, Vault};

/// `- <date> <time> agent:x pre-reviewed at <sha>: …` in a review's Summary.
static PRE_REVIEW_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^- (\S+ \S+) (agent:\S+) pre-reviewed at ([0-9a-f]+): (.*)$").unwrap()
});

/// The last pre-review in a review's Summary: (when, who, at head, what it said).
fn last_pre_review(page: &Page) -> Option<(String, String, String, String)> {
    said_under(&page.body, "Summary")
        .into_iter()
        .rev()
        .find_map(|(_, l)| PRE_REVIEW_RE.captures(l))
        .map(|m| {
            (
                m[1].to_string(),
                m[2].to_string(),
                m[3].to_string(),
                m[4].to_string(),
            )
        })
}

/// Whole days from one `YYYY-MM-DD…` to another.
fn days_between(from: &str, to: &str) -> Option<i32> {
    let a: jiff::civil::Date = from.get(..10)?.parse().ok()?;
    let b: jiff::civil::Date = to.get(..10)?.parse().ok()?;
    Some(a.until(b).ok()?.get_days())
}

/// `yajna review inbox`: what waits for the human, what each item unblocks first: branches
/// to merge, then reviews that sign pages, then reviews only to read; and the pages waiting
/// for a signature that no open review covers.
pub(crate) fn inbox(vault: &Vault, json: bool) -> Res<i32> {
    let data = inbox_data(vault)?;
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&data).map_err(|e| e.to_string())?
        );
        return Ok(0);
    }
    let items = data["reviews"].as_array().cloned().unwrap_or_default();
    let loose = data["pages"].as_array().cloned().unwrap_or_default();
    print_inbox(vault, &items, &loose);
    let decisions = data["decisions"].as_array().cloned().unwrap_or_default();
    if !decisions.is_empty() {
        println!("\nDecisions proposed, waiting for you to accept or reject them");
        for d in &decisions {
            println!(
                "  {}  {}{}",
                d["path"].as_str().unwrap_or(""),
                d["title"].as_str().unwrap_or(""),
                d["project"]
                    .as_str()
                    .map(|p| format!(" ({p})"))
                    .unwrap_or_default()
            );
        }
        let paths: Vec<&str> = decisions
            .iter()
            .filter_map(|d| d["path"].as_str())
            .collect();
        println!("  yajna adr accept {}", paths.join(" "));
        println!("  yajna adr reject <path> \"<why not>\"");
    }
    Ok(0)
}

/// What `review inbox` shows, as JSON: `{reviews: [...], pages: [...]}`, for the CLI and
/// `GET /api/inbox`.
/// A page as the index holds it.
fn page_of(vault: &Vault, e: crate::index::query::Entity) -> Page {
    Page {
        path: vault.root.join(&e.path),
        meta: e.meta.as_object().cloned(),
        body: e.body,
    }
}

pub(crate) fn inbox_data(vault: &Vault) -> Res<serde_json::Value> {
    let mut items = Vec::new();
    let mut covered_ids = std::collections::BTreeSet::new();
    // each checkout's index, opened once for all its reviews (ADR-0052)
    let mut index_of: std::collections::HashMap<PathBuf, Option<crate::index::Index>> =
        Default::default();
    for (root, page) in all_reviews(vault) {
        let status = page.field("status").unwrap_or("");
        if !matches!(status, "open" | "changes_requested") {
            continue;
        }
        let Ok(home) = Vault::open(root.clone()) else {
            continue;
        };
        let (kind, reference) = target_of(&page);
        // what its diff covers: for a phase or a branch, git's answer, so asked once
        let cov = covered(&home, &page);
        // the pending pages approving it signs that [review] sign asks a human for
        let ix = index_of
            .entry(root.clone())
            .or_insert_with(|| crate::index::Index::open(&home, false).ok());
        // as `Vault::find`: by ID, else by the ID a page had before `migrate-ids`
        let find = |id: &str| -> Option<Page> {
            let ix = ix.as_ref()?;
            let (now, _) = ix.path_of(id)?;
            ix.entity(&now).map(|e| page_of(&home, e))
        };
        let signs: Vec<String> = cov
            .iter()
            .filter(|pid| {
                find(pid).is_some_and(|p| {
                    p.field("review") == Some("pending")
                        && crate::conventions::needs_signature(&home.cfg.review, &p)
                })
            })
            .cloned()
            .collect();
        covered_ids.extend(cov);
        let threads = parse(&page.body).0;
        let count = |s: &str| threads.iter().filter(|t| t.state == s).count();
        let head = page.field("head").unwrap_or("").to_string();
        let pre = last_pre_review(&page).map(|(when, who, at, said)| {
            serde_json::json!({
                "when": when, "by": who, "at": at, "said": said,
                "current": head.starts_with(&at),
            })
        });
        let group = if kind == "branch" {
            "merge"
        } else if !signs.is_empty() {
            "sign"
        } else {
            "read"
        };
        let elsewhere = (root.canonicalize().ok() != vault.root.canonicalize().ok())
            .then(|| root.display().to_string());
        let text = crate::vault::read_text(&page.path).unwrap_or_default();
        items.push(serde_json::json!({
            "version": version(&text),
            "id": page.id().unwrap_or(""),
            "title": page.field("title").unwrap_or(""),
            "status": status,
            "group": group,
            "kind": kind,
            "ref": reference,
            "base": short(page.field("base").unwrap_or("")),
            "head": short(&head),
            "created": page.field("created").unwrap_or(""),
            "author": page.field("author").unwrap_or(""),
            "project": page.field("project"),
            "about": about_of(&page),
            "signs": signs,
            "threads": {
                "open": count("open"), "addressed": count("addressed"),
                "outdated": count("outdated"), "resolved": count("resolved"),
                "all": threads.len(),
            },
            "pre_review": pre,
            "overview": !overview_of(&page).is_empty(),
            "approvable": unsettled(&page).is_empty(),
            "in": elsewhere,
        }));
    }
    let rank = |g: &str| ["merge", "sign", "read"].iter().position(|x| *x == g);
    items.sort_by(|a, b| {
        let key = |v: &serde_json::Value| {
            (
                rank(v["group"].as_str().unwrap_or("")),
                v["created"].as_str().unwrap_or("").to_string(),
            )
        };
        key(a).cmp(&key(b))
    });
    // pending pages no open review signs, from the index
    let loose: Vec<serde_json::Value> = crate::index::Index::open(vault, false)?
        .pending()
        .into_iter()
        .map(|e| page_of(vault, e))
        .collect::<Vec<Page>>()
        .iter()
        .filter(|p| p.field("review") == Some("pending"))
        .filter_map(|p| {
            let id = p.id()?;
            (!covered_ids.contains(id)).then(|| {
                serde_json::json!({
                    "id": id,
                    "type": p.field("type").unwrap_or(""),
                    "title": p.field("title").unwrap_or(""),
                    "needed": crate::conventions::needs_signature(&vault.cfg.review, p),
                })
            })
        })
        .collect();
    // decision records an agent proposed: accepted by hand, not by a review
    // each opens in the files view, whose folders are named otherwise than the directories
    let folders = Folders {
        repo: vault.root.clone(),
        roots: crate::serve::roots(vault)
            .unwrap_or_default()
            .into_iter()
            .map(|r| (r.name, r.path))
            .collect(),
    };
    let decisions: Vec<serde_json::Value> = crate::adr::proposed(vault)
        .into_iter()
        .map(|a| serde_json::json!({ "path": a.path, "file": folders.at(&a.path), "number": a.number, "title": a.title, "project": a.project, "date": a.date }))
        .collect();
    Ok(serde_json::json!({ "reviews": items, "pages": loose, "decisions": decisions }))
}

fn print_inbox(vault: &Vault, items: &[serde_json::Value], loose: &[serde_json::Value]) {
    let today = date_of(&vault.now());
    let heading = |g: &str| match g {
        "merge" => "To merge: branches waiting for your approval",
        "sign" => "To approve: a yes approves the pages listed too",
        _ => "To read when you like: nothing waits on these",
    };
    let mut last = "";
    for it in items {
        let g = it["group"].as_str().unwrap_or("");
        if g != last {
            println!("{}{}", if last.is_empty() { "" } else { "\n" }, heading(g));
            last = g;
        }
        let created = it["created"].as_str().unwrap_or("");
        let age = days_between(created, &today)
            .map(|d| format!(", {d}d old"))
            .unwrap_or_default();
        println!(
            "  {}  {}{}{age}",
            it["id"].as_str().unwrap_or(""),
            it["title"].as_str().unwrap_or(""),
            if it["status"] == "changes_requested" {
                " (changes requested)"
            } else {
                ""
            },
        );
        let kind = it["kind"].as_str().unwrap_or("");
        let mut what = if kind == "range" {
            format!(
                "range {}..{}",
                it["base"].as_str().unwrap_or(""),
                it["head"].as_str().unwrap_or("")
            )
        } else {
            format!(
                "{kind} {} {}..{}",
                it["ref"].as_str().unwrap_or(""),
                it["base"].as_str().unwrap_or(""),
                it["head"].as_str().unwrap_or("")
            )
        };
        let about: Vec<&str> = it["about"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .collect();
        if !about.is_empty() {
            what.push_str(&format!("; about {}", about.join(", ")));
        }
        if let Some(r) = it["in"].as_str() {
            what.push_str(&format!("; in {r}"));
        }
        println!("      {what}");
        let signs: Vec<&str> = it["signs"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str())
            .collect();
        if !signs.is_empty() {
            println!("      approves {}", signs.join(", "));
        }
        let t = &it["threads"];
        let unsettled = t["open"].as_u64().unwrap_or(0) + t["addressed"].as_u64().unwrap_or(0);
        println!(
            "      threads: {} open, {} addressed, {} outdated, {} resolved",
            t["open"], t["addressed"], t["outdated"], t["resolved"]
        );
        if it["overview"] == false {
            println!("      no overview: its author has not said what it is");
        }
        match it["pre_review"].as_object() {
            Some(p) => println!(
                "      pre-reviewed by {} at {}{}: {}",
                p["by"].as_str().unwrap_or(""),
                p["at"].as_str().unwrap_or(""),
                if p["current"] == true {
                    ""
                } else {
                    " (the head has moved since)"
                },
                p["said"].as_str().unwrap_or("")
            ),
            None => println!("      not pre-reviewed"),
        }
        if unsettled == 0 {
            println!(
                "      ready: yajna review approve {}",
                it["id"].as_str().unwrap_or("")
            );
        }
    }
    if items.is_empty() {
        eprintln!("no open reviews");
    }
    let ready: Vec<&str> = items
        .iter()
        .filter(|i| i["approvable"] == true && i["group"] != "read")
        .filter_map(|i| i["id"].as_str())
        .collect();
    if ready.len() > 1 {
        println!(
            "\nAll that are ready to approve: yajna review approve {}",
            ready.join(" ")
        );
    }
    let needed: Vec<&serde_json::Value> = loose.iter().filter(|p| p["needed"] == true).collect();
    if !needed.is_empty() {
        println!("\nPages waiting for your approval that no open review covers");
        for p in &needed {
            println!(
                "  {}  {} {}",
                p["id"].as_str().unwrap_or(""),
                p["type"].as_str().unwrap_or(""),
                p["title"].as_str().unwrap_or("")
            );
        }
        let ids: Vec<&str> = needed.iter().filter_map(|p| p["id"].as_str()).collect();
        println!("  yajna approve {}", ids.join(" "));
    }
    let other = loose.len() - needed.len();
    if other > 0 {
        eprintln!(
            "\n{} with `review: pending` that [review] sign no longer asks for; yajna review inbox --json lists them", crate::vault::plural(other, "page")
        );
    }
}

/// The branch this checkout is on, if any.
fn current_branch(vault: &Vault) -> Option<String> {
    git(&vault.root, &["symbolic-ref", "--short", "HEAD"]).ok()
}

/// Notes for `validate --against`: reviews of this branch that are not approved yet.
pub fn unfinished(vault: &Vault) -> Vec<String> {
    let Some(branch) = current_branch(vault) else {
        return Vec::new();
    };
    all_reviews(vault)
        .into_iter()
        .filter(|(_, p)| target_of(p) == ("branch".to_string(), branch.clone()))
        .filter(|(_, p)| matches!(p.field("status"), Some("open" | "changes_requested")))
        .map(|(_, p)| {
            format!(
                "{} reviews {branch} and is {} with {} unsettled",
                p.id().unwrap_or(""),
                p.field("status").unwrap_or(""),
                crate::vault::plural(unsettled(&p).len(), "thread")
            )
        })
        .collect()
}

pub(crate) fn todo(vault: &Vault, json: bool) -> Res<i32> {
    let branch = current_branch(vault);
    let here = vault.root.canonicalize().ok();
    let mut owed = Vec::new();
    let mut silent = Vec::new();
    for (root, page) in all_reviews(vault) {
        if matches!(page.field("status"), Some("merged" | "closed" | "approved")) {
            continue;
        }
        let (kind, reference) = target_of(&page);
        let mine = if kind == "branch" {
            branch.as_deref() == Some(reference.as_str())
        } else {
            root.canonicalize().ok() == here
        };
        if !mine {
            continue;
        }
        // the author's own: what it is has to be said before anybody reads it
        if page.field("author") == Some(&vault.default_author()) && lacks_overview(&page) {
            silent.push(page.id().unwrap_or("").to_string());
        }
        for t in parse(&page.body).0 {
            if !matches!(t.state.as_str(), "open" | "outdated") {
                continue;
            }
            let since = t
                .replies
                .first()
                .map(|r| r.when.clone())
                .unwrap_or_default();
            let last = t
                .replies
                .last()
                .map(|r| format!("{} {}: {}", r.when, r.author, r.text))
                .unwrap_or_default();
            owed.push((
                since,
                page.id().unwrap_or("").to_string(),
                t.n,
                t.state,
                t.raw_anchor,
                last,
            ));
        }
    }
    owed.sort();
    let rows = owed.into_iter().map(|(since, id, n, state, anchor, last)| {
        let line = format!("{id} T{n} ({state}) {anchor}\n    {last}");
        let row = serde_json::json!({
            "review": id, "n": n, "state": state, "anchor": anchor, "since": since, "last": last,
        });
        (row, line)
    });
    let silent = silent.into_iter().map(|id| {
        let line = format!("{id} has no overview\n    {}", say_overview(&id));
        let row = serde_json::json!({ "review": id, "state": "no overview" });
        (row, line)
    });
    crate::out::list(json, silent.chain(rows).collect(), "no open threads");
    Ok(0)
}
