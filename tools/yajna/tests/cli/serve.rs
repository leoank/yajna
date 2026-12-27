use std::fs;
use std::process::Stdio;

use crate::common::*;

/// Start `yajna <args> --port 0 --out <root>/site` and return the child and its address.
fn spawn_server(v: &Vault, args: &[&str]) -> (std::process::Child, String) {
    spawn_server_with(v, args, &[])
}

fn spawn_server_with(
    v: &Vault,
    args: &[&str],
    env: &[(&str, &str)],
) -> (std::process::Child, String) {
    use std::io::{BufRead, BufReader};
    let mut child = yajna(&v.root.join(".cache"))
        .envs(env.iter().copied())
        .arg("--root")
        .arg(&v.root)
        .args(args)
        .args(["--port", "0"])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let url = loop {
        let line = lines.next().unwrap().unwrap();
        if let Some(rest) = line.strip_prefix("serving http://") {
            break rest
                .split(' ')
                .next()
                .unwrap()
                .trim_end_matches('/')
                .to_string();
        }
    };
    (child, url)
}

#[test]
fn serve_answers_http_rerenders_and_checks_the_host() {
    let v = indexed_lab();
    let (mut child, addr) = spawn_server(&v, &["serve", "--host", "box.tail1234.ts.net"]);
    let get = |path: &str| http_get(&addr, "localhost:8765", path);
    let app = get("/");
    assert!(
        app.starts_with("HTTP/1.1 200 OK") && app.contains("assets/app-"),
        "{app}"
    );
    assert!(get("/nope").starts_with("HTTP/1.1 404"));
    assert!(
        get("/../yajna.toml").starts_with("HTTP/1.1 404"),
        "no traversal"
    );
    assert!(
        get("/..%2Fyajna.toml").starts_with("HTTP/1.1 404"),
        "no encoded traversal"
    );
    // DNS rebinding: a page elsewhere reaching the port by another name is refused
    let foreign = http_get(&addr, "evil.example", "/");
    assert!(foreign.starts_with("HTTP/1.1 403"), "{foreign}");
    assert!(!foreign.contains("Archaeal"));
    assert!(http_get(&addr, "box.tail1234.ts.net", "/").starts_with("HTTP/1.1 200"));
    // a change in the vault shows up on the next request
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(v.run(&["new", "equipment", "Spinning disk"]).code, 0);
    assert!(
        get("/api/pages/EQP-0001").contains("Spinning disk"),
        "read again after a change"
    );
    child.kill().unwrap();
    let _ = child.wait();

    // `site --serve` is the same server
    let (mut child, addr) = spawn_server(&v, &["site", "--serve"]);
    assert!(http_get(&addr, "127.0.0.1", "/api/pages/EQP-0001").contains("Spinning disk"));
    assert!(http_get(&addr, "evil.example", "/").starts_with("HTTP/1.1 403"));
    child.kill().unwrap();
    let _ = child.wait();
}

#[test]
fn serve_git_api_says_what_is_changed_staged_and_committed() {
    let v = indexed_lab();
    git(&v.root, &["init", "-q", "-b", "main"]);
    git(&v.root, &["add", "."]);
    git(&v.root, &["commit", "-q", "-m", "the lab"]);
    let exp = v.root.join("notes").join(
        fs::read_dir(v.root.join("notes/projects"))
            .unwrap()
            .flatten()
            .next()
            .unwrap()
            .path()
            .strip_prefix(v.root.join("notes"))
            .unwrap(),
    );
    let readme = exp.join("README.md");
    let rel = readme
        .strip_prefix(&v.root)
        .unwrap()
        .to_string_lossy()
        .to_string();
    fs::write(
        &readme,
        fs::read_to_string(&readme).unwrap() + "\nA line from an agent.\n",
    )
    .unwrap();
    fs::write(v.root.join("notes/scratch.md"), "untracked\n").unwrap();
    let (mut child, addr) = spawn_server(&v, &["serve"]);

    let (status, s) = api_json(&addr, "/api/git/status?path=notes");
    assert!(status.contains("200"), "{status} {s}");
    assert_eq!(s["branch"], "main");
    assert_eq!(s["unstaged"][0]["rel"], rel.as_str(), "{s}");
    assert_eq!(
        s["unstaged"][0]["path"],
        rel.as_str(),
        "the vault root shows it at its own path"
    );
    // untracked; the server writes no site of its own any more (ADR-0054)
    let untracked = s["untracked"].as_array().unwrap();
    let scratch = untracked
        .iter()
        .find(|c| c["rel"] == "notes/scratch.md")
        .unwrap();
    assert_eq!(scratch["path"], "notes/scratch.md");
    assert!(
        !untracked
            .iter()
            .any(|c| c["rel"].as_str().unwrap().starts_with("site/")),
        "{s}"
    );
    let (_, l) = api_json(&addr, "/api/git/log?path=notes");
    assert_eq!(l["items"][0]["subject"], "the lab");
    let (_, d) = api_json(&addr, &format!("/api/git/diff?path={rel}"));
    assert!(
        d["diff"]
            .as_str()
            .unwrap()
            .contains("+A line from an agent."),
        "{d}"
    );
    let (status, _, body) = http_req(&addr, &format!("/api/git/file?path={rel}&at=HEAD"), &[]);
    assert!(status.contains("200") && !String::from_utf8_lossy(&body).contains("from an agent"));
    // the changes view is the viewer's app, at a page of its own
    let (status, _, body) = http_req(&addr, "/files/changes?wt=main", &[]);
    assert!(
        status.contains("200") && String::from_utf8_lossy(&body).contains("assets/app-"),
        "{status}"
    );
    // without --review the git writes are refused (ADR-0040)
    let (status, body) = http(
        &addr,
        "POST",
        "/api/git/stage",
        &[
            ("Content-Type", "application/json"),
            ("Origin", &format!("http://{addr}")),
        ],
        &format!("{{\"path\":\"{rel}\"}}"),
    );
    assert_eq!(status, 403, "{body}");
    child.kill().unwrap();
    let _ = child.wait();
}

#[test]
fn serve_serves_every_worktree_under_its_branch() {
    let v = indexed_lab();
    git(&v.root, &["init", "-q", "-b", "main"]);
    fs::write(v.root.join(".gitignore"), "/.cache/\n/site/\n").unwrap();
    git(&v.root, &["add", "."]);
    git(&v.root, &["commit", "-q", "-m", "the lab"]);
    // an agent's branch in a worktree of its own, with a page main does not have
    let elsewhere = tempfile::tempdir().unwrap();
    let topic = elsewhere.path().join("topic");
    git(
        &v.root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "lab/topic",
            topic.to_str().unwrap(),
        ],
    );
    let out = yajna(&v.root.join(".cache"))
        .args([
            "--root",
            topic.to_str().unwrap(),
            "new",
            "equipment",
            "Confocal on the branch",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let (mut child, addr) = spawn_server(&v, &["serve"]);

    // the list: both, which one is served here, and what is uncommitted in each
    let (status, l) = api_json(&addr, "/api/worktrees");
    assert!(status.contains("200"), "{status} {l}");
    let wts = l["worktrees"].as_array().unwrap();
    assert_eq!(wts.len(), 2, "{l}");
    let main = wts.iter().find(|w| w["name"] == "main").unwrap();
    let branch = wts.iter().find(|w| w["name"] == "lab/topic").unwrap();
    assert_eq!(
        (main["current"].as_bool(), branch["current"].as_bool()),
        (Some(true), Some(false))
    );
    assert_eq!(branch["url"], "w/lab%2Ftopic/");
    assert_eq!(branch["untracked"], 1, "{branch}");
    assert_eq!(main["untracked"], 0, "{main}");

    // everything a server of one checkout serves, for the branch under its prefix
    let page = http_get(&addr, "localhost", "/w/lab%2Ftopic/api/pages/EQP-0001");
    assert!(
        page.starts_with("HTTP/1.1 200") && page.contains("Confocal on the branch"),
        "{page}"
    );
    assert!(
        http_get(&addr, "localhost", "/api/pages/EQP-0001").starts_with("HTTP/1.1 404"),
        "not on main"
    );
    let (_, info) = api_json(&addr, "/w/lab%2Ftopic/api/info");
    assert_eq!(info["version"], env!("CARGO_PKG_VERSION"));
    let (_, s) = api_json(&addr, "/w/lab%2Ftopic/api/git/status?path=notes");
    assert_eq!(s["branch"], "lab/topic");
    assert!(
        s["untracked"][0]["rel"]
            .as_str()
            .unwrap()
            .starts_with("notes/equipment/EQP-0001"),
        "{s}"
    );
    let (status, _, _) = http_req(&addr, "/w/lab%2Ftopic/files/", &[]);
    assert!(status.contains("200"), "{status}");
    // the bare prefix goes to its slash form; an unknown worktree is not found
    let (status, headers, _) = http_req(&addr, "/w/lab%2Ftopic", &[]);
    assert!(
        status.contains("308") && headers.contains("location: lab%2ftopic/"),
        "{status} {headers}"
    );
    assert!(http_get(&addr, "localhost", "/w/nope/").starts_with("HTTP/1.1 404"));
    // the Host check covers the worktrees too
    assert!(
        http_get(&addr, "evil.example", "/w/lab%2Ftopic/api/pages/EQP-0001")
            .starts_with("HTTP/1.1 403")
    );

    // a worktree removed goes from the list once it is read again
    git(
        &v.root,
        &["worktree", "remove", "--force", topic.to_str().unwrap()],
    );
    std::thread::sleep(std::time::Duration::from_millis(3100));
    let (_, l) = api_json(&addr, "/api/worktrees");
    assert_eq!(l["worktrees"].as_array().unwrap().len(), 1, "{l}");
    assert!(http_get(&addr, "localhost", "/w/lab%2Ftopic/").starts_with("HTTP/1.1 404"));
    child.kill().unwrap();
    let _ = child.wait();

    // [serve] worktrees = "this": the checkout it runs in only
    let toml = fs::read_to_string(v.root.join("yajna.toml")).unwrap();
    fs::write(
        v.root.join("yajna.toml"),
        format!("{toml}\n[serve]\nworktrees = \"this\"\n"),
    )
    .unwrap();
    let (mut child, addr) = spawn_server(&v, &["serve"]);
    assert!(api_json(&addr, "/api/worktrees").0.contains("404"));
    child.kill().unwrap();
    let _ = child.wait();
    fs::write(
        v.root.join("yajna.toml"),
        format!("{toml}\n[serve]\nworktrees = \"some\"\n"),
    )
    .unwrap();
    let out = v.run(&["validate"]);
    assert!(
        out.stdout.contains("[serve] worktrees") || out.stderr.contains("[serve] worktrees"),
        "{}{}",
        out.stdout,
        out.stderr
    );
}

#[test]
fn serve_review_stages_and_commits_from_the_changes_view() {
    use std::io::BufRead;
    let v = indexed_lab();
    git(&v.root, &["init", "-q", "-b", "main"]);
    fs::write(v.root.join(".gitignore"), "/.cache/\n/site/\n").unwrap();
    git(&v.root, &["add", "."]);
    git(&v.root, &["commit", "-q", "-m", "the lab"]);
    fs::write(v.root.join("notes/scratch.md"), "an agent's note\n").unwrap();
    let mut child = yajna(&v.root.join(".cache"))
        .arg("--root")
        .arg(&v.root)
        .args(["serve", "--review", "--port", "0"])
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let url = std::io::BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map(|l| l.unwrap())
        .find_map(|l| l.strip_prefix("reviews, writable: ").map(str::to_string))
        .unwrap();
    let (addr, token) = url
        .strip_prefix("http://")
        .unwrap()
        .split_once("/?token=")
        .map(|(a, t)| (a.to_string(), t.to_string()))
        .unwrap();
    let origin = format!("http://{addr}");
    let headers = [
        ("Content-Type", "application/json"),
        ("Origin", origin.as_str()),
        ("X-Yajna-Token", token.as_str()),
    ];

    let (status, body) = http(
        &addr,
        "POST",
        "/api/git/stage",
        &headers,
        "{\"path\":\"notes/scratch.md\"}",
    );
    assert_eq!(status, 200, "{body}");
    let st: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(st["staged"][0]["rel"], "notes/scratch.md", "{st}");
    let tree = st["tree"].as_str().unwrap();
    let (status, body) = http(
        &addr,
        "POST",
        "/api/git/commit",
        &headers,
        &format!(
            "{{\"path\":\"notes\",\"message\":\"an agent's note, kept\",\"tree\":\"{tree}\"}}"
        ),
    );
    assert_eq!(status, 200, "{body}");
    assert_eq!(
        git(&v.root, &["log", "-1", "--format=%s"]).trim(),
        "an agent's note, kept"
    );
    // a review is opened for a branch, not for the base itself
    let (status, body) = http(
        &addr,
        "POST",
        "/api/reviews",
        &headers,
        "{\"branch\":\"main\"}",
    );
    assert!(
        status == 422 && body.contains("is the base"),
        "{status} {body}"
    );
    assert!(git(&v.root, &["status", "--porcelain", "--", "notes"])
        .trim()
        .is_empty());
    child.kill().unwrap();
    let _ = child.wait();
}

/// ADR-0055: a served notebook's index follows its watcher: one walk at the start, then only
/// the paths that changed, every change made before a request seen by it; a directory made
/// is walked.
#[test]
fn serve_keeps_the_index_from_the_watcher_without_walking_per_request() {
    let v = indexed_lab();
    let trace = v.root.join(".trace");
    let t = trace.to_string_lossy().to_string();
    let (mut child, addr) = spawn_server_with(
        &v,
        &["serve"],
        &[("YAJNA_TRACE_INDEX", &t), ("YAJNA_RECONCILE_SECS", "3600")],
    );
    let walks = || {
        fs::read_to_string(&trace)
            .unwrap_or_default()
            .lines()
            .filter(|l| *l == "walk")
            .count()
    };
    for _ in 0..3 {
        let (status, _) = api_json(&addr, "/api/pages/PRJ-0001");
        assert!(status.contains("200"), "{status}");
    }
    // the watcher is set up in the background: a request before it is ready walks; once it
    // is, nothing walks until something needs it
    let kept = std::time::Instant::now() + std::time::Duration::from_secs(30);
    let mut before = walks();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(200));
        let _ = api_json(&addr, "/api/pages/PRJ-0001");
        if walks() == before || std::time::Instant::now() > kept {
            break;
        }
        before = walks();
    }
    // an edit, seen by the very next request
    let mat = v.root.join("notes/materials/MAT-0001-strain-xyz.md");
    fs::write(
        &mat,
        v.read(&mat)
            .replace("title: Strain xyz", "title: Strain xyz, edited"),
    )
    .unwrap();
    let (_, m) = api_json(&addr, "/api/pages/MAT-0001");
    assert_eq!(m["title"], "Strain xyz, edited", "{m}");
    // a page removed
    let eqp = v.run(&["new", "equipment", "Short-lived"]);
    let (status, _) = api_json(&addr, "/api/pages/EQP-0001");
    assert!(status.contains("200"), "{status}");
    fs::remove_file(v.path(&eqp)).unwrap();
    assert!(api_json(&addr, "/api/pages/EQP-0001").0.contains("404"));
    assert_eq!(
        walks(),
        before,
        "{}",
        fs::read_to_string(&trace).unwrap_or_default()
    );
    // a directory made with a page in it: walked
    let dir = v.root.join("notes/equipment/moved");
    fs::create_dir_all(&dir).unwrap();
    fs::write(
        dir.join("EQP-0009-scope.md"),
        "---\nid: EQP-0009\ntype: equipment\ntitle: Scope\n---\n",
    )
    .unwrap();
    let (status, e) = api_json(&addr, "/api/pages/EQP-0009");
    assert!(status.contains("200"), "{status} {e}");
    assert!(
        walks() > before,
        "{}",
        fs::read_to_string(&trace).unwrap_or_default()
    );
    child.kill().unwrap();
    let _ = child.wait();
}

/// ADR-0059: a page has one address. The ones this server had before the app lead to it, under any
/// prefix, and a link in a page's text is the app's own, however it was written.
#[test]
fn the_classic_addresses_lead_to_the_app() {
    let v = indexed_lab();
    let prj = walk(&v.root.join("notes/projects"))
        .into_iter()
        .find(|p| p.ends_with("README.md"))
        .unwrap();
    let old = "\n[by hand](EXP-20261021-000001.html) and [a file](files/#notes/tasks.md), \\
               [[EXP-20261021-000001]], @shih2015cloning, [no page](nope.html), \
               [beside](files/data.csv), [beside](reviews/x.md)\n";
    fs::write(&prj, v.read(&prj) + old).unwrap();
    let (mut child, addr) = spawn_server(&v, &["serve"]);
    for (path, to) in [
        ("/PRJ-0001.html", "p/PRJ-0001"),
        ("/ref-shih2015cloning.html", "p/@shih2015cloning"),
        ("/index.html", "./"),
        ("/log.html", "log"),
        ("/tasks.html", "tasks"),
    ] {
        let (status, headers, _) = http_req(&addr, path, &[]);
        assert!(status.contains("308"), "{path}: {status}");
        // http_req gives the headers in lower case
        let line = format!("location: {}", to.to_lowercase());
        assert!(headers.lines().any(|l| l == line), "{path}: {headers}");
    }
    let (_, pr) = api_json(&addr, "/api/pages/PRJ-0001");
    let html = pr["html"].as_str().unwrap();
    for link in [
        r#"<a href="p/EXP-20261021-000001">by hand</a>"#,
        r#"<a href="files/notes/tasks.md">a file</a>"#,
        r#"<a href="p/EXP-20261021-000001">EXP-20261021-000001</a>"#,
        r#"<a href="p/@shih2015cloning">@shih2015cloning</a>"#,
        r#"<a href="nope.html">no page</a>"#,
        r#"<a href="./files/data.csv">beside</a>"#,
        r#"<a href="./reviews/x.md">beside</a>"#,
    ] {
        assert!(html.contains(link), "{link}: {html}");
    }
    let (status, _) = api_json(&addr, "/api/pages/@shih2015cloning");
    assert!(status.contains("200"), "{status}");
    // the app's page is asked for each time, and sent when it changed
    for path in ["/", "/log"] {
        let (_, headers, _) = http_req(&addr, path, &[]);
        let tag = headers
            .lines()
            .find_map(|l| l.strip_prefix("etag: "))
            .unwrap();
        let (status, _, body) = http_req(&addr, path, &[&format!("If-None-Match: {tag}")]);
        assert!(
            status.contains("304") && body.is_empty(),
            "{path}: {status}"
        );
    }
    child.kill().unwrap();
    let _ = child.wait();
}

#[test]
fn serve_pages_api_gives_the_web_app_the_notebook() {
    let v = indexed_lab();
    let (mut child, addr) = spawn_server(&v, &["serve"]);
    let (status, o) = api_json(&addr, "/api/notebook");
    assert!(status.contains("200"), "{status} {o}");
    let p = &o["projects"][0];
    assert_eq!(
        (p["id"].as_str(), p["experiments"].as_u64()),
        (Some("PRJ-0001"), Some(3)),
        "{o}"
    );
    assert!(
        o["collections"]
            .as_array()
            .unwrap()
            .iter()
            .any(|c| c["type"] == "experiment" && c["count"] == 3),
        "{o}"
    );

    // a project: its experiments with the line the project gives each, its body rendered
    let (_, pr) = api_json(&addr, "/api/pages/PRJ-0001");
    assert_eq!(pr["type"], "project");
    assert!(
        pr["experiments"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"] == "EXP-20261021-000001"),
        "{pr}"
    );
    assert!(
        pr["html"]
            .as_str()
            .unwrap()
            .contains("href=\"p/EXP-20261021-000001\""),
        "{pr}"
    );
    // and the directory its relative images and links come from, as the files view has it
    let path = pr["path"].as_str().unwrap();
    assert_eq!(
        pr["dir"].as_str(),
        path.rsplit_once('/').map(|(d, _)| d),
        "{pr}"
    );
    assert!(path.starts_with("notes/projects/PRJ-0001"), "{pr}");
    // an experiment: its fields, links to it and the project it belongs to
    let (_, e) = api_json(&addr, "/api/pages/EXP-20261021-000001");
    assert_eq!(e["project"], "PRJ-0001");
    assert!(
        e["backlinks"]
            .as_array()
            .unwrap()
            .iter()
            .any(|b| b["id"] == "PRJ-0001"),
        "{e}"
    );
    assert!(e["runs"]["rows"].is_array());
    // a project's experiments, phases and runs are on its page once, not among its links too
    let linked = pr["backlinks"].as_array().unwrap();
    let listed = |b: &serde_json::Value| {
        ["experiment", "phase", "run"]
            .iter()
            .any(|t| b["type"] == *t)
    };
    assert!(!linked.iter().any(listed), "{linked:?}");
    // but for a run of no experiment, which no list there has
    let out = v.run(&["new", "run", "--project", "PRJ-0001", "--kind", "bench"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let (_, pr) = api_json(&addr, "/api/pages/PRJ-0001");
    let linked = pr["backlinks"].as_array().unwrap();
    assert_eq!(linked.iter().filter(|b| listed(b)).count(), 1, "{linked:?}");
    // every list is a window, `{items, next, total}` (ADR-0053)
    let (_, list) = api_json(&addr, "/api/pages?type=experiment&project=PRJ-0001");
    assert_eq!(
        (
            list["items"].as_array().unwrap().len(),
            list["total"].as_u64()
        ),
        (3, Some(3)),
        "{list}"
    );
    assert!(list["next"].is_null(), "{list}");
    // following `next` reads every page once, newest first
    let (_, first) = api_json(&addr, "/api/pages?type=experiment&limit=2");
    assert_eq!(first["items"].as_array().unwrap().len(), 2, "{first}");
    let next = first["next"].as_str().expect("a next window");
    let (_, rest) = api_json(
        &addr,
        &format!("/api/pages?type=experiment&limit=2&cursor={next}"),
    );
    assert_eq!(rest["items"].as_array().unwrap().len(), 1, "{rest}");
    assert!(rest["next"].is_null(), "{rest}");
    let ids: Vec<String> = first["items"]
        .as_array()
        .unwrap()
        .iter()
        .chain(rest["items"].as_array().unwrap())
        .map(|e| e["id"].as_str().unwrap().to_string())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(sorted.len(), 3, "{ids:?}");
    let (_, runs) = api_json(&addr, "/api/pages?type=run&experiment=EXP-20261021-000001");
    assert_eq!(runs["total"].as_u64(), e["runs_total"].as_u64(), "{runs}");
    let (_, log) = api_json(&addr, "/api/log?limit=1");
    assert!(
        log["items"].as_array().is_some_and(|a| a.len() == 1) && log["total"].as_u64() == Some(2),
        "{log}"
    );
    let (_, older) = api_json(
        &addr,
        &format!(
            "/api/log?limit=1&cursor={}",
            log["next"].as_str().expect("an older window")
        ),
    );
    assert_eq!(older["items"].as_array().unwrap().len(), 1, "{older}");
    assert_ne!(older["items"][0], log["items"][0]);
    assert!(older["next"].is_null(), "{older}");
    let (_, tasks) = api_json(&addr, "/api/tasks?done=true");
    assert!(
        tasks["items"].is_array() && tasks["total"].is_u64(),
        "{tasks}"
    );
    assert!(http_req(&addr, "/api/pages/EXP-19990101-000000", &[])
        .0
        .contains("404"));
    // a page with problems is served with them (ADR-0052); a valid one has none
    assert_eq!(e["problems"].as_array().map(Vec::len), Some(0), "{e}");
    let mat = v.root.join("notes/materials/MAT-0001-strain-xyz.md");
    fs::write(&mat, v.read(&mat) + "\nSee [[PRO-0099]].\n").unwrap();
    let (status, m) = api_json(&addr, "/api/pages/MAT-0001");
    assert!(status.contains("200"), "{status} {m}");
    assert_eq!(
        m["problems"],
        serde_json::json!(["link to unknown id PRO-0099"]),
        "{m}"
    );
    fs::write(&mat, v.read(&mat).replace("\nSee [[PRO-0099]].\n", "")).unwrap();
    // search: every word in a page, the ID first when asked by it, a passage as plain
    // text, and the log lines with the words
    // search is a window too (ADR-0053): newest first, the best first on request, the words
    // as the starts of words
    let (_, s) = api_json(&addr, "/api/search?q=escrt");
    // the two experiments and the project page that lists them, all made today: by ID
    let ids: Vec<&str> = s["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["id"].as_str())
        .collect();
    assert_eq!(
        (ids, s["total"].as_u64(), s["exact"].as_bool()),
        (
            vec!["PRJ-0001", "EXP-20261021-000002", "EXP-20261021-000001"],
            Some(3),
            Some(true)
        ),
        "{s}"
    );
    // by rank, the word in a title above the word in a body
    let (_, s) = api_json(&addr, "/api/search?q=escrt&order=rank");
    assert_eq!(s["items"][2]["id"], "PRJ-0001", "{s}");
    let (_, s) = api_json(&addr, "/api/search?q=esc&limit=1");
    assert_eq!(s["items"].as_array().unwrap().len(), 1, "{s}");
    let (_, more) = api_json(
        &addr,
        &format!(
            "/api/search?q=esc&limit=1&cursor={}",
            s["next"].as_str().expect("a next window")
        ),
    );
    assert_ne!(more["items"][0]["id"], s["items"][0]["id"], "{more}");
    let (_, s) = api_json(&addr, "/api/search?q=EXP-20261021-000001");
    assert_eq!(s["items"][0]["id"], "EXP-20261021-000001", "{s}");
    let (_, s) = api_json(&addr, "/api/search?in=log&q=thawed%20mat-0001");
    assert!(
        s["total"].as_u64() >= Some(1)
            && s["items"][0]["html"]
                .as_str()
                .unwrap()
                .contains("p/MAT-0001"),
        "{s}"
    );
    let (_, s) = api_json(&addr, "/api/search?q=escrt%20zzzqqq");
    assert_eq!(s["total"].as_u64(), Some(0), "{s}");
    let (_, s) = api_json(&addr, "/api/search?q=archaeal");
    let snips: Vec<&str> = s["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|p| p["snippet"].as_str())
        .collect();
    assert!(
        snips.iter().all(|t| !t.contains("[[") && !t.contains("##")),
        "{s}"
    );
    assert!(http_req(&addr, "/search?q=x", &[]).0.ends_with("200 OK"));
    // the app's routes are the app's page
    for route in [
        "/p/PRJ-0001",
        "/c/experiment",
        "/log",
        "/tasks",
        "/search",
        "/changes",
        "/reviews",
        "/reviews/REV-20261021-000001",
    ] {
        let (status, _, body) = http_req(&addr, route, &[]);
        assert!(
            status.contains("200") && String::from_utf8_lossy(&body).contains("assets/app-"),
            "{route}: {status}"
        );
    }
    child.kill().unwrap();
    let _ = child.wait();
}

#[test]
fn serve_scopes_the_app_to_a_project_from_its_own_worktree() {
    // ADR-0043: a lab of two projects, the second worked on in a worktree of its own
    let v = indexed_lab();
    assert_eq!(v.run(&["new", "project", "Second"]).code, 0);
    assert_eq!(v.run(&["log", "tidied the bench, nothing named"]).code, 0);
    git(&v.root, &["init", "-q", "-b", "main"]);
    fs::write(v.root.join(".gitignore"), "/.cache/\n/site/\n").unwrap();
    git(&v.root, &["add", "."]);
    git(&v.root, &["commit", "-q", "-m", "the lab"]);
    let spot = tempfile::tempdir().unwrap();
    let wt = spot.path().join("second");
    assert_eq!(
        v.run(&[
            "worktree",
            "PRJ-0002",
            "main",
            "--path",
            wt.to_str().unwrap()
        ])
        .code,
        0
    );
    let on_branch = |args: &[&str]| {
        let out = yajna(&v.root.join(".cache"))
            .arg("--root")
            .arg(&wt)
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let made = on_branch(&[
        "new",
        "experiment",
        "Does the branch work",
        "--project",
        "PRJ-0002",
    ]);
    let exp = made.rsplit('/').next().unwrap()[..19].to_string();
    on_branch(&["log", &format!("started [[{exp}]] on the branch")]);
    on_branch(&["log", "an unnamed thought on the branch"]);
    git(&wt, &["add", "-A"]);
    git(&wt, &["commit", "-q", "-m", "work on second"]);
    let (mut child, addr) = spawn_server(&v, &["serve"]);

    // the projects, each with its worktrees and home, the branch one commit ahead
    let (status, pj) = api_json(&addr, "/api/projects");
    assert!(status.contains("200"), "{status} {pj}");
    let second = pj["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "PRJ-0002")
        .unwrap()
        .clone();
    assert_eq!(
        (second["slug"].as_str(), second["home"].as_str()),
        (Some("second"), Some("second/main")),
        "{pj}"
    );
    assert_eq!(second["worktrees"][0]["ahead"].as_u64(), Some(1), "{pj}");
    assert_eq!(second["url"], "project/second/");
    assert!(
        second["folders"]
            .as_array()
            .unwrap()
            .iter()
            .any(|f| f["label"] == "Notes"),
        "{pj}"
    );

    // its scope answers from the branch, for the project only
    let (status, o) = api_json(&addr, "/project/second/api/notebook");
    assert!(status.contains("200"), "{status} {o}");
    assert_eq!(o["scope"]["id"], "PRJ-0002", "{o}");
    let (_, exps) = api_json(&addr, "/project/second/api/pages?type=experiment");
    let ids: Vec<&str> = exps["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|e| e["id"].as_str())
        .collect();
    assert_eq!(ids, [exp.as_str()], "{exps}");
    // lab-wide pages stay listed in a scope
    let (_, pros) = api_json(&addr, "/project/second/api/pages?type=protocol");
    assert_eq!(pros["items"].as_array().unwrap().len(), 1, "{pros}");
    // a line names the project's page: in its scope; a line that names none: only in all
    let (_, log) = api_json(&addr, "/project/second/api/log");
    let text = log["items"].to_string();
    assert!(
        text.contains("on the branch") && !text.contains("unnamed") && !text.contains("tidied"),
        "{log}"
    );
    let (_, log) = api_json(&addr, "/project/archaeal-division/api/log");
    assert!(!log["items"].to_string().contains("tidied"), "{log}");
    let (_, s) = api_json(&addr, "/project/second/api/search?q=escrt");
    assert_eq!(
        (s["total"].as_u64(), s["outside"].as_u64().map(|n| n > 0)),
        (Some(0), Some(true)),
        "{s}"
    );

    // all projects: the branch's lines about its project merged in, marked with where
    // they were read; its unnamed line is not guessed at
    let (_, all) = api_json(&addr, "/api/log");
    let entries = all["items"].as_array().unwrap();
    let merged = entries
        .iter()
        .find(|e| e["html"].as_str().unwrap().contains("on the branch"))
        .expect("the branch's line");
    assert_eq!(
        (merged["scope"].as_str(), merged["worktree"].as_str()),
        (Some("second"), Some("second/main")),
        "{all}"
    );
    assert!(
        entries
            .iter()
            .any(|e| e["html"].as_str().unwrap().contains("tidied")),
        "{all}"
    );
    assert!(!all.to_string().contains("unnamed"), "{all}");
    // and the card counts the experiment made on the branch
    let (_, o) = api_json(&addr, "/api/notebook");
    let card = o["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["id"] == "PRJ-0002")
        .unwrap();
    assert_eq!(
        (card["experiments"].as_u64(), card["worktree"].as_str()),
        (Some(1), Some("second/main")),
        "{o}"
    );

    // the app under a scope, the bare form redirected, an unknown project not found
    let (status, _, body) = http_req(&addr, "/project/second/files/notes", &[]);
    assert!(
        status.contains("200") && String::from_utf8_lossy(&body).contains("assets/app-"),
        "{status}"
    );
    assert!(http_req(&addr, "/project/second", &[]).0.contains("308"));
    assert!(http_req(&addr, "/project/nope/api/notebook", &[])
        .0
        .contains("404"));
    assert!(http_req(&addr, "/project/second/w/main/api/notebook", &[])
        .0
        .contains("200"));
    assert!(
        http_req(&addr, "/project/second/w/lab%2Felse/api/notebook", &[])
            .0
            .contains("404")
    );
    child.kill().unwrap();
    let _ = child.wait();
}

#[test]
fn serve_files_api_lists_reads_and_refuses() {
    let v = indexed_lab();
    let scratch = tempfile::tempdir().unwrap();
    let s = scratch.path();
    // code/: a script, a binary, an image, a big directory, excluded things, a link out
    let code = v.root.join("code");
    fs::create_dir_all(code.join("big")).unwrap();
    for i in 0..1203 {
        fs::write(code.join(format!("big/f{i:04}.txt")), "").unwrap();
    }
    fs::write(code.join("run.py"), "print('hi')\n").unwrap();
    fs::write(code.join("data.bin"), b"\x00\x01\x02").unwrap();
    fs::write(code.join("plot.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    for d in [".git", "node_modules", "out"] {
        fs::create_dir_all(code.join(d)).unwrap();
        fs::write(code.join(d).join("x"), "x").unwrap();
    }
    fs::write(code.join("out/model.ckpt"), "w").unwrap();
    std::os::unix::fs::symlink(s, code.join("scratch-link")).unwrap();
    // the scratch root outside the repo, with a loop back to itself
    let log: String = (0..100).map(|i| format!("line {i:03}\n")).collect();
    fs::write(s.join("train.log"), &log).unwrap();
    std::os::unix::fs::symlink(s, s.join("again")).unwrap();
    let cfg = v.root.join("yajna.toml");
    let base = v.read(&cfg);
    fs::write(
        &cfg,
        format!(
            "{base}\n[files]\nexclude = [\"node_modules\"]\n\n[[files.roots]]\nname = \"code\"\npath = \"code\"\nexclude = [\"*.ckpt\"]\n\n[[files.roots]]\nname = \"scratch\"\npath = \"{}\"\nwatch = \"poll\"\n\n[[files.roots]]\nname = \"gone\"\npath = \"$YAJNA_TEST_SURELY_UNSET/runs\"\n",
            s.display()
        ),
    )
    .unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);

    let (mut child, addr) = spawn_server(&v, &["serve"]);
    let (status, roots) = api_json(&addr, "/api/files/roots");
    assert!(status.ends_with("200 OK"), "{status}");
    let names: Vec<(&str, bool, &str)> = roots
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["name"].as_str().unwrap(),
                r["exists"].as_bool().unwrap(),
                r["watch"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(
        names,
        [
            ("code", true, "auto"),
            ("scratch", true, "poll"),
            ("gone", false, "auto")
        ]
    );

    // directories first, excluded names absent, links resolved
    let (_, l) = api_json(&addr, "/api/files/list?path=code");
    let entries: Vec<(&str, &str)> = l["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["name"].as_str().unwrap(), e["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(
        entries,
        [
            ("big", "dir"),
            ("out", "dir"),
            ("scratch-link", "dir"),
            ("data.bin", "file"),
            ("plot.png", "file"),
            ("run.py", "file"),
        ]
    );
    let link = &l["items"][2];
    assert_eq!(link["link"].as_str().unwrap(), s.to_str().unwrap());
    assert_eq!(l["items"][5]["size"], 12);
    let (_, out) = api_json(&addr, "/api/files/list?path=code/out");
    assert_eq!(out["total"], 1, "*.ckpt excluded in this root: {out}");

    // pages of 500
    let (_, p0) = api_json(&addr, "/api/files/list?path=code/big");
    assert_eq!(
        (p0["total"].as_u64(), p0["next"].as_str()),
        (Some(1203), Some("file:f0499.txt"))
    );
    assert_eq!(p0["items"].as_array().unwrap().len(), 500);
    assert_eq!(p0["items"][0]["name"], "f0000.txt");
    // the cursor is a name, so a window follows it whether or not that file is still there
    fs::remove_file(v.root.join("code/big/f0999.txt")).unwrap();
    let (_, p2) = api_json(
        &addr,
        "/api/files/list?path=code/big&cursor=file%3Af0999.txt",
    );
    assert_eq!(p2["items"].as_array().unwrap().len(), 203);
    assert!(p2["next"].is_null());

    // through the link out of the repo, and a loop is shown, not entered
    let (_, via) = api_json(&addr, "/api/files/list?path=code/scratch-link");
    let kinds: Vec<(&str, &str)> = via["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["name"].as_str().unwrap(), e["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(kinds, [("again", "loop"), ("train.log", "file")]);
    assert!(http_req(&addr, "/api/files/list?path=scratch/again", &[])
        .0
        .contains("404"));

    // stat: text, binary, image
    let (_, st) = api_json(&addr, "/api/files/stat?path=code/run.py");
    assert_eq!(
        (st["kind"].as_str(), st["text"].as_bool()),
        (Some("file"), Some(true))
    );
    assert_eq!(st["mime"], "text/plain; charset=utf-8");
    let (_, st) = api_json(&addr, "/api/files/stat?path=code/data.bin");
    assert_eq!(
        (st["text"].as_bool(), st["mime"].as_str()),
        (Some(false), Some("application/octet-stream"))
    );
    let (_, st) = api_json(&addr, "/api/files/stat?path=code/plot.png");
    assert_eq!(st["mime"], "image/png");
    let (_, st) = api_json(&addr, "/api/files/stat?path=code/scratch-link");
    assert_eq!(
        (st["kind"].as_str(), st["link"].as_str()),
        (Some("dir"), s.to_str())
    );

    // raw: whole, a range, the tail, past the end, unchanged
    let (status, headers, body) = http_req(&addr, "/api/files/raw?path=scratch/train.log", &[]);
    assert!(status.ends_with("200 OK"), "{status}");
    assert_eq!(body, log.as_bytes());
    assert!(headers.contains("accept-ranges: bytes"), "{headers}");
    assert!(
        headers.contains("content-security-policy: sandbox"),
        "{headers}"
    );
    assert!(
        headers.contains("x-content-type-options: nosniff"),
        "{headers}"
    );
    let (status, headers, body) = http_req(
        &addr,
        "/api/files/raw?path=scratch/train.log",
        &["Range: bytes=9-17"],
    );
    assert!(status.contains("206"), "{status}");
    assert!(
        headers.contains("content-range: bytes 9-17/900"),
        "{headers}"
    );
    assert_eq!(body, b"line 001\n");
    let (_, _, body) = http_req(
        &addr,
        "/api/files/raw?path=scratch/train.log",
        &["Range: bytes=-9"],
    );
    assert_eq!(body, b"line 099\n");
    let (status, headers, _) = http_req(
        &addr,
        "/api/files/raw?path=scratch/train.log",
        &["Range: bytes=900-"],
    );
    assert!(
        status.contains("416") && headers.contains("content-range: bytes */900"),
        "{status}"
    );
    let etag = headers
        .lines()
        .find_map(|l| l.strip_prefix("etag: "))
        .unwrap()
        .to_string();
    let (status, _, body) = http_req(
        &addr,
        "/api/files/raw?path=scratch/train.log",
        &[&format!("If-None-Match: {etag}")],
    );
    assert!(status.contains("304") && body.is_empty(), "{status}");

    // refusals
    for (path, code) in [
        ("/api/files/raw?path=code/../yajna.toml", "400"),
        ("/api/files/list?path=code//big", "400"),
        ("/api/files/raw?path=code/.git/x", "404"),
        ("/api/files/raw?path=code/node_modules/x", "404"),
        ("/api/files/raw?path=code/out/model.ckpt", "404"),
        ("/api/files/raw?path=nope/x", "404"),
        ("/api/files/list?path=gone", "404"),
        ("/api/files/raw?path=code/big", "400"),
        ("/api/files/list?path=code/run.py", "400"),
    ] {
        let (status, _, body) = http_req(&addr, path, &[]);
        assert!(
            status.contains(code),
            "{path}: {status} {}",
            String::from_utf8_lossy(&body)
        );
    }
    let (_, gone) = api_json(&addr, "/api/files/list?path=gone");
    assert!(
        gone["error"]
            .as_str()
            .unwrap()
            .contains("not on this machine"),
        "{gone}"
    );
    assert!(http_get(&addr, "evil.example", "/api/files/roots").starts_with("HTTP/1.1 403"));
    child.kill().unwrap();
    let _ = child.wait();

    // a broken [files] table fails validate and stops serve from starting
    fs::write(
        &cfg,
        format!("{base}\n[[files.roots]]\nname = \"a b\"\npath = \"x\"\n\n[[files.roots]]\nname = \"x\"\npath = \"x\"\nwatch = \"sometimes\"\n\n[[files.roots]]\nname = \"y\"\npath = \"y\"\nexclude = [\"[\"]\n"),
    )
    .unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    let all = format!("{}{}", out.stdout, out.stderr);
    for want in ["root name \"a b\"", "watch \"sometimes\"", "exclude \"[\""] {
        assert!(all.contains(want), "{want}: {all}");
    }
    let out = v.run(&["serve", "--port", "0"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("watch \"sometimes\""), "{}", out.stderr);
}

#[test]
fn serve_files_viewer_render_and_site_links() {
    let v = indexed_lab();
    // a project with a code directory, and a markdown file with raw HTML in it
    let code = v.root.join("code/archaeal-division");
    fs::create_dir_all(&code).unwrap();
    fs::write(
        code.join("NOTES.md"),
        "# Notes\n\n<script>alert(1)</script>\n",
    )
    .unwrap();
    let prj = v
        .root
        .join("notes/projects/PRJ-0001-archaeal-division/README.md");
    let text = v.read(&prj);
    let text = if text.contains("code: null") {
        text.replace("code: null", "code: code/archaeal-division")
    } else {
        text.replacen("status:", "code: code/archaeal-division\nstatus:", 1)
    };
    // a figure beside the page, one in the code tree, and one that climbs out of the repo
    let figs = prj.parent().unwrap().join("figures");
    fs::create_dir_all(&figs).unwrap();
    fs::write(figs.join("ring 1.png"), b"\x89PNG\r\n\x1a\n").unwrap();
    fs::write(
        code.join("plot.svg"),
        "<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
    )
    .unwrap();
    fs::write(figs.join("tubulation.mov"), b"\0\0\0\x14ftypqt  ").unwrap();
    let text = format!(
        "{text}\n![ring](figures/ring%201.png)\n![plot](../../../code/archaeal-division/plot.svg)\n![out](../../../../outside.png)\n\n![A vesicle tubulating](figures/tubulation.mov)\n"
    );
    fs::write(&prj, text).unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);

    let (mut child, addr) = spawn_server(&v, &["serve"]);
    // the web app's files screen and its assets (ADR-0041), from the bundle in the binary;
    // the classic viewer is gone
    let mut assets = Vec::new();
    for page in ["/files/", "/files/code/run.py"] {
        let (status, headers, body) = http_req(&addr, page, &[]);
        assert!(
            status.ends_with("200 OK") && headers.contains("text/html"),
            "{page}: {status}"
        );
        assert!(headers.contains("no-cache"), "{headers}");
        let body = String::from_utf8_lossy(&body).into_owned();
        let named = body.split('"').filter(|w| w.starts_with("assets/app-"));
        assets = named.map(|a| format!("/{a}")).collect();
        assert_eq!(assets.len(), 2, "{body}");
    }
    // a file is kept for good under a name that says what is in it, and asked for with what
    // the browser holds it is not sent again
    for (asset, kind) in assets.iter().zip(["text/css", "text/javascript"]) {
        let (status, headers, _) = http_req(&addr, asset, &[]);
        assert!(status.ends_with("200 OK"), "{asset}: {status}");
        assert!(
            headers.contains(kind) && headers.contains("immutable"),
            "{headers}"
        );
    }
    let tag = |path: &str| {
        let (_, headers, _) = http_req(&addr, path, &[]);
        let line = headers.lines().find_map(|l| l.strip_prefix("etag: "));
        line.unwrap().to_string()
    };
    for path in ["/log", assets[0].as_str()] {
        let held = format!("If-None-Match: {}", tag(path));
        let (status, _, body) = http_req(&addr, path, &[&held]);
        assert!(
            status.contains("304") && body.is_empty(),
            "{path}: {status}"
        );
    }
    assert!(http_req(&addr, "/assets/nope.js", &[]).0.contains("404"));
    assert!(http_req(&addr, "/classic/", &[]).0.contains("404"));
    let (_, info) = api_json(&addr, "/api/info");
    assert_eq!(info["version"], env!("CARGO_PKG_VERSION"));

    // markdown as the site renders it, with the page's ID, and raw HTML as text
    let (status, r) = api_json(
        &addr,
        "/api/files/render?path=notes/projects/PRJ-0001-archaeal-division/README.md",
    );
    assert!(status.ends_with("200 OK"), "{status} {r}");
    assert_eq!(r["id"], "PRJ-0001");
    assert!(
        r["html"]
            .as_str()
            .unwrap()
            .contains("href=\"p/EXP-20261021-000001\""),
        "{r}"
    );
    let (_, r) = api_json(
        &addr,
        "/api/files/render?path=code/archaeal-division/NOTES.md",
    );
    let html = r["html"].as_str().unwrap();
    assert!(
        html.contains("&lt;script&gt;") && !html.contains("<script>"),
        "{html}"
    );
    assert!(r.get("id").is_none());

    // the project's code, where the files view has it, and an image and a video from the files API
    let (_, page) = api_json(&addr, "/api/pages/PRJ-0001");
    let code = page["fields"].as_array().unwrap();
    let code = code.iter().find(|f| f["key"] == "code").unwrap();
    assert_eq!(code["file"], "code/archaeal-division", "{code}");
    let raw = "/api/files/raw?path=notes%2Fprojects%2FPRJ-0001-archaeal-division%2Ffigures%2F";
    for (file, kind) in [
        ("ring%201.png", "image/png"),
        ("tubulation.mov", "video/quicktime"),
    ] {
        let (status, headers, _) = http_req(&addr, &format!("{raw}{file}"), &[]);
        assert!(
            status.ends_with("200 OK") && headers.contains(kind),
            "{file}: {status} {headers}"
        );
    }
    let (_, r) = api_json(
        &addr,
        "/api/files/render?path=notes/projects/PRJ-0001-archaeal-division/README.md",
    );
    assert!(
        r["html"].as_str().unwrap().contains(
            "<video controls playsinline preload=\"metadata\" src=\"figures/tubulation.mov\""
        ),
        "{r}"
    );
    child.kill().unwrap();
    let _ = child.wait();

    // a static export has neither, and carries its images in media/
    let out = v.root.join("export");
    assert_eq!(v.run(&["site", "--out", out.to_str().unwrap()]).code, 0);
    assert!(!v.read(&out.join("index.html")).contains("files/"));
    let page = v.read(&out.join("PRJ-0001.html"));
    assert!(!page.contains("files/#"));
    let rel = "notes/projects/PRJ-0001-archaeal-division/figures/ring%201.png";
    assert!(page.contains(&format!("src=\"media/{rel}\"")), "{page}");
    assert!(out
        .join("media/notes/projects/PRJ-0001-archaeal-division/figures/ring 1.png")
        .is_file());
    assert!(out.join("media/code/archaeal-division/plot.svg").is_file());
    assert!(page.contains("<video controls playsinline preload=\"metadata\" src=\"media/notes/projects/PRJ-0001-archaeal-division/figures/tubulation.mov\""), "{page}");
    assert!(out
        .join("media/notes/projects/PRJ-0001-archaeal-division/figures/tubulation.mov")
        .is_file());
}

/// An open `/api/events` stream: its `change` events as JSON, read until one matches.
struct Events {
    lines: std::io::Lines<std::io::BufReader<std::net::TcpStream>>,
}

impl Events {
    fn open(addr: &str, watch: &[&str]) -> Events {
        let q: Vec<String> = watch.iter().map(|w| format!("watch={w}")).collect();
        Events::query(addr, &q.join("&"))
    }

    fn query(addr: &str, query: &str) -> Events {
        use std::io::{BufRead, Write};
        let mut s = std::net::TcpStream::connect(addr).unwrap();
        write!(
            s,
            "GET /api/events?{query} HTTP/1.1\r\nHost: localhost\r\nAccept: text/event-stream\r\n\r\n"
        )
        .unwrap();
        s.set_read_timeout(Some(std::time::Duration::from_millis(500)))
            .unwrap();
        Events {
            lines: std::io::BufReader::new(s).lines(),
        }
    }

    /// The first change event `want` accepts within `secs` seconds.
    fn until(
        &mut self,
        secs: u64,
        want: impl Fn(&serde_json::Value) -> bool,
    ) -> Option<serde_json::Value> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        while std::time::Instant::now() < deadline {
            match self.lines.next() {
                Some(Ok(line)) => {
                    if let Some(data) = line
                        .strip_prefix("data: ")
                        .or_else(|| line.strip_prefix("data:"))
                    {
                        if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                            if want(&v) {
                                return Some(v);
                            }
                        }
                    }
                }
                Some(Err(_)) => continue, // a read timeout: look at the clock again
                None => return None,
            }
        }
        None
    }
}

#[test]
fn serve_events_follow_changes_by_watching_and_polling() {
    let v = indexed_lab();
    let code = v.root.join("code");
    fs::create_dir_all(&code).unwrap();
    fs::write(code.join("train.log"), "step 1\n").unwrap();
    let scratch = tempfile::tempdir().unwrap();
    fs::write(scratch.path().join("out.log"), "a\n").unwrap();
    let cfg = v.root.join("yajna.toml");
    let base = v.read(&cfg);
    fs::write(
        &cfg,
        format!(
            "{base}\n[[files.roots]]\nname = \"code\"\npath = \"code\"\n\n[[files.roots]]\nname = \"scratch\"\npath = \"{}\"\nwatch = \"poll\"\n",
            scratch.path().display()
        ),
    )
    .unwrap();
    let (mut child, addr) = spawn_server(&v, &["serve"]);
    let (_, roots) = api_json(&addr, "/api/files/roots");
    assert_eq!(roots[0]["live"], "notify", "{roots}");
    assert_eq!(roots[1]["live"], "poll", "{roots}");

    let mut ev = Events::open(
        &addr,
        &["code/train.log", "code", "scratch/out.log", "code/nope.log"],
    );
    // first, each path as it is now
    let mut initial = std::collections::BTreeMap::new();
    while initial.len() < 4 {
        let e = ev
            .until(5, |_| true)
            .expect("the initial state of every path");
        initial.insert(e["path"].as_str().unwrap().to_string(), e);
    }
    let log = &initial["code/train.log"];
    assert_eq!(
        (log["kind"].as_str(), log["size"].as_u64()),
        (Some("file"), Some(7))
    );
    assert_eq!(initial["code"]["kind"], "dir");
    assert_eq!(initial["scratch/out.log"]["size"], 2);
    assert_eq!(initial["code/nope.log"]["exists"], false);
    let is = |p: &'static str| move |e: &serde_json::Value| e["path"] == p;

    // a log that grows, watched through filesystem events
    let mut f = fs::OpenOptions::new()
        .append(true)
        .open(code.join("train.log"))
        .unwrap();
    std::io::Write::write_all(&mut f, b"step 2\n").unwrap();
    drop(f);
    let grew = ev
        .until(5, |e| e["path"] == "code/train.log" && e["size"] == 14)
        .expect("the append arrives");
    assert_eq!(grew["exists"], true);
    // a new file in a watched directory
    fs::write(code.join("plot.png"), "x").unwrap();
    assert!(ev.until(5, is("code")).is_some(), "the directory changed");
    // a polled root sees an append within its two seconds
    fs::write(scratch.path().join("out.log"), "a\nb\n").unwrap();
    assert!(ev
        .until(6, |e| e["path"] == "scratch/out.log" && e["size"] == 4)
        .is_some());
    // a removed file
    fs::remove_file(code.join("train.log")).unwrap();
    assert!(ev
        .until(5, |e| e["path"] == "code/train.log" && e["exists"] == false)
        .is_some());
    child.kill().unwrap();
    let _ = child.wait();
}

#[test]
fn serve_review_writes_only_with_the_token_and_never_over_a_change() {
    use std::io::BufRead;
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    fs::create_dir_all(root.join("code")).unwrap();
    fs::write(root.join("code/x.py"), "a = 1\n").unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "one"]);
    fs::write(root.join("code/x.py"), "a = 1\nb = 2\n").unwrap();
    git(&root, &["commit", "-q", "-am", "two"]);
    let out = lab.run(&["review", "open", "HEAD~1..HEAD"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = lab.path(&out);
    let id = page.file_name().unwrap().to_string_lossy()[..19].to_string();
    assert_eq!(
        lab.run(&["review", "comment", &id, "--at", "code/x.py:2", "why b?"])
            .code,
        0
    );

    let mut child = yajna(&root.join(".cache"))
        .arg("--root")
        .arg(&root)
        .args(["serve", "--review", "--port", "0"])
        // started from an agent's shell: the viewer still writes as the notebook's author
        .env("YAJNA_AUTHOR", "agent:claude")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut lines = std::io::BufReader::new(child.stdout.take().unwrap()).lines();
    let url = lines
        .by_ref()
        .map(|l| l.unwrap())
        .find_map(|l| l.strip_prefix("reviews, writable: ").map(str::to_string))
        .unwrap();
    let (addr, token) = {
        let rest = url.strip_prefix("http://").unwrap();
        let (addr, q) = rest.split_once("/?token=").unwrap();
        (addr.to_string(), q.to_string())
    };
    let origin = format!("http://{addr}");
    let version = |body: &str| {
        let v: serde_json::Value = serde_json::from_str(body).unwrap();
        v["version"].as_str().unwrap().to_string()
    };
    let (status, body) = http(&addr, "GET", "/api/info", &[], "");
    assert!(
        status == 200 && body.contains("\"review\":true"),
        "{status} {body}"
    );
    // a window of reviews, unfinished first (ADR-0053)
    let (status, body) = http(&addr, "GET", "/api/reviews", &[], "");
    let list: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(
        status == 200
            && list["items"][0]["id"] == id.as_str()
            && list["total"] == 1
            && list["next"].is_null(),
        "{status} {body}"
    );
    let (_, body) = http(&addr, "GET", &format!("/api/reviews/{id}"), &[], "");
    assert!(body.contains("\"quote\":[\"b = 2\"]"), "{body}");
    let v = version(&body);
    let reply =
        |v: &str| format!("{{\"version\":\"{v}\",\"thread\":\"T1\",\"text\":\"from the viewer\"}}");
    let post = |headers: &[(&str, &str)], body: &str| {
        let mut h = vec![("Content-Type", "application/json")];
        h.extend_from_slice(headers);
        http(&addr, "POST", &format!("/api/reviews/{id}/reply"), &h, body)
    };
    // no token, a wrong one, another origin
    assert_eq!(post(&[("Origin", &origin)], &reply(&v)).0, 403);
    assert_eq!(
        post(&[("Origin", &origin), ("X-Yajna-Token", "0")], &reply(&v)).0,
        403
    );
    assert_eq!(
        post(
            &[("Origin", "http://evil.example"), ("X-Yajna-Token", &token)],
            &reply(&v)
        )
        .0,
        403
    );
    // an agent replies from the CLI meanwhile: the viewer's write is refused, not lost
    assert_eq!(
        lab.run(&[
            "review",
            "reply",
            &id,
            "T1",
            "--author",
            "agent:claude",
            "b is new"
        ])
        .code,
        0
    );
    let (status, body) = post(
        &[("Origin", &origin), ("X-Yajna-Token", &token)],
        &reply(&v),
    );
    assert!(
        status == 409 && body.contains("changed since you read it"),
        "{status} {body}"
    );
    let (_, body) = http(&addr, "GET", &format!("/api/reviews/{id}"), &[], "");
    let (status, body) = post(
        &[("Origin", &origin), ("X-Yajna-Token", &token)],
        &reply(&version(&body)),
    );
    assert!(
        status == 200 && body.contains("from the viewer"),
        "{status} {body}"
    );
    assert!(
        fs::read_to_string(&page)
            .unwrap()
            .contains(" tester: from the viewer"),
        "the viewer writes as the notebook's author"
    );
    // what is not in the review yet: a change in the working tree and a new file, but not
    // the review page, which is not committed either
    fs::write(root.join("code/x.py"), "a = 1\nb = 3\n").unwrap();
    fs::write(root.join("code/y.py"), "c = 1\n").unwrap();
    let (_, body) = http(&addr, "GET", &format!("/api/reviews/{id}"), &[], "");
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    let later: Vec<String> = v["unreviewed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            format!(
                "{} {}",
                f["status"].as_str().unwrap(),
                f["path"].as_str().unwrap()
            )
        })
        .collect();
    assert!(
        later.contains(&"M code/x.py".to_string()) && later.contains(&"? code/y.py".to_string()),
        "{later:?}"
    );
    assert!(!later.iter().any(|f| f.ends_with(".md")), "{later:?}");
    let (status, body) = http(
        &addr,
        "GET",
        &format!("/api/reviews/{id}/file?path=code/x.py&work=true"),
        &[],
        "",
    );
    let sides: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(
        status == 200 && sides["base"] == "a = 1\nb = 2\n" && sides["head"] == "a = 1\nb = 3\n",
        "{status} {body}"
    );
    let (status, _) = http(
        &addr,
        "GET",
        &format!("/api/reviews/{id}/file?path=../x.py&work=true"),
        &[],
        "",
    );
    assert_eq!(status, 404);
    // a fix, read on its own: only between the commits the review names
    git(&root, &["add", "code"]);
    git(&root, &["commit", "-q", "-m", "fix"]);
    let fix = git(&root, &["rev-parse", "HEAD"]).trim().to_string();
    let parent = git(&root, &["rev-parse", "HEAD~1"]).trim().to_string();
    let out = lab.run(&[
        "review",
        "address",
        &id,
        "T1",
        "--commit",
        &fix,
        "--author",
        "agent:claude",
        "b is 3",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let (_, body) = http(&addr, "GET", &format!("/api/reviews/{id}"), &[], "");
    let v: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(
        v["fixes"][0]["sha"] == fix.as_str()
            && v["fixes"][0]["threads"] == serde_json::json!([1])
            && v["fixes"][0]["files"].to_string().contains("code/y.py"),
        "{body}"
    );
    let file = |from: &str| {
        http(
            &addr,
            "GET",
            &format!("/api/reviews/{id}/file?path=code/x.py&from={from}&to={fix}"),
            &[],
            "",
        )
    };
    let (status, body) = file(&parent);
    let sides: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert!(
        status == 200 && sides["base"] == "a = 1\nb = 2\n" && sides["head"] == "a = 1\nb = 3\n",
        "{status} {body}"
    );
    assert_eq!(file("HEAD").0, 404);
    child.kill().unwrap();
    let _ = child.wait();
    let text = lab.read(&page);
    assert!(
        text.contains(" agent:claude: b is new\n- ") && text.contains(" tester: from the viewer\n"),
        "{text}"
    );
    let out = lab.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
}

/// A log line, a todo and a new page written over HTTP (ADR-0045): only with the right to
/// write, never committed, and once per write id, even across a restart of the server.
#[test]
fn serve_writes_log_lines_todos_and_pages_once_per_id() {
    let v = indexed_lab();
    git(&v.root, &["init", "-q", "-b", "main"]);
    fs::write(v.root.join(".gitignore"), "/.cache/\n/site/\n").unwrap();
    git(&v.root, &["add", "."]);
    git(&v.root, &["commit", "-q", "-m", "the lab"]);
    let head = git(&v.root, &["rev-parse", "HEAD"]);
    let (mut child, addr, token) = serve_writable(&v.root);
    let origin = format!("http://{addr}");
    let ok = [
        ("Content-Type", "application/json"),
        ("Origin", origin.as_str()),
        ("X-Yajna-Token", token.as_str()),
    ];
    let post = |path: &str, body: &str| http(&addr, "POST", path, &ok, body);

    // the right to write: the token, as for reviews
    let (status, _) = http(
        &addr,
        "POST",
        "/api/log",
        &[("Content-Type", "application/json")],
        r#"{"id":"w0","text":"x"}"#,
    );
    assert_eq!(status, 403);
    let (_, info) = api_json(&addr, "/api/info");
    assert_eq!(info["write"], true, "{info}");
    // a write names itself
    let (status, body) = post("/api/log", r#"{"text":"fed the cells"}"#);
    assert_eq!(status, 400, "{body}");

    let log = r#"{"id":"w1","text":"fed the cells","project":"PRJ-0001"}"#;
    let (status, first) = post("/api/log", log);
    assert_eq!(status, 200, "{first}");
    let wrote: serde_json::Value = serde_json::from_str(&first).unwrap();
    assert_eq!(wrote["author"], "tester", "{wrote}");
    let file = v.root.join(wrote["path"].as_str().unwrap());
    let lines = || {
        fs::read_to_string(&file)
            .unwrap()
            .matches("fed the cells")
            .count()
    };
    let line = format!("{}\n", wrote["lines"][0].as_str().unwrap());
    assert!(
        line.ends_with(" [[PRJ-0001]] fed the cells\n")
            && fs::read_to_string(&file).unwrap().contains(&line),
        "{line}"
    );
    // the retry is answered as the first was, and writes nothing
    let (status, again) = post("/api/log", log);
    assert_eq!((status, &again), (200, &first));
    assert_eq!(lines(), 1);
    // the same id for another write is refused
    let (status, _) = post("/api/log", r#"{"id":"w1","text":"something else"}"#);
    assert_eq!(status, 409);

    let (status, body) = post(
        "/api/tasks",
        r#"{"id":"t1","text":"order media","project":"PRJ-0001"}"#,
    );
    assert_eq!(status, 200, "{body}");
    let tasks = fs::read_to_string(v.root.join("notes/tasks.md")).unwrap();
    assert!(tasks.contains("- [ ] order media"), "{tasks}");
    assert!(tasks.contains("PRJ-0001"), "{tasks}");

    let page =
        r#"{"id":"p1","type":"experiment","title":"Does it grow at 42C","project":"PRJ-0001"}"#;
    let (status, body) = post("/api/pages", page);
    assert_eq!(status, 200, "{body}");
    let made: serde_json::Value = serde_json::from_str(&body).unwrap();
    let exp = made["id"].as_str().unwrap().to_string();
    assert!(exp.starts_with("EXP-"), "{made}");
    let exp_path = v.root.join(made["path"].as_str().unwrap());
    let text = fs::read_to_string(&exp_path).unwrap();
    assert!(
        text.contains("author: tester\n") && text.contains("project: PRJ-0001\n"),
        "{text}"
    );
    // a page that cannot be made is refused, and the id can be used again once corrected
    let (status, _) = post(
        "/api/pages",
        r#"{"id":"p2","type":"experiment","title":"No project"}"#,
    );
    assert_eq!(status, 422);

    // the server stopped and started again still knows what it applied
    child.kill().unwrap();
    let _ = child.wait();
    let (mut child, addr, token) = serve_writable(&v.root);
    let origin = format!("http://{addr}");
    let ok = [
        ("Content-Type", "application/json"),
        ("Origin", origin.as_str()),
        ("X-Yajna-Token", token.as_str()),
    ];
    let (status, body) = http(&addr, "POST", "/api/pages", &ok, page);
    assert_eq!(status, 200, "{body}");
    let again: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(again["id"], exp.as_str());
    let made = fs::read_dir(exp_path.parent().unwrap())
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("does-it-grow")
        })
        .count();
    assert_eq!(made, 1);
    assert_eq!(lines(), 1);
    // nothing committed
    assert_eq!(git(&v.root, &["rev-parse", "HEAD"]), head);
    child.kill().unwrap();
    let _ = child.wait();
}

/// `/api/events?threads=1` says which threads there are, then sends each new thread, reply
/// and change of state, wherever it was written from.
#[test]
fn serve_events_follow_review_threads() {
    let v = indexed_lab();
    git(&v.root, &["init", "-q", "-b", "main"]);
    fs::write(v.root.join(".gitignore"), "/.cache/\n/site/\n").unwrap();
    git(&v.root, &["add", "."]);
    git(&v.root, &["commit", "-q", "-m", "the lab"]);
    let out = v.run(&["review", "open", "HEAD~0..HEAD", "--title", "The lab"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let rev = v.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string();
    assert_eq!(
        v.run(&["review", "comment", &rev, "what is this for?"])
            .code,
        0
    );
    let (mut child, addr, _) = serve_writable(&v.root);
    let mut events = Events::query(&addr, "threads=1");
    // first, every thread as it is
    let first = events
        .until(10, |e| e["threads"].is_array())
        .expect("the threads event");
    assert_eq!(
        first["threads"],
        serde_json::json!([{ "review": rev, "n": 1, "state": "open", "replies": 1 }])
    );
    // a thread from the CLI
    let out = v.run(&[
        "review",
        "comment",
        &rev,
        "--author",
        "agent:claude",
        "a second look",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let e = events.until(10, |e| e["n"] == 2).expect("the new thread");
    assert_eq!(e["change"], "new", "{e}");
    assert_eq!(e["review"], rev.as_str());
    assert_eq!(e["last"]["author"], "agent:claude");
    assert_eq!(e["last"]["text"], "a second look");
    // a reply, then resolving it
    assert_eq!(
        v.run(&[
            "review",
            "reply",
            &rev,
            "T1",
            "--author",
            "agent:claude",
            "the lab's notes"
        ])
        .code,
        0
    );
    let e = events.until(10, |e| e["n"] == 1).expect("the reply");
    assert_eq!(
        (e["change"].as_str(), e["replies"].as_u64()),
        (Some("reply"), Some(2)),
        "{e}"
    );
    assert_eq!(v.run(&["review", "resolve", &rev, "T1"]).code, 0);
    let e = events.until(10, |e| e["n"] == 1).expect("the resolve");
    assert_eq!(
        (e["state"].as_str(), e["last"]["action"].as_str()),
        (Some("resolved"), Some("resolved")),
        "{e}"
    );
    child.kill().unwrap();
    let _ = child.wait();
}

#[cfg(unix)]
#[test]
fn a_node_serves_every_notebook_with_a_home_page_on_its_socket_and_a_loopback_port() {
    use std::io::{BufRead, Read, Write};
    // a notebook with a project, its active phase, a log line, an agent at work and a
    // page waiting for a human; running a command registers it (ADR-0032)
    let lab = vault();
    let agent = [("YAJNA_AUTHOR", "agent:claude")];
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    let phs = lab.path(&lab.run(&["new", "phase", "Phase 1: speed", "--project", "PRJ-0001"]));
    let phs = phs.file_name().unwrap().to_string_lossy()[..19].to_string();
    git(&lab.root, &["init", "-q", "-b", "main"]);
    git(&lab.root, &["add", "-A"]);
    git(&lab.root, &["commit", "-q", "-m", "the project"]);
    assert_eq!(lab.run(&["phase", "start", &phs]).code, 0);
    assert_eq!(lab.run(&["log", "fed the cells"]).code, 0);
    assert_eq!(
        lab.run_with(&["new", "agent", "speed it up"], None, &agent)
            .code,
        0
    );
    let exp = lab.path(&lab.run_with(
        &["new", "experiment", "Faster?", "--project", "PRJ-0001"],
        None,
        &agent,
    ));
    // a conclusion drafted by the agent: what [review] sign asks a human for
    let text = lab
        .read(&exp)
        .replace("status: planned  ", "status: concluded")
        .replace("outcome: null  ", "outcome: positive")
        .replacen("\n---\n", "\nreview: pending\n---\n", 1);
    fs::write(&exp, text).unwrap();
    let exp_id = exp.file_name().unwrap().to_string_lossy()[..19].to_string();
    git(&lab.root, &["add", "-A"]);
    git(&lab.root, &["commit", "-q", "-m", "lab"]);

    let socket = lab.root.join("n.sock");
    let mut child = yajna(&lab.root.join(".cache"))
        .args(["node", "run", "--port", "0", "--socket"])
        .arg(&socket)
        .env("YAJNA_FIXED_TIME", "2026-10-21T00:00:00Z")
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let addr = std::io::BufReader::new(child.stdout.take().unwrap())
        .lines()
        .map(|l| l.unwrap())
        .find_map(|l| {
            l.strip_prefix("node on http://")
                .map(|r| r.split('/').next().unwrap().to_string())
        })
        .unwrap();
    let token = fs::read_to_string(lab.root.join(".cache/state/yajna/node.token"))
        .unwrap()
        .trim()
        .to_string();
    let origin = format!("http://{addr}");
    // without the token the port answers nothing: another user of the machine could reach it
    let (no_token, _, _) = http_req(&addr, "/api/home", &[]);
    // the address `node url` prints sets the cookie; with it, everything reads
    let (by_link, link_headers, root_body) = http_req(&addr, &format!("/?token={token}"), &[]);
    let cookie = format!("Cookie: yajna_node={token}");
    let get = |path: &str| -> serde_json::Value {
        let (status, _, body) = http_req(&addr, path, &[&cookie]);
        assert!(status.contains("200"), "{path}: {status}");
        serde_json::from_slice(&body).unwrap()
    };
    let info = get("/api/info");
    let home = get("/api/home");
    let waiting = get("/api/home/waiting");
    let n_info = get("/n/yajna/api/info");
    let body = format!(r#"{{"ids":["{exp_id}"]}}"#);
    let by_cookie = ("Cookie", format!("yajna_node={token}"));
    let foreign = http(
        &addr,
        "POST",
        "/n/yajna/api/approve",
        &[
            ("Content-Type", "application/json"),
            ("Origin", "http://evil.example"),
            (by_cookie.0, &by_cookie.1),
        ],
        &body,
    );
    let refused = http(
        &addr,
        "POST",
        "/n/yajna/api/approve",
        &[("Content-Type", "application/json"), ("Origin", &origin)],
        &body,
    );
    let signed = http(
        &addr,
        "POST",
        "/n/yajna/api/approve",
        &[
            ("Content-Type", "application/json"),
            ("Origin", &origin),
            (by_cookie.0, &by_cookie.1),
        ],
        &body,
    );
    // on the owner's socket: everything, no token
    let mut s = std::os::unix::net::UnixStream::connect(&socket).unwrap();
    s.write_all(b"GET /api/info HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .unwrap();
    let mut on_socket = String::new();
    s.read_to_string(&mut on_socket).unwrap();
    child.kill().unwrap();
    let _ = child.wait();

    // the port needs the token, the link sets it as a cookie; the socket is the owner's
    assert!(no_token.contains("401"), "{no_token}");
    assert!(
        by_link.contains("200")
            && String::from_utf8_lossy(&root_body).contains("<div id=\"root\">"),
        "{by_link}"
    );
    assert!(
        link_headers.contains(&format!(
            "set-cookie: yajna_node={token}; path=/; httponly; samesite=strict"
        )),
        "{link_headers}"
    );
    assert_eq!(info["serves"], "node", "{info}");
    assert!(
        on_socket.contains(r#""local":true"#) && on_socket.contains(r#""review":true"#),
        "{on_socket}"
    );
    assert_eq!(n_info["namespace"], "yajna", "{n_info}");
    assert_eq!(foreign.0, 403, "{}", foreign.1);
    // the home page: the project with its phase, the log line, the agent's session
    let project = &home["projects"][0];
    assert_eq!(project["id"], "PRJ-0001", "{home}");
    assert_eq!(project["phase"]["id"], phs.as_str(), "{home}");
    assert_eq!(project["url"], "/n/yajna/p/PRJ-0001", "{home}");
    assert!(
        home["recent"]["log"]
            .as_array()
            .unwrap()
            .iter()
            .any(|l| l["text"] == "fed the cells"),
        "{home}"
    );
    assert!(
        home["agents"]["sessions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|s| s["title"] == "speed it up"),
        "{home}"
    );
    assert_eq!(waiting["waiting"][0]["pages"], 1, "{waiting}");
    // a write on the port needs the token
    assert_eq!(refused.0, 401, "{}", refused.1);
    assert_eq!(signed.0, 200, "{}", signed.1);
    assert!(lab.read(&exp).contains("review: approved"));
    // the address with the token, for a browser here
    let out = yajna(&lab.root.join(".cache"))
        .args(["node", "url"])
        .output()
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        format!("http://127.0.0.1:7464/?token={token}\n")
    );
}

#[cfg(unix)]
#[test]
fn a_hub_relays_a_client_to_a_node_over_the_link_the_node_holds() {
    use std::io::BufRead;
    // ADR-0050: the node dials the hub, the hub relays /m/<node>/ to it, checking every
    // request against the client's per-notebook grants
    let lab = vault();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    git(&lab.root, &["init", "-q", "-b", "main"]);
    git(&lab.root, &["add", "notes", "yajna.toml"]);
    git(&lab.root, &["commit", "-q", "-m", "lab"]);
    git(
        &lab.root,
        &["worktree", "add", "-q", "-b", "lab/topic", "topic"],
    );
    let state = lab.root.join("hub-state");
    let st = state.to_string_lossy().to_string();
    let token = |args: &[&str]| -> String {
        let mut all = vec!["hub", "token", "new"];
        all.extend(args);
        all.extend(["--state", &st]);
        let out = yajna(&lab.root.join(".cache")).args(&all).output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let rogue = token(&["node", "rogue"]);
    let spark = token(&["node", "spark"]);
    let phone = token(&[
        "client",
        "phone",
        "--grant",
        "rogue:yajna:read",
        "--grant",
        "spark:*:read",
    ]);
    let tablet = token(&["client", "tablet", "--grant", "rogue:other:read"]);
    assert!(
        rogue.starts_with("yn_") && phone.starts_with("yc_") && phone.len() == 67,
        "{phone}"
    );
    // only hashes are kept
    let kept = fs::read_to_string(state.join("tokens.json")).unwrap();
    assert!(!kept.contains(&phone) && !kept.contains(&rogue), "{kept}");
    // a client needs a grant, a node takes none, and a node's name is taken once
    let refused = |args: &[&str]| {
        let mut all = vec!["hub", "token", "new"];
        all.extend(args);
        all.extend(["--state", &st]);
        !yajna(&lab.root.join(".cache"))
            .args(&all)
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(
        refused(&["client", "laptop"])
            && refused(&["node", "rogue"])
            && refused(&["node", "x", "--grant", "a:b:read"])
    );

    let dir = lab.root.join("hub");
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("node-token"), format!("{rogue}\n")).unwrap();
    fs::write(dir.join("spark-token"), format!("{spark}\n")).unwrap();
    let spawn = |args: &[&str]| {
        yajna(&lab.root.join(".cache"))
            .args(args)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    };
    let d = |f: &str| dir.join(f).to_string_lossy().to_string();
    let mut hub = spawn(&["hub", "run", "--listen", "127.0.0.1:0", "--state", &st]);
    let addr = std::io::BufReader::new(hub.stdout.take().unwrap())
        .lines()
        .map(|l| l.unwrap())
        .find_map(|l| {
            l.strip_prefix("hub on http://")
                .map(|r| r.trim_end_matches('/').to_string())
        })
        .unwrap();
    let socket = lab.root.join("n.sock");
    let mut node = spawn(&[
        "node",
        "run",
        "--no-port",
        "--socket",
        &socket.to_string_lossy(),
        "--hub",
        &format!("http://{addr}"),
        "--hub-token-file",
        &d("node-token"),
    ]);
    // a node whose machine reaches the hub only through a program, as `sandhi connect` on a
    // spark: its proxy command's stdin and stdout are the connection
    let spark_socket = lab.root.join("s.sock");
    let mut spark_node = spawn(&[
        "node",
        "run",
        "--no-port",
        "--socket",
        &spark_socket.to_string_lossy(),
        "--hub",
        &format!("http://{addr}"),
        "--hub-token-file",
        &d("spark-token"),
        "--hub-proxy-command",
        "nc %h %p",
    ]);
    let as_phone = format!("Authorization: Bearer {phone}");
    let as_tablet = format!("Authorization: Bearer {tablet}");
    let phone = as_phone.as_str();
    let tablet = as_tablet.as_str();
    // the nodes link within a few seconds; a loaded machine (a sandboxed build running the
    // tests in parallel) is given longer
    let mut linked = false;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while std::time::Instant::now() < deadline {
        let (_, _, body) = http_req(&addr, "/api/hub/nodes", &[phone]);
        let nodes: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
        if nodes["nodes"] == serde_json::json!(["rogue", "spark"]) {
            linked = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let (info_status, _, info) = http_req(&addr, "/m/rogue/api/info", &[phone]);
    let (no_token, _, _) = http_req(&addr, "/m/rogue/api/info", &[]);
    let (_, _, ticks) = http_req(&addr, "/m/rogue/api/hub/tick?n=3&ms=10", &[phone]);
    let (_, _, bytes) = http_req(&addr, "/m/rogue/api/hub/bytes?n=200000", &[phone]);
    let (unknown, _, _) = http_req(&addr, "/m/nobody/api/info", &[phone]);
    let (spark_status, _, _) = http_req(&addr, "/m/spark/api/info", &[phone]);
    // grants: the phone reads yajna on rogue but writes nothing; the tablet may see only a
    // notebook rogue does not have
    let (granted, _, _) = http_req(&addr, "/m/rogue/n/yajna/api/notebook", &[phone]);
    // a branch's name reaches the node as it was asked for, its slash still one part of the path
    let (branch, _, _) = http_req(
        &addr,
        "/m/rogue/n/yajna/w/lab%2Ftopic/api/notebook",
        &[phone],
    );
    let (written, _) = http(
        &addr,
        "POST",
        "/m/rogue/n/yajna/api/log",
        &[
            ("Content-Type", "application/json"),
            ("Authorization", &format!("Bearer {}", &phone[22..])),
        ],
        r#"{"id":"w1","text":"x"}"#,
    );
    let (other, _, _) = http_req(&addr, "/m/rogue/n/yajna/api/notebook", &[tablet]);
    // nor does another spelling of the path get it there: hub and node read it the same
    let spelled: Vec<(&str, String)> = [
        "%6E/yajna/api/notebook",
        "n%2Fyajna/api/notebook",
        "n/%79ajna/api/notebook",
        "/n/yajna/api/notebook",
        "n//yajna/api/notebook",
        "x/../n/yajna/api/notebook",
        "n/other/%2E%2E/yajna/api/notebook",
        "%61pi/home",
    ]
    .into_iter()
    .map(|p| {
        let (_, _, body) = http_req(&addr, &format!("/m/rogue/{p}"), &[tablet]);
        (p, String::from_utf8_lossy(&body).to_string())
    })
    .collect();
    let (_, _, phone_home) = http_req(&addr, "/m/rogue/api/home", &[phone]);
    let (_, _, tablet_home) = http_req(&addr, "/m/rogue/api/home", &[tablet]);
    let (_, _, tablet_nodes) = http_req(&addr, "/api/hub/nodes", &[tablet]);
    // revoking the phone ends its requests at once
    let out = yajna(&lab.root.join(".cache"))
        .args(["hub", "token", "list", "--state", &st])
        .output()
        .unwrap();
    let list = String::from_utf8_lossy(&out.stdout).to_string();
    let phone_id = list
        .lines()
        .find(|l| l.contains(" phone "))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_string();
    let out = yajna(&lab.root.join(".cache"))
        .args(["hub", "token", "revoke", &phone_id, "--state", &st])
        .output()
        .unwrap();
    assert!(out.status.success());
    let (revoked, _, _) = http_req(&addr, "/m/rogue/api/info", &[phone]);
    // the hub restarted a few seconds apart, three times: the node is back within 5 s each
    // time, its backoff reset by every link it made (RUN-20261214-mqpdce)
    let mut back = Vec::new();
    for _ in 0..3 {
        hub.kill().unwrap();
        let _ = hub.wait();
        std::thread::sleep(std::time::Duration::from_secs(2));
        hub = spawn(&["hub", "run", "--listen", &addr, "--state", &st]);
        let t0 = std::time::Instant::now();
        while t0.elapsed() < std::time::Duration::from_secs(40) {
            if std::net::TcpStream::connect(&addr).is_err() {
                std::thread::sleep(std::time::Duration::from_millis(100));
                continue;
            }
            let (status, _, _) = http_req(&addr, "/m/rogue/api/info", &[tablet]);
            if status.contains("200") {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        back.push(t0.elapsed());
    }
    for c in [&mut node, &mut spark_node, &mut hub] {
        c.kill().unwrap();
        let _ = c.wait();
    }
    assert!(linked, "the nodes never linked");
    assert!(
        info_status.contains("200")
            && String::from_utf8_lossy(&info).contains(r#""serves":"node""#),
        "{info_status} {}",
        String::from_utf8_lossy(&info)
    );
    assert!(no_token.contains("401"), "{no_token}");
    assert_eq!(String::from_utf8_lossy(&ticks).matches("data: ").count(), 3);
    // the answer comes chunked: its payload, without the chunk framing
    assert_eq!(bytes.iter().filter(|b| **b == b'y').count(), 200000);
    assert!(unknown.contains("403"), "{unknown}");
    assert!(spark_status.contains("200"), "{spark_status}");
    assert!(granted.contains("200"), "{granted}");
    assert!(branch.contains("200"), "{branch}");
    assert_eq!(written, 403);
    assert!(other.contains("403"), "{other}");
    for (path, body) in &spelled {
        assert!(
            !body.contains("Toy model") && !body.contains("yajna.toml"),
            "{path}: {body}"
        );
    }
    let projects = |b: &[u8]| {
        String::from_utf8_lossy(b)
            .matches(r#""id":"PRJ-0001""#)
            .count()
    };
    assert_eq!(
        projects(&phone_home),
        1,
        "{}",
        String::from_utf8_lossy(&phone_home)
    );
    assert_eq!(
        projects(&tablet_home),
        0,
        "{}",
        String::from_utf8_lossy(&tablet_home)
    );
    let tablet_nodes: serde_json::Value = serde_json::from_slice(&tablet_nodes).unwrap();
    assert_eq!(
        tablet_nodes["nodes"],
        serde_json::json!(["rogue"]),
        "{tablet_nodes}"
    );
    assert!(revoked.contains("401"), "{revoked}");
    assert!(
        back.iter().all(|t| *t < std::time::Duration::from_secs(5)),
        "{back:?}"
    );
}

/// A review that is there and cannot be read is not one that does not exist.
#[test]
fn an_unreadable_review_is_an_error_not_a_404() {
    let lab = git_lab();
    let out = lab.run(&["review", "open", "HEAD..HEAD", "--title", "Broken"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = walk(&lab.root.join("notes"))
        .into_iter()
        .find(|p| p.to_string_lossy().contains("REV-"))
        .unwrap();
    let id = page.file_name().unwrap().to_string_lossy()[..19].to_string();
    let (mut child, addr) = spawn_server(&lab, &["serve"]);
    let at = format!("/api/reviews/{id}");
    assert!(api_json(&addr, &at).0.contains("200"));
    fs::write(
        &page,
        lab.read(&page).replace("title: Broken", "title: [Broken"),
    )
    .unwrap();
    for path in [at.clone(), format!("{at}/file?path=a.py")] {
        let (status, v) = api_json(&addr, &path);
        assert!(status.contains("500"), "{path}: {status} {v}");
        assert!(v["error"].as_str().unwrap().contains(&id), "{v}");
    }
    let (status, _) = api_json(&addr, "/api/reviews/REV-20200101-nopage");
    assert!(status.contains("404"), "{status}");
    child.kill().unwrap();
    let _ = child.wait();
}

/// The reviews of a project: those on its pages and those of its branches, asked of the server so
/// that a window of them is whole (ADR-0053).
#[test]
fn reviews_are_listed_for_a_project() {
    let lab = git_lab();
    assert_eq!(lab.run(&["new", "project", "Other"]).code, 0);
    git(&lab.root, &["checkout", "-q", "-b", "toy/plates"]);
    for args in [
        &[
            "review",
            "open",
            "HEAD..HEAD",
            "--project",
            "PRJ-0001",
            "--title",
            "On its page",
        ][..],
        &[
            "review",
            "open",
            "HEAD..HEAD",
            "--project",
            "PRJ-0002",
            "--title",
            "Another's",
        ],
        &["review", "open", "toy/plates", "--title", "Of its branch"],
    ] {
        let out = lab.run(args);
        assert_eq!(out.code, 0, "{args:?}: {}", out.stderr);
    }
    let (mut child, addr) = spawn_server(&lab, &["serve"]);
    let titles = |path: &str| {
        let (_, v) = api_json(&addr, path);
        let items = v["items"].as_array().unwrap().clone();
        let mut titles: Vec<String> = items
            .iter()
            .map(|r| r["title"].as_str().unwrap().to_string())
            .collect();
        titles.sort();
        assert_eq!(v["total"].as_u64(), Some(titles.len() as u64), "{v}");
        titles
    };
    let (all, toy) = (
        titles("/api/reviews"),
        titles("/api/reviews?project=PRJ-0001"),
    );
    child.kill().unwrap();
    let _ = child.wait();
    assert_eq!(all.len(), 3, "{all:?}");
    assert_eq!(toy, ["Of its branch", "On its page"]);
}

#[test]
fn a_lesson_is_started_answered_and_followed_over_http() {
    use serde_json::{json, Value};
    let v = git_lab();
    fs::create_dir_all(v.root.join("code/growth")).unwrap();
    fs::write(v.root.join("code/growth/fit.py"), "a = 1\nb = 2\n").unwrap();
    let records = v.root.join("docs/decisions");
    fs::create_dir_all(&records).unwrap();
    fs::write(
        records.join("ADR-0003-fit.md"),
        "# ADR-0003: Fit\n\nStatus: accepted\n",
    )
    .unwrap();
    fs::write(
        records.join("README.md"),
        "| ADR | Status |\n|---|---|\n| [0003](ADR-0003-fit.md) | accepted |\n",
    )
    .unwrap();
    let (mut child, addr, token) = serve_writable_in(&v.root, &[]);
    let origin = format!("http://{addr}");
    let ok = [
        ("Content-Type", "application/json"),
        ("Origin", origin.as_str()),
        ("X-Yajna-Token", token.as_str()),
    ];
    let post = |path: &str, body: Value| {
        let (status, body) = http(&addr, "POST", path, &ok, &body.to_string());
        (status, serde_json::from_str::<Value>(&body).unwrap())
    };
    let teach = |args: &[&str], body: Value| {
        let env = [("YAJNA_AUTHOR", "agent:claude")];
        let out = v.run_with(&[&["learn"], args].concat(), Some(&body.to_string()), &env);
        assert_eq!(out.code, 0, "{args:?}: {}", out.stderr);
    };

    // who may write is who may write a review, and a write names itself
    let start = json!({"id": "s1", "goal": "Why log space?", "about": ["EXP-20261021-000001"], "files": ["code/growth"]});
    let none = [("Content-Type", "application/json")];
    let (status, _) = http(&addr, "POST", "/api/lessons", &none, &start.to_string());
    assert_eq!(status, 403);
    assert_eq!(post("/api/lessons", json!({"goal": "x"})).0, 400);
    assert_eq!(
        post("/api/lessons", json!({"id": "s0", "goal": " "})).0,
        422
    );
    assert_eq!(
        post(
            "/api/lessons",
            json!({"id": "s0", "goal": "x", "files": ["nowhere/x"]})
        )
        .0,
        422
    );
    let (status, made) = post("/api/lessons", start.clone());
    assert_eq!(status, 200, "{made}");
    // once, however often it is sent
    assert_eq!(post("/api/lessons", start).1, made);
    let id = made["id"].as_str().unwrap().to_string();
    assert_eq!(
        made["learner"], "tester",
        "the notebook's person, whoever started the server"
    );
    assert_eq!(
        (&made["stage"], &made["teacher"]["state"]),
        (&json!("waiting"), &json!("none"))
    );
    assert_eq!(made["teacher"]["line"], format!("yajna learn teach {id}"));
    assert_eq!(
        made["sources"],
        json!([{"path": "code/growth", "file": "code/growth"}])
    );
    let (_, list) = api_json(&addr, "/api/lessons");
    assert_eq!(
        (&list["total"], &list["items"][0]["asks"]),
        (&json!(1), &json!("Why log space?"))
    );
    assert_eq!(
        api_json(&addr, "/api/lessons?project=PRJ-0001").1["total"],
        1
    );

    // followed from here on: the teacher comes, asks, and is answered
    let mut events = Events::query(&addr, &format!("lesson={id}"));
    let first = events.until(10, |e| e["id"] == id.as_str()).unwrap();
    assert_eq!((&first["n"], &first["waits"]), (&json!(0), &json!(false)));
    teach(&["teach", &id], Value::Null);
    let quiz = |role: &str, node: Option<&str>| {
        let mut q = json!({"question": "Which of `code/growth/fit.py:2` and *b*?", "options": ["`a`", "b"], "answer": 2, "explanation": "SECRET", "role": role});
        if let Some(n) = node {
            q["node"] = n.into();
        }
        q
    };
    teach(&["post", &id, "quiz"], quiz("probe", None));
    let asked = events.until(10, |e| e["n"] == 1).unwrap();
    assert_eq!(
        (&asked["waits"], &asked["teacher"]["state"]),
        (&json!(true), &json!("writing"))
    );
    let lesson = |after: u64| api_json(&addr, &format!("/api/lessons/{id}?after={after}")).1;
    let l = lesson(0);
    assert_eq!((&l["open"], &l["stage"]), (&json!(1), &json!("probing")));
    // rendered here, a file of the repository a link; what was committed to is not sent
    let q = &l["blocks"][0];
    let html = q["html"]["question"].as_str().unwrap();
    assert!(
        html.contains(
            "<a href=\"files/code/growth/fit.py#L2\"><code>code/growth/fit.py:2</code></a>"
        ),
        "{html}"
    );
    assert_eq!(q["html"]["options"], json!(["<code>a</code>", "b"]));
    assert!(
        q.get("answer").is_none() && !l.to_string().contains("SECRET"),
        "{l}"
    );

    let action = |what: &str, body: Value| post(&format!("/api/lessons/{id}/{what}"), body);
    let answer = json!({"id": "a1", "to": 1, "pick": 1, "thinking": "a guess"});
    let (status, after) = action("answer", answer.clone());
    assert_eq!(status, 200, "{after}");
    // the block that was written, as the notebook's person's; a probe's says not how it went
    let wrote = &after["blocks"];
    assert_eq!(
        (
            wrote.as_array().unwrap().len(),
            &wrote[0]["by"],
            &wrote[0]["thinking"]
        ),
        (1, &json!("tester"), &json!("a guess"))
    );
    assert!(wrote[0].get("correct").is_none() && !lesson(0).to_string().contains("SECRET"));
    assert_eq!(action("answer", answer).1, after);
    assert_eq!(lesson(0)["blocks"].as_array().unwrap().len(), 2);
    // refused in the words of the command
    let (status, why) = action("answer", json!({"id": "a2", "pick": 1}));
    assert_eq!(
        (status, &why["error"]),
        (422, &json!("no question is open"))
    );
    assert_eq!(action("post", json!({"id": "a3"})).0, 422);
    assert_eq!(
        post(
            "/api/lessons/LSN-20200101-nopage/note",
            json!({"id": "a4", "text": "x"})
        )
        .0,
        422
    );

    // with the assessment the probe is told, and a client that has two blocks is given it again
    teach(
        &["post", &id, "assess"],
        json!({"goal": "g", "text": "By ADR-0003, not ADR-0009.\n\n> [!IMPORTANT]\n> so"}),
    );
    let l = lesson(2);
    let n: Vec<u64> = l["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|b| b["n"].as_u64().unwrap())
        .collect();
    assert_eq!(n, [1, 2, 3], "{l}");
    assert_eq!(
        (&l["blocks"][0]["answer"], &l["blocks"][1]["correct"]),
        (&json!(2), &json!(false))
    );
    let html = l["blocks"][2]["html"]["text"].as_str().unwrap();
    assert!(
        !html.contains("ADR-0009</a>") && html.contains("markdown-alert-important"),
        "{html}"
    );
    teach(
        &["post", &id, "plan"],
        json!({"approach": "Up.", "map": "graph TD\n  one[\"One\"] --> two"}),
    );
    assert_eq!(action("answer", json!({"id": "a5", "agree": true})).0, 200);
    teach(
        &["post", &id, "walk"],
        json!({"path": "code/growth/fit.py", "lines": "1-2", "text": "x", "node": "one"}),
    );
    teach(&["post", &id, "quiz"], quiz("check", Some("one")));
    let l = lesson(5);
    assert!(!l.to_string().contains("SECRET"));
    assert_eq!(
        (&l["plan"]["on"], &l["plan"]["nodes"]),
        (&json!("one"), &json!(["one", "two"]))
    );
    let walk = |l: &Value| l["blocks"][0].clone();
    assert_eq!(
        (&walk(&l)["quote"], &walk(&l)["changed"], &walk(&l)["file"]),
        (
            &json!("a = 1\nb = 2"),
            &json!(false),
            &json!("code/growth/fit.py")
        )
    );
    fs::write(v.root.join("code/growth/fit.py"), "a = 1\nc = 2\n").unwrap();
    assert_eq!(walk(&lesson(5))["changed"], true);
    let (_, after) = action("answer", json!({"id": "a6", "pick": 2}));
    assert_eq!(after["blocks"][0]["html"]["explanation"], "<p>SECRET</p>\n");
    assert_eq!(after["blocks"][1]["correct"], true);
    assert_eq!(
        action(
            "side",
            json!({"id": "a7", "on": 6, "quote": "a = 1", "text": "why 1?"})
        )
        .0,
        200
    );

    // a tangent is made once, has the learner's words, and is in its lesson and in no list
    let off = json!({"id": "g1", "on": 6, "quote": "a word", "text": "What of two writers?"});
    let (status, went) = action("tangent", off.clone());
    assert_eq!(status, 200, "{went}");
    assert_eq!(action("tangent", off).1, went);
    let t = went["made"].as_str().unwrap().to_string();
    let its = &went["tangents"][0];
    assert_eq!(
        (&its["id"], &its["on"], &its["label"], &its["stage"]),
        (&json!(t), &json!(6), &json!(null), &json!("waiting"))
    );
    assert_eq!(api_json(&addr, "/api/lessons").1["total"], 1);
    let tangent = api_json(&addr, &format!("/api/lessons/{t}")).1;
    let said = &tangent["blocks"][0];
    assert_eq!(
        (&tangent["parent"], &said["kind"], &said["quote"]),
        (&json!(id), &json!("note"), &json!("a word"))
    );
    let link = json!({"id": "g2", "label": "Two writers"});
    let (status, _) = post(&format!("/api/lessons/{t}/link"), link);
    assert_eq!(status, 200);
    let put = lesson(9);
    assert_eq!(
        (&put["tangents"][0]["label"], &put["blocks"][0]["kind"]),
        (&json!("Two writers"), &json!("tangent"))
    );

    // given up at the version it was read at
    let stale = l["version"].clone();
    let page = first_md(&v.root.join("notes/projects/PRJ-0001-toy/lessons"));
    fs::write(&page, v.read(&page) + "\nedited\n").unwrap();
    assert_eq!(
        action("abandon", json!({"id": "a8", "version": stale})).0,
        409
    );
    let version = lesson(0)["version"].clone();
    let (status, l) = action(
        "abandon",
        json!({"id": "a9", "version": version, "text": "enough"}),
    );
    assert_eq!(
        (status, &l["stage"], &l["teacher"]),
        (200, &json!("abandoned"), &Value::Null)
    );
    assert!(v.read(&page).contains("status: abandoned"));
    assert!(events.until(10, |e| e["teacher"].is_null()).is_some());
    let (status, _) = api_json(&addr, "/api/lessons/LSN-20200101-nopage");
    assert!(status.contains("404"), "{status}");
    child.kill().unwrap();
    let _ = child.wait();
}

/// With a hub nobody answers at, the app serves, and a lesson says why it has no teacher.
#[test]
#[cfg(feature = "teacher")]
fn a_lesson_says_why_no_teacher_could_be_started() {
    use serde_json::{json, Value};
    let v = git_lab();
    let config = v.root.join(".cache/config/yajna");
    fs::create_dir_all(&config).unwrap();
    let secret = "secret-token-of-the-app";
    let token_file = config.join("token");
    fs::write(&token_file, secret).unwrap();
    // a port nothing listens on
    let port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port();
    let toml = |more: &str| {
        let file = token_file.display();
        let text = format!("teacher = \"saarthi\"\nhub = \"http://127.0.0.1:{port}\"\ntoken_file = '{file}'\nnode = \"bench1\"\n{more}");
        fs::write(config.join("learn.toml"), text).unwrap();
    };
    toml("wait = 1\n");
    let (mut child, addr, token) = serve_writable_in(&v.root, &[]);
    let origin = format!("http://{addr}");
    let ok = [
        ("Content-Type", "application/json"),
        ("Origin", origin.as_str()),
        ("X-Yajna-Token", token.as_str()),
    ];
    let post = |path: &str, body: Value| {
        let (status, body) = http(&addr, "POST", path, &ok, &body.to_string());
        (status, serde_json::from_str::<Value>(&body).unwrap())
    };
    let (status, made) = post("/api/lessons", json!({"id": "s1", "goal": "Why?"}));
    assert_eq!(status, 200, "{made}");
    let id = made["id"].as_str().unwrap();
    // the lesson is there at once, and says when the start has failed
    let mut events = Events::query(&addr, &format!("lesson={id}"));
    let failed = events.until(20, |e| {
        !e["teacher"]["why"].is_null() && e["teacher"]["state"] == "none"
    });
    let teacher = &failed.unwrap()["teacher"];
    assert_eq!(
        (&teacher["state"], &teacher["starts"]),
        (&json!("none"), &json!(true))
    );
    assert!(
        teacher["why"]
            .as_str()
            .unwrap()
            .contains(&format!("http://127.0.0.1:{port}: the hub is not reached")),
        "{teacher}"
    );
    let (status, why) = post(&format!("/api/lessons/{id}/teacher"), json!({"id": "t1"}));
    assert_eq!(status, 422, "{why}");
    let (status, why) = post(
        &format!("/api/lessons/{id}/teacher"),
        json!({"id": "t2", "request": "p1", "allow": true}),
    );
    assert_eq!(
        (status, &why["error"]),
        (422, &json!("that is no longer asked"))
    );
    // what is not quite an answer is not taken for a start
    for odd in [
        json!({"id": "t3", "request": 5, "allow": false}),
        json!({"id": "t4", "request": "p1"}),
        json!({"id": "t5", "allow": true}),
    ] {
        let (status, why) = post(&format!("/api/lessons/{id}/teacher"), odd);
        assert!(
            status == 422 && why["error"].as_str().unwrap().contains("`request`"),
            "{why}"
        );
    }
    assert!(api_json(&addr, "/api/notebook").0.contains("200"));

    // the command makes the lesson, and says the same
    let start = v.run(&["learn", "start", "Why not?"]);
    assert_eq!(start.code, 0);
    assert!(
        start.stdout.trim().ends_with("why-not.md"),
        "{}",
        start.stdout
    );
    assert!(
        start
            .stderr
            .contains("warning: no teacher was started: http://127.0.0.1"),
        "{}",
        start.stderr
    );
    assert!(start.stderr.contains("run `yajna learn teach LSN-"));
    let doctor = v.run(&["learn", "doctor"]);
    assert_eq!(doctor.code, 1);
    assert!(
        doctor.stdout.contains("no  http://127.0.0.1")
            && doctor.stdout.contains("ok  a server watches"),
        "{}",
        doctor.stdout
    );
    #[cfg(unix)]
    assert!(
        doctor
            .stdout
            .contains("others on this machine can read it: chmod 600"),
        "{}",
        doctor.stdout
    );
    child.kill().unwrap();
    let _ = child.wait();
    let doctor2 = v.run(&["learn", "doctor"]);
    assert!(
        doctor2.stdout.contains("no  no server watches"),
        "{}",
        doctor2.stdout
    );
    // `wait` waits as long as the machine says
    let env = [("YAJNA_AUTHOR", "agent:claude")];
    v.run_with(&["learn", "teach", id], None, &env);
    v.run_with(
        &["learn", "post", id, "ask"],
        Some("{\"question\": \"?\"}"),
        &env,
    );
    let out = v.run_with(&["learn", "wait", id], None, &env);
    assert!(out.stdout.contains("they are away"), "{}", out.stdout);

    // the token is in nothing that was said or written
    for said in [
        &start.stdout,
        &start.stderr,
        &doctor.stdout,
        &doctor.stderr,
        &made.to_string(),
        &why.to_string(),
    ] {
        assert!(!said.contains(secret), "{said}");
    }
    for file in walk(&v.root).into_iter().filter(|p| *p != token_file) {
        let bytes = fs::read(&file).unwrap_or_default();
        assert!(
            !String::from_utf8_lossy(&bytes).contains(secret),
            "{}",
            file.display()
        );
    }
    // a setting that is wrong is said, by its file and line and not its value, and stops nobody who
    // was started by hand
    toml(&format!("token = \"{secret}\"\n"));
    let out = v.run(&["learn", "doctor"]);
    assert!(
        out.code == 1 && out.stdout.contains("learn.toml:5: `token` is no setting"),
        "{}",
        out.stdout
    );
    let brief = v.run_with(&["learn", "brief", id], None, &env);
    assert!(
        brief.code == 0 && brief.stderr.contains("warning: "),
        "{}",
        brief.stderr
    );
    for said in [&out.stdout, &out.stderr, &brief.stdout, &brief.stderr] {
        assert!(!said.contains(secret), "{said}");
    }
    // nor is a token that was put where its file's path or the hub's address belongs
    for text in [
        format!("hub = \"http://127.0.0.1:{port}\"\ntoken_file = \"{secret}\""),
        format!("hub = \"{secret}\"\ntoken_file = \"x\""),
    ] {
        fs::write(
            config.join("learn.toml"),
            format!("teacher = \"saarthi\"\n{text}\n"),
        )
        .unwrap();
        for args in [&["learn", "doctor"][..], &["learn", "start", "Once more?"]] {
            let out = v.run(args);
            let said = format!("{}{}", out.stdout, out.stderr);
            assert!(
                !said.contains(secret)
                    && (said.contains("`token_file` names cannot be read")
                        || said.contains("`hub` is an address")),
                "{said}"
            );
        }
    }
    fs::write(config.join("learn.toml"), "teacher = \"none\"\n").unwrap();
    let out = v.run(&["learn", "doctor"]);
    assert!(
        out.code == 0 && out.stdout.contains("started by hand"),
        "{}",
        out.stdout
    );
}

/// A server an agent started in its own session takes nothing that is a person's to send: the agent
/// could send it as well.
#[test]
fn a_server_in_an_agents_session_takes_no_answer_and_no_leave() {
    use serde_json::json;
    let v = git_lab();
    let out = v.run(&["learn", "start", "Why?"]);
    let id = out
        .stdout
        .split('/')
        .find(|p| p.starts_with("LSN-"))
        .unwrap()[..19]
        .to_string();
    let teacher = [("CLAUDE_CODE_SESSION_ID", "s-1"), ("CLAUDECODE", "1")];
    assert_eq!(v.run_with(&["learn", "teach", &id], None, &teacher).code, 0);
    let ask = r#"{"question": "What for?"}"#;
    assert_eq!(
        v.run_with(&["learn", "post", &id, "ask"], Some(ask), &teacher)
            .code,
        0
    );
    // known by its session, or by its name alone
    for env in [&teacher[..], &[("YAJNA_AUTHOR", "agent:claude")]] {
        let (mut child, addr, token) = serve_writable_in(&v.root, env);
        let origin = format!("http://{addr}");
        let ok = [
            ("Content-Type", "application/json"),
            ("Origin", origin.as_str()),
            ("X-Yajna-Token", token.as_str()),
        ];
        for (action, body) in [
            ("answer", json!({"id": "a1", "text": "x"})),
            ("note", json!({"id": "a2", "text": "x"})),
            (
                "teacher",
                json!({"id": "a3", "request": "p1", "allow": true}),
            ),
        ] {
            let path = format!("/api/lessons/{id}/{action}");
            let (status, why) = http(&addr, "POST", &path, &ok, &body.to_string());
            assert!(
                status == 422 && why.contains("an agent started this server"),
                "{action}: {status} {why}"
            );
        }
        // reading is anybody's
        let (_, l) = api_json(&addr, &format!("/api/lessons/{id}"));
        assert_eq!(l["blocks"].as_array().unwrap().len(), 1);
        child.kill().unwrap();
        let _ = child.wait();
    }
}
