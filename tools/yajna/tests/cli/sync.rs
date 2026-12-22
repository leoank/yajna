use std::fs;
use std::path::Path;
use std::process::Command;

use crate::common::*;

/// What the fake Google API has seen and holds.
#[derive(Default)]
struct Drive {
    docs: std::collections::BTreeMap<String, (String, String)>, // id -> (last html upload, yajna_hash)
    uploads: usize,
    comments: std::collections::BTreeMap<String, Vec<serde_json::Value>>,
    resolved: Vec<String>,
    folders: std::collections::BTreeMap<String, serde_json::Value>, // id -> its metadata
    parents: std::collections::BTreeMap<String, Vec<String>>,       // doc or folder -> parents
    moves: usize,
    props: std::collections::BTreeMap<String, serde_json::Value>, // doc -> appProperties
    revisions: std::collections::BTreeMap<String, Vec<(String, String)>>, // doc -> (export, who)
}

/// Drive's Markdown export of an uploaded doc, as far as the tests need it: the header in
/// bold, headings bold, paragraphs on one line, list items as `> *`, links kept.
fn export_of(html: &str) -> String {
    let tag = regex::Regex::new(r"<[^>]+>").unwrap();
    let link = regex::Regex::new(r#"<a href="([^"]*)">([^<]*)</a>"#).unwrap();
    let block = regex::Regex::new(r"(?s)<(p|h1|h2|h3|li)>(.*?)</(?:p|h1|h2|h3|li)>").unwrap();
    let mut out: Vec<String> = Vec::new();
    for c in block.captures_iter(html) {
        let text = link.replace_all(&c[2], "[$2]($1)");
        let text = tag
            .replace_all(&text, "")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .replace("&quot;", "\"")
            .replace("&amp;", "&");
        out.push(match &c[1] {
            "h1" => format!("# **{text}**"),
            "h2" => format!("## **{text}**"),
            "h3" => format!("### **{text}**"),
            "li" => format!("> * {text}"),
            _ if out.is_empty() => format!(
                "**{}**",
                text.replacen(' ', "** ", 1).trim_end_matches("**")
            ),
            _ => text,
        });
    }
    out.join("\n\n")
}

impl Drive {
    /// The folder path a doc sits in, from its parent's `yajna_path` ("" for the root).
    fn path_of(&self, id: &str) -> Option<String> {
        let parent = self.parents.get(id)?.first()?;
        let folder = self.folders.get(parent)?;
        Some(
            folder["appProperties"]["yajna_path"]
                .as_str()
                .unwrap_or("")
                .to_string(),
        )
    }
}

/// A query parameter of a request target, percent-decoded.
fn query_param(target: &str, name: &str) -> Option<String> {
    let q = target.split_once('?')?.1;
    let raw = q
        .split('&')
        .find_map(|kv| kv.strip_prefix(&format!("{name}=")))?;
    let bytes = raw.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            out.push(u8::from_str_radix(&raw[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(if bytes[i] == b'+' { b' ' } else { bytes[i] });
            i += 1;
        }
    }
    Some(String::from_utf8(out).unwrap())
}

/// A fake of the Drive endpoints `yajna sync` uses, on a free port.
fn fake_drive() -> (String, std::sync::Arc<std::sync::Mutex<Drive>>) {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let state = std::sync::Arc::new(std::sync::Mutex::new(Drive::default()));
    let st = state.clone();
    let base_url = base.clone();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let mut stream = stream.unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut line = String::new();
            reader.read_line(&mut line).unwrap();
            let mut parts = line.split_whitespace();
            let (method, target) = (
                parts.next().unwrap_or("").to_string(),
                parts.next().unwrap_or("").to_string(),
            );
            let mut len = 0;
            loop {
                let mut h = String::new();
                reader.read_line(&mut h).unwrap();
                if h.trim().is_empty() {
                    break;
                }
                if let Some(v) = h.to_ascii_lowercase().strip_prefix("content-length:") {
                    len = v.trim().parse().unwrap();
                }
            }
            let mut body = vec![0; len];
            reader.read_exact(&mut body).unwrap();
            let body = String::from_utf8_lossy(&body).to_string();
            let path = target.split('?').next().unwrap().to_string();
            let mut d = st.lock().unwrap();
            let seg: Vec<&str> = path.trim_start_matches('/').split('/').collect();
            let hash_of = |b: &str| {
                b.split("\"yajna_hash\":\"")
                    .nth(1)
                    .map(|r| r[..r.find('"').unwrap()].to_string())
                    .unwrap_or_default()
            };
            let html_of = |b: &str| b[b.find("<html>").unwrap_or(0)..].to_string();
            // the JSON metadata part of a multipart upload
            let meta_of = |b: &str| -> serde_json::Value {
                b.split("\r\n\r\n")
                    .nth(1)
                    .and_then(|r| r.split("\r\n--").next())
                    .and_then(|m| serde_json::from_str(m).ok())
                    .unwrap_or_default()
            };
            let ids_of = |v: &serde_json::Value| -> Vec<String> {
                v.as_array()
                    .map(|a| {
                        a.iter()
                            .filter_map(|x| x.as_str().map(str::to_string))
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let reply = match (method.as_str(), seg.as_slice()) {
                ("POST", ["upload", "drive", "v3", "files"]) => {
                    let id = format!("doc{}", d.docs.len() + 1);
                    d.docs.insert(id.clone(), (html_of(&body), hash_of(&body)));
                    let export = export_of(&html_of(&body));
                    d.revisions
                        .entry(id.clone())
                        .or_default()
                        .push((export, "Ank".into()));
                    let parents = ids_of(&meta_of(&body)["parents"]);
                    d.parents.insert(id.clone(), parents);
                    d.uploads += 1;
                    serde_json::json!({"id": id})
                }
                ("POST", ["drive", "v3", "files"]) => {
                    let meta: serde_json::Value = serde_json::from_str(&body).unwrap();
                    assert_eq!(meta["mimeType"], "application/vnd.google-apps.folder");
                    let id = format!("folder{}", d.folders.len() + 1);
                    d.parents.insert(id.clone(), ids_of(&meta["parents"]));
                    d.folders.insert(id.clone(), meta);
                    serde_json::json!({"id": id})
                }
                ("GET", ["drive", "v3", "files"]) => {
                    // only the appProperties clauses yajna sends: key='k' and value='v'
                    let q = query_param(&target, "q").unwrap();
                    let pairs: Vec<(String, String)> = q
                        .split("key='")
                        .skip(1)
                        .map(|c| {
                            let k = c[..c.find('\'').unwrap()].to_string();
                            let v = c.split("value='").nth(1).unwrap();
                            (k, v[..v.find('\'').unwrap()].to_string())
                        })
                        .collect();
                    let files: Vec<serde_json::Value> = d
                        .folders
                        .iter()
                        .filter(|(_, m)| {
                            pairs
                                .iter()
                                .all(|(k, v)| m["appProperties"][k] == v.as_str())
                        })
                        .map(|(id, _)| serde_json::json!({"id": id}))
                        .collect();
                    serde_json::json!({"files": files})
                }
                ("PATCH", ["drive", "v3", "files", id]) if !target.contains("addParents") => {
                    let meta: serde_json::Value = serde_json::from_str(&body).unwrap();
                    let props = d
                        .props
                        .entry(id.to_string())
                        .or_insert(serde_json::json!({}));
                    for (k, v) in meta["appProperties"].as_object().into_iter().flatten() {
                        if v.is_null() {
                            props.as_object_mut().unwrap().remove(k);
                        } else {
                            props[k] = v.clone();
                        }
                    }
                    serde_json::json!({"id": id})
                }
                ("PATCH", ["drive", "v3", "files", id]) => {
                    let add = query_param(&target, "addParents").unwrap_or_default();
                    let remove = query_param(&target, "removeParents").unwrap_or_default();
                    let entry = d.parents.entry(id.to_string()).or_default();
                    entry.retain(|p| !remove.split(',').any(|r| r == p));
                    entry.push(add);
                    d.moves += 1;
                    serde_json::json!({"id": id})
                }
                ("PATCH", ["upload", "drive", "v3", "files", id]) => {
                    d.docs
                        .insert(id.to_string(), (html_of(&body), hash_of(&body)));
                    let export = export_of(&html_of(&body));
                    d.revisions
                        .entry(id.to_string())
                        .or_default()
                        .push((export, "Ank".into()));
                    let props = d
                        .props
                        .entry(id.to_string())
                        .or_insert(serde_json::json!({}));
                    for (k, v) in meta_of(&body)["appProperties"]
                        .as_object()
                        .into_iter()
                        .flatten()
                    {
                        props[k] = v.clone();
                    }
                    d.uploads += 1;
                    serde_json::json!({"id": id})
                }
                ("GET", ["drive", "v3", "files", id]) => {
                    let h = d.docs.get(*id).map(|x| x.1.clone()).unwrap_or_default();
                    let parents = d.parents.get(*id).cloned().unwrap_or_default();
                    let mut props = d.props.get(*id).cloned().unwrap_or(serde_json::json!({}));
                    props["yajna_hash"] = h.into();
                    serde_json::json!({"id": id, "trashed": false, "appProperties": props, "parents": parents})
                }
                ("GET", ["drive", "v3", "files", id, "revisions"]) => {
                    let revs: Vec<serde_json::Value> = d
                        .revisions
                        .get(*id)
                        .into_iter()
                        .flatten()
                        .enumerate()
                        .map(|(n, (_, who))| serde_json::json!({"id": (n + 1).to_string(), "lastModifyingUser": {"displayName": who}}))
                        .collect();
                    serde_json::json!({"revisions": revs})
                }
                ("GET", ["drive", "v3", "files", id, "revisions", rev]) => {
                    serde_json::json!({"exportLinks": {"text/markdown": format!("{base_url}/export/{id}/{rev}")}})
                }
                ("GET", ["drive", "v3", "files", id, "export"]) => {
                    serde_json::Value::String(d.revisions[*id].last().unwrap().0.clone())
                }
                ("GET", ["export", id, rev]) => {
                    let n: usize = rev.parse().unwrap();
                    serde_json::Value::String(d.revisions[*id][n - 1].0.clone())
                }
                ("GET", ["drive", "v3", "files", id, "comments"]) => {
                    serde_json::json!({"comments": d.comments.get(*id).cloned().unwrap_or_default()})
                }
                ("POST", ["drive", "v3", "files", id, "comments", cid, "replies"]) => {
                    assert!(body.contains("\"resolve\""), "{body}");
                    let cid = cid.to_string();
                    for c in d.comments.get_mut(*id).into_iter().flatten() {
                        if c["id"] == cid.as_str() {
                            c["resolved"] = true.into();
                        }
                    }
                    d.resolved.push(cid);
                    serde_json::json!({"id": "r1"})
                }
                _ => serde_json::json!({"error": format!("{method} {path}")}),
            };
            // an export is text, everything else JSON
            let text = match reply {
                serde_json::Value::String(s) => s,
                other => other.to_string(),
            };
            write!(stream, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{text}", text.len()).unwrap();
        }
    });
    (base, state)
}

#[test]
fn mirror_pages_pull_doc_edits_as_a_merge_and_publish_only_when_committed() {
    let v = vault();
    git(&v.root, &["init", "-q", "-b", "main"]);
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "lab"]);
    let out = v.run(&[
        "new",
        "doc",
        "Plan",
        "--kind",
        "note",
        "--dir",
        "notes/docs",
    ]);
    let page = v.path(&out);
    let text = v.read(&page).replace(
        "sync: {provider: gdoc, mode: publish}",
        "sync: {provider: gdoc, mode: mirror}",
    );
    let fm = &text[..text.find("\n---\n").unwrap() + 5];
    let body = "\n## Purpose\nWe grow the strain at 30C for two days, with `yajna` keeping the\nnotes, and measure the doubling time.\n\n## Next steps\n- [ ] order media\n- [ ] book the reader\n";
    fs::write(&page, format!("{fm}{body}")).unwrap();
    let (base, drive) = fake_drive();
    let env = [("YAJNA_GDOC_API", base.as_str()), ("YAJNA_GDOC_TOKEN", "t")];
    let sync = |args: &[&str]| {
        let mut a = vec!["sync"];
        a.extend_from_slice(args);
        v.run_with(&a, None, &env)
    };
    let commit = |msg: &str| {
        git(&v.root, &["add", "-A"]);
        git(&v.root, &["commit", "-q", "-m", msg]);
    };

    // a mirror page publishes only what is committed
    let out = sync(&[]);
    assert!(out.stdout.contains("it is not committed"), "{}", out.stdout);
    assert_eq!(
        drive.lock().unwrap().uploads,
        0,
        "no doc for a page that cannot publish"
    );
    commit("plan");
    let out = sync(&[]);
    assert!(
        out.stdout.contains("1 published"),
        "{}{}",
        out.stdout,
        out.stderr
    );
    let doc = v
        .read(&page)
        .split("doc_id: ")
        .nth(1)
        .unwrap()
        .split('}')
        .next()
        .unwrap()
        .to_string();
    let props = drive.lock().unwrap().props[&doc].clone();
    let head = git(&v.root, &["rev-parse", "HEAD"]);
    assert_eq!(props["yajna_commit"], head.trim(), "{props}");
    assert_eq!(props["yajna_rev"], "2", "{props}");
    assert!(drive.lock().unwrap().docs[&doc]
        .0
        .contains("edits and comments here come back"));
    commit("doc id");
    assert!(sync(&["pull"]).stdout.contains("no edits in the doc"));

    // someone edits the doc; the repo changes another line meanwhile
    let edit = |d: &mut Drive, from: &str, to: &str, who: &str| {
        let revs = d.revisions.get_mut(&doc).unwrap();
        let now = revs.last().unwrap().0.clone();
        assert!(now.contains(from), "{now}");
        revs.push((now.replace(from, to), who.to_string()));
    };
    edit(
        &mut drive.lock().unwrap(),
        "at 30C for two days",
        "at 37C for two days",
        "Sam Lee",
    );
    edit(
        &mut drive.lock().unwrap(),
        "☐ book the reader",
        "☑ book the reader",
        "Sam Lee",
    );
    fs::write(
        &page,
        v.read(&page).replace("order media", "order YPD media"),
    )
    .unwrap();
    commit("ypd");
    let out = sync(&[]);
    assert!(
        out.stdout
            .contains("the doc has edits that are not in the page"),
        "{}",
        out.stdout
    );
    let uploads = drive.lock().unwrap().uploads;

    let out = sync(&["pull"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("pulled notes/docs/")
            && out
                .stdout
                .contains("2 edited line(s) from the doc by Sam Lee"),
        "{}",
        out.stdout
    );
    let pulled = v.read(&page);
    assert!(
        pulled.contains("We grow the strain at 37C for two days, with `yajna` keeping the\nnotes,")
            && pulled.contains("- [ ] order YPD media\n- [x] book the reader\n"),
        "{pulled}"
    );
    assert!(
        git(&v.root, &["status", "--porcelain"]).contains(" M notes/docs/"),
        "pull commits nothing"
    );

    // edits thrown away after a pull are still the doc's: sync refuses, a pull brings them again
    git(&v.root, &["checkout", "--", "."]);
    let out = sync(&[]);
    assert!(
        out.stdout
            .contains("the doc has edits that are not in the page"),
        "{}",
        out.stdout
    );
    let out = sync(&["pull"]);
    assert!(
        out.stdout
            .contains("2 edited line(s) from the doc by Sam Lee"),
        "{}",
        out.stdout
    );
    assert_eq!(v.read(&page), pulled);
    let out = sync(&["pull"]);
    assert!(
        out.stdout
            .contains("the doc's edits by Sam Lee are already in the page"),
        "{}",
        out.stdout
    );
    assert_eq!(drive.lock().unwrap().uploads, uploads);

    // overlapping edits on both sides are left as markers; validate and sync refuse them
    commit("pulled");
    edit(
        &mut drive.lock().unwrap(),
        "measure the doubling time",
        "measure the lag phase",
        "Sam Lee",
    );
    fs::write(
        &page,
        v.read(&page)
            .replace("measure the doubling time", "measure the growth rate"),
    )
    .unwrap();
    commit("growth rate");
    let out = sync(&[]);
    assert!(
        out.stdout
            .contains("the doc has edits that are not in the page"),
        "a line changed on both sides is not resolved before a pull shows it: {}",
        out.stdout
    );
    let out = sync(&["pull"]);
    assert!(
        out.stdout.contains("1 conflict(s) left as markers"),
        "{}",
        out.stdout
    );
    let conflicted = v.read(&page);
    assert!(
        conflicted.contains("<<<<<<< this page") && conflicted.contains(">>>>>>> the doc"),
        "{conflicted}"
    );
    assert_eq!(v.run(&["validate"]).code, 1);
    assert!(sync(&[]).stdout.contains("conflict markers"));

    // resolved and committed, the next sync publishes over the pulled edits
    let resolved = regex::Regex::new(r"(?s)<<<<<<< this page\n.*?>>>>>>> the doc\n")
        .unwrap()
        .replace(
            &conflicted,
            "notes, and measure the growth rate and the lag phase.\n",
        )
        .into_owned();
    fs::write(&page, resolved).unwrap();
    assert_eq!(
        v.run(&["validate"]).code,
        0,
        "{}",
        v.run(&["validate"]).stdout
    );
    commit("resolved");
    let out = sync(&[]);
    assert!(out.stdout.contains("1 published"), "{}", out.stdout);
    let d = drive.lock().unwrap();
    assert!(d.docs[&doc].0.contains("growth rate and the lag phase"));
    assert_eq!(
        d.props[&doc]["yajna_rev"],
        d.revisions[&doc].len().to_string()
    );
    assert!(d.props[&doc].get("yajna_pulled").is_none());
}

#[test]
fn sync_carries_figures_and_fenced_blocks_into_the_doc() {
    let v = vault();
    v.run(&["new", "project", "Archaea"]);
    let prj = v.root.join("notes/projects/PRJ-0001-archaea/README.md");
    let figures = v.root.join("notes/projects/PRJ-0001-archaea/figures");
    fs::create_dir_all(&figures).unwrap();
    fs::write(figures.join("e0 bench.png"), b"\x89PNG fake").unwrap();
    fs::write(figures.join("e1.png"), b"PNG2").unwrap();
    let body = "\n![Figure 1. The benchmark.](figures/e0%20bench.png)\n\n![Figure 2. The splits.](figures/e1.png)\n\n```mermaid\nflowchart LR\n  A[x] --> B\n```\n";
    fs::write(
        &prj,
        v.read(&prj).replace(
            "\ntags: []\n",
            "\ntags: []\nsync: {provider: gdoc, mode: publish}\n",
        ) + body,
    )
    .unwrap();
    let (base, drive) = fake_drive();
    let env = [("YAJNA_GDOC_API", base.as_str()), ("YAJNA_GDOC_TOKEN", "t")];
    let out = v.run_with(&["sync"], None, &env);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let doc = v
        .read(&prj)
        .split("doc_id: ")
        .nth(1)
        .unwrap()
        .split('}')
        .next()
        .unwrap()
        .to_string();
    let html = drive.lock().unwrap().docs[&doc].0.clone();
    // each figure its own paragraph, the file inline, the alt text as its caption under it
    assert!(
        html.contains("<p style=\"text-align:center\"><img src=\"data:image/png;base64,iVBORyBmYWtl\" alt=\"Figure 1. The benchmark.\" /></p>\n<p style=\"text-align:center;margin-bottom:12pt\"><i>Figure 1. The benchmark.</i></p>")
            && html.contains("src=\"data:image/png;base64,UE5HMg==\"")
            && html.contains("<i>Figure 2. The splits.</i>"),
        "{html}"
    );
    // a fenced block keeps its lines and indentation in a monospaced paragraph
    assert!(
        html.contains("<span style=\"font-family:&quot;Roboto Mono&quot;\">flowchart&nbsp;LR<br>&nbsp;&nbsp;A[x]&nbsp;--&gt;&nbsp;B</span></p>"),
        "{html}"
    );
    assert!(!html.contains("<pre"), "{html}");
    // an image outside the repo, or one Docs cannot show, is an error rather than nothing
    for (src, why) in [
        ("../../../../x.png", "no such file in the repo"),
        ("figures/e1.svg", "PNG, JPEG or GIF"),
    ] {
        fs::write(figures.join("e1.svg"), "<svg/>").unwrap();
        fs::write(&prj, v.read(&prj) + &format!("\n![a]({src})\n")).unwrap();
        let out = v.run_with(&["sync"], None, &env);
        assert!(
            out.stderr.contains(why) || out.stdout.contains(why),
            "{src}: {}{}",
            out.stdout,
            out.stderr
        );
        fs::write(&prj, v.read(&prj).replace(&format!("\n![a]({src})\n"), "")).unwrap();
    }
}

#[test]
fn sync_publishes_and_pulls_comments_back() {
    let v = vault();
    v.run(&["new", "project", "Archaea"]);
    v.run(&["new", "protocol", "Transformation"]);
    v.run(&["new", "experiment", "Timing", "--project", "PRJ-0001"]);
    let prj = v.root.join("notes/projects/PRJ-0001-archaea/README.md");
    let exp = first_md(&v.root.join("notes/projects/PRJ-0001-archaea/experiments"));
    for p in [&prj, &exp] {
        fs::write(
            p,
            v.read(p).replace(
                "\ntags: []\n",
                "\ntags: []\nsync: {provider: gdoc, mode: publish}\n",
            ),
        )
        .unwrap();
    }
    fs::write(
        &exp,
        v.read(&exp)
            + "\nPart of [[PRJ-0001|the project]]; not [[PRO-0001]].\n\n- [ ] open\n- [x] done\n",
    )
    .unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    let (base, drive) = fake_drive();
    let env = [("YAJNA_GDOC_API", base.as_str()), ("YAJNA_GDOC_TOKEN", "t")];
    let sync = |args: &[&str]| {
        let mut a = vec!["sync"];
        a.extend_from_slice(args);
        v.run_with(&a, None, &env)
    };

    let out = sync(&["--dry-run"]);
    assert!(out.stdout.contains("create a new doc"), "{}", out.stdout);
    assert_eq!(drive.lock().unwrap().uploads, 0, "dry run is offline");

    // first sync: both pages get a doc, their IDs land in the frontmatter, links point at docs
    let out = sync(&[]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("2 page(s) synced: 2 published"),
        "{}",
        out.stdout
    );
    let prj_text = v.read(&prj);
    assert!(
        prj_text.contains("sync: {provider: gdoc, mode: publish, doc_id: doc"),
        "{prj_text}"
    );
    let exp_doc = v
        .read(&exp)
        .split("doc_id: ")
        .nth(1)
        .unwrap()
        .split('}')
        .next()
        .unwrap()
        .to_string();
    let prj_doc = prj_text
        .split("doc_id: ")
        .nth(1)
        .unwrap()
        .split('}')
        .next()
        .unwrap()
        .to_string();
    let html = drive.lock().unwrap().docs[&exp_doc].0.clone();
    assert!(
        html.contains(&format!(
            "href=\"https://docs.google.com/document/d/{prj_doc}/edit\">the project</a>"
        )),
        "{html}"
    );
    assert!(
        html.contains("not PRO-0001") && html.contains("<b>EXP-20261021-000001</b>"),
        "{html}"
    );
    // Docs drops <input> on import, so task state travels as a character
    assert!(
        html.contains("☐ open") && html.contains("☑ done") && !html.contains("<input"),
        "{html}"
    );
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    // docs mirror the notebook's folders without notes/, under one root named after it
    {
        let d = drive.lock().unwrap();
        assert_eq!(
            d.path_of(&prj_doc).as_deref(),
            Some("projects/PRJ-0001-archaea")
        );
        assert_eq!(
            d.path_of(&exp_doc).as_deref(),
            Some("projects/PRJ-0001-archaea/experiments")
        );
        let roots: Vec<_> = d
            .folders
            .values()
            .filter(|m| m["appProperties"]["yajna_notebook"].is_string())
            .collect();
        assert_eq!(roots.len(), 1);
        assert_eq!(
            d.folders.len(),
            4,
            "root, projects, the project, experiments"
        );
    }

    // nothing changed: nothing uploaded, no folder made twice, nothing moved
    let before = drive.lock().unwrap().uploads;
    let out = sync(&[]);
    assert!(out.stdout.contains("0 published"), "{}", out.stdout);
    assert!(out.stdout.contains("0 moved"), "{}", out.stdout);
    assert_eq!(drive.lock().unwrap().uploads, before);
    assert_eq!(drive.lock().unwrap().folders.len(), 4);

    // a comment in the doc comes back under ## Review, and is not republished into the doc
    drive.lock().unwrap().comments.insert(prj_doc.clone(), vec![serde_json::json!({
        "id": "c1", "author": {"displayName": "The PI"}, "content": "Is this @ 37C?",
        "quotedFileContent": {"value": "Current belief"}, "createdTime": "2026-10-19T10:00:00Z", "resolved": false,
        "replies": [{"author": {"displayName": "Ank"}, "content": "yes", "createdTime": "2026-10-19T11:00:00Z"}]})]);
    let out = sync(&[]);
    assert!(out.stdout.contains("1 new comment(s)"), "{}", out.stdout);
    let prj_text = v.read(&prj);
    assert!(prj_text.contains("## Review\n") && prj_text.contains("- [ ] The PI, 2026-10-19 on \"Current belief\": Is this &#64; 37C? <!-- gdoc:c1 -->\n  - Ank, 2026-10-19: yes\n"), "{prj_text}");
    assert!(
        !drive.lock().unwrap().docs[&prj_doc].0.contains("The PI"),
        "Review stays out of the doc"
    );
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(v.run(&["tasks"]).stdout.contains("Review: The PI"));

    // ticking it resolves the comment in the doc; editing the page republishes
    fs::write(
        &prj,
        v.read(&prj)
            .replace("- [ ] The PI", "- [x] The PI")
            .replace("## Open questions", "## Open questions\n- Is 37C right?"),
    )
    .unwrap();
    let out = sync(&["PRJ-0001"]);
    assert!(
        out.stdout
            .contains("1 page(s) synced: 1 published, 0 new comment(s), 1 resolved"),
        "{}",
        out.stdout
    );
    assert_eq!(drive.lock().unwrap().resolved, vec!["c1"]);
    assert!(drive.lock().unwrap().docs[&prj_doc]
        .0
        .contains("Is 37C right?"));
    let out = sync(&[]);
    assert!(
        out.stdout
            .contains("0 published, 0 new comment(s), 0 resolved"),
        "{}",
        out.stdout
    );

    // other modes are skipped, other providers too
    fs::write(&exp, v.read(&exp).replace("mode: publish", "mode: import")).unwrap();
    let out = sync(&[]);
    assert!(
        out.stdout.contains("mode import is not built yet"),
        "{}",
        out.stdout
    );
    let out = v.run_with(
        &["sync"],
        None,
        &[("YAJNA_GDOC_CREDENTIALS", "/nonexistent")],
    );
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("yajna sync login"), "{}", out.stderr);
    // a refresh token Google no longer takes asks for a new sign-in, not an HTTP error
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let token_uri = format!("http://{}/token", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        use std::io::{Read, Write};
        let (mut s, _) = listener.accept().unwrap();
        // the whole request read before the answer: a socket closed with bytes unread
        // resets the connection, and the client sees that instead of the answer
        let mut got: Vec<u8> = Vec::new();
        let mut buf = [0; 4096];
        loop {
            let n = s.read(&mut buf).unwrap_or(0);
            got.extend_from_slice(&buf[..n]);
            let text = String::from_utf8_lossy(&got).to_string();
            if let Some(end) = text.find("\r\n\r\n") {
                let length = text[..end]
                    .lines()
                    .find_map(|l| {
                        l.to_ascii_lowercase()
                            .strip_prefix("content-length:")
                            .map(|v| v.trim().parse::<usize>().unwrap_or(0))
                    })
                    .unwrap_or(0);
                if got.len() >= end + 4 + length {
                    break;
                }
            }
            if n == 0 {
                break;
            }
        }
        let body = r#"{"error": "invalid_grant", "error_description": "Bad Request"}"#;
        let _ = write!(s, "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len());
        let _ = s.flush();
        let _ = s.shutdown(std::net::Shutdown::Write);
    });
    let creds = v.root.join("gdoc.json");
    fs::write(&creds, format!(r#"{{"client_id": "c", "client_secret": "s", "refresh_token": "r", "token_uri": "{token_uri}"}}"#)).unwrap();
    let out = v.run_with(
        &["sync"],
        None,
        &[("YAJNA_GDOC_CREDENTIALS", creds.to_str().unwrap())],
    );
    assert_eq!(out.code, 1);
    assert!(
        out.stderr
            .contains("has expired or was revoked; run `yajna sync login --client")
            && !out.stderr.contains("HTTP 400"),
        "{}",
        out.stderr
    );
}

#[test]
fn docs_go_where_asked_and_sync() {
    let v = vault();
    assert_eq!(v.run(&["new", "project", "Thesis"]).code, 0);
    // a thesis folder with an ordinary pandoc file already in it
    fs::create_dir_all(v.root.join("thesis")).unwrap();
    fs::write(
        v.root.join("thesis/chapter1.md"),
        "---\ntitle: Chapter 1\nbibliography: refs.bib\n---\nText.\n",
    )
    .unwrap();

    let out = v.run(&[
        "new",
        "doc",
        "Committee meeting",
        "--kind",
        "meeting",
        "--dir",
        "thesis/meetings",
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        out.stdout.trim(),
        "thesis/meetings/DOC-20261021-000001-committee-meeting.md"
    );
    assert!(
        out.stderr.contains("registered thesis/ under [docs]"),
        "{}",
        out.stderr
    );
    let cfg = v.read(&v.root.join("yajna.toml"));
    assert!(cfg.contains("\n[docs]\ndirs = [\"thesis\"]"), "{cfg}");
    let page = v.read(&v.path(&out));
    assert!(
        page.contains("kind: meeting\n")
            && page.contains("sync: {provider: gdoc, mode: publish}")
            && page.contains("### Actions")
            && page.contains("### Transcript"),
        "{page}"
    );
    let date = page
        .split("\ndate: ")
        .nth(1)
        .unwrap()
        .split(' ')
        .next()
        .unwrap();
    assert!(
        page.contains("project: PRJ-0001\n") && page.contains(&format!("\n## {date}\n")),
        "{page}"
    );
    fs::write(v.path(&out), page.replace("### Actions\nEach action as a checkbox with who and by when; `yajna tasks` lists the open ones.\n- [ ] \n", "### Actions\n- [ ] send the slides to the committee\n")).unwrap();

    // a second doc in the registered folder; the default location; the folder question
    let out = v.run(&[
        "new",
        "doc",
        "Budget",
        "--kind",
        "admin",
        "--dir",
        "thesis/admin",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!out.stderr.contains("registered"), "already covered");
    assert_eq!(
        v.read(&v.root.join("yajna.toml"))
            .matches("dirs = ")
            .count(),
        1
    );
    let out = v.run(&["new", "doc", "Lab rota"]);
    assert_eq!(
        out.stdout.trim(),
        "notes/docs/DOC-20261021-000003-lab-rota.md",
        "{}",
        out.stderr
    );
    assert!(v.read(&v.path(&out)).contains("kind: note "));
    let out = v.run_with(
        &["new"],
        None,
        &[(
            "YAJNA_ANSWERS",
            "doc\nVisa letter\nlogistics\nthesis/logistics",
        )],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout
            .contains("thesis/logistics/DOC-20261021-000004-visa-letter.md"),
        "{}",
        out.stdout
    );

    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("5 page(s)"),
        "the pandoc chapter is not a page: {}",
        out.stdout
    );
    assert!(v
        .run(&["tasks"])
        .stdout
        .contains("send the slides to the committee"));
    let out = v.run(&["sync", "--dry-run"]);
    assert!(
        out.stdout.contains(
            "thesis/meetings/DOC-20261021-000001-committee-meeting.md: create a new doc in thesis/meetings"
        ) && out.stdout.contains("notes/docs/DOC-20261021-000003-lab-rota.md: create a new doc in docs"),
        "{}",
        out.stdout
    );
    // docs outside the vault keep their repo path in Drive, and follow the page when it moves
    let (base, drive) = fake_drive();
    let env = [("YAJNA_GDOC_API", base.as_str()), ("YAJNA_GDOC_TOKEN", "t")];
    let out = v.run_with(&["sync"], None, &env);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let meeting = v
        .root
        .join("thesis/meetings/DOC-20261021-000001-committee-meeting.md");
    let doc_of = |p: &Path| {
        v.read(p)
            .split("doc_id: ")
            .nth(1)
            .unwrap()
            .split('}')
            .next()
            .unwrap()
            .to_string()
    };
    let meeting_doc = doc_of(&meeting);
    let rota_doc = doc_of(&v.root.join("notes/docs/DOC-20261021-000003-lab-rota.md"));
    assert_eq!(
        drive.lock().unwrap().path_of(&meeting_doc).as_deref(),
        Some("thesis/meetings")
    );
    assert_eq!(
        drive.lock().unwrap().path_of(&rota_doc).as_deref(),
        Some("docs")
    );
    fs::create_dir_all(v.root.join("thesis/archive")).unwrap();
    fs::rename(
        &meeting,
        v.root
            .join("thesis/archive/DOC-20261021-000001-committee-meeting.md"),
    )
    .unwrap();
    let out = v.run_with(&["sync"], None, &env);
    assert!(
        out.stdout.contains(
            "moved thesis/archive/DOC-20261021-000001-committee-meeting.md -> thesis/archive"
        ) && out.stdout.contains("1 moved"),
        "{}",
        out.stdout
    );
    assert_eq!(
        drive.lock().unwrap().path_of(&meeting_doc).as_deref(),
        Some("thesis/archive")
    );
    assert_eq!(drive.lock().unwrap().moves, 1);
    let site = v.root.join("site");
    assert_eq!(v.run(&["site", "--out", site.to_str().unwrap()]).code, 0);
    assert!(v.read(&site.join("index.html")).contains("<h2>Docs</h2>"));
    assert!(site.join("DOC-20261021-000001.html").is_file());

    assert_eq!(v.run(&["new", "doc", "X", "--dir", "../outside"]).code, 1);
    assert_eq!(
        v.run(&[
            "new",
            "experiment",
            "E",
            "--project",
            "PRJ-0001",
            "--dir",
            "thesis"
        ])
        .code,
        1
    );
}

#[test]
fn citations_resolve_in_the_page_bibliography_and_render_through_pandoc() {
    let v = vault();
    let out = v.run(&[
        "new", "doc", "Proposal", "--kind", "proposal", "--dir", "thesis",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = v.path(&out);
    // Zotero writes italics in titles as HTML
    let bib = "@article{shih2015cloning,\n title={A versatile microfluidic device for <i>Escherichia coli</i>},\n author={Shih, Steve and Moraes, Christopher},\n year={2015},\n journal={ACS Synth Biol}\n}\n";
    fs::write(v.root.join("thesis/refs.bib"), bib).unwrap();
    let text = v
        .read(&page)
        .replacen("\ntags: []\n", "\ntags: []\nbibliography: refs.bib\n", 1);
    fs::write(
        &page,
        format!("{text}\nBuilds on [@shih2015cloning].\n- [ ] ask the committee\n"),
    )
    .unwrap();
    // the page's own bibliography counts for validation
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    fs::write(&page, v.read(&page) + "And @nobody2020.\n").unwrap();
    let out = v.run(&["validate"]);
    assert!(
        out.stdout
            .contains("citation @nobody2020 not in references/library.bib or thesis/refs.bib"),
        "{}",
        out.stdout
    );
    fs::write(&page, v.read(&page).replace("And @nobody2020.\n", "")).unwrap();

    let (base, drive) = fake_drive();
    let env = [("YAJNA_GDOC_API", base.as_str()), ("YAJNA_GDOC_TOKEN", "t")];
    assert!(v
        .run(&["sync", "--dry-run"])
        .stdout
        .contains("citations through pandoc"));
    // without pandoc the page is skipped with the reason, and nothing else breaks
    let out = v.run_with(&["sync"], None, &[env[0], env[1], ("PATH", "/nonexistent")]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("rendering citations needs pandoc on PATH"),
        "{}",
        out.stdout
    );
    // with pandoc: author-year citations and a reference list, task state as characters.
    // The release workflow's runners have no pandoc; nix flake check always does
    if Command::new("pandoc").arg("--version").output().is_err() {
        eprintln!("pandoc is not on PATH: the rendering half of this test is skipped");
        return;
    }
    let out = v.run_with(&["sync"], None, &env);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("1 published"), "{}", out.stdout);
    let html = drive
        .lock()
        .unwrap()
        .docs
        .values()
        .next()
        .unwrap()
        .0
        .clone();
    assert!(
        html.contains("Shih and Moraes 2015")
            && html.contains(">References</h2>")
            && html.contains("A Versatile Microfluidic Device for <em><span>Escherichia</span> <span class=\"nocase\">coli</span></em>")
            && html.contains("<p style=\"margin-top:0;margin-bottom:8pt;line-height:1.3;font-size:10pt\">Shih, Steve")
            && !html.contains("csl-entry")
            && !html.contains("id=\"refs\"")
            && !html.contains("&lt;i&gt;")
            && html.contains("☐ ask the committee")
            && !html.contains("@shih2015cloning"),
        "{html}"
    );
    // a missing bibliography file is a validation problem
    fs::remove_file(v.root.join("thesis/refs.bib")).unwrap();
    let out = v.run(&["validate"]);
    assert!(
        out.stdout
            .contains("bibliography thesis/refs.bib does not exist"),
        "{}",
        out.stdout
    );
}

#[test]
fn adopt_makes_pages_of_existing_files() {
    let v = vault();
    assert_eq!(v.run(&["new", "project", "Thesis"]).code, 0);
    let bib = "@article{shih2015cloning,\n title={A versatile microfluidic device},\n author={Shih, Steve},\n year={2015}\n}\n";
    let adopt = |file: &Path, extra: &[&str]| {
        let f = file.to_str().unwrap().to_string();
        let mut a = vec!["adopt", f.as_str()];
        a.extend_from_slice(extra);
        v.run(&a)
    };

    // a plain markdown file with a .bib beside it: a proposal doc, kept where it is
    fs::create_dir_all(v.root.join("thesis/proposals")).unwrap();
    let src = v.root.join("thesis/proposals/g2a-proposal.md");
    fs::write(&src, "## Question\nWhy? [@shih2015cloning]\n").unwrap();
    fs::write(v.root.join("thesis/proposals/g2a-proposal.bib"), bib).unwrap();
    let out = adopt(&src, &["--kind", "proposal", "--dry-run"]);
    assert!(
        out.stdout
            .contains("would become a doc (proposal) titled \"g2a proposal\"")
            && out.stdout.contains("with bibliography g2a-proposal.bib"),
        "{}",
        out.stdout
    );
    assert!(src.is_file(), "a dry run changes nothing");
    let out = adopt(&src, &["--kind", "proposal", "--title", "G2A proposal"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        out.stdout.trim(),
        "thesis/proposals/DOC-20261021-000001-g2a-proposal.md"
    );
    assert!(!src.exists());
    let page = v.read(&v.path(&out));
    assert!(
        page.contains("title: G2A proposal\n")
            && page.contains("kind: proposal")
            && page.contains("sync: {provider: gdoc, mode: publish}")
            && page.contains(
                "bibliography: g2a-proposal.bib\n---\n\n## Question\nWhy? [@shih2015cloning]\n"
            )
            && !page.contains("## Purpose"),
        "{page}"
    );
    assert!(v
        .read(&v.root.join("yajna.toml"))
        .contains("dirs = [\"thesis\"]"));
    assert_eq!(adopt(&v.path(&out), &[]).code, 1, "already a page");

    // a pandoc file: its own keys stay, title is the page's, author becomes authors
    let src = v.root.join("thesis/chapter2.md");
    fs::write(
        &src,
        "---\ntitle: \"Chapter 2: methods\"\nauthor: Ank Kumar\nlang: en-GB\n---\n# Chapter 2: methods\n\nText.\n",
    )
    .unwrap();
    let out = adopt(&src, &["--kind", "report"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = v.read(&v.path(&out));
    assert!(
        page.contains("title: \"Chapter 2: methods\"")
            && page.contains("\nauthors: Ank Kumar\n")
            && page.contains("\nlang: en-GB\n")
            && page.ends_with("---\n\nText.\n"),
        "{page}"
    );

    // other types move to where they live; their flags work as for `new`
    fs::create_dir_all(v.root.join("old")).unwrap();
    let src = v.root.join("old/pcr.md");
    fs::write(&src, "# PCR\n\n## Steps\n1. Mix. {duration: 5m}\n").unwrap();
    let out = adopt(&src, &["--type", "protocol", "--kind", "compute"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stdout.trim(), "notes/protocols/PRO-0001-pcr.md");
    assert!(v.read(&v.path(&out)).contains("\nkind: compute "));
    let src = v.root.join("old/spike.md");
    fs::write(&src, "Tried a thing.\n").unwrap();
    assert_eq!(
        adopt(&src, &["--type", "experiment"]).code,
        1,
        "needs --project"
    );
    let out = adopt(&src, &["--type", "experiment", "--project", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out
        .stdout
        .contains("notes/projects/PRJ-0001-thesis/experiments/EXP-"));

    // frontmatter yajna writes itself is refused before anything is made
    let src = v.root.join("old/done.md");
    fs::write(&src, "---\nstatus: done\n---\nx\n").unwrap();
    let out = adopt(&src, &[]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("sets status"), "{}", out.stderr);
    assert!(src.is_file());
    assert_eq!(adopt(Path::new("/etc/hosts"), &[]).code, 1);

    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
}
