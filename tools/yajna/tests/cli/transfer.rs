use std::fs;
use std::io::Write;
use std::path::PathBuf;

use crate::common::*;

#[test]
fn ref_and_citation_check() {
    let v = vault();
    fs::create_dir_all(v.root.join("references")).unwrap();
    fs::write(
        v.root.join("references/library.bib"),
        "@article{shih2015cloning,\n  title = {Cloning on a {Chip}},\n  author = {Shih, Steve and Goyal, Garima},\n  year = {2015},\n  doi = {10.1021/acs.analchem.5b01905},\n  journal = {Analytical Chemistry}\n}\n",
    )
    .unwrap();
    fs::write(v.root.join("yajna.toml"), "author = \"tester\"\nvault = \"notes\"\ntimezone = \"UTC\"\nbibliography = \"references/library.bib\"\n").unwrap();
    let out = v.run(&["ref", "shih2015cloning", "--note"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("Cloning on a Chip"), "{}", out.stdout);
    let note = v.root.join("notes/references/shih2015cloning.md");
    assert!(note.is_file());
    let text = v.read(&note);
    assert!(text.contains("doi: 10.1021/acs.analchem.5b01905"));
    assert!(text.contains("year: 2015"));
    fs::write(
        &note,
        text.replace("[[PRJ-0001]]", "") + "\nBuilds on [@shih2015cloning] and @nobody2020.\n",
    )
    .unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout
            .contains("citation @nobody2020 not in references/library.bib"),
        "{}",
        out.stdout
    );
    assert!(!out.stdout.contains("shih2015cloning not in"));
    assert_eq!(v.run(&["ref", "nobody2020"]).code, 1);
}

#[test]
fn export_bundles_what_changed_since_the_last_export() {
    let v = git_lab();
    let out_dir = v.root.join("eln");
    let out = |args: &[&str]| {
        let mut a = vec!["export", "--out", out_dir.to_str().unwrap()];
        a.extend_from_slice(args);
        v.run(&a)
    };
    // the first export takes everything
    let r = out(&[]);
    assert_eq!(r.code, 0, "{}{}", r.stdout, r.stderr);
    assert!(r.stdout.contains("2 page(s), all pages"), "{}", r.stdout);
    let bundles: Vec<PathBuf> = fs::read_dir(&out_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    assert_eq!(bundles.len(), 1);
    let b = &bundles[0];
    let name = b.file_name().unwrap().to_string_lossy().to_string();
    assert!(name.starts_with("eln-yajna-"), "{name}");
    assert!(out_dir.join(format!("{name}.tar.gz")).is_file());
    for f in [
        "index.html",
        "manifest.json",
        "SHA256SUMS",
        "PRJ-0001.html",
        "EXP-20261021-000001.html",
    ] {
        assert!(b.join(f).is_file(), "{f}");
    }
    assert!(b
        .join("source/notes/projects/PRJ-0001-toy/README.md")
        .is_file());
    let manifest: serde_json::Value =
        serde_json::from_str(&v.read(&b.join("manifest.json"))).unwrap();
    let head = git(&v.root, &["rev-parse", "HEAD"]);
    assert_eq!(manifest["commit"], head.trim());
    assert_eq!(manifest["pages"].as_array().unwrap().len(), 2);
    let sums = v.read(&b.join("SHA256SUMS"));
    assert!(
        sums.contains("  EXP-20261021-000001.html\n") && sums.contains("  manifest.json\n"),
        "{sums}"
    );
    assert!(
        fs::metadata(b.join("index.html"))
            .unwrap()
            .permissions()
            .readonly(),
        "read-only"
    );
    let record = v.root.join("notes/exports.tsv");
    assert!(v
        .read(&record)
        .starts_with("exported_at\tcommit\tbundle\tpages\tselection\n"));

    // uncommitted changes are refused, so a bundle always matches its commit
    let r = out(&[]);
    assert_eq!(r.code, 1, "exports.tsv itself is uncommitted");
    assert!(r.stderr.contains("uncommitted changes"), "{}", r.stderr);
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "export recorded"]);
    let r = out(&[]);
    assert_eq!(r.code, 0);
    assert!(r.stdout.contains("nothing to export"), "{}", r.stdout);

    // a change to a page and to a run's sidecar exports just those pages
    let exp = first_md(&v.root.join("notes/projects/PRJ-0001-toy/experiments"));
    fs::write(
        &exp,
        v.read(&exp)
            + "\nSee [[PRJ-0001]] and [[EXP-20261021-000002]] and `[[EXP-20261021-000009]]`.\n",
    )
    .unwrap();
    assert_eq!(
        v.run(&["new", "experiment", "Second", "--project", "PRJ-0001"])
            .code,
        0
    );
    // keep the project page out of this export: new listed the experiment on it
    git(
        &v.root,
        &["checkout", "--", "notes/projects/PRJ-0001-toy/README.md"],
    );
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "work"]);
    let r = out(&["--dry-run"]);
    assert!(
        r.stdout
            .contains("2 page(s) would be exported (changed since"),
        "{}",
        r.stdout
    );
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let r = out(&[]);
    assert_eq!(r.code, 0, "{}{}", r.stdout, r.stderr);
    let newest = fs::read_dir(&out_dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p != b)
        .max()
        .unwrap();
    let html = v.read(&newest.join("EXP-20261021-000001.html"));
    assert!(
        html.contains("<a href=\"EXP-20261021-000002.html\">EXP-20261021-000002</a>"),
        "in the bundle: linked"
    );
    assert!(
        !html.contains("PRJ-0001.html") && html.contains("PRJ-0001"),
        "outside the bundle: plain text"
    );
    assert!(
        html.contains("<code>[[EXP-20261021-000009]]</code>"),
        "code spans untouched"
    );
    assert!(!newest.join("PRJ-0001.html").exists());
    assert_eq!(v.read(&record).lines().count(), 3);

    // named pages, and errors
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "second export"]);
    let r = out(&["PRJ-0001", "--dry-run"]);
    assert!(
        r.stdout
            .contains("1 page(s) would be exported (named: PRJ-0001)"),
        "{}",
        r.stdout
    );
    assert_eq!(out(&["EXP-0099"]).code, 1);
}

#[test]
fn import_benchling_genbank_and_entries() {
    let v = vault();
    assert_eq!(v.run(&["new", "project", "Cloning"]).code, 0);
    let src = v.root.join("export");
    fs::create_dir_all(src.join("seq")).unwrap();
    fs::write(
        src.join("seq/plasmids.gb"),
        "LOCUS       pYJ001        2686 bp    DNA     circular SYN 19-OCT-2026\nDEFINITION  pUC19 backbone with sfGFP.\nFEATURES             Location/Qualifiers\n     CDS             100..817\n                     /label=\"sfGFP\"\nORIGIN\n        1 tcgcgcgttt\n//\nLOCUS       pYJ002        3000 bp    DNA     circular SYN 19-OCT-2026\n//\n",
    )
    .unwrap();
    fs::write(
        src.join("entry.json"),
        r#"{"id": "etr_abc", "displayId": "EXP123", "name": "Cloning sfGFP: day one",
            "createdAt": "2026-03-04T10:00:00Z", "modifiedAt": "2026-03-05T12:00:00Z",
            "creator": {"handle": "ank", "name": "Ankur"}, "webURL": "https://x.benchling.com/e/etr_abc",
            "days": [{"date": "2026-03-04", "notes": [
                {"type": "text", "text": "Digest with @EcoRI, ask @sam"},
                {"type": "list_checkbox", "checked": true, "text": "gel run"},
                {"type": "list_checkbox", "checked": false, "text": "sequence"},
                {"type": "table", "table": {"name": "Gel", "columnLabels": ["lane", "band"], "rows": [{"cells": [{"text": "1"}, {"text": "2.7 kb"}]}]}},
                {"type": "registration_table"}]}]}"#,
    )
    .unwrap();
    let srcs = src.to_str().unwrap();
    let out = v.run(&[
        "import",
        "benchling",
        srcs,
        "--project",
        "PRJ-0001",
        "--dry-run",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("would import 3"), "{}", out.stdout);
    assert!(!v.root.join("notes/materials/MAT-0001-pyj001.md").exists());

    let out = v.run(&["import", "benchling", srcs, "--project", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("imported 3, skipped 0"),
        "{}",
        out.stdout
    );
    let mat = v.read(&v.root.join("notes/materials/MAT-0001-pyj001.md"));
    assert!(
        mat.contains("kind: plasmid")
            && mat.contains("benchling: genbank:pYJ001")
            && mat.contains("source: Benchling"),
        "{mat}"
    );
    assert!(
        mat.contains("pUC19 backbone with sfGFP. 2686 bp circular DNA."),
        "{mat}"
    );
    assert!(mat.contains("| CDS | sfGFP | 100..817 |"), "{mat}");
    let gb = v.read(&v.root.join("notes/materials/MAT-0001/pyj001.gb"));
    assert!(
        gb.starts_with("LOCUS       pYJ001")
            && gb.trim_end().ends_with("//")
            && !gb.contains("pYJ002")
    );
    let exp = v.read(&v.root.join(
        "notes/projects/PRJ-0001-cloning/experiments/EXP-20261021-000001-cloning-sfgfp-day-one.md",
    ));
    assert!(
        exp.contains("title: \"Cloning sfGFP: day one\"") && exp.contains("status: concluded\n"),
        "{exp}"
    );
    assert!(
        exp.contains("created: 2026-03-04\n") && exp.contains("benchling: entry:etr_abc"),
        "{exp}"
    );
    assert!(
        exp.contains("## 2026-03-04\n") && exp.contains("&#64;EcoRI"),
        "{exp}"
    );
    assert!(exp.contains("- [x] gel run\n- [ ] sequence\n"), "{exp}");
    assert!(
        exp.contains("| 1 | 2.7 kb |") && exp.contains("`registration_table` part is not imported"),
        "{exp}"
    );
    // an import is the past: what Benchling does not have is still to be written, and
    // `--since` lets the notebook pass while it is
    let out = v.run(&["validate"]);
    assert!(
        out.code == 1
            && out.stdout.contains("concluded without an outcome")
            && out.stdout.contains("concluded with no Conclusion written"),
        "{}",
        out.stdout
    );
    let out = v.run(&["validate", "--since", "2026-10-01"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    // a second import changes nothing
    let out = v.run(&["import", "benchling", srcs, "--project", "PRJ-0001"]);
    assert!(
        out.stdout.contains("imported 0, skipped 3"),
        "{}",
        out.stdout
    );
    // entries need a project; junk is refused
    let out = v.run(&[
        "import",
        "benchling",
        src.join("entry.json").to_str().unwrap(),
    ]);
    assert_eq!(
        out.code, 0,
        "already imported entries need nothing: {}",
        out.stderr
    );
    fs::write(src.join("other.json"), r#"{"id": "etr_new", "name": "N"}"#).unwrap();
    let out = v.run(&[
        "import",
        "benchling",
        src.join("other.json").to_str().unwrap(),
    ]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("--project"), "{}", out.stderr);
    fs::write(src.join("bad.json"), r#"{"x": 1}"#).unwrap();
    assert_eq!(
        v.run(&[
            "import",
            "benchling",
            src.join("bad.json").to_str().unwrap(),
            "--project",
            "PRJ-0001"
        ])
        .code,
        1
    );
}

/// A stand-in for doi.org and Crossref: one DOI, and a search that finds one paper.
fn refs_stub() -> String {
    use std::io::{BufRead, BufReader};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        for s in listener.incoming() {
            let Ok(mut s) = s else { continue };
            let mut r = BufReader::new(s.try_clone().unwrap());
            let (mut first, mut accept) = (String::new(), String::new());
            r.read_line(&mut first).unwrap();
            loop {
                let mut h = String::new();
                if r.read_line(&mut h).unwrap() == 0 || h == "\r\n" {
                    break;
                }
                if let Some(v) = h.to_lowercase().strip_prefix("accept:") {
                    accept = v.trim().to_string();
                }
            }
            let path = first.split_whitespace().nth(1).unwrap_or("").to_string();
            let body = if path.starts_with("/10.1000/real") && accept.contains("csl") {
                r#"{"title":"Cloning on a Chip","issued":{"date-parts":[[2016]]},"container-title":"Analytical Chemistry"}"#.to_string()
            } else if path.starts_with("/10.1000/real") {
                "@article{Shih_2016, title={Cloning on a Chip}, year={2016}, DOI={10.1000/real}}"
                    .to_string()
            } else if path.starts_with("/works") {
                r#"{"message":{"items":[{"title":["Deep Residual Learning for Image Recognition"],"DOI":"10.1000/resnet","issued":{"date-parts":[[2016]]}}]}}"#.to_string()
            } else {
                let _ = s.write_all(
                    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                );
                continue;
            };
            let _ = s.write_all(
                format!(
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .as_bytes(),
            );
            let _ = s.shutdown(std::net::Shutdown::Both);
        }
    });
    format!("http://{addr}")
}

/// checkrefs resolves each cited entry's DOI or searches its title, fails what does not
/// match, skips what is cited by URL, and --update rewrites an entry from its DOI keeping
/// its key and every other entry.
#[test]
fn checkrefs_checks_what_pages_cite_and_updates_keeping_keys() {
    let v = vault();
    let url = refs_stub();
    fs::create_dir_all(v.root.join("references")).unwrap();
    let bib = "@article{shih,\n  title = {Cloning on a {Chip}},\n  year = {2015},\n  doi = {10.1000/real}\n}\n\n\
@article{resnet,\n  title = {Deep residual learning for image recognition},\n  year = {2016}\n}\n\n\
@article{invented,\n  title = {Quantum entanglement of yeast colonies},\n  year = {2024}\n}\n\n\
@misc{tool,\n  title = {A tool},\n  howpublished = {\\url{https://example.org}}\n}\n\n\
@article{gone,\n  title = {Gone},\n  doi = {10.1000/missing}\n}\n";
    fs::write(v.root.join("references/library.bib"), bib).unwrap();
    assert_eq!(v.run(&["new", "project", "Refs"]).code, 0);
    let page = fs::read_dir(v.root.join("notes/projects"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
        .join("README.md");
    let text = fs::read_to_string(&page).unwrap() + "\nSee [@shih] and @resnet, and `@notacite`.\n";
    fs::write(&page, text).unwrap();
    let env = [
        ("YAJNA_DOI_URL", url.as_str()),
        ("YAJNA_CROSSREF_URL", url.as_str()),
    ];

    // the page's two citations: one resolved by its DOI, one found by its title
    let out = v.run_with(&["checkrefs"], None, &env);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("2 key(s) cited") && out.stdout.contains("2/2 references check out"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("note: the entry says 2015, the DOI 2016"),
        "{}",
        out.stdout
    );

    // the whole bib: the invented paper and the dead DOI fail, the tool cited by URL is skipped
    let out = v.run_with(
        &["checkrefs", "references/library.bib", "--json"],
        None,
        &env,
    );
    assert_eq!(out.code, 1, "{}", out.stderr);
    let rows: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let verdict = |k: &str| {
        rows.as_array()
            .unwrap()
            .iter()
            .find(|r| r["key"] == k)
            .map(|r| r["verdict"].as_str().unwrap().to_string())
    };
    assert_eq!(verdict("shih").as_deref(), Some("ok"));
    assert_eq!(verdict("resnet").as_deref(), Some("ok"));
    assert_eq!(verdict("invented").as_deref(), Some("fail"), "{rows}");
    assert_eq!(verdict("tool").as_deref(), Some("skip"), "{rows}");
    assert_eq!(verdict("gone").as_deref(), Some("fail"), "{rows}");

    // --update: from its DOI, under its own key; the rest as they were
    let out = v.run_with(
        &["checkrefs", "references/library.bib", "--update"],
        None,
        &env,
    );
    assert_eq!(out.code, 1);
    let after = fs::read_to_string(v.root.join("references/library.bib")).unwrap();
    assert!(
        after.contains("@article{shih, title={Cloning on a Chip}, year={2016}"),
        "{after}"
    );
    assert!(!after.contains("Shih_2016"), "{after}");
    for kept in [
        "@article{resnet,",
        "@article{invented,",
        "@misc{tool,",
        "@article{gone,",
    ] {
        assert!(after.contains(kept), "{kept} lost: {after}");
    }
    // --update needs a .bib
    assert_eq!(v.run_with(&["checkrefs", "--update"], None, &env).code, 1);
}
