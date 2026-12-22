//! `yajna sync` (architecture 5.8, ADR-0011): pages marked
//! `sync: {provider: gdoc, mode: publish}` become Google Docs that are updated in place, and
//! the comments people leave there come back into the page under `## Review`. Ticking a
//! review item resolves its comment in the doc. `import` waits until publishing is routine.
//!
//! `mirror` pages publish the same way and their edits come back (architecture 5.8): a
//! mirror page is published only when it is committed, and the doc records that commit,
//! its revision after the upload and a hash of that revision's export in `appProperties`.
//! `yajna sync pull` carries what people changed in the doc onto the page as published
//! (`mirror.rs`) and three-way merges it with the page as it is now, leaving conflicts as
//! markers and nothing committed. `yajna sync` refuses to overwrite a doc with edits not
//! yet pulled.
//!
//! Docs mirror the notebook's folders under one root folder in Drive (ADR-0024): a page's
//! directory relative to the vault, or to the repo for a `[docs]` directory. Pages that
//! cite papers are rendered by pandoc's citeproc against the notebook's bibliography and
//! the page's own `bibliography`; pandoc is needed only for those.
//!
//! Credentials: `yajna sync login --client <client_secret.json>` runs the desktop OAuth
//! flow once and stores a refresh token at `$YAJNA_GDOC_CREDENTIALS` or
//! `~/.config/yajna/gdoc.json` (never in the repo). `YAJNA_GDOC_TOKEN` supplies an access
//! token directly and `YAJNA_GDOC_API` another endpoint; tests use both.

pub(crate) mod drive;
pub(crate) mod oauth;
pub(crate) mod render;

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::process::Command;
use std::sync::LazyLock;

use regex::Regex;
use serde_json::{json, Value};

use crate::frontmatter::edit_frontmatter;
use crate::git::git;
use crate::sync::drive::{drive_path, shown, Api, Folders, DOC_MIME};
use crate::sync::oauth::urlencode;
use crate::sync::render::{cites, find_section, hash, render, without_review};
use crate::vault::{rel, split_frontmatter, without_code, At, Page, Res, Vault};
use crate::{mirror, refs};

pub(crate) const REVIEW: &str = "## Review";

static REVIEW_ITEM_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^- \[( |x|X)\] .*<!-- gdoc:(\S+) -->\s*$").unwrap());

// --- pages --------------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct SyncField {
    pub provider: String,
    pub mode: String,
    pub doc_id: Option<String>,
}

pub fn sync_field(page: &Page) -> Option<SyncField> {
    let v = page.meta.as_ref()?.get("sync")?;
    Some(SyncField {
        provider: v.get("provider")?.as_str()?.to_string(),
        mode: v
            .get("mode")
            .and_then(|m| m.as_str())
            .unwrap_or("publish")
            .to_string(),
        doc_id: v.get("doc_id").and_then(|d| d.as_str()).map(str::to_string),
    })
}

pub fn doc_url(doc_id: &str) -> String {
    format!("https://docs.google.com/document/d/{doc_id}/edit")
}

/// Write `sync: {provider: gdoc, mode: <mode>, doc_id: <id>}` as one flow-mapping line.
fn set_doc_id(text: &str, mode: &str, doc_id: &str) -> String {
    edit_frontmatter(text, |lines| {
        let line = format!("sync: {{provider: gdoc, mode: {mode}, doc_id: {doc_id}}}");
        match lines.iter().position(|l| l.starts_with("sync:")) {
            Some(i) => {
                let mut j = i + 1;
                while j < lines.len() && lines[j].starts_with([' ', '\t']) {
                    j += 1;
                }
                lines.splice(i..j, [line]);
            }
            None => lines.push(line),
        }
    })
}

fn one_line(s: &str) -> String {
    crate::import::literal(&s.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Merge the doc's comments into the page's `## Review` section. Returns the new text, the
/// comment IDs ticked in the repo but still open in the doc, and how many items are new.
fn merge_review(text: &str, comments: &[Value]) -> (String, Vec<String>, usize) {
    let (fm, body) = match text
        .strip_prefix("---\n")
        .and_then(|r| r.find("\n---\n").map(|i| i + 4 + 5))
    {
        Some(end) => (&text[..end], &text[end..]),
        None => ("", text),
    };
    // what the repo already has: ticks, and items whose comment is gone from the doc
    let mut ticked = BTreeSet::new();
    let mut known = BTreeSet::new();
    let mut kept: Vec<(String, Vec<String>)> = Vec::new();
    let mut section_rest = String::from(
        "Comments from the Google Doc, pulled by `yajna sync`. Tick a box to resolve the comment there.\n",
    );
    if let Some((s, e)) = find_section(body) {
        let section = &body[s..e];
        let mut current: Option<(String, Vec<String>)> = None;
        let mut intro = String::new();
        for line in section.lines().skip(1) {
            if let Some(m) = REVIEW_ITEM_RE.captures(line) {
                if let Some(c) = current.take() {
                    kept.push(c);
                }
                if m[1].eq_ignore_ascii_case("x") {
                    ticked.insert(m[2].to_string());
                }
                known.insert(m[2].to_string());
                current = Some((line.to_string(), Vec::new()));
            } else if let Some(c) = current.as_mut() {
                if !line.trim().is_empty() {
                    c.1.push(line.to_string());
                }
            } else if !line.trim().is_empty() {
                intro.push_str(line);
                intro.push('\n');
            }
        }
        if let Some(c) = current {
            kept.push(c);
        }
        if !intro.is_empty() {
            section_rest = intro;
        }
    }
    let in_doc: BTreeMap<String, &Value> = comments
        .iter()
        .filter(|c| !c["deleted"].as_bool().unwrap_or(false))
        .filter_map(|c| c["id"].as_str().map(|id| (id.to_string(), c)))
        .collect();
    let mut to_resolve = Vec::new();
    let mut fresh = 0;
    let mut items: Vec<String> = Vec::new();
    // comments still in the doc, rendered from the doc, ticks kept
    let mut ordered: Vec<&Value> = in_doc.values().copied().collect();
    ordered.sort_by(|a, b| a["createdTime"].as_str().cmp(&b["createdTime"].as_str()));
    for c in ordered {
        let id = c["id"].as_str().unwrap_or("");
        let resolved = c["resolved"].as_bool().unwrap_or(false);
        let tick = ticked.contains(id);
        if tick && !resolved {
            to_resolve.push(id.to_string());
        }
        if !known.contains(id) {
            fresh += 1;
        }
        let who = one_line(c["author"]["displayName"].as_str().unwrap_or("someone"));
        let when = c["createdTime"]
            .as_str()
            .unwrap_or("")
            .get(..10)
            .unwrap_or("");
        let quoted = c["quotedFileContent"]["value"].as_str().unwrap_or("");
        let on = if quoted.is_empty() {
            String::new()
        } else {
            format!(" on \"{}\"", one_line(quoted))
        };
        let mut item = format!(
            "- [{}] {who}, {when}{on}: {} <!-- gdoc:{id} -->\n",
            if resolved || tick { "x" } else { " " },
            one_line(c["content"].as_str().unwrap_or(""))
        );
        for r in c["replies"].as_array().into_iter().flatten() {
            if r["deleted"].as_bool().unwrap_or(false)
                || r["content"].as_str().unwrap_or("").is_empty()
            {
                continue;
            }
            item.push_str(&format!(
                "  - {}, {}: {}\n",
                one_line(r["author"]["displayName"].as_str().unwrap_or("someone")),
                r["createdTime"]
                    .as_str()
                    .unwrap_or("")
                    .get(..10)
                    .unwrap_or(""),
                one_line(r["content"].as_str().unwrap_or(""))
            ));
        }
        items.push(item);
    }
    // items whose comment was deleted in the doc stay as they were: the notebook never forgets
    for (line, rest) in kept {
        let id = REVIEW_ITEM_RE
            .captures(&line)
            .map(|m| m[2].to_string())
            .unwrap_or_default();
        if !in_doc.contains_key(&id) {
            let mut item = format!("{line}\n");
            for r in rest {
                item.push_str(&format!("{r}\n"));
            }
            items.push(item);
        }
    }
    if items.is_empty() && find_section(body).is_none() {
        return (text.to_string(), to_resolve, 0);
    }
    let section = format!("{REVIEW}\n{section_rest}\n{}", items.concat());
    let new_body = match find_section(body) {
        Some((s, e)) => {
            let tail = &body[e..];
            let sep = if tail.is_empty() { "" } else { "\n" };
            format!("{}{section}{sep}{tail}", &body[..s])
        }
        None => format!(
            "{}\n{section}",
            body.trim_end_matches('\n').to_string() + "\n"
        ),
    };
    (format!("{fm}{new_body}"), to_resolve, fresh)
}

// --- the command --------------------------------------------------------------------------

/// Whether a page still has the conflict markers a pull left.
pub fn has_markers(body: &str) -> bool {
    without_code(body)
        .lines()
        .any(|l| l.starts_with("<<<<<<< ") || l.starts_with(">>>>>>> "))
}

/// The commit a mirror page is published at: HEAD, when what the doc shows of the page
/// (title, status, body without the review section) is committed there.
fn committed(vault: &Vault, page: &Page) -> Res<String> {
    let r = rel(&page.path, &vault.root).to_string();
    let head = git(&vault.root, &["rev-parse", "HEAD"]).map_err(|_| {
        "mirror pages publish only committed text, and this is not a git repository with commits"
            .to_string()
    })?;
    let text = git(&vault.root, &["show", &format!("HEAD:./{r}")])
        .map_err(|_| "it is not committed; mirror pages publish only committed text".to_string())?;
    let (meta, body) = split_frontmatter(&text);
    let field = |k: &str| {
        meta.as_ref()
            .and_then(|m| m.get(k))
            .and_then(|v| v.as_str())
            .map(str::to_string)
    };
    if without_review(&body).trim_end() != without_review(&page.body).trim_end()
        || field("title").as_deref() != page.field("title")
        || field("status").as_deref() != page.field("status")
    {
        return Err(
            "it has changes that are not committed; mirror pages publish only committed text"
                .into(),
        );
    }
    Ok(head)
}

pub fn cmd_sync(
    vault: &Vault,
    ids: &[String],
    dry_run: bool,
    no_comments: bool,
    overwrite: bool,
) -> Res<i32> {
    let ids = vault.current_ids(ids)?;
    let pages: Vec<Page> = vault
        .pages()?
        .into_iter()
        .filter(|p| sync_field(p).is_some())
        .filter(|p| ids.is_empty() || p.id().map(|i| ids.iter().any(|x| x == i)).unwrap_or(false))
        .collect();
    if pages.is_empty() {
        eprintln!(
            "no page has `sync: {{provider: gdoc, mode: publish}}`{}",
            if ids.is_empty() {
                ""
            } else {
                " among those named"
            }
        );
        return Ok(0);
    }
    let mut work = Vec::new();
    for p in pages {
        let s = sync_field(&p).unwrap();
        let r = rel(&p.path, &vault.root).to_string();
        if s.provider != "gdoc" {
            crate::out::note(format!(
                "skipped {r}: provider {} is not supported",
                s.provider
            ));
        } else if s.mode != "publish" && s.mode != "mirror" {
            crate::out::note(format!(
                "skipped {r}: mode {} is not built yet (publish and mirror are)",
                s.mode
            ));
        } else if has_markers(&p.body) {
            crate::out::note(format!(
                "skipped {r}: it has conflict markers from `yajna sync pull`; resolve them and commit"
            ));
        } else if let Err(e) = if s.mode == "mirror" {
            committed(vault, &p)
        } else {
            Ok(String::new())
        } {
            crate::out::note(format!("skipped {r}: {e}"));
        } else {
            work.push((p, s));
        }
    }
    if dry_run {
        for (p, s) in &work {
            let what = match &s.doc_id {
                Some(d) => format!(
                    "update {}{}",
                    doc_url(d),
                    if no_comments {
                        ""
                    } else {
                        " and pull comments"
                    }
                ),
                None => "create a new doc".to_string(),
            };
            let pandoc = if cites(p) {
                ", citations through pandoc"
            } else {
                ""
            };
            let what = if s.mode == "mirror" {
                format!("{what} (mirror)")
            } else {
                what
            };
            println!(
                "{}: {what} in {}{pandoc}",
                rel(&p.path, &vault.root),
                shown(&drive_path(vault, p))
            );
        }
        return Ok(0);
    }
    let api = Api::new()?;
    let mut folders = Folders::open(&api, vault)?;

    // 1. every page gets a doc first, so links between synced pages can point at docs
    let mut docs: BTreeMap<String, String> = vault
        .pages()?
        .iter()
        .filter_map(|p| Some((p.id()?.to_string(), sync_field(p)?.doc_id?)))
        .collect();
    for (page, s) in work.iter_mut() {
        if s.doc_id.is_some() {
            continue;
        }
        let title = format!(
            "{} {}",
            page.id().unwrap_or(""),
            page.field("title").unwrap_or("")
        )
        .trim()
        .to_string();
        let folder = folders.get(&drive_path(vault, page))?;
        let meta = json!({"name": title, "mimeType": DOC_MIME, "parents": [folder]});
        let v = api.upload(None, &meta, "<html><body><p>Publishing…</p></body></html>")?;
        let id = v["id"]
            .as_str()
            .ok_or("create doc: no id in the reply")?
            .to_string();
        let text = crate::vault::read_text(&page.path).at(&page.path)?;
        fs::write(&page.path, set_doc_id(&text, &s.mode, &id)).at(&page.path)?;
        println!(
            "created {} for {}",
            doc_url(&id),
            rel(&page.path, &vault.root)
        );
        if let Some(pid) = page.id() {
            docs.insert(pid.to_string(), id.clone());
        }
        s.doc_id = Some(id);
        *page = vault.read(&page.path)?;
    }

    // 2. per page: comments back first (an overwrite orphans their anchors), then publish
    let (mut published, mut pulled, mut resolved, mut moved) = (0, 0, 0, 0);
    for (page, s) in &work {
        let doc = s.doc_id.clone().unwrap();
        let r = rel(&page.path, &vault.root).to_string();
        if !no_comments {
            let comments = api.comments(&doc)?;
            let text = crate::vault::read_text(&page.path).at(&page.path)?;
            let (new_text, to_resolve, fresh) = merge_review(&text, &comments);
            for cid in &to_resolve {
                api.post_json(
                    &format!("/drive/v3/files/{doc}/comments/{cid}/replies?fields=id"),
                    &json!({"action": "resolve", "content": "Resolved in the notebook."}),
                )?;
                resolved += 1;
            }
            if new_text != text {
                fs::write(&page.path, &new_text).at(&page.path)?;
            }
            if fresh > 0 {
                println!(
                    "{r}: {} under {REVIEW}",
                    crate::vault::plural(fresh, "new comment")
                );
            }
            pulled += fresh;
        }
        let page = vault.read(&page.path)?;
        let mirror = s.mode == "mirror";
        if has_markers(&page.body) {
            crate::out::note(format!(
                "skipped {r}: it has conflict markers from `yajna sync pull`; resolve them and commit"
            ));
            continue;
        }
        let commit = if mirror {
            match committed(vault, &page) {
                Ok(c) => Some(c),
                Err(e) => {
                    crate::out::note(format!("skipped {r}: {e}"));
                    continue;
                }
            }
        } else {
            None
        };
        let html = match render(vault, &page, &docs) {
            Ok(h) => h,
            Err(e) => {
                crate::out::note(format!("skipped {r}: {e}"));
                continue;
            }
        };
        let digest = hash(&html);
        let current = api.get(&format!(
            "/drive/v3/files/{doc}?fields=id,trashed,appProperties,parents"
        ))?;
        if current["trashed"].as_bool().unwrap_or(false) {
            crate::out::warn(format!(
                "{r}: the doc is in the trash; restore it or remove doc_id to publish a new one"
            ));
            continue;
        }
        // a page that moved (or a doc from before folders) goes where the page is now
        let path = drive_path(vault, &page);
        let want = folders.get(&path)?;
        let parents: Vec<String> = current["parents"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|p| p.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        if !parents.contains(&want) {
            api.patch_json(
                &format!(
                    "/drive/v3/files/{doc}?addParents={want}&removeParents={}&fields=id",
                    urlencode(&parents.join(","))
                ),
                &json!({}),
            )?;
            moved += 1;
            println!("moved {r} -> {}", shown(&path));
        }
        let props = &current["appProperties"];
        let same = props["yajna_hash"].as_str() == Some(digest.as_str());
        if mirror {
            // edits in the doc since the publish must be in the page before they are
            // overwritten: taken by a pull, or their lines changed in the page since
            let links = mirror::Links {
                docs: docs.iter().map(|(p, d)| (d.clone(), p.clone())).collect(),
                site: vault.cfg.sync.site_url.clone(),
            };
            let id = page.id().unwrap_or("");
            let edits = doc_edits(&api, vault, &page, &doc, props, &links)?;
            let missing = match &edits {
                Edits::Unpublished | Edits::None => None,
                Edits::Unknown(why) => Some(why.clone()),
                Edits::Found(f) if f.theirs.changes == 0 => None,
                Edits::Found(f) => {
                    let m = mirror::merge3(
                        &without_review(&page.body),
                        &f.base,
                        &f.theirs.body,
                        ["", ""],
                    );
                    // lines changed on both sides count as resolved only once a pull
                    // has shown the doc's version of them
                    let seen = props["yajna_pulled"].as_str() == Some(f.now.as_str());
                    (m.theirs_only > 0 || (m.conflicts > 0 && !seen)).then(|| format!(
                        "the doc has edits that are not in the page; `yajna sync pull {id}` brings them in first (--overwrite discards them)"
                    ))
                }
            };
            if let (Some(why), false) = (missing, overwrite) {
                crate::out::note(format!("skipped {r}: {why}"));
                continue;
            }
            if same && matches!(edits, Edits::None) {
                continue;
            }
        } else if same {
            continue;
        }
        let mut app = json!({"yajna_id": page.id().unwrap_or(""), "yajna_hash": digest});
        if let Some(c) = &commit {
            app["yajna_commit"] = c.clone().into();
        }
        let meta = json!({
            "name": format!("{} {}", page.id().unwrap_or(""), page.field("title").unwrap_or("")).trim(),
            "appProperties": app,
        });
        api.upload(Some(&doc), &meta, &html)?;
        if mirror {
            // what was published, for the next pull to tell edits from the export's own ways
            let rev = api.last_revision(&doc)?;
            let export = api.export(&doc)?;
            api.patch_json(
                &format!("/drive/v3/files/{doc}?fields=id"),
                &json!({"appProperties": {
                    "yajna_rev": rev,
                    "yajna_export": hash(&export),
                    "yajna_pulled": null,
                }}),
            )?;
        }
        published += 1;
        println!("published {r} -> {}", doc_url(&doc));
    }
    println!(
        "{} synced: {published} published, {}, {resolved} resolved in the doc, {moved} moved",
        crate::vault::plural(work.len(), "page"),
        crate::vault::plural(pulled, "new comment")
    );
    if published + pulled + resolved > 0 {
        crate::out::next("yajna validate, review the Review sections, and commit the pages");
    }
    Ok(0)
}

/// A file at a commit, exactly as it is there (`git` trims its output).
fn show(vault: &Vault, commit: &str, path: &str) -> Res<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(&vault.root)
        .args(["show", &format!("{commit}:./{path}")])
        .output()
        .map_err(|e| format!("git: {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// A mirror page's text at the commit it was published at: at its path now, or, if it has
/// moved since, the file in that commit whose name starts with its ID.
fn text_at(vault: &Vault, commit: &str, page: &Page) -> Res<String> {
    let short = &commit[..commit.len().min(7)];
    if git(
        &vault.root,
        &["cat-file", "-e", &format!("{commit}^{{commit}}")],
    )
    .is_err()
    {
        return Err(format!(
            "it was published at commit {short}, which is not in this clone; fetch it first"
        ));
    }
    let r = rel(&page.path, &vault.root).to_string();
    if let Ok(t) = show(vault, commit, &r) {
        return Ok(t);
    }
    let id = page.id().unwrap_or("");
    let tree = git(&vault.root, &["ls-tree", "-r", "--name-only", commit])?;
    for path in tree.lines() {
        let named = path.split('/').any(|c| c.starts_with(id));
        if named && path.ends_with(".md") {
            let t = show(vault, commit, path)?;
            if split_frontmatter(&t)
                .0
                .and_then(|m| m.get("id").and_then(|v| v.as_str()).map(|s| s == id))
                .unwrap_or(false)
            {
                return Ok(t);
            }
        }
    }
    Err(format!("{id} is not in commit {short}"))
}

/// What a mirror doc holds beyond what yajna published.
enum Edits {
    /// never published as a mirror page
    Unpublished,
    /// no revision since the publish
    None,
    /// edited, but the edits cannot be told apart
    Unknown(String),
    Found(Found),
}

struct Found {
    /// the page body as published
    base: String,
    /// the page body as the doc has it
    theirs: mirror::Theirs,
    /// who edited the doc since the publish
    editors: Vec<String>,
    /// a hash of the doc's export now, which a pull records as `yajna_pulled`
    now: String,
}

/// The edits made in a mirror page's doc since yajna published it: the published
/// revision's export against the doc's now, carried onto the published source.
fn doc_edits(
    api: &Api,
    vault: &Vault,
    page: &Page,
    doc: &str,
    props: &Value,
    links: &mirror::Links,
) -> Res<Edits> {
    let (Some(rev), Some(commit), Some(export_hash)) = (
        props["yajna_rev"].as_str(),
        props["yajna_commit"].as_str(),
        props["yajna_export"].as_str(),
    ) else {
        return Ok(Edits::Unpublished);
    };
    let revs = api.revisions(doc)?;
    if revs.last().and_then(|v| v["id"].as_str()).unwrap_or(rev) == rev {
        return Ok(Edits::None);
    }
    let published = api.revision_export(doc, rev)?;
    if hash(&published) != export_hash {
        return Ok(Edits::Unknown(format!("Drive no longer has the revision as it was published (it merged later edits into it), so the edits cannot be told apart; compare the doc by hand, then `yajna sync {} --overwrite`", page.id().unwrap_or(""))));
    }
    let now = api.export(doc)?;
    let base_text = match text_at(vault, commit, page) {
        Ok(t) => t,
        Err(e) => return Ok(Edits::Unknown(e)),
    };
    let base = without_review(&split_frontmatter(&base_text).1);
    let cites = !refs::citations(&without_code(&base)).is_empty();
    let theirs = mirror::theirs(&base, &published, &now, cites, links);
    let rev_n: u64 = rev.parse().unwrap_or(0);
    let editors: BTreeSet<String> = revs
        .iter()
        .filter(|v| {
            v["id"]
                .as_str()
                .and_then(|i| i.parse::<u64>().ok())
                .map(|i| i > rev_n)
                .unwrap_or(true)
        })
        .filter_map(|v| {
            v["lastModifyingUser"]["displayName"]
                .as_str()
                .map(str::to_string)
        })
        .collect();
    Ok(Edits::Found(Found {
        base,
        theirs,
        editors: editors.into_iter().collect(),
        now: hash(&now),
    }))
}

/// `yajna sync pull`: edits made in the docs of mirror pages come into the pages as
/// uncommitted changes, merged with what changed in the repo since the publish.
pub fn cmd_pull(vault: &Vault, ids: &[String]) -> Res<i32> {
    let ids = vault.current_ids(ids)?;
    let all = vault.pages()?;
    let pages: Vec<&Page> = all
        .iter()
        .filter(|p| {
            sync_field(p)
                .map(|s| s.mode == "mirror" && s.doc_id.is_some())
                .unwrap_or(false)
        })
        .filter(|p| ids.is_empty() || p.id().map(|i| ids.iter().any(|x| x == i)).unwrap_or(false))
        .collect();
    if pages.is_empty() {
        eprintln!("no page has `sync: {{provider: gdoc, mode: mirror}}` and a doc yet; `yajna sync` publishes them first");
        return Ok(0);
    }
    let api = Api::new()?;
    let links = mirror::Links {
        docs: all
            .iter()
            .filter_map(|p| Some((sync_field(p)?.doc_id?, p.id()?.to_string())))
            .collect(),
        site: vault.cfg.sync.site_url.clone(),
    };
    let (mut pulled, mut conflicts) = (0, 0);
    for page in pages {
        let r = rel(&page.path, &vault.root).to_string();
        let id = page.id().unwrap_or("");
        let doc = sync_field(page).unwrap().doc_id.unwrap();
        if has_markers(&page.body) {
            crate::out::note(format!(
                "skipped {r}: resolve the conflict markers from the last pull first"
            ));
            continue;
        }
        let current = api.get(&format!("/drive/v3/files/{doc}?fields=appProperties"))?;
        let found = match doc_edits(&api, vault, page, &doc, &current["appProperties"], &links)? {
            Edits::Unpublished => {
                crate::out::note(format!(
                    "skipped {r}: not published as a mirror page yet; `yajna sync {id}` does that"
                ));
                continue;
            }
            Edits::None => {
                crate::out::note(format!("{r}: no edits in the doc to pull"));
                continue;
            }
            Edits::Unknown(why) => {
                crate::out::note(format!("skipped {r}: {why}"));
                continue;
            }
            Edits::Found(f) => f,
        };
        let theirs = &found.theirs;
        if let Some(t) = &theirs.title {
            crate::out::note(format!("{r}: the title was changed in the doc to \"{t}\"; titles live in the frontmatter, so change it there if it should stay"));
        }
        let by = if found.editors.is_empty() {
            String::new()
        } else {
            format!(" by {}", found.editors.join(", "))
        };
        if theirs.changes == 0 {
            crate::out::note(format!(
                "{r}: the doc changed{by} only in ways the page does not keep (formatting)"
            ));
            continue;
        }
        let ours = without_review(&page.body);
        let m = mirror::merge3(&ours, &found.base, &theirs.body, ["this page", "the doc"]);
        if m.conflicts == 0 && m.theirs_only == 0 {
            crate::out::note(format!("{r}: the doc's edits{by} are already in the page"));
            continue;
        }
        // the page around the merged body: its frontmatter and its review section, untouched
        let text = crate::vault::read_text(&page.path).at(&page.path)?;
        let fm = &text[..text.len() - page.body.len()];
        let review = find_section(&page.body)
            .map(|(s, e)| &page.body[s..e])
            .unwrap_or("");
        let mut body = m.text;
        if !review.is_empty() {
            if !body.ends_with("\n\n") {
                body.push('\n');
            }
            body.push_str(review);
        }
        let new_text = format!("{fm}{body}");
        if new_text != text {
            fs::write(&page.path, &new_text).at(&page.path)?;
        }
        // the doc as pulled: its version of lines changed on both sides has been seen
        api.patch_json(
            &format!("/drive/v3/files/{doc}?fields=id"),
            &json!({"appProperties": {"yajna_pulled": found.now}}),
        )?;
        let n = m.conflicts;
        pulled += 1;
        conflicts += n;
        println!(
            "pulled {r}: {} from the doc{by}{}{}",
            crate::vault::plural(theirs.changes, "edited line"),
            if n > 0 {
                format!(", {} left as markers", crate::vault::plural(n, "conflict"))
            } else {
                String::new()
            },
            if theirs.approximate > 0 {
                format!(
                    "; {} touched citations or code the doc does not keep, taken as the doc has them",
                    theirs.approximate
                )
            } else {
                String::new()
            }
        );
    }
    if pulled > 0 {
        crate::out::next(format!(
            "review with git diff{}, commit, then yajna sync publishes the result",
            if conflicts > 0 {
                ", resolve the conflict markers"
            } else {
                ""
            }
        ));
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_id_is_one_flow_line() {
        let t =
            "---\nid: PRJ-0001\nsync:\n  provider: gdoc\n  mode: publish\ntitle: x\n---\nbody\n";
        assert_eq!(
            set_doc_id(t, "publish", "abc"),
            "---\nid: PRJ-0001\nsync: {provider: gdoc, mode: publish, doc_id: abc}\ntitle: x\n---\nbody\n"
        );
    }

    #[test]
    fn review_merge_keeps_ticks_and_deleted_items() {
        let page = "---\nid: X\n---\n\n## Notes\nhi\n\n## Review\nmine\n\n- [x] Sam, 2026-10-01: old <!-- gdoc:c1 -->\n- [ ] Ann, 2026-10-02: gone <!-- gdoc:c9 -->\n  - Bob, 2026-10-03: reply\n";
        let comments = vec![
            serde_json::json!({"id": "c1", "author": {"displayName": "Sam"}, "content": "old", "createdTime": "2026-10-01T00:00:00Z", "resolved": false}),
            serde_json::json!({"id": "c2", "author": {"displayName": "PI"}, "content": "why\nthis @x?", "quotedFileContent": {"value": "the [[result]]"}, "createdTime": "2026-10-04T00:00:00Z", "resolved": false,
                               "replies": [{"author": {"displayName": "Ank"}, "content": "because", "createdTime": "2026-10-05T00:00:00Z"}]}),
        ];
        let (out, resolve, fresh) = merge_review(page, &comments);
        assert_eq!(resolve, vec!["c1"]);
        assert_eq!(fresh, 1);
        assert!(out.contains("## Notes\nhi\n\n## Review\nmine\n\n- [x] Sam, 2026-10-01: old <!-- gdoc:c1 -->\n- [ ] PI, 2026-10-04 on \"the &#91;&#91;result]]\": why this &#64;x? <!-- gdoc:c2 -->\n  - Ank, 2026-10-05: because\n- [ ] Ann, 2026-10-02: gone <!-- gdoc:c9 -->\n  - Bob, 2026-10-03: reply\n"), "{out}");
        // nothing to merge, nothing changes
        let plain = "---\nid: X\n---\nbody\n";
        assert_eq!(merge_review(plain, &[]).0, plain);
    }
}
