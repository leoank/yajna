use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub struct Vault {
    pub _dir: tempfile::TempDir,
    pub root: PathBuf,
}

pub fn vault() -> Vault {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().to_path_buf();
    for d in [
        "projects",
        "protocols",
        "materials",
        "equipment",
        "builds",
        "agents",
        "log",
        "references",
    ] {
        fs::create_dir_all(root.join("notes").join(d)).unwrap();
    }
    fs::write(
        root.join("notes/counters.yaml"),
        "PRJ: 0\nEXP: 0\nPRO: 0\nMAT: 0\nANA: 0\nEQP: 0\nBLD: 0\n",
    )
    .unwrap();
    fs::write(root.join("notes/tasks.md"), "# Tasks\n\n- [ ] \n").unwrap();
    fs::write(
        root.join("yajna.toml"),
        "shape = \"lab\"\nnamespace = \"yajna\"\nauthor = \"tester\"\nvault = \"notes\"\ntimezone = \"UTC\"\n",
    )
    .unwrap();
    Vault { _dir: dir, root }
}

/// An empty directory: for `init` and as a graduation target.
pub fn empty() -> Vault {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    Vault { _dir: dir, root }
}

pub const BIB: &str = "@article{shih2015cloning,\n  title = {Cloning on a {Chip}},\n  author = {Shih, Steve and Goyal, Garima},\n  year = {2015},\n  doi = {10.1021/acs.analchem.5b01905},\n  journal = {Analytical Chemistry}\n}\n\n@book{other2020,\n  title = {Unrelated},\n  year = {2020}\n}\n";

pub fn git(root: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@example.com")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@example.com")
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).into_owned()
}

pub struct Out {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// The binary, kept from the machine it is tested on: the index, the registry (ADR-0032), the
/// user's config and the data store are under `base`, and what the environment says of an
/// author, an editor or a harness's session is taken away. A test that needs one of these
/// sets it on the command; one that needs less takes it off (`env_remove`).
pub fn yajna(base: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_yajna"));
    for var in [
        "EDITOR",
        "VISUAL",
        "YAJNA_ANSWERS",
        "YAJNA_AUTHOR",
        "CLAUDE_CODE_SESSION_ID",
        "CLAUDECODE",
        "YAJNA_SESSION_ID",
        "YAJNA_HARNESS",
    ] {
        cmd.env_remove(var);
    }
    cmd.env("YAJNA_CACHE", base)
        .env("XDG_STATE_HOME", base.join("state"))
        .env("XDG_CONFIG_HOME", base.join("config"))
        .env("XDG_DATA_HOME", base.join("data"))
        .env("YAJNA_REMEMBER_TEMP", "1");
    cmd
}

impl Vault {
    /// The binary with this notebook's own cache, registry and config.
    pub fn command(&self) -> Command {
        yajna(&self.root.join(".cache"))
    }

    pub fn run(&self, args: &[&str]) -> Out {
        self.run_with(args, None, &[])
    }

    pub fn run_with(&self, args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> Out {
        let mut cmd = self.command();
        cmd.arg("--root")
            .arg(&self.root)
            .args(args)
            // reproducible date IDs: this day, then a sequence (EXP-20261021-000001)
            .env("YAJNA_FIXED_TIME", "2026-10-21T00:00:00Z");
        for (k, v) in env {
            cmd.env(k, v);
        }
        cmd.stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        let mut child = cmd.spawn().unwrap();
        if let Some(text) = stdin {
            child
                .stdin
                .take()
                .unwrap()
                .write_all(text.as_bytes())
                .unwrap();
        }
        let out = child.wait_with_output().unwrap();
        Out {
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    pub fn path(&self, out: &Out) -> PathBuf {
        self.root.join(out.stdout.lines().next().unwrap().trim())
    }

    pub fn read(&self, p: &Path) -> String {
        fs::read_to_string(p).unwrap()
    }
}

/// A lab with two themed experiments, runs with metrics, a protocol, a material, a
/// reading note and log lines: what the index, the queries and the site are tested on.
pub fn indexed_lab() -> Vault {
    let v = vault();
    fs::create_dir_all(v.root.join("references")).unwrap();
    fs::write(v.root.join("references/library.bib"), BIB).unwrap();
    assert_eq!(v.run(&["new", "project", "Archaeal division"]).code, 0);
    assert_eq!(v.run(&["new", "protocol", "Transformation"]).code, 0);
    let out = v.run(&["new", "material", "Strain xyz", "--kind", "strain"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = v.run(&["new", "experiment", "ESCRT timing", "--project", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let e1 = v.path(&out);
    fs::write(
        &e1,
        v.read(&e1)
            .replace("status: planned", "status: concluded")
            .replace("outcome: null", "outcome: positive")
            .replace("tags: []", "tags: [timing]")
            .replace("materials: []", "materials: [MAT-0001]")
            .replace("protocols: []", "protocols: [PRO-0001@1]")
            + "\nBuilds on [@shih2015cloning]; see [[PRO-0001|the protocol]].\n\n- [ ] repeat at 37C\n",
    )
    .unwrap();
    let out = v.run(&[
        "new",
        "experiment",
        "ESCRT timing under confinement",
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let e2 = v.path(&out);
    fs::write(
        &e2,
        v.read(&e2)
            .replace("tags: []", "tags: [timing]")
            .replace("influenced_by: []", "influenced_by: [EXP-20261021-000001]"),
    )
    .unwrap();
    let out = v.run(&[
        "new",
        "experiment",
        "Membrane tension",
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let e3 = v.path(&out);
    fs::write(&e3, v.read(&e3).replace("tags: []", "tags: [mechanics]")).unwrap();
    for (loss, lr) in [("0.42", "0.01"), ("0.31", "0.001"), ("0.35", "0.003")] {
        let out = v.run_with(
            &["result", "--experiment", "EXP-20261021-000001"],
            Some(&format!(
                "===RESULT=== {{\"loss\": {loss}, \"lr\": {lr}}}\n"
            )),
            &[],
        );
        assert_eq!(out.code, 0, "{}", out.stderr);
    }
    // the project page lists its experiments with one line each, the experiment its runs
    let prj = v
        .root
        .join("notes/projects/PRJ-0001-archaeal-division/README.md");
    fs::write(
        &prj,
        v.read(&prj) + "- [[EXP-20261021-000001]] timing of ESCRT recruitment, positive\n- [[EXP-20261021-000002]] the same under confinement\n- [[EXP-20261021-000003]] membrane tension as a confound\n",
    )
    .unwrap();
    let first_run = walk(
        &v.root
            .join("notes/projects/PRJ-0001-archaeal-division/runs"),
    )
    .into_iter()
    .find(|p| p.extension().map(|e| e == "md").unwrap_or(false))
    .unwrap();
    let first_run_id = first_run.file_stem().unwrap().to_string_lossy().to_string();
    fs::write(
        &e1,
        v.read(&e1) + &format!("\n- [[{first_run_id}]] the baseline sweep point\n"),
    )
    .unwrap();
    assert_eq!(v.run(&["ref", "shih2015cloning", "--note"]).code, 0);
    assert_eq!(
        v.run(&[
            "log",
            "Thawed [[MAT-0001]] for [[EXP-20261021-000001]]",
            "--date",
            "2026-10-15",
            "--time",
            "09:10"
        ])
        .code,
        0
    );
    assert_eq!(
        v.run(&[
            "log",
            "--author",
            "agent:planner",
            "--date",
            "2026-10-16",
            "--time",
            "11:00",
            "Drafted [[EXP-20261021-000002]]"
        ])
        .code,
        0
    );
    // the planner's session that day
    let out = v.run(&[
        "new",
        "agent",
        "Plan the timing work",
        "--author",
        "agent:planner",
    ]);
    let ags = v.path(&out);
    let text = v.read(&ags);
    let started = text.lines().find(|l| l.starts_with("started:")).unwrap();
    fs::write(
        &ags,
        text.replace(started, "started: 2026-10-16T10:00+01:00")
            .replace("harness: \"\"", "harness: claude-code"),
    )
    .unwrap();
    fill_experiments(&v.root);
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    v
}

pub fn first_md(dir: &Path) -> PathBuf {
    let mut pages: Vec<PathBuf> = walk(dir)
        .into_iter()
        .filter(|p| p.extension().map(|e| e == "md").unwrap_or(false))
        .collect();
    pages.sort();
    pages.remove(0)
}

/// A committed lab with one project and one experiment, on branch `main`.
pub fn git_lab() -> Vault {
    let v = vault();
    assert_eq!(v.run(&["new", "project", "Toy"]).code, 0);
    assert_eq!(
        v.run(&["new", "experiment", "First", "--project", "PRJ-0001"])
            .code,
        0
    );
    git(&v.root, &["init", "-q", "-b", "main"]);
    // the test's cache lives in the vault's root; it is never part of the history
    fs::write(v.root.join(".gitignore"), "/.cache/\n").unwrap();
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "lab"]);
    v
}

/// One HTTP/1.1 request to the server at `addr`, its headers as given: the answer's head and
/// body as they came.
fn exchange(
    addr: &str,
    method: &str,
    path: &str,
    headers: &[&str],
    body: &str,
) -> (String, Vec<u8>) {
    use std::io::Read;
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    let mut req = format!("{method} {path} HTTP/1.1\r\nConnection: close\r\n");
    for h in headers {
        req.push_str(h);
        req.push_str("\r\n");
    }
    req.push_str("\r\n");
    req.push_str(body);
    s.write_all(req.as_bytes()).unwrap();
    let mut out = Vec::new();
    s.read_to_end(&mut out).unwrap();
    let split = out.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&out[..split]).to_string();
    (head, out[split + 4..].to_vec())
}

/// A GET of `path` addressed to `host`: the whole answer as text.
pub fn http_get(addr: &str, host: &str, path: &str) -> String {
    let (head, body) = exchange(addr, "GET", path, &[&format!("Host: {host}")], "");
    format!("{head}\r\n\r\n{}", String::from_utf8_lossy(&body))
}

/// A GET with more headers: (status line, headers in lower case, body).
pub fn http_req(addr: &str, path: &str, extra: &[&str]) -> (String, String, Vec<u8>) {
    let (head, body) = exchange(
        addr,
        "GET",
        path,
        &[&["Host: localhost"], extra].concat(),
        "",
    );
    let (status, headers) = head.split_once("\r\n").unwrap_or((&head, ""));
    (status.to_string(), headers.to_lowercase(), body)
}

pub fn api_json(addr: &str, path: &str) -> (String, serde_json::Value) {
    let (status, _, body) = http_req(addr, path, &[]);
    (status, serde_json::from_slice(&body).unwrap())
}

/// Fill what `yajna new experiment` leaves for the author in every experiment under `root`
/// (Question, Hypothesis, Plan, Success criteria), as an author does before the first run.
pub fn fill_experiments(root: &Path) {
    for p in walk(&root.join("notes")) {
        let Ok(text) = fs::read_to_string(&p) else {
            continue;
        };
        if !text.contains("\ntype: experiment\n") {
            continue;
        }
        let filled = text
            .replace("## Question\n\n", "## Question\nDoes it hold?\n\n")
            .replace(
                "If H1 is true we expect ... ; if false we expect ...",
                "If it holds, the runs agree.",
            )
            .replace("## Plan\n1. \n", "## Plan\n1. Run it.\n")
            .replace(
                "## Success criteria\n\n",
                "## Success criteria\nThe runs agree.\n\n",
            );
        fs::write(&p, filled).unwrap();
    }
}

pub fn walk(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Ok(rd) = fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                out.extend(walk(&p));
            } else {
                out.push(p);
            }
        }
    }
    out
}

/// A home for the user registry, and yajna run from any directory with it (ADR-0032).
pub struct Home {
    pub dir: tempfile::TempDir,
}

impl Home {
    pub fn new() -> Home {
        Home {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    pub fn config(&self, text: &str) {
        let p = self.dir.path().join("config/yajna/config.toml");
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    pub fn run(&self, cwd: &Path, args: &[&str], env: &[(&str, &str)]) -> Out {
        let mut cmd = yajna(self.dir.path());
        cmd.current_dir(cwd)
            .args(args)
            .env("YAJNA_CACHE", self.dir.path().join("cache"))
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@example.com")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@example.com")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .stdin(Stdio::null());
        for (k, v) in env {
            cmd.env(k, v);
        }
        let out = cmd.output().unwrap();
        Out {
            code: out.status.code().unwrap_or(-1),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }
}

/// One HTTP/1.1 request to the server at `addr`: (status, body).
pub fn http(
    addr: &str,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (u16, String) {
    let mut all = vec![
        format!("Host: {addr}"),
        format!("Content-Length: {}", body.len()),
    ];
    all.extend(headers.iter().map(|(k, v)| format!("{k}: {v}")));
    let all: Vec<&str> = all.iter().map(String::as_str).collect();
    let (head, out) = exchange(addr, method, path, &all, body);
    let status = head[9..12].parse().unwrap();
    let out = String::from_utf8(out).unwrap();
    let body = out.as_str();
    // a chunked body: the JSON is on the line after the first size
    let body = match body.split_once("\r\n") {
        Some((size, rest)) if u64::from_str_radix(size.trim(), 16).is_ok() => {
            rest.rsplit_once("\r\n0").map_or(rest, |(b, _)| b)
        }
        _ => body,
    };
    (status, body.to_string())
}

/// Today in UTC, the timezone of the scratch notebooks.
pub fn today() -> String {
    let out = Command::new("date")
        .args(["-u", "+%Y-%m-%d"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A directory of stand-ins for tools a test cannot run for real, put first on PATH.
pub fn fake_bin(tools: &[(&str, &str)]) -> (Vault, String) {
    let bin = empty();
    for (name, body) in tools {
        let p = bin.root.join(name);
        fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&p, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let path = format!("{}:{}", bin.root.display(), std::env::var("PATH").unwrap());
    (bin, path)
}

pub fn set_field(page: &Path, key: &str, value: &str) {
    let text = fs::read_to_string(page).unwrap();
    let line = text
        .lines()
        .find(|l| l.starts_with(&format!("{key}:")))
        .map(str::to_string);
    let text = match line {
        Some(l) => text.replacen(&l, &format!("{key}: {value}"), 1),
        None => text.replacen("\ncreated:", &format!("\n{key}: {value}\ncreated:"), 1),
    };
    fs::write(page, text).unwrap();
}

pub fn executable(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

/// A lab whose run RUN-20261021-000001 wrote `out.txt` beside its script from `SEED` and
/// printed a loss, recorded with its env, output and results.tsv row, all committed.
pub fn reproducible_lab() -> (Vault, String, PathBuf) {
    let v = git_lab();
    fill_experiments(&v.root);
    let out = v.run(&[
        "new",
        "run",
        "--experiment",
        "EXP-20261021-000001",
        "--kind",
        "compute",
    ]);
    let page = v.path(&out);
    let id = page.file_stem().unwrap().to_str().unwrap().to_string();
    let dir = format!("notes/projects/PRJ-0001-toy/runs/{id}");
    executable(
        &v.root.join(&dir).join("run.sh"),
        "#!/bin/sh\nout=\"${YAJNA_RUN_DIR:-$(dirname \"$0\")}\"\nmkdir -p \"$out\"\necho \"seed $SEED\" > \"$out/out.txt\"\necho '===RESULT=== {\"loss\": 0.5}'\n",
    );
    set_field(&page, "script", &format!("{dir}/run.sh"));
    set_field(&page, "status", "done");
    // through sh, not executed itself: on Linux a file just written can still be held open
    // for writing by a child another test is forking, and exec fails with ETXTBSY
    let ran = Command::new("sh")
        .arg(v.root.join(&dir).join("run.sh"))
        .current_dir(&v.root)
        .env("SEED", "1")
        .output()
        .unwrap();
    assert!(ran.status.success());
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "code"]);
    let out = v.run_with(
        &[
            "run",
            "record",
            &id,
            "--env",
            "SEED",
            "--outputs",
            v.root.join(&dir).join("out.txt").to_str().unwrap(),
        ],
        None,
        &[("SEED", "1")],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let tsv = v
        .root
        .join("notes/projects/PRJ-0001-toy/experiments/EXP-20261021-000001/results.tsv");
    fs::create_dir_all(tsv.parent().unwrap()).unwrap();
    fs::write(
        &tsv,
        format!("run\tfinished\tloss\r\n{id}\t2026-10-21T00:00+00:00\t0.5\r\n"),
    )
    .unwrap();
    // what it showed, its own line (ADR-0056)
    set_field(&page, "found", "seed 1, loss 0.5");
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "run"]);
    assert_eq!(
        v.run(&["validate"]).code,
        0,
        "{}",
        v.run(&["validate"]).stdout
    );
    (v, id, tsv)
}

/// `yajna serve --review` started on `root`: the child and its address and token.
pub fn serve_writable(root: &Path) -> (std::process::Child, String, String) {
    // started from an agent's shell: what the owner writes is still the owner's
    serve_writable_in(root, &[("YAJNA_AUTHOR", "agent:claude")])
}

/// The same with this environment, a person's shell when it is empty.
pub fn serve_writable_in(
    root: &Path,
    env: &[(&str, &str)],
) -> (std::process::Child, String, String) {
    use std::io::BufRead;
    let mut child = yajna(&root.join(".cache"))
        .arg("--root")
        .arg(root)
        .args(["serve", "--review", "--port", "0"])
        .envs(env.iter().copied())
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
        .unwrap();
    (child, addr.to_string(), token.to_string())
}

/// Every file under `dir` but git's and the caches, with its bytes: two of these are equal when
/// nothing was changed.
pub fn snapshot(dir: &Path) -> std::collections::BTreeMap<PathBuf, Vec<u8>> {
    walk(dir)
        .into_iter()
        .filter(|p| {
            !p.components()
                .any(|c| [".git", ".cache"].contains(&c.as_os_str().to_str().unwrap_or("")))
        })
        .map(|p| (p.clone(), fs::read(&p).unwrap_or_default()))
        .collect()
}
