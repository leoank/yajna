//! End-to-end checks of the binary against a throwaway vault. These mirror the Python
//! CLI's test suite; parity between the two is judged by them.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

struct Vault {
    _dir: tempfile::TempDir,
    root: PathBuf,
}

fn vault() -> Vault {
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
fn empty() -> Vault {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    Vault { _dir: dir, root }
}

const BIB: &str = "@article{shih2015cloning,\n  title = {Cloning on a {Chip}},\n  author = {Shih, Steve and Goyal, Garima},\n  year = {2015},\n  doi = {10.1021/acs.analchem.5b01905},\n  journal = {Analytical Chemistry}\n}\n\n@book{other2020,\n  title = {Unrelated},\n  year = {2020}\n}\n";

fn git(root: &Path, args: &[&str]) -> String {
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

struct Out {
    code: i32,
    stdout: String,
    stderr: String,
}

impl Vault {
    fn run(&self, args: &[&str]) -> Out {
        self.run_with(args, None, &[])
    }

    fn run_with(&self, args: &[&str], stdin: Option<&str>, env: &[(&str, &str)]) -> Out {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_yajna"));
        cmd.arg("--root")
            .arg(&self.root)
            .args(args)
            .env_remove("EDITOR")
            .env_remove("VISUAL")
            .env_remove("YAJNA_ANSWERS")
            // an agent's session exports its handle; the tests are the human's unless they say
            .env_remove("YAJNA_AUTHOR")
            // nor the harness's session the tests may run in
            .env_remove("CLAUDE_CODE_SESSION_ID")
            .env_remove("CLAUDECODE")
            .env_remove("YAJNA_SESSION_ID")
            .env_remove("YAJNA_HARNESS")
            .env("YAJNA_CACHE", self.root.join(".cache"))
            // the user registry (ADR-0032) stays out of the real home
            .env("XDG_STATE_HOME", self.root.join(".cache/state"))
            .env("YAJNA_REMEMBER_TEMP", "1")
            .env("XDG_CONFIG_HOME", self.root.join(".cache/config"))
            .env("XDG_DATA_HOME", self.root.join(".cache/data"))
            // reproducible date IDs: EXP-20261021-000001 of the counter days is EXP-20261021-000001 here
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

    fn path(&self, out: &Out) -> PathBuf {
        self.root.join(out.stdout.lines().next().unwrap().trim())
    }

    fn read(&self, p: &Path) -> String {
        fs::read_to_string(p).unwrap()
    }
}

#[test]
fn new_log_result_tasks_validate() {
    let v = vault();
    let out = v.run(&["new", "project", "Archaeal division"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("PRJ-0001-archaeal-division/README.md"));

    let out = v.run(&["new", "experiment", "ESCRT timing", "--project", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out
        .stdout
        .contains("experiments/EXP-20261021-000001-escrt-timing.md"));

    assert_eq!(
        v.run(&["new", "material", "Strain xyz", "--kind", "strain"])
            .code,
        0
    );
    let out = v.run(&["new", "protocol", "Transformation"]);
    assert_eq!(out.code, 0);
    let pro = v.path(&out);
    let text = v.read(&pro).replace(
        "1. First step. {duration: 5m}\n2. \n",
        "1. Thaw [[MAT-0001]] on ice. {duration: 15m, materials: [MAT-0001], check: \"tube on ice\"}\n2. Spin at 4000 g. {duration: 10m, wait: true}\n3. Plain step with no attributes.\n",
    );
    fs::write(&pro, text).unwrap();

    let out = v.run(&["new", "run", "--experiment", "EXP-20261021-000001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let re = regex_lite(&out.stdout, "runs/RUN-");
    assert!(re, "{}", out.stdout);
    let run = v.path(&out);
    assert!(v.read(&run).contains("experiment: EXP-20261021-000001"));

    let out = v.run(&[
        "log",
        "Started",
        "induction",
        "for",
        "[[EXP-20261021-000001]]",
        "--time",
        "09:10",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let day = walk(&v.root.join("notes/log"))
        .into_iter()
        .find(|p| p.extension().map(|e| e == "md").unwrap_or(false))
        .unwrap();
    assert!(v
        .read(&day)
        .contains("- 09:10 Started induction for [[EXP-20261021-000001]]\n"));

    let output =
        "training...\n===RESULT=== {\"loss\": 0.42, \"steps\": 3000, \"tag\": \"baseline\"}\n";
    let out = v.run_with(
        &["result", "--experiment", "EXP-20261021-000001"],
        Some(output),
        &[],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let tsv = v.root.join(
        "notes/projects/PRJ-0001-archaeal-division/experiments/EXP-20261021-000001/results.tsv",
    );
    assert!(tsv.is_file());
    let run_page = v.path(&out);
    let page = v.read(&run_page);
    assert!(page.contains("status: done\n"), "{page}");
    assert!(page.contains("| loss | 0.42 |"), "{page}");
    let out = v.run_with(
        &["result", "--experiment", "EXP-20261021-000001"],
        Some("===RESULT=== {\"loss\": 0.40, \"steps\": 3000, \"lr\": 0.001}\n"),
        &[],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let tsv_text = v.read(&tsv);
    let lines: Vec<&str> = tsv_text.lines().collect();
    assert_eq!(
        lines[0].split('\t').collect::<Vec<_>>(),
        vec!["run", "finished", "loss", "steps", "tag", "lr"]
    );
    assert_eq!(lines.len(), 3);
    assert!(lines[1].ends_with("baseline\t"), "{}", lines[1]);

    let out = v.run(&["tasks"]);
    assert_eq!(out.code, 0);
    assert!(!out.stdout.contains("counters"));

    fill_experiments(&v.root);
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("valid"));
}

#[test]
fn validate_catches_problems() {
    let v = vault();
    v.run(&["new", "project", "P"]);
    let out = v.run(&["new", "experiment", "E", "--project", "PRJ-0001"]);
    let exp = v.path(&out);
    fs::write(
        &exp,
        v.read(&exp)
            .replace("status: planned", "status: bogus")
            .replace("materials: []", "materials: [MAT-0099]"),
    )
    .unwrap();
    let out = v.run(&["new", "protocol", "Bad steps"]);
    let pro = v.path(&out);
    fs::write(
        &pro,
        v.read(&pro).replace(
            "1. First step. {duration: 5m}\n2. \n",
            "1. Ok. {duration: 5m}\n3. Skipped number. {duration: nonsense}\n",
        ),
    )
    .unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout.contains("status:") && out.stdout.contains("is not one of"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("link to unknown id MAT-0099"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("step numbering: expected 2, found 3"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("duration"), "{}", out.stdout);
}

/// A code-native protocol (docs/protocol-framework.md): `source` is a path, not a link, even
/// when its directory is named by the protocol's ID; it must exist; the generated steps,
/// with their keys, groups and decisions, validate. A material's `source` stays a link.
#[test]
fn codified_protocol_source_is_a_path() {
    let v = vault();
    let out = v.run(&["new", "material", "Cells", "--kind", "strain"]);
    let mat = v.path(&out);
    let out = v.run(&["new", "protocol", "Transformation"]);
    let pro = v.path(&out);
    let steps = "## Steps\n### Prepare\n\
        1. Add 50 uL of cells [[MAT-0001]] to T1, T2, on ice. {materials: [MAT-0001], volume: 50uL, keys: [\"prepare.add_cells[T1]\", \"prepare.add_cells[T2]\"]}\n\
        2. Measure OD600 of T1 and record it. {measure: od600, record: true, key: \"prepare.od[T1]\"}\n\n\
        ### Plate\n\
        3. Decision: if OD600 of T1 is below 0.5, use 100 uL; otherwise 20 uL. {key: \"plate.volume[T1]\"}\n\
        4. Plate 100 uL or 20 uL (step 3) of T1 onto agar plates, spread. {volume: \"100uL or 20uL\", key: \"plate.spread[T1]\"}\n";
    let source = "source: notes/protocols/PRO-0001/protocol.py";
    let page = v
        .read(&pro)
        .replace("stage: text ", &format!("stage: codified\n{source}\n#"))
        .replace("## Steps\n1. First step. {duration: 5m}\n2. \n", steps);
    fs::write(&pro, page).unwrap();

    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    let missing = "source notes/protocols/PRO-0001/protocol.py does not exist";
    assert!(out.stdout.contains(missing), "{}", out.stdout);
    assert!(!out.stdout.contains("namespace"), "{}", out.stdout);

    let code = v.root.join("notes/protocols/PRO-0001");
    fs::create_dir_all(&code).unwrap();
    fs::write(code.join("protocol.py"), "").unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    // a material's source is not a path: an ID there is still a link to check
    let made = v
        .read(&mat)
        .replace("tags: []", "tags: []\nsource: PRO-0099");
    fs::write(&mat, made).unwrap();
    let out = v.run(&["validate"]);
    assert!(out.stdout.contains("PRO-0099"), "{}", out.stdout);
}

#[test]
fn missing_title_is_an_error_without_a_terminal() {
    let v = vault();
    let out = v.run(&["new", "experiment"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("a title is required for an experiment"),
        "{}",
        out.stderr
    );
    let out = v.run(&["new", "protocol"]);
    assert!(
        out.stderr.contains("required for a protocol"),
        "{}",
        out.stderr
    );
}

#[test]
fn title_with_colon_and_unfinished_agent_page() {
    let v = vault();
    v.run(&["new", "project", "P"]);
    let out = v.run(&[
        "new",
        "experiment",
        "Ratio: a vs b",
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(v.read(&v.path(&out)).contains("title: \"Ratio: a vs b\"\n"));
    let out = v.run(&["new", "agent", "Plate layout", "--author", "agent:claude"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let ags = v.path(&out);
    assert!(v.read(&ags).contains("finished: null"));
    fs::write(
        &ags,
        v.read(&ags)
            .replace("harness: \"\"", "harness: claude-code"),
    )
    .unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
}

#[test]
fn interactive_new() {
    let v = vault();
    v.run(&["new", "project", "P"]);
    let out = v.run_with(
        &["new"],
        None,
        &[("YAJNA_ANSWERS", "experiment\nInteractive one\nPRJ-0001")],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout
            .contains("experiments/EXP-20261021-000001-interactive-one.md"),
        "{}",
        out.stdout
    );
    let out = v.run_with(
        &["new"],
        None,
        &[("YAJNA_ANSWERS", "run\nEXP-20261021-000001\ncompute")],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("runs/RUN-"));
    let run = v.read(&v.path(&out));
    assert!(run.contains("kind: compute"));
    assert!(run.contains("experiment: EXP-20261021-000001"));
    // The scripted answer for a run's kind may be empty: the default (first enum value) wins.
    let out = v.run_with(
        &["new"],
        None,
        &[("YAJNA_ANSWERS", "run\nEXP-20261021-000001\n")],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(v.read(&v.path(&out)).contains("kind: bench"));
}

#[test]
fn interactive_project_with_code() {
    let v = vault();
    let out = v.run_with(
        &["new"],
        None,
        &[("YAJNA_ANSWERS", "project\nToy model\ny")],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("PRJ-0001-toy-model/README.md"));
    assert!(v.read(&v.path(&out)).contains("code: code/toy-model"));
    assert!(v.root.join("code/toy-model/flake.nix").is_file());
}

#[test]
fn ref_note_quotes_a_title_with_a_colon() {
    let v = vault();
    fs::create_dir_all(v.root.join("references")).unwrap();
    fs::write(
        v.root.join("references/library.bib"),
        "@software{cedar,\n  title = {Cedar: a policy language and evaluation engine},\n  author = {{Cedar contributors}: core #1},\n  year = {2026}\n}\n",
    )
    .unwrap();
    fs::write(v.root.join("yajna.toml"), "author = \"tester\"\nvault = \"notes\"\ntimezone = \"UTC\"\nbibliography = \"references/library.bib\"\n").unwrap();
    assert_eq!(v.run(&["ref", "cedar", "--note"]).code, 0);
    let text = v.read(&v.root.join("notes/references/cedar.md"));
    assert!(
        text.contains("title: \"Cedar: a policy language and evaluation engine\"\n"),
        "{text}"
    );
    assert!(
        text.contains("authors: \"Cedar contributors: core #1\"\n"),
        "{text}"
    );
    let out = v.run(&["validate"]);
    assert!(!out.stdout.contains("does not parse"), "{}", out.stdout);
}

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
fn project_code_scaffold() {
    let v = vault();
    fs::write(
        v.root.join("flake.nix"),
        "{\n# projects: registered by yajna new project --code\n}\n",
    )
    .unwrap();
    let out = v.run(&["new", "project", "Toy model", "--code"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let flake = v.read(&v.root.join("flake.nix"));
    assert!(
        flake.contains(
            "inputs.toy-model = { url = \"path:./code/toy-model\"; inputs.nixpkgs.follows"
        ),
        "{flake}"
    );
    assert!(v
        .read(&v.root.join("code/toy-model/flake.nix"))
        .contains("flake-parts"));
    let arch = v.read(&v.root.join("code/toy-model/docs/architecture.md"));
    assert!(
        arch.starts_with("# Toy model: architecture") && arch.contains("[[PRJ-0001]]"),
        "{arch}"
    );
    assert!(v
        .read(&v.root.join("code/toy-model/docs/decisions/README.md"))
        .contains("ADR-0001"));
    let page = v.read(&v.path(&out));
    assert!(page.contains("code: code/toy-model"));
    let readme = v.read(&v.root.join("code/toy-model/README.md"));
    assert!(readme.contains("[[PRJ-0001]]"));
    assert!(readme.contains("notes/projects/PRJ-0001-toy-model/README.md"));
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    fs::remove_dir_all(v.root.join("code/toy-model")).unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    assert!(out
        .stdout
        .contains("code directory code/toy-model does not exist"));
    assert_eq!(v.run(&["new", "protocol", "P", "--code"]).code, 1);
}

#[test]
fn missing_project_is_an_error() {
    let v = vault();
    let out = v.run(&["new", "experiment", "E", "--project", "PRJ-0042"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("PRJ-0042"));
    let out = v.run(&["new", "experiment", "E"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("--project"));
}

#[test]
fn flags_a_type_has_no_field_for_are_errors() {
    let v = vault();
    // a project has no kind: --kind used to be dropped silently
    let out = v.run(&["new", "project", "P", "--kind", "code"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("--code"), "{}", out.stderr);
    assert_eq!(v.run(&["new", "project", "P"]).code, 0);
    let out = v.run(&[
        "new",
        "experiment",
        "E",
        "--project",
        "PRJ-0001",
        "--kind",
        "bench",
    ]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr
            .contains("--kind does not apply to experiment pages"),
        "{}",
        out.stderr
    );
    let out = v.run(&["new", "protocol", "Pr", "--project", "PRJ-0001"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("--project does not apply"),
        "{}",
        out.stderr
    );

    // a kind outside the schema fails here, not at the next validate
    let out = v.run(&["new", "run", "--project", "PRJ-0001", "--kind", "compte"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("bench, compute, assembly, calibration"),
        "{}",
        out.stderr
    );
    let out = v.run(&["new", "material", "M", "--kind", "plasmid"]);
    assert_eq!(out.code, 0, "{}", out.stderr);

    // a protocol's kind comes from --kind (it was always written as bench)
    let out = v.run(&["new", "protocol", "Pr", "--kind", "compute"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(v.read(&v.path(&out)).contains("\nkind: compute "));
    let out = v.run(&["new", "protocol", "Pr2"]);
    assert!(v.read(&v.path(&out)).contains("\nkind: bench "));

    let out = v.run(&["new", "experiment", "E", "--project", "PRJ-0001"]);
    let exp = v.path(&out);
    let id = v
        .read(&exp)
        .split("id: ")
        .nth(1)
        .unwrap()
        .lines()
        .next()
        .unwrap()
        .to_string();
    let out = v.run(&["result", "--experiment", &id, "--kind", "gpu"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr
            .contains("--kind gpu: run kind must be one of bench, compute"),
        "{}",
        out.stderr
    );
    let out = v.run(&["import", "benchling", "nothing", "--status", "done"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr
            .contains("--status done: experiment status must be one of"),
        "{}",
        out.stderr
    );
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
}

#[test]
fn namespaced_links_need_a_registered_repo() {
    let v = vault();
    v.run(&["new", "project", "P"]);
    let out = v.run(&["new", "experiment", "E", "--project", "PRJ-0001"]);
    let exp = v.path(&out);
    fs::write(
        &exp,
        v.read(&exp) + "\nSee [[rc2s2/EXP-20261021-000003]] and [[yajna/PRO-0012@2]].\n",
    )
    .unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout.contains("namespace rc2s2 not in [repos]"),
        "{}",
        out.stdout
    );
    fs::write(v.root.join("yajna.toml"), "author = \"tester\"\nvault = \"notes\"\ntimezone = \"UTC\"\n[repos]\nrc2s2 = \"github:leoank/rc2s2\"\nyajna = \"github:leoank/yajna\"\n").unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
}

#[test]
fn init_lab() {
    let v = empty();
    let out = v.run(&["init", "lab", "--namespace", "mylab", "--author", "tester"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(v.root.join("notes/counters.yaml").is_file());
    assert!(v.root.join("notes/protocols").is_dir());
    assert!(v.root.join("references/library.bib").is_file());
    let cfg = v.read(&v.root.join("yajna.toml"));
    assert!(cfg.contains("shape = \"lab\""), "{cfg}");
    assert!(cfg.contains("namespace = \"mylab\""), "{cfg}");
    assert!(cfg.contains("[repos]"), "{cfg}");
    let out = v.run(&["new", "project", "Archaeal division"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(v.read(&v.path(&out)).contains("author: tester"));
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(v.run(&["init", "lab"]).code, 1, "a second init must refuse");
}

#[test]
fn init_project_in_a_code_repo() {
    let v = empty();
    fs::write(v.root.join("README.md"), "# toy\n").unwrap();
    fs::create_dir_all(v.root.join("docs")).unwrap();
    fs::write(v.root.join("docs/architecture.md"), "mine\n").unwrap();
    let out = v.run(&[
        "init",
        "project",
        "Toy model: a colon",
        "--namespace",
        "toy",
        "--author",
        "tester",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = v.read(&v.root.join("notes/README.md"));
    assert!(page.contains("id: PRJ-0001\n"), "{page}");
    assert!(page.contains("title: \"Toy model: a colon\"\n"), "{page}");
    assert!(page.contains("\ncode: .  "), "{page}");
    assert!(
        page.contains("## Progress") && page.contains("`docs/architecture.md`"),
        "{page}"
    );
    assert_eq!(
        v.read(&v.root.join("docs/architecture.md")),
        "mine\n",
        "existing docs are kept"
    );
    assert!(v
        .read(&v.root.join("docs/decisions/README.md"))
        .contains("ADR-0001"));
    assert!(v.root.join("notes/references/library.bib").is_file());
    assert!(!v.root.join("notes/projects").exists());
    let cfg = v.read(&v.root.join("yajna.toml"));
    assert!(cfg.contains("shape = \"project\""), "{cfg}");
    assert!(
        cfg.contains("bibliography = \"notes/references/library.bib\""),
        "{cfg}"
    );

    // no --project needed: the repo's one project is implied
    let out = v.run(&["new", "experiment", "Timing"]);
    // a new repo gives experiments date IDs (ADR-0022)
    let exp = v.read(&v.path(&out));
    let exp_id = exp
        .lines()
        .find_map(|l| l.strip_prefix("id: "))
        .unwrap()
        .to_string();
    assert!(regex_like_date_id(&exp_id), "{exp_id}");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        out.stdout.trim(),
        format!("notes/experiments/{exp_id}-timing.md")
    );
    assert!(v.read(&v.path(&out)).contains("project: PRJ-0001\n"));
    let out = v.run(&["new", "run", "--experiment", &exp_id, "--kind", "compute"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.starts_with("notes/runs/RUN-"), "{}", out.stdout);
    let out = v.run_with(
        &["result", "--experiment", &exp_id],
        Some("===RESULT=== {\"loss\": 0.5}\n"),
        &[],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(v
        .root
        .join(format!("notes/experiments/{exp_id}/results.tsv"))
        .is_file());
    let out = v.run_with(
        &["new"],
        None,
        &[("YAJNA_ANSWERS", "experiment\nInteractive")],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("-interactive.md") && out.stdout.contains("notes/experiments/EXP-2"),
        "{}",
        out.stdout
    );

    for shared in ["protocol", "material", "equipment", "build", "project"] {
        let out = v.run(&["new", shared, "Nope"]);
        assert_eq!(
            out.code, 1,
            "{shared} must not be created in a project repo"
        );
    }
    fill_experiments(&v.root);
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
}

/// A lab with a code-bearing project, an experiment that cites and links shared pages,
/// a run and a reading note: the input to import and graduation.
fn lab_with_project() -> Vault {
    let v = vault();
    fs::create_dir_all(v.root.join("references")).unwrap();
    fs::write(v.root.join("references/library.bib"), BIB).unwrap();
    fs::write(
        v.root.join("flake.nix"),
        "{\n# projects: registered by yajna new project --code\n}\n",
    )
    .unwrap();
    assert_eq!(v.run(&["new", "project", "Other"]).code, 0);
    assert_eq!(v.run(&["new", "protocol", "Transformation"]).code, 0);
    assert_eq!(
        v.run(&["new", "material", "Strain", "--kind", "strain"])
            .code,
        0
    );
    let out = v.run(&["new", "project", "Toy model", "--code"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = v.run(&["new", "experiment", "Timing", "--project", "PRJ-0002"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let exp = v.path(&out);
    fs::write(
        &exp,
        v.read(&exp).replace("protocols: []", "protocols: [PRO-0001]")
            + "\nUses [[PRO-0001@1|the protocol]] and [[MAT-0001]] after [[PRJ-0001]]; see [@shih2015cloning].\n",
    )
    .unwrap();
    assert_eq!(v.run(&["ref", "shih2015cloning", "--note"]).code, 0);
    assert_eq!(
        v.run(&["new", "run", "--experiment", "EXP-20261021-000001"])
            .code,
        0
    );
    fs::create_dir_all(
        v.root
            .join("notes/projects/PRJ-0002-toy-model/experiments/EXP-20261021-000001"),
    )
    .unwrap();
    fs::write(
        v.root
            .join("notes/projects/PRJ-0002-toy-model/experiments/EXP-20261021-000001/notes.txt"),
        "sidecar\n",
    )
    .unwrap();
    fill_experiments(&v.root);
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    v
}

#[test]
fn init_project_from_a_lab() {
    let lab = lab_with_project();
    let v = empty();
    fs::write(v.root.join("flake.nix"), "{ }\n").unwrap();
    let out = v.run(&[
        "init",
        "project",
        "PRJ-0002",
        "--from",
        lab.root.to_str().unwrap(),
        "--namespace",
        "toy",
    ]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    let page = v.read(&v.root.join("notes/README.md"));
    assert!(
        page.contains("id: PRJ-0001\norigin: yajna/PRJ-0002\n"),
        "{page}"
    );
    assert!(page.contains("code: .\n"), "{page}");
    assert!(page.contains("title: Toy model\n"), "{page}");
    let exp = v.read(
        &v.root
            .join("notes/experiments/EXP-20261021-000001-timing.md"),
    );
    assert!(exp.contains("project: PRJ-0001\n"), "{exp}");
    assert!(exp.contains("protocols: [yajna/PRO-0001]\n"), "{exp}");
    assert!(
        exp.contains(
            "[[yajna/PRO-0001@1|the protocol]] and [[yajna/MAT-0001]] after [[yajna/PRJ-0001]]"
        ),
        "{exp}"
    );
    assert!(v
        .root
        .join("notes/experiments/EXP-20261021-000001/notes.txt")
        .is_file());
    assert_eq!(walk(&v.root.join("notes/runs")).len(), 1);
    assert!(v
        .read(&walk(&v.root.join("notes/runs"))[0])
        .contains("project: PRJ-0001\n"));
    assert!(v.root.join("notes/references/shih2015cloning.md").is_file());
    let bib = v.read(&v.root.join("notes/references/library.bib"));
    assert!(bib.contains("@article{shih2015cloning,"), "{bib}");
    assert!(!bib.contains("other2020"), "{bib}");
    let counters = v.read(&v.root.join("notes/counters.yaml"));
    assert!(counters.ends_with("PRJ: 1\n"), "{counters}");
    let cfg = v.read(&v.root.join("yajna.toml"));
    assert!(cfg.contains("namespace = \"toy\""), "{cfg}");
    assert!(cfg.contains("\nyajna = { path = \""), "{cfg}");
    assert!(
        v.read(&v.root.join("flake.nix")) == "{ }\n",
        "the code tree is untouched"
    );

    // the lab is checked out at the registered path, so its IDs are resolved
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let exp_path = v
        .root
        .join("notes/experiments/EXP-20261021-000001-timing.md");
    fs::write(&exp_path, exp + "\nAlso [[yajna/PRO-0099]].\n").unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout.contains("link to unknown id yajna/PRO-0099"),
        "{}",
        out.stdout
    );

    assert_eq!(
        v.run(&[
            "init",
            "project",
            "PRJ-0002",
            "--from",
            lab.root.to_str().unwrap()
        ])
        .code,
        1
    );
    let lab_v = empty();
    let out = lab_v.run(&[
        "init",
        "project",
        "PRJ-0042",
        "--from",
        lab.root.to_str().unwrap(),
        "--namespace",
        "x",
    ]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("PRJ-0042"));
}

#[test]
fn graduate_moves_code_and_notebook() {
    let lab = lab_with_project();
    // a run whose script and page name the lab's layout
    let script = "notes/projects/PRJ-0002-toy-model/runs/bench/run.sh";
    let out = lab.run(&[
        "new",
        "run",
        "--experiment",
        "EXP-20261021-000001",
        "--script",
        script,
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let run = lab.path(&out);
    fs::write(
        &run,
        lab.read(&run) + "\nReproduce: `nix develop ./code/toy-model -c " + script + "`.\n",
    )
    .unwrap();
    let mut sh = fs::OpenOptions::new()
        .append(true)
        .open(lab.root.join(script))
        .unwrap();
    writeln!(sh, "cargo run --manifest-path code/toy-model/Cargo.toml").unwrap();
    // a loose todo of the project, which goes along
    let out = lab.run(&["todo", "--in", "PRJ-0002", "tune the model"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    git(&lab.root, &["init", "-q", "-b", "main"]);
    git(&lab.root, &["add", "-A"]);
    git(&lab.root, &["commit", "-q", "-m", "lab"]);
    assert!(lab
        .read(&lab.root.join("flake.nix"))
        .contains("inputs.toy-model = "));
    let into = empty();
    git(&into.root, &["init", "-q", "-b", "main"]);

    let out = lab.run(&[
        "graduate",
        "PRJ-0002",
        "--to",
        "github:leoank/toy",
        "--into",
        into.root.to_str().unwrap(),
    ]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    // the code tree is the new repo's root, with its history
    assert!(into
        .read(&into.root.join("flake.nix"))
        .contains("flake-parts"));
    assert!(
        into.read(&into.root.join("README.md"))
            .contains("[[PRJ-0002]]"),
        "the code tree is untouched"
    );
    assert_eq!(
        git(&into.root, &["rev-list", "--count", "HEAD"]).trim(),
        "1"
    );
    assert!(git(&into.root, &["status", "--porcelain"]).contains("notes/"));
    assert!(git(&lab.root, &["branch", "--list", "graduate/*"])
        .trim()
        .is_empty());
    let page = into.read(&into.root.join("notes/README.md"));
    assert!(page.contains("origin: yajna/PRJ-0002\n"), "{page}");
    assert!(into
        .root
        .join("notes/experiments/EXP-20261021-000001-timing.md")
        .is_file());
    // paths name the project repo's layout: notes/ for the notebook, the root for the code
    let run = run
        .strip_prefix(lab.root.join("notes/projects/PRJ-0002-toy-model"))
        .unwrap();
    let page = into.read(&into.root.join("notes").join(run));
    assert!(page.contains("script: notes/runs/bench/run.sh"), "{page}");
    assert!(
        page.contains("Reproduce: `nix develop . -c notes/runs/bench/run.sh`."),
        "{page}"
    );
    let sh = into.root.join("notes/runs/bench/run.sh");
    assert!(into
        .read(&sh)
        .contains("cargo run --manifest-path Cargo.toml\n"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_ne!(fs::metadata(&sh).unwrap().permissions().mode() & 0o111, 0);
    }

    // the lab page points onward
    let moved = lab.read(&lab.root.join("notes/projects/PRJ-0002-toy-model/README.md"));
    assert!(moved.contains("status: moved\n"), "{moved}");
    assert!(
        moved.contains("code: github:leoank/toy\ncontinued_in: toy/PRJ-0001\n"),
        "{moved}"
    );
    assert!(
        moved.contains("---\n\nContinued in [[toy/PRJ-0001]].\n\n## Introduction"),
        "{moved}"
    );
    assert!(!lab
        .read(&lab.root.join("flake.nix"))
        .contains("inputs.toy-model"));
    let cfg = lab.read(&lab.root.join("yajna.toml"));
    assert!(
        cfg.contains("\n[repos]\ntoy = { url = \"github:leoank/toy\", path = \""),
        "{cfg}"
    );

    assert!(into
        .read(&into.root.join("notes/tasks.md"))
        .contains("- [ ] tune the model\n"));
    let tasks = lab.read(&lab.root.join("notes/tasks.md"));
    assert!(
        tasks.contains("## PRJ-0002 Toy model\n\nMoved to `notes/tasks.md` in [[toy/PRJ-0001]]")
            && !tasks.contains("tune the model"),
        "{tasks}"
    );

    let out = lab.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = into.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert_eq!(
        lab.run(&[
            "graduate",
            "PRJ-0002",
            "--to",
            "github:leoank/toy",
            "--into",
            into.root.to_str().unwrap()
        ])
        .code,
        1
    );
}

/// A lab with two themed experiments, runs with metrics, a protocol, a material, a
/// reading note and log lines: what the index, the queries and the site are tested on.
fn indexed_lab() -> Vault {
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

#[test]
fn the_index_follows_the_files_and_indexes_an_invalid_vault() {
    let v = indexed_lab();
    let out = v.run(&["index"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("11 entities"), "{}", out.stdout);
    assert!(
        out.stdout.contains("3 runs results") || out.stdout.contains("6 run results"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("2 log entries"), "{}", out.stdout);
    assert!(out.stdout.contains("3 mentions"), "{}", out.stdout);
    let db = walk(&v.root.join(".cache"))
        .into_iter()
        .find(|p| p.extension().map(|e| e == "sqlite").unwrap_or(false))
        .expect("index file");
    let built = db.metadata().unwrap().modified().unwrap();
    // a later page makes the index stale; the next query rebuilds it
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert_eq!(v.run(&["new", "equipment", "Spinning disk"]).code, 0);
    let out = v.run(&["show", "EQP-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("Spinning disk"), "{}", out.stdout);
    assert!(
        db.metadata().unwrap().modified().unwrap() > built,
        "index rebuilt"
    );
    // an invalid vault is indexed too (ADR-0052): its pages answer, `validate` and the site
    // say what is wrong
    fs::write(
        v.root.join("notes/equipment/EQP-0001-spinning-disk.md"),
        "---\nid: EQP-0001\ntype: equipment\n---\n",
    )
    .unwrap();
    let out = v.run(&["index"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = v.run(&["show", "EQP-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = v.run(&["show", "MAT-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout.contains("EQP-0001-spinning-disk.md: "),
        "{}",
        out.stdout
    );
    let site = v.root.join(".site");
    let out = v.run(&["site", "--out", site.to_str().unwrap()]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr
            .contains("problem(s); the site is rendered with them"),
        "{}",
        out.stderr
    );
    assert!(site.join("EQP-0001.html").is_file());
}

/// ADR-0052: the index kept per file, through any sequence of edits, equals one built from
/// scratch: the whole rendered site, which reads every table. `YAJNA_PROPERTY_STEPS` runs
/// longer sequences.
#[test]
fn the_index_kept_per_file_equals_one_built_from_scratch() {
    let v = indexed_lab();
    let steps: usize = std::env::var("YAJNA_PROPERTY_STEPS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(30);
    let mut rng = fastrand::Rng::with_seed(52);
    let notes = v.root.join("notes");
    let render = |cache: &Path, out: &Path| -> std::collections::BTreeMap<String, String> {
        let _ = fs::remove_dir_all(out);
        let c = cache.to_string_lossy().to_string();
        let o = out.to_string_lossy().to_string();
        let r = v.run_with(&["site", "--out", &o], None, &[("YAJNA_CACHE", &c)]);
        assert_eq!(r.code, 0, "{}", r.stderr);
        walk(out)
            .into_iter()
            .map(|p| {
                (
                    p.strip_prefix(out).unwrap().to_string_lossy().to_string(),
                    fs::read_to_string(&p).unwrap_or_default(),
                )
            })
            .collect::<std::collections::BTreeMap<String, String>>()
    };
    let pages = || -> Vec<PathBuf> {
        let mut p: Vec<PathBuf> = walk(&notes)
            .into_iter()
            .filter(|p| {
                let s = p.to_string_lossy();
                s.ends_with(".md")
                    && [
                        "/experiments/",
                        "/materials/",
                        "/protocols/",
                        "/projects/",
                        "/equipment/",
                    ]
                    .iter()
                    .any(|d| s.contains(d))
            })
            .collect();
        p.sort();
        p
    };
    let ids = ["PRJ-0001", "PRO-0001", "MAT-0001", "EXP-20261021-000001"];
    let mut made: Vec<PathBuf> = Vec::new();
    let mut ops = Vec::new();
    for step in 0..steps {
        let all = pages();
        let page = all[rng.usize(..all.len())].clone();
        let op = rng.usize(..10);
        ops.push(op);
        match op {
            0 => {
                let t = v.read(&page) + &format!("\nNotes of step {step}.\n");
                fs::write(&page, t).unwrap();
            }
            1 => {
                let t = v.read(&page) + &format!("\n- [ ] task of step {step}\n");
                fs::write(&page, t).unwrap();
            }
            2 => {
                let t = v.read(&page).replacen("- [ ]", "- [x]", 1);
                fs::write(&page, t).unwrap();
            }
            3 => {
                let t = v.read(&page) + &format!("\nSee [[{}]].\n", ids[rng.usize(..ids.len())]);
                fs::write(&page, t).unwrap();
            }
            4 => {
                let out = v.run(&["new", "equipment", &format!("Scope {step}")]);
                assert_eq!(out.code, 0, "{}", out.stderr);
                made.push(v.path(&out));
            }
            5 if !made.is_empty() => {
                fs::remove_file(made.remove(rng.usize(..made.len()))).unwrap();
            }
            6 if !made.is_empty() => {
                let i = rng.usize(..made.len());
                let from = made[i].clone();
                let name = from.file_name().unwrap().to_string_lossy().to_string();
                let to = from.with_file_name(format!("{}-renamed-{step}.md", &name[..8]));
                fs::rename(&from, &to).unwrap();
                made[i] = to;
            }
            7 => {
                // a rewrite of the same size within the same mtime: only the racy mark sees it
                let t = v.read(&page) + "\nmark A\n";
                fs::write(&page, &t).unwrap();
                let f = fs::File::options().write(true).open(&page).unwrap();
                let now = std::time::SystemTime::now();
                f.set_modified(now).unwrap();
                drop(f);
                assert_eq!(v.run(&["show", "PRJ-0001"]).code, 0);
                fs::write(&page, t.replace("mark A", "mark B")).unwrap();
                let f = fs::File::options().write(true).open(&page).unwrap();
                f.set_modified(now).unwrap();
            }
            8 => {
                let out = v.run_with(
                    &["log", &format!("step {step} with [[MAT-0001]]")],
                    None,
                    &[("YAJNA_AUTHOR", "agent:test")],
                );
                assert_eq!(out.code, 0, "{}", out.stderr);
            }
            _ => {
                let tsv = walk(&notes)
                    .into_iter()
                    .find(|p| p.file_name().map(|n| n == "results.tsv").unwrap_or(false))
                    .expect("results.tsv");
                let t = v.read(&tsv);
                let last = t.lines().last().unwrap().to_string();
                let row = last.replacen('\t', &format!("-{step}\t"), 1);
                fs::write(&tsv, t + &row + "\n").unwrap();
            }
        }
        let kept = render(&v.root.join(".cache"), &v.root.join(".site-kept"));
        let fresh = render(
            &v.root.join(format!(".fresh-{step}")),
            &v.root.join(".site-fresh"),
        );
        let differ: Vec<&String> = kept
            .keys()
            .chain(fresh.keys())
            .filter(|k| kept.get(*k) != fresh.get(*k))
            .collect();
        assert!(differ.is_empty(), "after ops {ops:?}: {differ:?}");
        let _ = fs::remove_dir_all(v.root.join(format!(".fresh-{step}")));
    }
    // the sequence reached every kind of edit
    assert!((0..10).all(|op| ops.contains(&op)), "{ops:?}");
}

/// ADR-0052: the worktrees of one notebook share one index file, each seeing its own pages.
#[test]
fn worktrees_of_one_notebook_share_one_index_file() {
    let v = indexed_lab();
    git(&v.root, &["init", "-q"]);
    git(&v.root, &["add", "-A", "notes", "references", "yajna.toml"]);
    git(&v.root, &["commit", "-q", "-m", "lab"]);
    let wt = v.root.join(".wt");
    git(
        &v.root,
        &["worktree", "add", "-q", "-b", "side", wt.to_str().unwrap()],
    );
    // the index of the vault before it was in git is keyed by its path; count from here
    for p in walk(&v.root.join(".cache")) {
        if p.file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("index-")
        {
            fs::remove_file(p).unwrap();
        }
    }
    let out = v.run(&["new", "equipment", "Only on main"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let show = |root: &Path, id: &str| {
        Command::new(env!("CARGO_BIN_EXE_yajna"))
            .arg("--root")
            .arg(root)
            .args(["show", id])
            .env("YAJNA_CACHE", v.root.join(".cache"))
            .env("YAJNA_FIXED_TIME", "2026-10-21T00:00:00Z")
            .output()
            .unwrap()
    };
    assert!(show(&v.root, "EQP-0001").status.success());
    let side = show(&wt, "EQP-0001");
    assert!(!side.status.success(), "the side worktree has no EQP-0001");
    let out = show(&wt, "PRJ-0001");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let files: Vec<PathBuf> = walk(&v.root.join(".cache"))
        .into_iter()
        .filter(|p| {
            let n = p.file_name().unwrap().to_string_lossy().to_string();
            n.starts_with("index-") && n.ends_with(".sqlite")
        })
        .collect();
    assert_eq!(files.len(), 1, "{files:?}");
}

#[test]
fn show_timeline_tree_runs() {
    let v = indexed_lab();
    let out = v.run(&["show", "MAT-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("EXP-20261021-000001  (materials)"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("log mentions: 1"), "{}", out.stdout);

    // "everything I did with MAT-0001": the experiment that lists it and the log line
    let out = v.run(&["timeline", "MAT-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("created material MAT-0001 by tester"),
        "{}",
        out.stdout
    );
    // the log line is dated before the page was created, so it comes first
    assert!(out.stdout.starts_with("2026-10-15 09:10"), "{}", out.stdout);
    assert!(
        out.stdout
            .contains("2026-10-15 09:10 [tester] Thawed [[MAT-0001]] for [[EXP-20261021-000001]]"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("experiment EXP-20261021-000001 (materials)  ESCRT timing"),
        "{}",
        out.stdout
    );
    let out = v.run(&["timeline", "EXP-20261021-000001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stdout.matches("run RUN-").count(), 3, "{}", out.stdout);
    assert!(out.stdout.contains("loss=0.31"), "{}", out.stdout);
    assert!(
        out.stdout
            .contains("experiment EXP-20261021-000002 (influenced_by)"),
        "{}",
        out.stdout
    );

    let out = v.run(&["tree", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("\ntiming\n"), "{}", out.stdout);
    assert!(out.stdout.contains("\nmechanics\n"), "{}", out.stdout);
    assert!(out.stdout.contains("concluded/positive"), "{}", out.stdout);
    assert!(out.stdout.contains("(3 runs)"), "{}", out.stdout);
    assert!(
        out.stdout.contains("EXP-20261021-000002") && out.stdout.contains("<- EXP-20261021-000001"),
        "{}",
        out.stdout
    );

    // "all runs for EXP-20261021-000001 by metric"
    let out = v.run(&["runs", "EXP-20261021-000001", "--by", "loss"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let rows: Vec<&str> = out.stdout.lines().skip(1).collect();
    assert_eq!(rows.len(), 3, "{}", out.stdout);
    assert!(rows[0].ends_with("0.31\t0.001"), "{}", out.stdout);
    assert!(rows[2].contains("0.42"), "{}", out.stdout);
    let out = v.run(&["runs", "EXP-20261021-000001", "--by", "loss", "--desc"]);
    assert!(
        out.stdout.lines().nth(1).unwrap().contains("0.42"),
        "{}",
        out.stdout
    );
    assert_eq!(
        v.run(&["runs", "EXP-20261021-000001", "--by", "nothing"])
            .code,
        1
    );
    assert_eq!(v.run(&["runs", "PRO-0001"]).code, 1);
    assert_eq!(v.run(&["show", "EXP-0099"]).code, 1);
}

#[test]
fn site_renders_tree_links_and_log() {
    let v = indexed_lab();
    let out_dir = v.root.join("site");
    let out = v.run(&["site", "--out", out_dir.to_str().unwrap()]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("page(s)"), "{}", out.stdout);
    let project = v.read(&out_dir.join("PRJ-0001.html"));
    assert!(project.contains("<svg"), "tree on the project page");
    assert!(
        project.contains("<div class=\"card tree\"><svg")
            && project.contains(">EXP-20261021</tspan><tspan"),
        "date IDs label on two lines in a scrolling box"
    );
    assert!(
        project.contains("stroke-dasharray"),
        "influence edge is dotted"
    );
    assert!(
        project.contains("<circle class=\"positive\""),
        "positive outcome takes its colour from the theme"
    );
    assert!(
        project.contains(">timing<") && project.contains(">mechanics<"),
        "{project}"
    );
    assert!(
        project.contains("<h2>Experiments</h2>") && project.contains("the same under confinement"),
        "{project}"
    );
    let exp = v.read(&out_dir.join("EXP-20261021-000001.html"));
    assert!(
        exp.contains("<a href=\"PRO-0001.html\">the protocol</a>"),
        "{exp}"
    );
    assert!(
        exp.contains("<a href=\"ref-shih2015cloning.html\">@shih2015cloning</a>"),
        "{exp}"
    );
    assert!(
        exp.contains("<a href=\"MAT-0001.html\""),
        "material in the frontmatter table"
    );
    assert!(
        exp.contains("<h2>Runs</h2>") && exp.contains("0.31"),
        "{exp}"
    );
    assert!(
        exp.contains("<th>in short</th>") && exp.contains("the baseline sweep point"),
        "{exp}"
    );
    assert!(
        exp.contains("<h2>Log</h2>") && exp.contains("Thawed"),
        "{exp}"
    );
    let mat = v.read(&out_dir.join("MAT-0001.html"));
    assert!(
        mat.contains("Linked from") && mat.contains("EXP-20261021-000001.html"),
        "{mat}"
    );
    assert!(out_dir.join("ref-shih2015cloning.html").is_file());
    let log = v.read(&out_dir.join("log.html"));
    assert!(
        log.contains("agent:planner") && log.contains("<a href=\"EXP-20261021-000002.html\">"),
        "{log}"
    );
    assert!(v
        .read(&out_dir.join("tasks.html"))
        .contains("repeat at 37C"));
    assert!(v
        .read(&out_dir.join("index.html"))
        .contains("Archaeal division"));
}

#[test]
fn agents_author_their_pages_and_runs_carry_a_script() {
    let v = vault();
    v.run(&["new", "project", "P"]);
    v.run(&["new", "experiment", "E", "--project", "PRJ-0001"]);
    // --author on new, and YAJNA_AUTHOR as the session-wide default
    let out = v.run(&["new", "agent", "Plan", "--author", "agent:claude"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let ags = v.path(&out);
    assert!(v.read(&ags).contains("author: agent:claude\n"));
    fs::write(
        &ags,
        v.read(&ags)
            .replace("harness: \"\"", "harness: claude-code"),
    )
    .unwrap();
    fill_experiments(&v.root);
    let out = v.run_with(
        &[
            "new",
            "run",
            "--experiment",
            "EXP-20261021-000001",
            "--kind",
            "compute",
            "--script",
            "notes/projects/PRJ-0001-p/runs/run.sh",
        ],
        None,
        &[("YAJNA_AUTHOR", "agent:claude")],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = v.read(&v.path(&out));
    assert!(page.contains("author: agent:claude\n"), "{page}");
    assert!(
        page.contains("script: notes/projects/PRJ-0001-p/runs/run.sh"),
        "{page}"
    );
    assert!(page.contains("## Reproduce"), "{page}");
    let script = v.root.join("notes/projects/PRJ-0001-p/runs/run.sh");
    let stub = v.read(&script);
    assert!(stub.starts_with("#!/usr/bin/env bash"), "{stub}");
    assert!(
        stub.contains("Re-creates RUN-") && stub.contains("for EXP-20261021-000001"),
        "{stub}"
    );
    // the human's log file stays the human's even when an agent logs
    let out = v.run_with(
        &["log", "did a thing", "--time", "10:00"],
        None,
        &[("YAJNA_AUTHOR", "agent:claude")],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains(".agent-claude.md"), "{}", out.stdout);
    let out = v.run(&["log", "human thing", "--time", "10:01"]);
    assert!(!out.stdout.contains(".agent-claude.md"), "{}", out.stdout);
    // result records the script that produced the line, which must exist
    let out = v.run_with(
        &[
            "result",
            "--experiment",
            "EXP-20261021-000001",
            "--script",
            "notes/projects/PRJ-0001-p/runs/run.sh",
        ],
        Some("===RESULT=== {\"loss\": 0.1}\n"),
        &[("YAJNA_AUTHOR", "agent:claude")],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = v.read(&v.path(&out));
    assert!(
        page.contains("author: agent:claude\n")
            && page.contains("script: notes/projects/PRJ-0001-p/runs/run.sh\n"),
        "{page}"
    );
    let out = v.run_with(
        &[
            "result",
            "--experiment",
            "EXP-20261021-000001",
            "--script",
            "nowhere.sh",
        ],
        Some("===RESULT=== {\"loss\": 0.1}\n"),
        &[],
    );
    assert_eq!(out.code, 1);
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    // a script that disappears fails validation
    fs::remove_file(&script).unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout
            .contains("script notes/projects/PRJ-0001-p/runs/run.sh does not exist"),
        "{}",
        out.stdout
    );
    assert_eq!(
        v.run(&[
            "new",
            "experiment",
            "X",
            "--project",
            "PRJ-0001",
            "--script",
            "x.sh"
        ])
        .code,
        1
    );
}

#[test]
fn skill_is_embedded_and_installed() {
    let v = vault();
    let out = v.run(&["skill", "--print"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.starts_with("---\nname: yajna\n"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("YAJNA_AUTHOR=agent:<name>"));
    let out = v.run(&["skill"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(out.stdout.trim(), ".claude/skills/yajna/SKILL.md");
    assert!(v
        .read(&v.root.join(".claude/skills/yajna/SKILL.md"))
        .contains("Reproducible runs"));
    let fresh = empty();
    assert_eq!(
        fresh
            .run(&["init", "project", "T", "--namespace", "t", "--author", "a"])
            .code,
        0
    );
    assert!(fresh.root.join(".claude/skills/yajna/SKILL.md").is_file());
}

#[test]
fn links_in_code_are_text() {
    let v = vault();
    v.run(&["new", "project", "P"]);
    let prj = v.root.join("notes/projects/PRJ-0001-p/README.md");
    fs::write(
        &prj,
        v.read(&prj) + "\nWrite `[[EXP-0042]]` or `@citekey`; in a block:\n```\n[[nope/EXP-1]] @nobody\n```\n",
    )
    .unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out_dir = v.root.join("site");
    assert_eq!(v.run(&["site", "--out", out_dir.to_str().unwrap()]).code, 0);
    assert!(v
        .read(&out_dir.join("PRJ-0001.html"))
        .contains("<code>[[EXP-0042]]</code>"));
}

/// ADR-0056: an experiment's and a run's line is their own `asks:` and `found:`; `yajna new`
/// no longer lists them on their parents, a bare link to one is fine, a phase in Progress
/// still needs its line, and the site and the API show the line from the fields.
#[test]
fn experiments_and_runs_say_their_own_line() {
    let v = vault();
    v.run(&["new", "project", "P"]);
    let out = v.run(&[
        "new",
        "experiment",
        "Does the strain divide",
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let exp = v.path(&out);
    assert!(
        v.read(&exp).contains("asks: Does the strain divide"),
        "{}",
        v.read(&exp)
    );
    let prj = v.root.join("notes/projects/PRJ-0001-p/README.md");
    assert!(
        !v.read(&prj).contains("[[EXP-20261021-000001]]"),
        "not listed by hand any more"
    );
    // a bare link in a list is fine
    fs::write(&prj, v.read(&prj) + "- [[EXP-20261021-000001]]\n").unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    // a run's line from `yajna result`
    let out = v.run_with(
        &["result", "--experiment", "EXP-20261021-000001"],
        Some("===RESULT=== {\"loss\": 0.42}\n"),
        &[],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let run = v.path(&out);
    assert!(
        v.read(&run).contains("found: loss 0.42"),
        "{}",
        v.read(&run)
    );
    assert!(
        !v.read(&exp).contains("[[RUN-"),
        "the run is not listed on the experiment by hand"
    );
    // concluded: what came of it is asked
    fs::write(
        &exp,
        v.read(&exp)
            .replace("status: planned", "status: concluded")
            .replace("outcome: null", "outcome: positive"),
    )
    .unwrap();
    let out = v.run(&["validate"]);
    assert!(
        out.stdout.contains("concluded without `found:`"),
        "{}",
        out.stdout
    );
    fs::write(
        &exp,
        v.read(&exp)
            .replace("found: null", "found: it divides at 37C"),
    )
    .unwrap();
    let out = v.run(&["validate"]);
    assert!(
        !out.stdout.contains("concluded without `found:`"),
        "{}",
        out.stdout
    );
    // the line in the site's experiments table
    let site = v.root.join(".site");
    assert_eq!(v.run(&["site", "--out", site.to_str().unwrap()]).code, 0);
    assert!(v
        .read(&site.join("PRJ-0001.html"))
        .contains("Does the strain divide; it divides at 37C"));
    // a phase in Progress still needs its line
    fs::write(&prj, v.read(&prj) + "\n## Progress\n- [ ] [[PHS-0001]]\n").unwrap();
    let out = v.run(&["validate"]);
    assert!(
        out.stdout
            .contains("PHS-0001 is listed without a short description"),
        "{}",
        out.stdout
    );
}

/// ADR-0056: `yajna migrate-lines` moves the lines parents give their experiments and runs
/// into the children's own `asks:` and `found:`; `--dry-run` changes nothing.
#[test]
fn migrate_lines_moves_listed_lines_into_the_pages() {
    let v = vault();
    v.run(&["new", "project", "P"]);
    let e1 = v.path(&v.run(&["new", "experiment", "One", "--project", "PRJ-0001"]));
    let e2 = v.path(&v.run(&["new", "experiment", "Two", "--project", "PRJ-0001"]));
    let r1 = v.path(&v.run(&["new", "run", "--experiment", "EXP-20261021-000001"]));
    // as pages were before ADR-0056: no fields, a line on the parent
    let strip = |p: &Path| {
        let t: String = v
            .read(p)
            .lines()
            .filter(|l| !l.starts_with("asks:") && !l.starts_with("found:"))
            .map(|l| format!("{l}\n"))
            .collect();
        fs::write(p, t).unwrap();
    };
    for p in [&e1, &e2, &r1] {
        strip(p);
    }
    let prj = v.root.join("notes/projects/PRJ-0001-p/README.md");
    let rid = r1.file_stem().unwrap().to_string_lossy()[..19].to_string();
    // the second concluded, its line saying what came of it with no `; `
    fs::write(
        &e2,
        v.read(&e2).replace("status: planned", "status: concluded"),
    )
    .unwrap();
    fs::write(&prj, v.read(&prj).replace("## Experiments\n", "## Experiments\n- [[EXP-20261021-000001]] does one divide; positive: it does\n- [[EXP-20261021-000002]] two divides at 37C\n")).unwrap();
    fs::write(
        &e1,
        v.read(&e1).replace(
            "## Runs\n",
            &format!("## Runs\n- [[{rid}]] seed 1, loss 0.5\n"),
        ),
    )
    .unwrap();
    let before = (v.read(&prj), v.read(&e1));
    let out = v.run(&["migrate-lines", "--dry-run"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("2 line(s) moved out") || out.stdout.contains("line(s) moved out"),
        "{}",
        out.stdout
    );
    assert_eq!(
        (v.read(&prj), v.read(&e1)),
        before,
        "a dry run changes nothing"
    );
    let out = v.run(&["migrate-lines"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("3 line(s) moved into 3 page(s)"),
        "{}",
        out.stdout
    );
    let one = v.read(&e1);
    assert!(
        one.contains("asks: does one divide") && one.contains("found: 'positive: it does'"),
        "{one}"
    );
    let two = v.read(&e2);
    assert!(
        two.contains("found: two divides at 37C") && !two.contains("\nasks:"),
        "{two}"
    );
    assert!(
        v.read(&r1).contains("asks: seed 1, loss 0.5"),
        "{}",
        v.read(&r1)
    );
    assert!(
        !v.read(&prj).contains("[[EXP-20261021-000001]]") && !one.contains(&format!("[[{rid}]]")),
        "{}",
        v.read(&prj)
    );
    let out = v.run(&["validate"]);
    assert!(
        !out.stdout.contains("listed") && !out.stdout.contains("found:"),
        "{}",
        out.stdout
    );
    // run again: nothing left to move
    let out = v.run(&["migrate-lines"]);
    assert!(
        out.stdout.contains("0 line(s) moved into 0 page(s)"),
        "{}",
        out.stdout
    );
}

fn first_md(dir: &Path) -> PathBuf {
    let mut pages: Vec<PathBuf> = walk(dir)
        .into_iter()
        .filter(|p| p.extension().map(|e| e == "md").unwrap_or(false))
        .collect();
    pages.sort();
    pages.remove(0)
}

/// A committed lab with one project and one experiment, on branch `main`.
fn git_lab() -> Vault {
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

#[test]
fn validate_against_finds_ids_allocated_on_both_branches() {
    let v = git_lab();
    let real_time = [("YAJNA_FIXED_TIME", "")];
    git(&v.root, &["checkout", "-q", "-b", "toy/aero"]);
    assert_eq!(v.run(&["new", "project", "Branch one"]).code, 0);
    // experiments carry date IDs, so making them on both branches never collides
    assert_eq!(
        v.run_with(
            &["new", "experiment", "Branch exp", "--project", "PRJ-0002"],
            None,
            &real_time
        )
        .code,
        0
    );
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "branch"]);
    let out = v.run(&["validate", "--against", "main"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    // main allocates PRJ-0002 too
    git(&v.root, &["checkout", "-q", "main"]);
    assert_eq!(v.run(&["new", "project", "Main one"]).code, 0);
    assert_eq!(
        v.run_with(
            &["new", "experiment", "Main exp", "--project", "PRJ-0001"],
            None,
            &real_time
        )
        .code,
        0
    );
    assert_eq!(v.run(&["new", "protocol", "Shared"]).code, 0);
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "main"]);
    git(&v.root, &["checkout", "-q", "toy/aero"]);
    assert_eq!(
        v.run(&["validate"]).code,
        0,
        "each branch is valid on its own"
    );
    let out = v.run(&["validate", "--against", "main"]);
    assert_eq!(out.code, 1, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("PRJ-0002 was also created on main"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("yajna renumber PRJ-0002"),
        "{}",
        out.stdout
    );
    assert!(
        !out.stdout.contains("EXP-"),
        "experiments do not collide: {}",
        out.stdout
    );
    // the fix: renumber on the branch, then the merge is clean
    let out = v.run(&["renumber", "PRJ-0002", "PRJ-0003"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "renumber"]);
    let out = v.run(&["validate", "--against", "main"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stderr.contains("merge main before allocating"),
        "{}",
        out.stderr
    );
    assert_eq!(v.run(&["validate", "--against", "nope"]).code, 1);
}

#[test]
fn renumber_moves_page_sidecar_and_every_reference() {
    let v = vault();
    fs::write(
        v.root.join("yajna.toml"),
        v.read(&v.root.join("yajna.toml")) + "[repos]\nother = \"github:x/other\"\n",
    )
    .unwrap();
    assert_eq!(v.run(&["new", "project", "Toy"]).code, 0);
    assert_eq!(v.run(&["new", "protocol", "Transformation"]).code, 0);
    assert_eq!(
        v.run(&["new", "experiment", "Timing", "--project", "PRJ-0001"])
            .code,
        0
    );
    let exp = first_md(&v.root.join("notes/projects/PRJ-0001-toy/experiments"));
    fs::write(
        &exp,
        v.read(&exp)
            .replace("protocols: []", "protocols: [PRO-0001@1]")
            + "\nUses [[PRO-0001@1|it]], not PRO-00011 or [[other/PRO-0001]].\n",
    )
    .unwrap();
    assert_eq!(
        v.run(&["log", "ran [[PRO-0001]]", "--time", "09:00"]).code,
        0
    );

    let out = v.run(&["renumber", "PRO-0001", "PRO-0007"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(v
        .root
        .join("notes/protocols/PRO-0007-transformation.md")
        .is_file());
    assert!(!v
        .root
        .join("notes/protocols/PRO-0001-transformation.md")
        .exists());
    assert!(v
        .read(&v.root.join("notes/protocols/PRO-0007-transformation.md"))
        .contains("id: PRO-0007\n"));
    let page = v.read(&exp);
    assert!(page.contains("protocols: [PRO-0007@1]"), "{page}");
    assert!(
        page.contains("[[PRO-0007@1|it]]")
            && page.contains("PRO-00011")
            && page.contains("[[other/PRO-0001]]"),
        "{page}"
    );
    assert!(v
        .read(&v.root.join("notes/counters.yaml"))
        .contains("PRO: 7\n"));
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);

    // without a new ID the next free one is taken; projects move their directory
    let out = v.run(&["renumber", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(v
        .root
        .join("notes/projects/PRJ-0002-toy/README.md")
        .is_file());
    let moved = first_md(&v.root.join("notes/projects/PRJ-0002-toy/experiments"));
    assert!(v.read(&moved).contains("project: PRJ-0002\n"));
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);

    assert_eq!(
        v.run(&["renumber", "PRO-0007", "PRJ-0009"]).code,
        1,
        "prefix kept"
    );
    assert_eq!(v.run(&["renumber", "PRO-0099"]).code, 1, "unknown id");
    let out = v.run(&["renumber", "EXP-20261021-000001"]);
    assert_eq!(out.code, 1, "date ids never collide");
    assert!(out.stderr.contains("migrate-ids"), "{}", out.stderr);
}

#[test]
fn worktree_branches_with_its_own_author() {
    let v = git_lab();
    let wt = empty();
    let target = wt.root.join("aero");
    let out = v.run(&[
        "worktree",
        "PRJ-0001",
        "Aero map",
        "--path",
        target.to_str().unwrap(),
    ]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("branch   toy/aero-map"),
        "{}",
        out.stdout
    );
    assert_eq!(
        git(&target, &["rev-parse", "--abbrev-ref", "HEAD"]).trim(),
        "toy/aero-map"
    );
    assert_eq!(
        fs::read_to_string(target.join(".yajna/author")).unwrap(),
        "agent:claude-toy-aero-map\n"
    );
    assert!(
        git(&target, &["status", "--porcelain"]).trim().is_empty(),
        "the author file is not tracked"
    );
    // pages and log lines made in the worktree carry the worktree's author
    let w = Vault {
        _dir: tempfile::tempdir().unwrap(),
        root: target.clone(),
    };
    let out = w.run(&["log", "first step", "--time", "10:00"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains(".agent-claude-toy-aero-map.md"),
        "{}",
        out.stdout
    );
    let out = w.run(&[
        "new",
        "run",
        "--experiment",
        "EXP-20261021-000001",
        "--kind",
        "compute",
    ]);
    assert!(w
        .read(&w.path(&out))
        .contains("author: agent:claude-toy-aero-map\n"));
    // YAJNA_AUTHOR still wins
    let out = w.run_with(
        &["log", "x", "--time", "10:01"],
        None,
        &[("YAJNA_AUTHOR", "agent:other")],
    );
    assert!(out.stdout.contains(".agent-other.md"), "{}", out.stdout);
    assert_eq!(
        v.run(&[
            "worktree",
            "PRJ-0001",
            "Aero map",
            "--path",
            target.to_str().unwrap()
        ])
        .code,
        1
    );
    assert_eq!(
        v.run(&["worktree", "EXP-20261021-000001", "x"]).code,
        1,
        "a project is required"
    );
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
fn migrate_ids_moves_experiments_to_date_ids_the_same_way_everywhere() {
    // a notebook from before ADR-0022: counter experiments, a run and a session with the
    // old 4-character suffix
    let v = vault();
    assert_eq!(v.run(&["new", "project", "Toy"]).code, 0);
    let dir = v.root.join("notes/projects/PRJ-0001-toy");
    let page = |id: &str, ty: &str, extra: &str| {
        format!("---\nid: {id}\ntype: {ty}\nschema_version: 1\ntitle: {id} page\nproject: PRJ-0001\ncreated: 2026-10-16\nauthor: tester\n{extra}---\n")
    };
    fs::create_dir_all(dir.join("experiments/EXP-0002")).unwrap();
    fs::create_dir_all(dir.join("runs/RUN-20261016-k7f3")).unwrap();
    fs::write(
        dir.join("experiments/EXP-0001-first.md"),
        page("EXP-0001", "experiment", "status: concluded\n"),
    )
    .unwrap();
    fs::write(
        dir.join("experiments/EXP-0002-second.md"),
        page(
            "EXP-0002",
            "experiment",
            "status: active\ninfluenced_by: [EXP-0001]\n",
        ) + "\n## Runs\n- [[RUN-20261016-k7f3]] the sweep point\n\nData in `notes/projects/PRJ-0001-toy/experiments/EXP-0002/results.tsv`.\n",
    )
    .unwrap();
    fs::write(
        dir.join("experiments/EXP-0002/results.tsv"),
        "run\tfinished\tloss\nRUN-20261016-k7f3\t2026-10-16T09:31+01:00\t0.5\n",
    )
    .unwrap();
    fs::write(
        dir.join("runs/RUN-20261016-k7f3/run.sh"),
        "#!/bin/sh\necho RUN-20261016-k7f3\n",
    )
    .unwrap();
    fs::write(dir.join("runs/RUN-20261016-k7f3.md"), page("RUN-20261016-k7f3", "run",
        "kind: compute\nexperiment: EXP-0002\nstatus: done\nstarted: 2026-10-16T09:30+01:00\nscript: notes/projects/PRJ-0001-toy/runs/RUN-20261016-k7f3/run.sh\n")).unwrap();
    fs::write(v.root.join("notes/agents/AGS-20261016-ab2c.md"), "---\nid: AGS-20261016-ab2c\ntype: agent_session\nschema_version: 1\ntitle: s\nmodel: x\nstarted: 2026-10-16T07:00+01:00\ncreated_entities: [EXP-0001, RUN-20261016-k7f3]\noutcome: done\ncreated: 2026-10-16\nauthor: agent:claude\n---\n").unwrap();
    fs::write(
        v.root.join("notes/counters.yaml"),
        "PRJ: 1\nEXP: 2\nPRO: 0\n",
    )
    .unwrap();
    let prj = dir.join("README.md");
    fs::write(
        &prj,
        v.read(&prj)
            + "- [[EXP-0001]] the first\n- [[EXP-0002]] the second, after [[EXP-0001@1|it]]\n",
    )
    .unwrap();
    assert_eq!(
        v.run(&[
            "log",
            "ran [[RUN-20261016-k7f3]] for [[EXP-0002]]",
            "--date",
            "2026-10-16",
            "--time",
            "09:31"
        ])
        .code,
        0
    );
    // written before the conventions were checked
    let out = v.run(&["validate", "--since", "2026-10-17"]);
    assert_eq!(out.code, 0, "the legacy notebook is valid: {}", out.stdout);
    git(&v.root, &["init", "-q", "-b", "main"]);
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "legacy"]);
    let other = empty();
    git(
        &v.root,
        &[
            "worktree",
            "add",
            "-q",
            "-b",
            "side",
            other.root.join("w").to_str().unwrap(),
        ],
    );
    let w = Vault {
        _dir: tempfile::tempdir().unwrap(),
        root: other.root.join("w"),
    };

    let dry = v.run(&["migrate-ids", "--dry-run"]);
    assert!(
        dry.stdout.contains("4 page(s) would be migrated"),
        "{}",
        dry.stdout
    );
    let out = v.run(&["migrate-ids"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out_w = w.run(&["migrate-ids"]);
    assert_eq!(out_w.code, 0, "{}", out_w.stderr);
    let mapping = |o: &str| -> std::collections::BTreeMap<String, String> {
        o.lines()
            .filter(|l| !l.starts_with("renamed") && l.contains(" -> "))
            .map(|l| {
                let m = l.split("  ").next().unwrap();
                let (a, b) = m.split_once(" -> ").unwrap();
                (a.to_string(), b.to_string())
            })
            .collect()
    };
    let map = mapping(&out.stdout);
    assert_eq!(
        map,
        mapping(&out_w.stdout),
        "every worktree migrates to the same IDs"
    );
    let (n1, n2, run, ags) = (
        &map["EXP-0001"],
        &map["EXP-0002"],
        &map["RUN-20261016-k7f3"],
        &map["AGS-20261016-ab2c"],
    );
    assert!(
        regex_like_date_id(n1) && regex_like_date_id(n2) && n1 < n2,
        "{map:?}"
    );
    // a run keeps its day and takes its recorded time of day: 08:30 UTC is 306000 tenths
    assert!(
        run.starts_with("RUN-20261016-9atg") && regex_like_date_id(run),
        "{run}"
    );
    assert!(ags.starts_with("AGS-20261016-6jy0"), "{ags}");

    let exps = dir.join("experiments");
    let page2 = v.read(&exps.join(format!("{n2}-second.md")));
    assert!(
        page2.contains(&format!("id: {n2}\nprevious_id: EXP-0002\n")),
        "{page2}"
    );
    assert!(
        page2.contains(&format!("influenced_by: [{n1}]"))
            && page2.contains(&format!("- [[{run}]] the sweep point")),
        "{page2}"
    );
    assert!(
        page2.contains(&format!("experiments/{n2}/results.tsv")),
        "paths are rewritten too: {page2}"
    );
    let tsv = v.read(&exps.join(n2).join("results.tsv"));
    assert!(
        tsv.contains(&format!("\n{run}\t")),
        "results.tsv names the new run: {tsv}"
    );
    let run_page = v.read(&dir.join("runs").join(format!("{run}.md")));
    assert!(
        run_page.contains(&format!("experiment: {n2}\n"))
            && run_page.contains(&format!(
                "script: notes/projects/PRJ-0001-toy/runs/{run}/run.sh"
            )),
        "{run_page}"
    );
    assert!(
        dir.join("runs").join(run).join("run.sh").is_file(),
        "the run's folder moved"
    );
    let agent = v.read(&v.root.join("notes/agents").join(format!("{ags}.md")));
    assert!(
        agent.contains(&format!("created_entities: [{n1}, {run}]")),
        "{agent}"
    );
    let prj_text = v.read(&prj);
    assert!(
        prj_text.contains(&format!("- [[{n2}]] the second, after [[{n1}@1|it]]")),
        "{prj_text}"
    );
    assert!(!v.read(&v.root.join("notes/counters.yaml")).contains("EXP:"));
    let out = v.run(&["validate", "--since", "2026-10-17"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    // old IDs still find their pages and are written as the current ones
    let out = v.run(&["show", "RUN-20261016-k7f3"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.starts_with(run.as_str()), "{}", out.stdout);
    let out = v.run(&["new", "run", "--experiment", "EXP-0002"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(v
        .read(&v.path(&out))
        .contains(&format!("experiment: {n2}\n")));
    let out = v.run(&["validate", "--since", "2026-10-17"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    fs::write(&prj, v.read(&prj) + "\nSee [[EXP-0001]].\n").unwrap();
    let out = v.run(&["validate", "--since", "2026-10-17"]);
    assert!(
        out.stdout
            .contains(&format!("link to EXP-0001, which is now {n1}")),
        "{}",
        out.stdout
    );
    fs::write(&prj, v.read(&prj).replace("\nSee [[EXP-0001]].\n", "")).unwrap();
    // a re-run repairs a path the first pass missed and leaves prose that names an old ID
    let note = v.root.join("notes/agents").join(format!("{ags}.md"));
    fs::write(
        &note,
        v.read(&note)
            + "\nEXP-0002 became a date ID; data in `experiments/EXP-0002/results.tsv`.\n",
    )
    .unwrap();
    let out = v.run(&["migrate-ids"]);
    assert!(out.stdout.contains("nothing to migrate"), "{}", out.stdout);
    let text = v.read(&note);
    assert!(
        text.contains(&format!(
            "\nEXP-0002 became a date ID; data in `experiments/{n2}/results.tsv`.\n"
        )),
        "{text}"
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
    let mut child = Command::new(env!("CARGO_BIN_EXE_yajna"))
        .envs(env.iter().copied())
        .arg("--root")
        .arg(&v.root)
        .args(args)
        .args(["--port", "0", "--out"])
        .arg(v.root.join("site"))
        .env("YAJNA_CACHE", v.root.join(".cache"))
        // the user registry (ADR-0032) stays out of the real home
        .env("XDG_STATE_HOME", v.root.join(".cache/state"))
        .env("XDG_CONFIG_HOME", v.root.join(".cache/config"))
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

/// A raw HTTP/1.1 GET with the given Host header; the whole response as text.
fn http_get(addr: &str, host: &str, path: &str) -> String {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n\r\n"
    )
    .unwrap();
    let mut body = String::new();
    s.read_to_string(&mut body).unwrap();
    body
}

#[test]
fn serve_answers_http_rerenders_and_checks_the_host() {
    let v = indexed_lab();
    let (mut child, addr) = spawn_server(&v, &["serve", "--host", "box.tail1234.ts.net"]);
    let get = |path: &str| http_get(&addr, "localhost:8765", path);
    // the web app at the root (ADR-0041), the static site's pages beside it
    let app = get("/");
    assert!(
        app.starts_with("HTTP/1.1 200 OK") && app.contains("assets/app.js"),
        "{app}"
    );
    let home = get("/index.html");
    assert!(home.starts_with("HTTP/1.1 200 OK"), "{home}");
    assert!(
        home.contains("text/html") && home.contains("Archaeal division"),
        "{home}"
    );
    assert!(get("/EXP-20261021-000001.html").contains("ESCRT timing"));
    assert!(get("/nope.html").starts_with("HTTP/1.1 404"));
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
        get("/EQP-0001.html").contains("Spinning disk"),
        "re-rendered after a change"
    );
    child.kill().unwrap();
    let _ = child.wait();

    // `site --serve` is the same server
    let (mut child, addr) = spawn_server(&v, &["site", "--serve"]);
    assert!(http_get(&addr, "127.0.0.1", "/EQP-0001.html").contains("Spinning disk"));
    assert!(http_get(&addr, "evil.example", "/").starts_with("HTTP/1.1 403"));
    child.kill().unwrap();
    let _ = child.wait();
}

/// A raw HTTP/1.1 GET with extra header lines: (status line, headers, body bytes).
fn http_req(addr: &str, path: &str, extra: &[&str]) -> (String, String, Vec<u8>) {
    use std::io::{Read, Write};
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    let mut req = format!("GET {path} HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n");
    for h in extra {
        req.push_str(h);
        req.push_str("\r\n");
    }
    req.push_str("\r\n");
    s.write_all(req.as_bytes()).unwrap();
    let mut buf = Vec::new();
    s.read_to_end(&mut buf).unwrap();
    let split = buf.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
    let head = String::from_utf8_lossy(&buf[..split]).to_string();
    let (status, headers) = head.split_once("\r\n").unwrap_or((&head, ""));
    (
        status.to_string(),
        headers.to_lowercase(),
        buf[split + 4..].to_vec(),
    )
}

fn api_json(addr: &str, path: &str) -> (String, serde_json::Value) {
    let (status, _, body) = http_req(addr, path, &[]);
    (status, serde_json::from_slice(&body).unwrap())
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
    assert_eq!(l["commits"][0]["subject"], "the lab");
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
        status.contains("200") && String::from_utf8_lossy(&body).contains("app.js"),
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
    let out = Command::new(env!("CARGO_BIN_EXE_yajna"))
        .args([
            "--root",
            topic.to_str().unwrap(),
            "new",
            "equipment",
            "Confocal on the branch",
        ])
        .env("YAJNA_CACHE", v.root.join(".cache"))
        .env("XDG_STATE_HOME", v.root.join(".cache/state"))
        .env("XDG_CONFIG_HOME", v.root.join(".cache/config"))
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
    let page = http_get(&addr, "localhost", "/w/lab%2Ftopic/EQP-0001.html");
    assert!(
        page.starts_with("HTTP/1.1 200") && page.contains("Confocal on the branch"),
        "{page}"
    );
    assert!(
        http_get(&addr, "localhost", "/EQP-0001.html").starts_with("HTTP/1.1 404"),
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
        http_get(&addr, "evil.example", "/w/lab%2Ftopic/EQP-0001.html").starts_with("HTTP/1.1 403")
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
    let mut child = Command::new(env!("CARGO_BIN_EXE_yajna"))
        .arg("--root")
        .arg(&v.root)
        .args(["serve", "--review", "--port", "0", "--out"])
        .arg(v.root.join("site"))
        .env("YAJNA_CACHE", v.root.join(".cache"))
        .env("XDG_STATE_HOME", v.root.join(".cache/state"))
        .env("XDG_CONFIG_HOME", v.root.join(".cache/config"))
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

/// ADR-0054: the classic site's pages are rendered when asked for, nothing beforehand, and
/// a page shows an edit made after it was first served.
#[test]
fn serve_renders_a_classic_page_when_it_is_asked_for() {
    let v = indexed_lab();
    let (mut child, addr) = spawn_server(&v, &["serve"]);
    assert!(
        !v.root.join("site/PRJ-0001.html").exists(),
        "nothing rendered before it was asked for"
    );
    let (status, _, body) = http_req(&addr, "/PRJ-0001.html", &[]);
    let body = String::from_utf8_lossy(&body);
    assert!(status.contains("200"), "{status}");
    assert!(body.contains("Archaeal division"), "{body}");
    let prj = walk(&v.root.join("notes/projects"))
        .into_iter()
        .find(|p| p.ends_with("README.md"))
        .unwrap();
    fs::write(
        &prj,
        v.read(&prj).replace(
            "title: Archaeal division",
            "title: Archaeal division, renamed",
        ),
    )
    .unwrap();
    let (_, _, body) = http_req(&addr, "/PRJ-0001.html", &[]);
    let body = String::from_utf8_lossy(&body);
    assert!(body.contains("Archaeal division, renamed"), "{body}");
    let (status, _, body) = http_req(&addr, "/index.html", &[]);
    let body = String::from_utf8_lossy(&body);
    assert!(
        status.contains("200") && body.contains("PRJ-0001"),
        "{status} {body}"
    );
    assert!(http_req(&addr, "/EXP-19990101-000000.html", &[])
        .0
        .contains("404"));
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
            .contains("href=\"EXP-20261021-000001.html\""),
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
                .contains("MAT-0001.html"),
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
            status.contains("200") && String::from_utf8_lossy(&body).contains("assets/app.js"),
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
        let out = Command::new(env!("CARGO_BIN_EXE_yajna"))
            .arg("--root")
            .arg(&wt)
            .args(args)
            .env_remove("YAJNA_AUTHOR")
            .env("YAJNA_CACHE", v.root.join(".cache"))
            .env("XDG_STATE_HOME", v.root.join(".cache/state"))
            .env("XDG_CONFIG_HOME", v.root.join(".cache/config"))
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
        status.contains("200") && String::from_utf8_lossy(&body).contains("assets/app.js"),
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
fn review_comment_on_uncommitted_lines_is_anchored_at_work_and_follows_them_into_a_commit() {
    let _home = Home::new();
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    fs::create_dir_all(root.join("code")).unwrap();
    fs::write(root.join("code/x.py"), "a = 1\nb = 2\nc = 3\n").unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "lab"]);
    let spot = empty();
    let wt = spot.root.join("speedup");
    assert_eq!(
        lab.run(&[
            "worktree",
            "PRJ-0001",
            "speedup",
            "--path",
            wt.to_str().unwrap()
        ])
        .code,
        0
    );
    fs::write(wt.join("code/x.py"), "a = 1\nb = 20\nc = 30\n").unwrap();
    git(&wt, &["commit", "-q", "-am", "faster"]);
    let out = lab.run(&["review", "open", "toy-model/speedup"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let rev_path = PathBuf::from(out.stdout.lines().next().unwrap());
    let id = rev_path.file_name().unwrap().to_string_lossy()[..19].to_string();

    // the agent is still at work: two new lines, and one it will delete, not committed
    fs::write(
        wt.join("code/x.py"),
        "a = 1\nb = 20\nc = 30\nd = 40  # new\ne = 50  # new\ntmp = 0\n",
    )
    .unwrap();
    for (at, words) in [
        ("code/x.py:4-5", "why these?"),
        ("code/x.py:6", "drop this"),
    ] {
        let out = lab.run(&[
            "review", "comment", &id, "--at", at, "--commit", "work", words,
        ]);
        assert_eq!(out.code, 0, "{}", out.stderr);
    }
    let page = fs::read_to_string(&rev_path).unwrap();
    assert!(
        page.contains(
            "### T1 (open) code/x.py:4-5 @ work\n```py\nd = 40  # new\ne = 50  # new\n```"
        ),
        "{page}"
    );
    assert!(page.contains("### T2 (open) code/x.py:6 @ work"), "{page}");
    // the review is on the branch: validated there, where the `@ work` anchors are
    let out = Command::new(env!("CARGO_BIN_EXE_yajna"))
        .args(["--root", wt.to_str().unwrap(), "validate"])
        .env("YAJNA_CACHE", lab.root.join(".cache"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    // lines that are not there are refused, on disk as at a commit
    assert_ne!(
        lab.run(&[
            "review",
            "comment",
            &id,
            "--at",
            "code/x.py:7-9",
            "--commit",
            "work",
            "x"
        ])
        .code,
        0
    );

    // the agent commits the two lines, moved down by one, and drops the third
    fs::write(
        wt.join("code/x.py"),
        "a = 1\nb = 20\nc = 30\n# more\nd = 40  # new\ne = 50  # new\n",
    )
    .unwrap();
    git(&wt, &["commit", "-q", "-am", "more"]);
    let tip = git(&wt, &["rev-parse", "--short=7", "HEAD"])
        .trim()
        .to_string();
    let out = lab.run(&["review", "update", &id]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = fs::read_to_string(&rev_path).unwrap();
    assert!(
        page.contains(&format!("### T1 (open) code/x.py:5-6 @ {tip}")),
        "{page}"
    );
    assert!(
        page.contains("### T2 (outdated) code/x.py:6 @ work"),
        "{page}"
    );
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
    let entries: Vec<(&str, &str)> = l["entries"]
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
    let link = &l["entries"][2];
    assert_eq!(link["link"].as_str().unwrap(), s.to_str().unwrap());
    assert_eq!(l["entries"][5]["size"], 12);
    let (_, out) = api_json(&addr, "/api/files/list?path=code/out");
    assert_eq!(out["total"], 1, "*.ckpt excluded in this root: {out}");

    // pages of 500
    let (_, p0) = api_json(&addr, "/api/files/list?path=code/big");
    assert_eq!(
        (p0["total"].as_u64(), p0["next"].as_u64()),
        (Some(1203), Some(500))
    );
    assert_eq!(p0["entries"].as_array().unwrap().len(), 500);
    assert_eq!(p0["entries"][0]["name"], "f0000.txt");
    let (_, p2) = api_json(&addr, "/api/files/list?path=code/big&cursor=1000");
    assert_eq!(p2["entries"].as_array().unwrap().len(), 203);
    assert!(p2.get("next").is_none());

    // through the link out of the repo, and a loop is shown, not entered
    let (_, via) = api_json(&addr, "/api/files/list?path=code/scratch-link");
    let kinds: Vec<(&str, &str)> = via["entries"]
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
    for (page, asset) in [
        ("/files/", "/assets/app.js"),
        ("/files/code/run.py", "/assets/app.css"),
    ] {
        let (status, headers, body) = http_req(&addr, page, &[]);
        assert!(
            status.ends_with("200 OK") && headers.contains("text/html"),
            "{page}: {status}"
        );
        assert!(String::from_utf8_lossy(&body).contains("app.js"), "{page}");
        let (status, _, _) = http_req(&addr, asset, &[]);
        assert!(status.ends_with("200 OK"), "{asset}: {status}");
    }
    let (_, headers, _) = http_req(&addr, "/assets/app.js", &[]);
    assert!(headers.contains("text/javascript"), "{headers}");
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
            .contains("href=\"EXP-20261021-000001.html\""),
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

    // the served site links the viewer, and the project's code into it (the app opens
    // `files/#…` links as its own files screen)
    let home = http_get(&addr, "localhost", "/index.html");
    assert!(home.contains("<a href=\"files/\">files</a>"), "{home}");
    let page = http_get(&addr, "localhost", "/PRJ-0001.html");
    assert!(
        page.contains("<a href=\"files/#code/archaeal-division\">code/archaeal-division</a>"),
        "{page}"
    );
    // served, a page's images come from the files API, from beside the page's file
    let src =
        "api/files/raw?path=notes%2Fprojects%2FPRJ-0001-archaeal-division%2Ffigures%2Fring%201.png";
    assert!(page.contains(&format!("src=\"{src}\"")), "{page}");
    assert!(
        page.contains("src=\"api/files/raw?path=code%2Farchaeal-division%2Fplot.svg\""),
        "{page}"
    );
    assert!(http_req(&addr, &format!("/{src}"), &[])
        .0
        .ends_with("200 OK"));
    assert!(
        page.contains("src=\"../../../../outside.png\""),
        "left as written: {page}"
    );
    // a video in markdown is a player, its file from the files API, served as a video
    let src = "api/files/raw?path=notes%2Fprojects%2FPRJ-0001-archaeal-division%2Ffigures%2Ftubulation.mov";
    assert!(
        page.contains(&format!("<video controls playsinline preload=\"metadata\" src=\"{src}\" aria-label=\"A vesicle tubulating\"")),
        "{page}"
    );
    let (status, headers, _) = http_req(&addr, &format!("/{src}"), &[]);
    assert!(
        status.ends_with("200 OK") && headers.contains("video/quicktime"),
        "{status} {headers}"
    );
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

/// `EXP-20261021-0k3m9x`: a date ID with the 6-character time-sortable suffix.
fn regex_like_date_id(id: &str) -> bool {
    let parts: Vec<&str> = id.split('-').collect();
    parts.len() == 3
        && parts[1].len() == 8
        && parts[1].chars().all(|c| c.is_ascii_digit())
        && parts[2].len() == 6
        && parts[2]
            .chars()
            .all(|c| "0123456789abcdefghjkmnpqrstvwxyz".contains(c))
}

/// Fill what `yajna new experiment` leaves for the author in every experiment under `root`
/// (Question, Hypothesis, Plan, Success criteria), as an author does before the first run.
fn fill_experiments(root: &Path) {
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

fn walk(dir: &Path) -> Vec<PathBuf> {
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

fn regex_lite(text: &str, needle: &str) -> bool {
    text.contains(needle) && text.trim().ends_with(".md")
}

/// A home for the user registry, and yajna run from any directory with it (ADR-0032).
struct Home {
    dir: tempfile::TempDir,
}

impl Home {
    fn new() -> Home {
        Home {
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn config(&self, text: &str) {
        let p = self.dir.path().join("config/yajna/config.toml");
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, text).unwrap();
    }

    fn run(&self, cwd: &Path, args: &[&str], env: &[(&str, &str)]) -> Out {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_yajna"));
        cmd.current_dir(cwd)
            .args(args)
            .env_remove("EDITOR")
            .env_remove("VISUAL")
            .env_remove("YAJNA_ANSWERS")
            .env_remove("YAJNA_AUTHOR")
            .env("YAJNA_CACHE", self.dir.path().join("cache"))
            .env("XDG_STATE_HOME", self.dir.path().join("state"))
            .env("YAJNA_REMEMBER_TEMP", "1")
            .env("XDG_CONFIG_HOME", self.dir.path().join("config"))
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

#[test]
fn a_notebook_in_the_temporary_directory_is_not_remembered() {
    let home = Home::new();
    let lab = vault();
    let state = home.dir.path().join("state/yajna/repos.toml");
    // as a user runs yajna: no opt-in, the notebook under the temporary directory
    let mut cmd_env = Command::new(env!("CARGO_BIN_EXE_yajna"));
    let out = cmd_env
        .current_dir(&lab.root)
        .arg("validate")
        .env("YAJNA_CACHE", home.dir.path().join("cache"))
        .env("XDG_STATE_HOME", home.dir.path().join("state"))
        .env("XDG_CONFIG_HOME", home.dir.path().join("config"))
        .env_remove("YAJNA_REMEMBER_TEMP")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let recorded = fs::read_to_string(&state).unwrap_or_default();
    assert!(!recorded.contains("[repos."), "{recorded}");
    // with the opt-in, as the other tests run, it is
    let out = home.run(&lab.root, &["validate"], &[]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(fs::read_to_string(&state).unwrap().contains("[repos."));
}

#[test]
fn todos_and_log_lines_from_anywhere() {
    let home = Home::new();
    let lab = vault();
    let lab_root = lab.root.canonicalize().unwrap();
    assert_eq!(lab.run(&["new", "project", "Vesicle imaging"]).code, 0);
    git(&lab_root, &["init", "-q", "-b", "main"]);
    git(&lab_root, &["add", "-A"]);
    git(&lab_root, &["commit", "-q", "-m", "lab"]);
    let elsewhere = empty();
    let away = elsewhere.root.as_path();

    // outside any notebook, nothing is known yet
    let out = home.run(away, &["log", "x"], &[]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("--in"), "{}", out.stderr);
    // running yajna in the lab records it
    assert_eq!(home.run(&lab_root, &["validate"], &[]).code, 0);
    let out = home.run(away, &["repos"], &[]);
    assert!(
        out.stdout.contains("yajna") && out.stdout.contains(lab_root.to_str().unwrap()),
        "{}",
        out.stdout
    );

    // a log line into a project of the lab, committed alone
    fs::write(lab_root.join("notes/scratch.md"), "not mine\n").unwrap();
    let out = home.run(
        away,
        &["log", "--in", "yajna/vesicle", "re-imaged scene 3"],
        &[],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let log = lab.read(
        &lab_root.join("notes/log/2026").join(
            fs::read_dir(lab_root.join("notes/log/2026"))
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .file_name(),
        ),
    );
    assert!(log.contains(" [[PRJ-0001]] re-imaged scene 3\n"), "{log}");
    assert_eq!(
        git(&lab_root, &["log", "-1", "--format=%s"]).trim(),
        "docs(notes): log"
    );
    assert_eq!(
        git(&lab_root, &["status", "--porcelain"]).trim(),
        "?? notes/scratch.md"
    );

    // todos: the lab's list, a project's section, tokens
    let out = home.run(
        away,
        &[
            "todo",
            "--in",
            "yajna",
            "order agarose",
            "--due",
            "2020-01-01",
            "-p",
            "2",
        ],
        &[],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = home.run(
        away,
        &["todo", "--in", "yajna/PRJ-0001", "image scene 4", "-p", "1"],
        &[],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = home.run(away, &["todo", "--in", "yajna", "clean the bench"], &[]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let tasks = lab.read(&lab_root.join("notes/tasks.md"));
    assert!(
        tasks.ends_with(
            "- [ ] order agarose due:2020-01-01 p:2\n- [ ] clean the bench\n\n## PRJ-0001 Vesicle imaging\n\n- [ ] image scene 4 p:1\n"
        ),
        "{tasks}"
    );
    assert_eq!(
        git(&lab_root, &["log", "-1", "--format=%s"]).trim(),
        "docs(notes): todo"
    );
    assert_eq!(home.run(&lab_root, &["validate"], &[]).code, 0);

    // a project's listing, and every listing: overdue first, then priority
    let out = home.run(away, &["tasks", "--in", "yajna/vesicle"], &[]);
    assert!(out.stdout.contains("image scene 4"), "{}", out.stdout);
    assert!(!out.stdout.contains("agarose"), "{}", out.stdout);
    let out = home.run(away, &["tasks", "--all"], &[]);
    let lines: Vec<&str> = out.stdout.lines().collect();
    assert!(
        lines[0].starts_with("  1! yajna:notes/tasks.md:") && lines[0].contains("order agarose"),
        "{}",
        out.stdout
    );
    assert!(lines[1].contains("image scene 4"), "{}", out.stdout);
    assert!(lines[2].contains("clean the bench"), "{}", out.stdout);

    // tick by number from that listing; a stale number is refused
    let out = home.run(away, &["todo", "done", "2"], &[]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let tasks = lab.read(&lab_root.join("notes/tasks.md"));
    assert!(tasks.contains("- [x] image scene 4 p:1 done:"), "{tasks}");
    assert_eq!(
        git(&lab_root, &["log", "-1", "--format=%s"]).trim(),
        "docs(notes): todo done"
    );
    assert_eq!(home.run(away, &["todo", "done", "2"], &[]).code, 1);
    // and by words
    let out = home.run(away, &["todo", "done", "--in", "yajna", "bench"], &[]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(lab
        .read(&lab_root.join("notes/tasks.md"))
        .contains("- [x] clean the bench done:"));

    // a file with changes of its own is written but not committed
    let tasks = lab.read(&lab_root.join("notes/tasks.md"));
    fs::write(lab_root.join("notes/tasks.md"), tasks + "- [ ] by hand\n").unwrap();
    let out = home.run(away, &["todo", "--in", "yajna", "after the hand edit"], &[]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stderr.contains("left uncommitted"), "{}", out.stderr);
    assert!(git(&lab_root, &["status", "--porcelain"]).contains("notes/tasks.md"));
    git(&lab_root, &["checkout", "--", "notes/tasks.md"]);

    // -e: one entry per paragraph
    let editor = "sh -c 'printf \"first\\nline\\n\\nsecond\\n\" >> \"$1\"' sh";
    let out = home.run(
        away,
        &["todo", "--in", "yajna", "-e"],
        &[("EDITOR", editor)],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let tasks = lab.read(&lab_root.join("notes/tasks.md"));
    assert!(
        tasks.contains("- [ ] first line\n- [ ] second\n"),
        "{tasks}"
    );
    let out = home.run(away, &["log", "--in", "yajna", "-e"], &[("EDITOR", "true")]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("nothing added"), "{}", out.stdout);

    // the default notebook, outside any
    home.config("default = \"yajna\"\n");
    let out = home.run(away, &["log", "from the default"], &[]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.starts_with("yajna: notes/log/"),
        "{}",
        out.stdout
    );

    // from a worktree, --in writes to the main checkout; without it, to the worktree
    let wt = elsewhere.root.join("wt");
    git(
        &lab_root,
        &["worktree", "add", "-q", "-b", "side", wt.to_str().unwrap()],
    );
    let out = home.run(&wt, &["todo", "--in", "yajna", "from the side branch"], &[]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(lab
        .read(&lab_root.join("notes/tasks.md"))
        .contains("from the side branch"));
    assert!(!fs::read_to_string(wt.join("notes/tasks.md"))
        .unwrap()
        .contains("from the side branch"));
    let out = home.run(&wt, &["todo", "on the branch"], &[]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(fs::read_to_string(wt.join("notes/tasks.md"))
        .unwrap()
        .contains("on the branch"));
    assert!(
        git(&wt, &["status", "--porcelain"]).contains("notes/tasks.md"),
        "left uncommitted where you are"
    );

    // validation: a heading that names no project, a bad token
    fs::write(
        lab_root.join("notes/tasks.md"),
        "# Tasks\n\n- [ ] x p:7\n\n## PRJ-0099 Gone\n",
    )
    .unwrap();
    let out = home.run(&lab_root, &["validate"], &[]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout.contains("p:7: priority is 1, 2 or 3"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("PRJ-0099 is not a project here"),
        "{}",
        out.stdout
    );
}

#[test]
fn review_a_branch_a_range_and_a_page() {
    let home = Home::new();
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    fs::create_dir_all(root.join("code")).unwrap();
    fs::write(root.join("code/x.py"), "a = 1\nb = 2\nc = 3\n").unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "lab"]);
    let main_tip = git(&root, &["rev-parse", "HEAD"]).trim().to_string();

    // an agent's branch in its own worktree, with one commit
    let spot = empty();
    let wt = spot.root.join("speedup");
    let out = lab.run(&[
        "worktree",
        "PRJ-0001",
        "speedup",
        "--path",
        wt.to_str().unwrap(),
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    fs::write(wt.join("code/x.py"), "a = 1\nb = 20\nc = 30\n").unwrap();
    git(&wt, &["commit", "-q", "-am", "faster"]);

    // a review of the branch is written on the branch
    let out = lab.run(&["review", "open", "toy-model/speedup"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let rev_path = PathBuf::from(out.stdout.lines().next().unwrap());
    assert!(
        rev_path.starts_with(&wt)
            && rev_path
                .to_string_lossy()
                .contains("notes/projects/PRJ-0001-toy-model/reviews/REV-20261021-"),
        "{}",
        out.stdout
    );
    let id = rev_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    let page = fs::read_to_string(&rev_path).unwrap();
    assert!(page.contains("target:\n  kind: branch"), "{page}");
    assert!(page.contains(&format!("base: {main_tip}\n")), "{page}");
    assert!(page.contains("project: PRJ-0001\n"), "{page}");

    // ank comments from main, on lines and in general
    let out = lab.run(&[
        "review",
        "comment",
        &id,
        "--at",
        "code/x.py:2-3",
        "why",
        "these",
        "numbers?",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = lab.run(&["review", "comment", &id, "add a test"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        lab.run(&["review", "comment", &id, "--at", "code/x.py:3-9", "x"])
            .code,
        1
    );
    let page = fs::read_to_string(&rev_path).unwrap();
    assert!(
        page.contains("### T1 (open) code/x.py:2-3 @ ")
            && page.contains("```py\nb = 20\nc = 30\n```\n- 2026-")
            && page.contains(" tester: why these numbers?\n\n### T2 (open) general\n- "),
        "{page}"
    );
    let out = lab.run(&["review", "list"]);
    assert!(
        out.stdout.contains(&id) && out.stdout.contains("2/2 open") && out.stdout.contains("(in "),
        "{}",
        out.stdout
    );

    // the agent addresses T1 with a commit on the branch; it may not resolve
    fs::write(wt.join("code/x.py"), "a = 1\nb = 20  # measured\nc = 30\n").unwrap();
    git(&wt, &["commit", "-q", "-am", "explain"]);
    let out = home.run(
        &wt,
        &[
            "review",
            "address",
            &id,
            "T1",
            "explained",
            "in",
            "a",
            "comment",
        ],
        &[],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = home.run(&wt, &["review", "resolve", &id, "T1"], &[]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("only a human resolves"),
        "{}",
        out.stderr
    );
    // a commit that is not on the branch does not address anything
    fs::write(root.join("notes/other.md"), "x\n").unwrap();
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "elsewhere"]);
    let out = lab.run(&["review", "address", &id, "T2", "--commit", "HEAD", "done"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("is not on toy-model/speedup"),
        "{}",
        out.stderr
    );

    // ank resolves from main; the page validates on the branch
    let out = lab.run(&["review", "resolve", &id, "T1", "thanks"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = fs::read_to_string(&rev_path).unwrap();
    assert!(
        page.contains("### T1 (resolved) code/x.py:2-3 @ "),
        "{page}"
    );
    assert!(
        page.contains(" agent:claude-toy-model-speedup addressed in "),
        "{page}"
    );
    assert!(page.contains(" tester resolved: thanks\n"), "{page}");
    let out = home.run(&wt, &["validate"], &[]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = lab.run(&["review", "show", &id]);
    assert!(
        out.stdout.contains("### T1 (resolved)") && out.stdout.contains("### T2 (open) general"),
        "{}",
        out.stdout
    );
    let out = lab.run(&["review", "show", &id, "--diff"]);
    assert!(out.stdout.contains("+b = 20"), "{}", out.stdout);

    // validation catches what the CLI refuses
    fs::write(
        &rev_path,
        page.replace(" tester resolved: thanks", " agent:claude resolved"),
    )
    .unwrap();
    let out = home.run(&wt, &["validate"], &[]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout.contains("only a human resolves a thread"),
        "{}",
        out.stdout
    );
    fs::write(&rev_path, &page).unwrap();

    // a range and a page, reviewed on main
    let out = lab.run(&[
        "review",
        "open",
        &format!("{main_tip}..HEAD"),
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout
            .starts_with("notes/projects/PRJ-0001-toy-model/reviews/REV-"),
        "{}",
        out.stdout
    );
    let out = lab.run(&["review", "open", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page_rev = lab.path(&out);
    let pid = page_rev.file_name().unwrap().to_string_lossy()[..19].to_string();
    let out = lab.run(&[
        "review",
        "comment",
        &pid,
        "--at",
        "notes/projects/PRJ-0001-toy-model/README.md#Introduction",
        "say",
        "what",
        "it",
        "is",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(lab
        .read(&page_rev)
        .contains("### T1 (open) notes/projects/PRJ-0001-toy-model/README.md#Introduction @ "));
    let out = lab.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = lab.run(&["new", "review", "x"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("yajna review open"), "{}", out.stderr);
}

#[test]
fn review_a_run_an_experiment_a_phase_and_update() {
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    let commit = |msg: &str| {
        git(&root, &["add", "notes", "code"]);
        git(&root, &["commit", "-q", "-m", msg]);
        git(&root, &["rev-parse", "HEAD"]).trim().to_string()
    };
    let out = lab.run(&["new", "project", "Toy model"]);
    let prj = lab.path(&out);
    let text = lab
        .read(&prj)
        .replace("code: null", "code: code/toy-model")
        .replace(
            "items with the rest.\n",
            "items with the rest.\n- [x] Setup of the model\n- [ ] Speed it up\n- [ ] Write it down\n",
        );
    fs::write(&prj, text).unwrap();
    let file: Vec<String> = (1..=12).map(|i| format!("line{i} = {i}")).collect();
    fs::create_dir_all(root.join("code/toy-model")).unwrap();
    fs::write(root.join("code/toy-model/x.py"), file.join("\n") + "\n").unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    let c0 = commit("lab");

    // a phase starts where it says
    let out = lab.run(&["phase", "start", "PRJ-0001", "speed"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        lab.read(&prj)
            .contains(&format!("- [ ] Speed it up (since {})\n", &c0[..7])),
        "{}",
        lab.read(&prj)
    );
    assert_eq!(lab.run(&["phase", "start", "PRJ-0001", "it"]).code, 1);
    assert_eq!(lab.run(&["phase", "start", "PRJ-0001", "setup"]).code, 1);
    let c1 = commit("start");

    // an experiment, and two runs at two commits
    let out = lab.run(&[
        "new",
        "experiment",
        "Does it scale",
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let exp_path = lab.path(&out);
    let exp = exp_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    commit("experiment");
    let ran = |at: &str, started: &str| {
        let out = lab.run(&["new", "run", "--experiment", &exp, "--kind", "compute"]);
        assert_eq!(out.code, 0, "{}", out.stderr);
        let path = lab.path(&out);
        let text = lab.read(&path).replace(
            "status: planned",
            // quoted: a short SHA of digits alone would be a number
            &format!("status: done\nstarted: {started}\ncommit: \"{at}\""),
        );
        fs::write(&path, text).unwrap();
        path.file_stem().unwrap().to_string_lossy().to_string()
    };
    let mut changed = file.clone();
    changed[1] = "line2 = 20".to_string();
    fs::write(root.join("code/toy-model/x.py"), changed.join("\n") + "\n").unwrap();
    let c3 = commit("faster");
    let run1 = ran(&c3, "2026-10-21T10:00Z");
    commit("run 1");
    changed[2] = "line3 = 30".to_string();
    fs::write(root.join("code/toy-model/x.py"), changed.join("\n") + "\n").unwrap();
    let c5 = commit("fastest");
    let run2 = ran(&c5[..7], "2026-10-21T11:00Z");
    commit("run 2");

    // a run against the run before it; the first run against the experiment's start
    let open = |args: &[&str]| {
        let out = lab.run(&[&["review", "open"], args].concat());
        assert_eq!(out.code, 0, "{}", out.stderr);
        let path = lab.path(&out);
        (
            path.file_name().unwrap().to_string_lossy()[..19].to_string(),
            lab.read(&path),
            path,
        )
    };
    let (_, page, _) = open(&[&run2]);
    assert!(
        page.contains("  kind: run   ")
            && page.contains(&format!("\n  ref: {run2}\n"))
            && page.contains(&format!("base: {c3}\nhead: {c5}\n"))
            && page.contains(&format!(
                "Base: the commit of the previous run, [[{run1}]]."
            ))
            && page.contains("code/toy-model"),
        "{page}"
    );
    let (rid2, _, _) = open(&[&run2]);
    let out = lab.run(&["review", "show", &rid2, "--diff"]);
    assert!(
        out.stdout.contains("+line3 = 30") && !out.stdout.contains("+line2 = 20"),
        "{}",
        out.stdout
    );
    let (_, page, _) = open(&[&run1]);
    assert!(
        page.contains(&format!("base: {c1}\nhead: {c3}\n")),
        "{page}"
    );

    // an open experiment runs to now; a concluded one to its last run
    let (_, page, _) = open(&[&exp]);
    let now = git(&root, &["rev-parse", "HEAD"]).trim().to_string();
    assert!(
        page.contains(&format!("base: {c1}\nhead: {now}\n")),
        "{page}"
    );
    fs::write(
        &exp_path,
        lab.read(&exp_path)
            .replace("status: planned", "status: concluded"),
    )
    .unwrap();
    let (_, page, _) = open(&[&exp]);
    assert!(page.contains(&format!("head: {c5}\n")), "{page}");

    // a phase from its (since …) to now, then to the commit that ticked it; the next one
    // from that tick, said to be inferred
    let (_, page, _) = open(&["PRJ-0001", "--phase", "speed"]);
    assert!(
        page.contains("\n  ref: PRJ-0001\n  phase: Speed it up\nbase: ")
            && page.contains(&format!("base: {c0}\nhead: {now}\n")),
        "{page}"
    );
    fs::write(
        &prj,
        lab.read(&prj)
            .replace("- [ ] Speed it up", "- [x] Speed it up"),
    )
    .unwrap();
    let ticked = commit("sped up");
    let (_, page, _) = open(&["PRJ-0001", "--phase", "speed"]);
    assert!(page.contains(&format!("head: {ticked}\n")), "{page}");
    let (_, page, _) = open(&["PRJ-0001", "--phase", "write"]);
    assert!(
        page.contains(&format!("base: {ticked}\n"))
            && page.contains(
                "Base inferred: the commit that ticked the item before it, \"Speed it up\""
            ),
        "{page}"
    );
    let out = lab.run(&["review", "open", "PRJ-0001", "--phase", "it"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("Progress items; say more"),
        "{}",
        out.stderr
    );

    // update: a thread follows its lines through a rename; an open one whose lines went is
    // outdated, an addressed one stays addressed for a human to check the fix
    fs::write(
        &exp_path,
        lab.read(&exp_path)
            .replace("status: concluded", "status: active"),
    )
    .unwrap();
    commit("reopened");
    let (rid, _, rpath) = open(&[&exp]);
    commit("review");
    let at = |at: &str| {
        let out = lab.run(&["review", "comment", &rid, "--at", at, "look"]);
        assert_eq!(out.code, 0, "{}", out.stderr);
    };
    at("code/toy-model/x.py:9-10");
    at("code/toy-model/x.py:5");
    at(&format!("{}#Question", rel_of(&lab.root, &exp_path)));
    lab.run(&["review", "comment", &rid, "in general"]);
    at("code/toy-model/x.py:5");
    commit("comments");
    git(&root, &["mv", "code/toy-model/x.py", "code/toy-model/y.py"]);
    let mut moved = vec!["import os".to_string(), "import sys".to_string()];
    moved.extend(changed.iter().filter(|l| !l.starts_with("line5 ")).cloned());
    fs::write(root.join("code/toy-model/y.py"), moved.join("\n") + "\n").unwrap();
    let c9 = commit("renamed");
    let out = lab.run_with(
        &[
            "review",
            "address",
            &rid,
            "T5",
            "--commit",
            &c9,
            "dropped line 5",
        ],
        None,
        &[("YAJNA_AUTHOR", "agent:claude")],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = lab.run(&["review", "update", &rid]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout
            .contains("T5 addressed: code/toy-model/x.py:5 @ ")
            && out.stdout.contains("changed, as a fix does"),
        "{}",
        out.stdout
    );
    let page = lab.read(&rpath);
    let s = &c9[..7];
    assert!(
        page.contains(&format!("head: {c9}\n"))
            && page.contains("### T5 (addressed) code/toy-model/x.py:5 @ ")
            && page.contains(&format!("### T1 (open) code/toy-model/y.py:10-11 @ {s}\n"))
            && page.contains("### T2 (outdated) code/toy-model/x.py:5 @ ")
            && page.contains(&format!("#Question @ {s}\n"))
            && page.contains("### T4 (open) general\n"),
        "{}\n{page}",
        out.stdout
    );
    let out = lab.run(&["review", "update", &rid]);
    assert!(out.stdout.contains("already"), "{}", out.stdout);
    fill_experiments(&root);
    let out = lab.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
}

fn rel_of(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap().to_string_lossy().to_string()
}

#[test]
fn review_approve_request_changes_merge_and_todo() {
    let home = Home::new();
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    let out = lab.run(&["new", "experiment", "Q", "--project", "PRJ-0001"]);
    let exp_path = lab.path(&out);
    let exp = exp_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    fs::write(
        &exp_path,
        lab.read(&exp_path)
            .replacen("\n---\n", "\nreview: pending\n---\n", 1),
    )
    .unwrap();
    fs::create_dir_all(root.join("code")).unwrap();
    fs::write(root.join("code/x.py"), "a = 1\nb = 2\n").unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "notes", "code", "yajna.toml"]);
    git(&root, &["commit", "-q", "-m", "lab"]);

    let spot = empty();
    let wt = spot.root.join("speedup");
    let out = lab.run(&[
        "worktree",
        "PRJ-0001",
        "speedup",
        "--path",
        wt.to_str().unwrap(),
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    fs::write(wt.join("code/x.py"), "a = 1\nb = 20\n").unwrap();
    git(&wt, &["commit", "-q", "-am", "faster"]);
    let out = lab.run(&["review", "open", "toy-model/speedup"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let rev_path = PathBuf::from(out.stdout.lines().next().unwrap());
    let id = rev_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    let out = lab.run(&["review", "comment", &id, "--at", "code/x.py:2", "why 20?"]);
    assert_eq!(out.code, 0, "{}", out.stderr);

    // nothing merges or is approved while a thread is open, and no agent approves
    let out = home.run(&root, &["review", "merge", &id], &[]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("the review is open, not approved")
            && out.stderr.contains("threads T1 (open) are not resolved"),
        "{}",
        out.stderr
    );
    let out = lab.run(&["review", "approve", &id]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("settle first: T1 (open)"),
        "{}",
        out.stderr
    );
    let out = home.run(&wt, &["review", "approve", &id], &[]);
    assert!(
        out.stderr.contains("only a human approves"),
        "{}",
        out.stderr
    );
    let out = lab.run(&["review", "request-changes", &id, "explain", "20"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = fs::read_to_string(&rev_path).unwrap();
    assert!(
        page.contains("status: changes_requested # open | ")
            && page.contains(" tester requested changes: explain 20\n\n## Threads"),
        "{page}"
    );

    // the agent sees what it owes, and validate --against says the review is unfinished
    let out = home.run(&wt, &["review", "todo"], &[]);
    assert!(
        out.stdout
            .contains(&format!("{id} T1 (open) code/x.py:2 @ "))
            && out.stdout.contains(" tester: why 20?"),
        "{}",
        out.stdout
    );
    let out = home.run(&wt, &["validate", "--against", "main"], &[]);
    assert!(
        out.stderr.contains(&format!(
            "{id} reviews toy-model/speedup and is changes_requested with 1 thread(s) unsettled"
        )),
        "{}",
        out.stderr
    );
    fs::write(wt.join("code/x.py"), "a = 1\nb = 20  # measured\n").unwrap();
    git(&wt, &["commit", "-q", "-am", "explain"]);
    let out = home.run(&wt, &["review", "address", &id, "T1", "explained"], &[]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(home
        .run(&wt, &["review", "todo"], &[])
        .stdout
        .contains("no open threads"));
    assert_eq!(lab.run(&["review", "resolve", &id, "T1"]).code, 0);
    let out = lab.run(&["review", "approve", &id, "good"]);
    assert_eq!(out.code, 0, "{}", out.stderr);

    // the review must be committed on the branch before it merges
    let out = home.run(&root, &["review", "merge", &id], &[]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr
            .contains("commit them on toy-model/speedup first"),
        "{}",
        out.stderr
    );
    git(&wt, &["add", "notes"]);
    git(&wt, &["commit", "-q", "-m", "review"]);
    let tip = git(&wt, &["rev-parse", "HEAD"]).trim().to_string();
    let out = home.run(&root, &["review", "merge", &id], &[]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let rel_page = rev_path.strip_prefix(&wt).unwrap();
    let merged = fs::read_to_string(root.join(rel_page)).unwrap();
    assert!(
        merged.contains("status: merged            # open | ")
            && merged.contains(&format!("merge: {tip}\n"))
            && merged.contains(" tester approved: good\n- ")
            && merged.contains(" tester merged into main\n"),
        "{merged}"
    );
    let parents = git(&root, &["log", "-1", "--format=%P"]);
    assert!(parents.trim().ends_with(&tip), "{parents}");
    assert!(lab.read(&root.join("code/x.py")).contains("# measured"));
    assert_eq!(home.run(&root, &["review", "merge", &id], &[]).code, 1);
    let out = lab.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    // approving a page review signs the page
    let out = lab.run(&["review", "open", &exp]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let pid = lab.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string();
    let out = lab.run(&["review", "approve", &pid]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains(&format!("review: approved in {pid}")),
        "{}",
        out.stdout
    );
    assert!(!lab.read(&exp_path).contains("review: pending"));
    assert!(lab
        .run(&["review", "merge", &pid])
        .stderr
        .contains("only a branch review is merged"));
}

/// One HTTP/1.1 request to the server at `addr`: (status, body).
fn http(
    addr: &str,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &str,
) -> (u16, String) {
    use std::io::Read;
    let mut s = std::net::TcpStream::connect(addr).unwrap();
    let mut req = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (k, v) in headers {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str("\r\n");
    req.push_str(body);
    s.write_all(req.as_bytes()).unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let status = out[9..12].parse().unwrap();
    let body = out.split_once("\r\n\r\n").map_or("", |(_, b)| b);
    // a chunked body: the JSON is on the line after the first size
    let body = match body.split_once("\r\n") {
        Some((size, rest)) if u64::from_str_radix(size.trim(), 16).is_ok() => {
            rest.rsplit_once("\r\n0").map_or(rest, |(b, _)| b)
        }
        _ => body,
    };
    (status, body.to_string())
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

    let mut child = Command::new(env!("CARGO_BIN_EXE_yajna"))
        .arg("--root")
        .arg(&root)
        .args(["serve", "--review", "--port", "0"])
        .env("YAJNA_CACHE", root.join(".cache"))
        .env("XDG_STATE_HOME", root.join(".cache/state"))
        .env("YAJNA_REMEMBER_TEMP", "1")
        .env("XDG_CONFIG_HOME", root.join(".cache/config"))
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
        v["fixes"][0]["commit"] == fix.as_str()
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

#[test]
fn conventions_are_checked_from_a_date() {
    let v = vault();
    let today = today();
    assert_eq!(v.run(&["new", "project", "P"]).code, 0);
    assert_eq!(v.run(&["new", "protocol", "Prep"]).code, 0);
    let out = v.run(&[
        "new",
        "experiment",
        "Does it hold?",
        "--project",
        "PRJ-0001",
    ]);
    let exp = v.path(&out);
    let eid = exp.file_name().unwrap().to_string_lossy()[..19].to_string();
    // an experiment says its own line (ADR-0056); its project page does not list it
    let prj = v.read(&v.root.join("notes/projects/PRJ-0001-p/README.md"));
    assert!(!prj.contains(&format!("[[{eid}]]")), "{prj}");
    assert!(
        v.read(&exp).contains("asks: Does it hold?"),
        "{}",
        v.read(&exp)
    );
    let agent = [("YAJNA_AUTHOR", "agent:claude")];
    let out = v.run_with(
        &["new", "run", "--experiment", &eid, "--kind", "compute"],
        None,
        &agent,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let rid = v.path(&out).file_stem().unwrap().to_string_lossy()[..19].to_string();
    assert!(!v.read(&exp).contains(&format!("[[{rid}]]")));
    assert_eq!(
        v.run_with(&["log", "ran it", "--time", "10:00"], None, &agent)
            .code,
        0
    );
    let log = v
        .root
        .join(format!("notes/log/{}/{today}.agent-claude.md", &today[..4]));
    fs::write(&log, v.read(&log) + "an unstamped line\n").unwrap();
    fs::write(
        &exp,
        v.read(&exp)
            .replace("status: planned", "status: concluded")
            .replacen("\n---\n", "\nreview: approved\n---\n", 1)
            .replace("## Runs\n", "## Runs\nUses [[PRO-0001@3]].\n"),
    )
    .unwrap();
    fs::write(v.root.join("notes/broken.md"), "---\nid: [\n---\n\nbody\n").unwrap();

    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    for expected in [
        &format!("agent:claude logged on {today} but has no session page"),
        "an agent's compute run has a script that re-creates it",
        "concluded without an outcome",
        "concluded with no Conclusion written",
        "concluded without `found:`",
        "Question is still the template's, and the experiment has runs",
        "review: approved without an approval record",
        "PRO-0001@3: PRO-0001 is at version 1",
        "not a log line (`- HH:MM text`): an unstamped line",
        "notes/broken.md: the frontmatter does not parse",
    ] {
        assert!(out.stdout.contains(expected), "{expected}\n{}", out.stdout);
    }
    // from a later day only what is checked whatever the date is left
    let out = v.run(&["validate", "--since", "2099-01-01"]);
    assert!(
        out.code == 1
            && out.stdout.contains("PRO-0001@3")
            && out.stdout.contains("does not parse")
            && !out.stdout.contains("session page")
            && !out.stdout.contains("concluded"),
        "{}",
        out.stdout
    );
    assert_eq!(v.run(&["validate", "--since", "21-10-2026"]).code, 1);

    // a human signs a pending page off directly; an agent cannot
    fs::write(
        &exp,
        v.read(&exp).replace("review: approved", "review: pending"),
    )
    .unwrap();
    assert_eq!(v.run_with(&["approve", &eid], None, &agent).code, 1);
    let out = v.run(&["approve", &eid]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(v.read(&exp).contains(&format!(
        "review: approved\napproval: {{by: tester, on: {today}}}\n"
    )));
    let out = v.run(&["approve", &eid]);
    assert!(
        out.stderr.contains("does not wait for review"),
        "{}",
        out.stderr
    );
    let out = v.run(&["validate"]);
    assert!(!out.stdout.contains("approval record"), "{}", out.stdout);
}

#[test]
fn an_agents_conclusion_is_a_draft_until_a_human_approves_it() {
    let v = vault();
    assert_eq!(v.run(&["new", "project", "Toy"]).code, 0);
    let out = v.run(&[
        "new",
        "experiment",
        "Does it fold?",
        "--project",
        "PRJ-0001",
    ]);
    let exp = v.path(&out);
    let eid = v
        .read(&exp)
        .lines()
        .find_map(|l| l.strip_prefix("id: ").map(str::to_string))
        .unwrap();
    // the template's hint alone is not a conclusion
    let concluded = v
        .read(&exp)
        .replace("status: planned", "status: concluded")
        .replace("outcome: null", "outcome: positive")
        .replace("tags: []", "tags: [folding]");
    fs::write(
        &exp,
        concluded.replace("\ntags:", "\nreview: pending\ntags:"),
    )
    .unwrap();
    assert!(v
        .run(&["validate"])
        .stdout
        .contains("concluded with no Conclusion written"));
    // an agent's conclusion under review: pending
    let text = v.read(&exp);
    let hint = text
        .lines()
        .skip_while(|l| *l != "## Conclusion")
        .nth(1)
        .unwrap()
        .to_string();
    fs::write(&exp, text.replace(&hint, "It folds, in all three runs.")).unwrap();
    let out = v.run(&["validate"]);
    assert!(!out.stdout.contains("Conclusion"), "{}", out.stdout);
    let out = v.run(&["tree", "PRJ-0001"]);
    assert!(
        out.stdout.contains("concluded/positive (draft)"),
        "{}",
        out.stdout
    );
    let site = v.root.join("site");
    assert_eq!(v.run(&["site", "--out", site.to_str().unwrap()]).code, 0);
    let project = v.read(&site.join("PRJ-0001.html"));
    assert!(
        project.contains("<circle class=\"positive draft\"")
            && project.contains("(concluded, positive; draft conclusion, awaiting approval)")
            && project.contains("svg circle.draft{")
            && project.contains(">draft</span>"),
        "{project}"
    );
    // approved by a human, it is a conclusion like any other
    assert_eq!(v.run(&["approve", &eid]).code, 0);
    assert!(v
        .run(&["tree", "PRJ-0001"])
        .stdout
        .contains("concluded/positive  "));
    assert_eq!(v.run(&["site", "--out", site.to_str().unwrap()]).code, 0);
    let project = v.read(&site.join("PRJ-0001.html"));
    assert!(
        project.contains("<circle class=\"positive\"") && !project.contains(">draft</span>"),
        "{project}"
    );
}

#[test]
fn crlf_pages_from_a_windows_checkout_are_read_and_written_as_lf() {
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    assert_eq!(lab.run(&["new", "project", "Toy"]).code, 0);
    let out = lab.run(&["new", "experiment", "Q", "--project", "PRJ-0001"]);
    let exp = lab.path(&out);
    assert_eq!(lab.run(&["log", "a line"]).code, 0);
    // what git's core.autocrlf checks out on Windows
    let crlf = |p: &Path| fs::write(p, lab.read(p).replace('\n', "\r\n")).unwrap();
    let mut pages = vec![exp.clone()];
    for dir in ["notes/projects", "notes/log"] {
        let mut stack = vec![root.join(dir)];
        while let Some(d) = stack.pop() {
            for e in fs::read_dir(&d).unwrap() {
                let p = e.unwrap().path();
                if p.is_dir() {
                    stack.push(p);
                } else if p.extension().is_some_and(|x| x == "md") {
                    pages.push(p);
                }
            }
        }
    }
    for p in &pages {
        crlf(p);
    }
    let out = lab.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    // a template override with CRLF still makes an LF page
    fs::create_dir_all(root.join(".yajna/templates")).unwrap();
    let template = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../templates/experiment.md"),
    )
    .unwrap();
    fs::write(
        root.join(".yajna/templates/experiment.md"),
        template.replace('\n', "\r\n"),
    )
    .unwrap();
    let out = lab.run(&["new", "experiment", "Q2", "--project", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!lab.read(&lab.path(&out)).contains('\r'));
    let out = lab.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
}

#[test]
fn review_rounds_and_fixes_leave_out_work_in_between() {
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    fs::create_dir_all(root.join("code")).unwrap();
    fs::write(root.join("code/x.py"), "a = 1\n").unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    let commit = |msg: &str| {
        git(&root, &["add", "notes", "code", "yajna.toml"]);
        git(&root, &["commit", "-q", "-m", msg]);
        git(&root, &["rev-parse", "HEAD"]).trim().to_string()
    };
    let c1 = commit("one");
    fs::write(root.join("code/x.py"), "a = 2\n").unwrap();
    let c2 = commit("feature A");
    let out = lab.run(&["review", "open", &format!("{c1}..{c2}")]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let rev_path = lab.path(&out);
    let rid = rev_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    assert_eq!(
        lab.run(&["review", "comment", &rid, "--at", "code/x.py:1", "why 2?"])
            .code,
        0
    );
    // another feature lands, then the fix, then more of the other feature
    fs::write(root.join("code/y.py"), "big\n").unwrap();
    commit("feature B");
    fs::write(root.join("code/x.py"), "a = 3\n").unwrap();
    let f1 = commit("fix: a is 3");
    let out = lab.run(&[
        "review",
        "address",
        &rid,
        "T1",
        "--commit",
        &f1,
        "--author",
        "agent:claude",
        "a is 3",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    fs::write(root.join("code/y.py"), "bigger\n").unwrap();
    let c4 = commit("feature B, more");

    // the fix on its own, without B or the review page it carried
    let out = lab.run(&["review", "show", &rid, "--fixes"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout
            .contains(&format!("# {} fix: a is 3 (addresses T1)", &f1[..7]))
            && out.stdout.contains("+a = 3")
            && !out.stdout.contains("big")
            && !out.stdout.contains("reviews/"),
        "{}",
        out.stdout
    );
    // a comment on the fix is anchored to it
    let out = lab.run(&[
        "review",
        "comment",
        &rid,
        "--at",
        "code/x.py:1",
        "--commit",
        &f1,
        "why not 4?",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        lab.read(&rev_path).contains(&format!(
            "### T2 (open) code/x.py:1 @ {}\n```py\na = 3\n",
            &f1[..7]
        )),
        "{}",
        lab.read(&rev_path)
    );
    assert_eq!(
        lab.run(&["review", "comment", &rid, "--commit", &f1, "x"])
            .code,
        2,
        "--commit needs --at"
    );

    // rounds: each update keeps the head it moved from
    let out = lab.run(&["review", "show", &rid, "--round"]);
    assert!(out.stderr.contains("has had one round"), "{}", out.stderr);
    assert_eq!(lab.run(&["review", "update", &rid, "--to", &f1]).code, 0);
    assert!(lab
        .read(&rev_path)
        .contains(&format!("head: {f1}\nrounds: [{c2}]\n")));
    assert_eq!(lab.run(&["review", "update", &rid, "--to", "HEAD"]).code, 0);
    assert!(lab
        .read(&rev_path)
        .contains(&format!("head: {c4}\nrounds: [{c2}, {f1}]\n")));
    let out = lab.run(&["review", "show", &rid, "--round"]);
    assert!(
        out.stdout.contains("# since round 2")
            && out.stdout.contains("+bigger")
            && !out.stdout.contains("a = 3"),
        "{}",
        out.stdout
    );
    let out = lab.run(&["review", "show", &rid]);
    assert!(
        out.stdout
            .contains(&format!("round 3, after heads {}, {}", &c2[..7], &f1[..7])),
        "{}",
        out.stdout
    );
}

#[test]
fn review_about_signs_its_pages_and_a_range_moves_on() {
    let lab = vault();
    let today = today();
    let root = lab.root.canonicalize().unwrap();
    assert_eq!(lab.run(&["new", "project", "Toy"]).code, 0);
    let out = lab.run(&["new", "experiment", "Q", "--project", "PRJ-0001"]);
    let exp_path = lab.path(&out);
    let exp = exp_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    fs::write(
        &exp_path,
        lab.read(&exp_path)
            .replacen("\n---\n", "\nreview: pending\n---\n", 1),
    )
    .unwrap();
    let out = lab.run(&["new", "run", "--experiment", &exp]);
    let run = lab.path(&out).file_stem().unwrap().to_string_lossy()[..19].to_string();
    fs::create_dir_all(root.join("code")).unwrap();
    fs::write(root.join("code/x.py"), "a = 1\n").unwrap();
    git(&root, &["init", "-q", "-b", "main"]);
    let commit = |msg: &str| {
        git(&root, &["add", "notes", "code", "yajna.toml"]);
        git(&root, &["commit", "-q", "-m", msg]);
        git(&root, &["rev-parse", "HEAD"]).trim().to_string()
    };
    let c1 = commit("one");
    fs::write(root.join("code/x.py"), "a = 2\n").unwrap();
    let c2 = commit("two");

    let range = format!("{c1}..{c2}");
    let out = lab.run(&["review", "open", &range, "--about", "EXP-20991231-zzzzzz"]);
    assert_eq!(out.code, 1, "an unknown page");
    let out = lab.run(&[
        "review",
        "open",
        &range,
        "--about",
        &exp,
        "--title",
        "The feature",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let rev_path = lab.path(&out);
    let rid = rev_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    assert!(lab.read(&rev_path).contains(&format!("about: [{exp}]")));
    let out = lab.run(&["review", "about", &rid, &run, &exp]);
    assert!(
        out.stdout.contains(&format!("is about {exp}, {run}")),
        "{}",
        out.stdout
    );
    let out = lab.run(&["review", "list", "--target", &run]);
    assert!(out.stdout.contains(&rid), "{}", out.stdout);

    // a past range moves on to the commits that answer it, never back
    fs::write(root.join("code/x.py"), "a = 3\n").unwrap();
    let c3 = commit("three");
    let out = lab.run(&["review", "update", &rid, "--to", &c1]);
    assert!(out.stderr.contains("does not come after"), "{}", out.stderr);
    let out = lab.run(&["review", "update", &rid, "--to", "HEAD"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = lab.read(&rev_path);
    assert!(
        page.contains(&format!("head: {c3}\n")) && page.contains(&format!("ref: {c1}..{c3}\n")),
        "{page}"
    );
    let out = lab.run(&["review", "update", &rid]);
    assert!(out.stdout.contains("already"), "{}", out.stdout);

    // approving signs what it is about, in the review
    let out = lab.run(&["review", "approve", &rid]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout
            .contains(&format!("{exp}: review: approved in {rid}")),
        "{}",
        out.stdout
    );
    assert!(lab.read(&exp_path).contains(&format!(
        "review: approved\napproval: {{by: tester, on: {today}, in: {rid}}}\n"
    )));
    fill_experiments(&root);
    let out = lab.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    // an approval naming a review that does not cover the page
    fs::write(
        &rev_path,
        lab.read(&rev_path)
            .replace(&format!("about: [{exp}, {run}]"), "about: []"),
    )
    .unwrap();
    let out = lab.run(&["validate"]);
    assert!(
        out.stdout.contains(&format!(
            "approved in {rid}, which neither reviews nor is about {exp}"
        )),
        "{}",
        out.stdout
    );
}

#[test]
fn validate_against_keeps_shared_pages_on_main_and_a_branch_on_one_project() {
    let v = git_lab();
    assert_eq!(v.run(&["new", "protocol", "Prep"]).code, 0);
    assert_eq!(v.run(&["new", "project", "Two"]).code, 0);
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "shared"]);
    git(&v.root, &["checkout", "-q", "-b", "toy/x"]);
    let pro = v.root.join("notes/protocols/PRO-0001-prep.md");
    fs::write(&pro, v.read(&pro) + "\nA change.\n").unwrap();
    let out = v.run(&["validate", "--against", "main"]);
    assert!(
        out.code == 1
            && out
                .stdout
                .contains("PRO-0001 is a shared entity edited on this branch; edit it on main"),
        "{}{}",
        out.stdout,
        out.stderr
    );
    git(&v.root, &["checkout", "--", "notes"]);
    for p in ["PRJ-0001-toy", "PRJ-0002-two"] {
        let page = v.root.join(format!("notes/projects/{p}/README.md"));
        fs::write(&page, v.read(&page) + "\nMore.\n").unwrap();
    }
    let out = v.run(&["validate", "--against", "main"]);
    assert!(
        out.stdout
            .contains("this branch changes 2 projects (PRJ-0001, PRJ-0002)"),
        "{}",
        out.stdout
    );
}

/// Today in UTC, the timezone of the scratch notebooks.
fn today() -> String {
    let out = Command::new("date")
        .args(["-u", "+%Y-%m-%d"])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

#[test]
fn runs_record_commit_host_env_and_outputs_and_their_commit_resolves() {
    let v = git_lab();
    fill_experiments(&v.root);
    let data = empty();
    fs::create_dir_all(data.root.join("maps")).unwrap();
    fs::write(data.root.join("maps/a.png"), "pixels").unwrap();
    let dir = v.root.join("notes/projects/PRJ-0001-toy");
    fs::write(dir.join("manifest.tsv"), "a\t1\n").unwrap();
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "filled"]);
    let head = git(&v.root, &["rev-parse", "HEAD"]).trim().to_string();
    let data_root = data.root.to_str().unwrap();
    let env = [("VPI_DATA", data_root), ("API_TOKEN", "x")];

    // result writes the full commit and this host, and env and outputs when asked
    let out = v.run_with(
        &[
            "result",
            "--experiment",
            "EXP-20261021-000001",
            "--env",
            "VPI_DATA",
            "--outputs",
            dir.join("manifest.tsv").to_str().unwrap(),
            data.root.join("maps/a.png").to_str().unwrap(),
        ],
        Some("===RESULT=== {\"loss\": 0.1}\n"),
        &env,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = v.read(&v.path(&out));
    assert!(page.contains(&format!("commit: {head}\n")), "{page}");
    assert!(page.contains("\nhost: "), "{page}");
    assert!(
        page.contains(&format!("env:\n  VPI_DATA: {data_root}\n")),
        "{page}"
    );
    assert!(
        page.contains(
            "outputs:\n  - path: notes/projects/PRJ-0001-toy/manifest.tsv\n    sha256: \
             9493985885f1acd67f91eb1c725fe4c30a6d46aff62b1e80d42dfb490bb84d4d\n"
        ),
        "{page}"
    );
    assert!(
        page.contains(
            "  - path: $VPI_DATA/maps/a.png\n    sha256: \
             6ec9c2b0eb14010746c8bce8939303b382344b296206612eb8a907a37b2b2f37\n"
        ),
        "{page}"
    );
    // credentials and files outside the repo and every root are refused
    let refused = v.run_with(
        &[
            "result",
            "--experiment",
            "EXP-20261021-000001",
            "--env",
            "API_TOKEN",
        ],
        Some("===RESULT=== {\"loss\": 0.1}\n"),
        &env,
    );
    assert_eq!(refused.code, 1);
    assert!(
        refused.stderr.contains("looks like a credential"),
        "{}",
        refused.stderr
    );
    let refused = v.run_with(
        &[
            "result",
            "--experiment",
            "EXP-20261021-000001",
            "--outputs",
            data.root.join("maps/a.png").to_str().unwrap(),
        ],
        Some("===RESULT=== {\"loss\": 0.1}\n"),
        &env,
    );
    assert_eq!(refused.code, 1);
    assert!(
        refused.stderr.contains("under no variable"),
        "{}",
        refused.stderr
    );
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);

    // run record fills a run made by new run; a short commit is written in full
    let out = v.run(&[
        "new",
        "run",
        "--experiment",
        "EXP-20261021-000001",
        "--kind",
        "compute",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let run = v.path(&out);
    let id = run.file_stem().unwrap().to_str().unwrap().to_string();
    let out = v.run_with(
        &[
            "run",
            "record",
            &id,
            "--commit",
            &head[..7],
            "--env",
            "VPI_DATA",
            "--outputs",
            dir.join("manifest.tsv").to_str().unwrap(),
        ],
        None,
        &env,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = v.read(&run);
    assert!(page.contains(&format!("commit: {head}\n")), "{page}");
    assert!(page.contains("\nhost: "), "{page}");
    assert!(
        page.contains("  - path: notes/projects/PRJ-0001-toy/manifest.tsv\n"),
        "{page}"
    );
    // recorded again, the blocks are replaced, not repeated
    let out = v.run_with(
        &[
            "run",
            "record",
            &id,
            "--outputs",
            data.root.join("maps/a.png").to_str().unwrap(),
            "--env",
            "VPI_DATA",
        ],
        None,
        &env,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = v.read(&run);
    assert_eq!(page.matches("outputs:").count(), 1, "{page}");
    assert_eq!(page.matches("env:").count(), 1, "{page}");
    assert!(!page.contains("manifest.tsv"), "{page}");
    assert!(page.contains("  - path: $VPI_DATA/maps/a.png\n"), "{page}");
    assert_eq!(
        v.run(&["validate"]).code,
        0,
        "{}",
        v.run(&["validate"]).stdout
    );

    // a commit that is not in the repository fails, unless the clone is shallow
    let set_commit = |c: &str| {
        let text = v.read(&run);
        let line = text
            .lines()
            .find(|l| l.starts_with("commit:"))
            .unwrap()
            .to_string();
        fs::write(&run, text.replace(&line, &format!("commit: {c}"))).unwrap();
    };
    set_commit("d071239");
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout.contains("commit d071239: not a commit here"),
        "{}",
        out.stdout
    );
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "runs"]);
    let shallow = empty();
    let url = format!("file://{}", v.root.display());
    let clone = shallow.root.join("c");
    git(
        &shallow.root,
        &["clone", "-q", "--depth", "1", &url, clone.to_str().unwrap()],
    );
    let out = Command::new(env!("CARGO_BIN_EXE_yajna"))
        .args(["--root", clone.to_str().unwrap(), "validate"])
        .env("YAJNA_CACHE", shallow.root.join(".cache"))
        .env("XDG_STATE_HOME", shallow.root.join(".cache/state"))
        .env("YAJNA_REMEMBER_TEMP", "1")
        .env("XDG_CONFIG_HOME", shallow.root.join(".cache/config"))
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );

    // `unknown` needs the reason under Notes
    let out = v.run(&["run", "record", &id, "--commit", "unknown"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout
            .contains("commit: unknown needs the reason under Notes"),
        "{}",
        out.stdout
    );
    let text = v.read(&run);
    fs::write(
        &run,
        text.replacen("## Notes\n", "## Notes\nRan from an uncommitted tree.\n", 1),
    )
    .unwrap();
    assert_eq!(v.run(&["validate"]).code, 0);

    // a credential written into env by hand fails validation
    let text = v.read(&run);
    fs::write(&run, text.replace("env:\n", "env:\n  API_TOKEN: x\n")).unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout
            .contains("env API_TOKEN: looks like a credential"),
        "{}",
        out.stdout
    );
}

#[test]
fn graduate_maps_the_commits_runs_name_to_the_split_ones() {
    let lab = lab_with_project();
    for _ in 0..3 {
        let out = lab.run(&[
            "new",
            "run",
            "--experiment",
            "EXP-20261021-000001",
            "--kind",
            "compute",
        ]);
        assert_eq!(out.code, 0, "{}", out.stderr);
    }
    let run = |n: u32| {
        lab.root.join(format!(
            "notes/projects/PRJ-0002-toy-model/runs/RUN-20261021-00000{n}.md"
        ))
    };
    // c0 has no code; c1 and c2 change it; c3 changes only the notebook
    git(&lab.root, &["init", "-q", "-b", "main"]);
    git(&lab.root, &["add", "yajna.toml"]);
    git(&lab.root, &["commit", "-q", "-m", "c0"]);
    let c0 = git(&lab.root, &["rev-parse", "HEAD"]).trim().to_string();
    git(&lab.root, &["add", "-A"]);
    git(&lab.root, &["commit", "-q", "-m", "c1"]);
    let c1 = git(&lab.root, &["rev-parse", "HEAD"]).trim().to_string();
    let readme = lab.root.join("code/toy-model/README.md");
    fs::write(&readme, lab.read(&readme) + "\nMore.\n").unwrap();
    git(&lab.root, &["commit", "-q", "-am", "c2"]);
    let c2 = git(&lab.root, &["rev-parse", "HEAD"]).trim().to_string();
    fs::write(lab.root.join("notes/tasks.md"), "# Tasks\n").unwrap();
    git(&lab.root, &["commit", "-q", "-am", "c3"]);
    let c3 = git(&lab.root, &["rev-parse", "HEAD"]).trim().to_string();
    let set = |p: &Path, c: &str| {
        let text = lab.read(p);
        fs::write(
            p,
            text.replacen("\ncreated:", &format!("\ncommit: '{c}'\ncreated:"), 1),
        )
        .unwrap();
    };
    set(&run(2), &c1[..7]);
    set(&run(3), &c3[..7]);
    set(&run(4), &c0[..7]);
    let prj = lab.root.join("notes/projects/PRJ-0002-toy-model/README.md");
    fs::write(
        &prj,
        lab.read(&prj) + &format!("\n- [ ] Phase 2 (since {})\n", &c2[..7]),
    )
    .unwrap();
    // a phase that claims c1 and c2 (ADR-0047), started at c1
    let out = lab.run(&["new", "phase", "Phase 3", "--project", "PRJ-0002"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let phs_name = lab
        .path(&out)
        .file_name()
        .unwrap()
        .to_string_lossy()
        .to_string();
    let phs = lab.path(&out);
    let text = lab
        .read(&phs)
        .replace("since: null ", &format!("since: {c1} "))
        .replace("commits: [] ", &format!("commits: [{c1}, {c2}] "));
    fs::write(&phs, text).unwrap();
    git(&lab.root, &["add", "-A"]);
    git(&lab.root, &["commit", "-q", "-am", "runs"]);

    let into = empty();
    git(&into.root, &["init", "-q", "-b", "main"]);
    let out = lab.run(&[
        "graduate",
        "PRJ-0002",
        "--to",
        "github:leoank/toy",
        "--into",
        into.root.to_str().unwrap(),
    ]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    // the split commits, newest first: c2's code and c1's
    let split: Vec<String> = git(&into.root, &["rev-list", "HEAD"])
        .lines()
        .map(str::to_string)
        .collect();
    assert_eq!(split.len(), 2);
    // the phase's since and the commits it claims are the split ones
    let moved = into.read(&into.root.join("notes/phases").join(&phs_name));
    assert!(
        moved.contains(&format!("since: {} ", split[1]))
            && moved.contains(&format!("commits: [{}, {}] ", split[1], split[0])),
        "{moved}"
    );
    let page = |n: u32| {
        into.read(
            &into
                .root
                .join(format!("notes/runs/RUN-20261021-00000{n}.md")),
        )
    };
    assert!(
        page(2).contains(&format!(
            "commit: {}\norigin_commit: yajna@{c1}\n",
            split[1]
        )),
        "{}\n{}",
        page(2),
        out.stdout
    );
    // a commit that changed no code maps to the latest split commit with its code
    assert!(
        page(3).contains(&format!(
            "commit: {}\norigin_commit: yajna@{c3}\n",
            split[0]
        )),
        "{}",
        page(3)
    );
    // one from before the code existed keeps its value, the lab's as origin_commit, and is reported
    assert!(
        page(4).contains(&format!(
            "commit: '{}'\norigin_commit: yajna@{c0}\n",
            &c0[..7]
        )),
        "{}",
        page(4)
    );
    assert!(
        out.stdout
            .contains("no split commit has the code of: RUN-20261021-000004"),
        "{}",
        out.stdout
    );
    let readme = into.read(&into.root.join("notes/README.md"));
    assert!(
        readme.contains(&format!("(since {})", split[0])),
        "{readme}"
    );

    // --commits-only maps what a graduated repo still names, and changes nothing twice
    let p2 = into.root.join("notes/runs/RUN-20261021-000002.md");
    fs::write(&p2, page(2).replace(&split[1], &format!("'{}'", &c1[..7]))).unwrap();
    let only = [
        "graduate",
        "PRJ-0002",
        "--commits-only",
        "--into",
        into.root.to_str().unwrap(),
    ];
    let out = lab.run(&only);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("commits: 1 mapped"), "{}", out.stdout);
    assert_eq!(page(2).matches("origin_commit:").count(), 1, "{}", page(2));
    assert!(
        page(2).contains(&format!("commit: {}\n", split[1])),
        "{}",
        page(2)
    );
    let out = lab.run(&only);
    assert!(out.stdout.contains("commits: 0 mapped"), "{}", out.stdout);
}

/// A directory of stand-ins for tools a test cannot run for real, put first on PATH.
fn fake_bin(tools: &[(&str, &str)]) -> (Vault, String) {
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

fn set_field(page: &Path, key: &str, value: &str) {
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

fn executable(path: &Path, body: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, body).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
    }
}

#[cfg(unix)]
#[test]
fn run_shell_opens_the_commit_with_the_run_directory_from_now() {
    let v = git_lab();
    fill_experiments(&v.root);
    let prj = v.root.join("notes/projects/PRJ-0001-toy");
    fs::write(prj.join("data.txt"), "v1\n").unwrap();
    fs::write(v.root.join("flake.nix"), "{ }\n").unwrap();
    let out = v.run(&[
        "new",
        "run",
        "--experiment",
        "EXP-20261021-000001",
        "--kind",
        "compute",
    ]);
    let id = v
        .path(&out)
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "c1"]);
    let c1 = git(&v.root, &["rev-parse", "HEAD"]).trim().to_string();
    // the code moves on, the script is written after, and the project is renamed
    fs::write(prj.join("data.txt"), "v2\n").unwrap();
    executable(
        &prj.join(format!("runs/{id}/run.sh")),
        "#!/bin/sh\necho \"data $(cat notes/projects/PRJ-0001-toy/data.txt)\"\necho \"dir $YAJNA_RUN_DIR\"\n",
    );
    git(&v.root, &["add", "-A"]);
    git(
        &v.root,
        &[
            "mv",
            "notes/projects/PRJ-0001-toy",
            "notes/projects/PRJ-0001-toy-model",
        ],
    );
    let page = v
        .root
        .join(format!("notes/projects/PRJ-0001-toy-model/runs/{id}.md"));
    set_field(&page, "commit", &c1);
    set_field(
        &page,
        "script",
        &format!("notes/projects/PRJ-0001-toy-model/runs/{id}/run.sh"),
    );
    let text = v.read(&page);
    fs::write(
        &page,
        text.replacen("\ncreated:", "\nenv:\n  DATA: /nowhere/data\ncreated:", 1),
    )
    .unwrap();
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "later"]);

    let cache = empty();
    let (_bin, path) = fake_bin(&[(
        "nix",
        "echo \"fake nix develop $2\" >&2\nshift 3\nexec \"$@\"",
    )]);
    let env = [
        ("PATH", path.as_str()),
        ("YAJNA_CACHE", cache.root.to_str().unwrap()),
    ];
    let shell = |extra: &[&str]| {
        let mut args = vec!["run", "shell", id.as_str()];
        args.extend_from_slice(extra);
        v.run_with(&args, None, &env)
    };
    let out = shell(&[
        "-c",
        "$YAJNA_RUN_DIR/run.sh; echo \"commit $YAJNA_RUN_COMMIT\"; echo \"env $DATA\"",
    ]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("data v1\n"),
        "the code at the commit: {}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains(&format!("PRJ-0001-toy-model/runs/{id}\n")),
        "the run's directory at its current path: {}",
        out.stdout
    );
    assert!(
        out.stdout.contains(&format!("commit {c1}\n")),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("env /nowhere/data\n"), "{}", out.stdout);
    for said in [
        "is not at",
        "did not exist at",
        "fake nix develop",
        "env DATA=/nowhere/data: no such path here",
    ] {
        assert!(out.stderr.contains(said), "{said}: {}", out.stderr);
    }

    // a shell, not a command, starts in the run's directory
    let mut with_sh = env.to_vec();
    with_sh.push(("SHELL", "/bin/sh"));
    let out = v.run_with(&["run", "shell", &id], Some("pwd\n"), &with_sh);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .trim_end()
            .ends_with(&format!("PRJ-0001-toy-model/runs/{id}")),
        "{}",
        out.stdout
    );

    // --working-tree takes an uncommitted fix to the script; without it, HEAD's
    let script = v.root.join(format!(
        "notes/projects/PRJ-0001-toy-model/runs/{id}/run.sh"
    ));
    executable(&script, "#!/bin/sh\necho fixed\n");
    let out = shell(&["--working-tree", "-c", "$YAJNA_RUN_DIR/run.sh"]);
    assert!(out.stdout.contains("fixed"), "{}{}", out.stdout, out.stderr);
    let out = shell(&["-c", "$YAJNA_RUN_DIR/run.sh"]);
    assert!(
        out.stdout.contains("data v1"),
        "{}{}",
        out.stdout,
        out.stderr
    );

    // clean keeps a worktree with changes outside the run's directory unless --force
    let wt = fs::read_dir(cache.root.join("runs"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path()
        .join(&id);
    fs::write(wt.join("stray.txt"), "x").unwrap();
    let out = v.run_with(&["run", "clean"], None, &env);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stderr.contains("stray.txt"), "{}", out.stderr);
    assert!(wt.is_dir());
    let out = v.run_with(&["run", "clean", &id, "--force"], None, &env);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!wt.exists());
    // a run without a commit has nothing to open
    let out = v.run(&["new", "run", "--experiment", "EXP-20261021-000001"]);
    let other = v
        .path(&out)
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let out = v.run_with(&["run", "shell", &other, "-c", "true"], None, &env);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("records no commit"), "{}", out.stderr);
}

/// A lab whose run RUN-20261021-000001 wrote `out.txt` beside its script from `SEED` and
/// printed a loss, recorded with its env, output and results.tsv row, all committed.
fn reproducible_lab() -> (Vault, String, PathBuf) {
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

#[cfg(unix)]
#[test]
fn run_reproduce_compares_outputs_and_metrics_and_records_a_verdict() {
    let (v, id, tsv) = reproducible_lab();
    let cache = empty();
    let env = [("YAJNA_CACHE", cache.root.to_str().unwrap())];
    let out = v.run_with(&["run", "reproduce", &id], None, &env);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains(": reproduced"), "{}", out.stdout);
    let page = v.path(&out);
    let text = v.read(&page);
    let new = page.file_stem().unwrap().to_str().unwrap().to_string();
    for want in [
        format!("reproduces: {id}\n"),
        "verdict: reproduced\n".to_string(),
        "env:\n  SEED: '1'\n".to_string(),
        format!("  - path: notes/projects/PRJ-0001-toy/runs/{new}/out.txt\n"),
        format!("## Reproduction\nReproduces [[{id}]] at "),
    ] {
        assert!(text.contains(&want), "{want}: {text}");
    }
    assert!(page.with_extension("").join("stdout.log").is_file());
    let rows = v.read(&tsv);
    assert!(rows.contains(&format!("{new}\t")), "{rows}");
    // its line says what it reproduces (ADR-0056)
    assert!(
        text.contains(&format!("reproduces {id}: reproduced")) && text.contains("found: "),
        "{text}"
    );
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);

    // a metric off by a little differs exactly, and agrees within a tolerance
    fs::write(
        &tsv,
        v.read(&tsv).replacen("\t0.5\r\n", "\t0.5000001\r\n", 1),
    )
    .unwrap();
    let out = v.run_with(&["run", "reproduce", &id], None, &env);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout
            .contains(": differs\n  loss: recorded 0.5000001, now 0.5"),
        "{}",
        out.stdout
    );
    let out = v.run_with(
        &["run", "reproduce", &id, "--tolerance", "0.001"],
        None,
        &env,
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    // another seed writes another file
    let orig = v
        .root
        .join(format!("notes/projects/PRJ-0001-toy/runs/{id}.md"));
    fs::write(&orig, v.read(&orig).replace("SEED: '1'", "SEED: '2'")).unwrap();
    let out = v.run_with(
        &["run", "reproduce", &id, "--tolerance", "0.001"],
        None,
        &env,
    );
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(out.stdout.contains("out.txt`: recorded"), "{}", out.stdout);

    // a run that recorded nothing to compare is not run again
    let out = v.run(&[
        "new",
        "run",
        "--experiment",
        "EXP-20261021-000001",
        "--kind",
        "compute",
    ]);
    let bare = v.path(&out);
    let head = git(&v.root, &["rev-parse", "HEAD"]).trim().to_string();
    set_field(&bare, "commit", &head);
    set_field(
        &bare,
        "script",
        &format!("notes/projects/PRJ-0001-toy/runs/{id}/run.sh"),
    );
    let bare_id = bare.file_stem().unwrap().to_str().unwrap().to_string();
    let runs_before = fs::read_dir(bare.parent().unwrap()).unwrap().count();
    let out = v.run_with(&["run", "reproduce", &bare_id], None, &env);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr
            .contains("records no outputs and has no row in results.tsv"),
        "{}",
        out.stderr
    );
    assert_eq!(
        fs::read_dir(bare.parent().unwrap()).unwrap().count(),
        runs_before,
        "no run was made"
    );

    // outputs outside the repo are not written over unless their root is redirected
    let text = v.read(&orig).replace(
        "outputs:\n",
        &format!(
            "outputs:\n  - path: $DATA/maps/a.png\n    sha256: {}\n",
            "0".repeat(64)
        ),
    );
    fs::write(&orig, text).unwrap();
    let out = v.run_with(&["run", "reproduce", &id], None, &env);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("--out-root"), "{}", out.stderr);
    let scratch = empty();
    let out = v.run_with(
        &[
            "run",
            "reproduce",
            &id,
            "--out-root",
            &format!("DATA={}", scratch.root.display()),
        ],
        None,
        &env,
    );
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stdout
            .contains("$DATA/maps/a.png`: recorded 000000000000, now missing"),
        "{}",
        out.stdout
    );
}

#[cfg(unix)]
#[test]
fn run_diff_shows_what_differs_between_two_runs() {
    let v = git_lab();
    fill_experiments(&v.root);
    let result = |seed: &str, loss: &str| {
        let out = v.run_with(
            &[
                "result",
                "--experiment",
                "EXP-20261021-000001",
                "--env",
                "SEED",
            ],
            Some(&format!("===RESULT=== {{\"loss\": {loss}}}\n")),
            &[("SEED", seed)],
        );
        assert_eq!(out.code, 0, "{}", out.stderr);
        v.path(&out)
            .file_stem()
            .unwrap()
            .to_str()
            .unwrap()
            .to_string()
    };
    let a = result("1", "0.1");
    fs::write(
        v.root.join("notes/projects/PRJ-0001-toy/model.txt"),
        "two layers\n",
    )
    .unwrap();
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "model"]);
    let b = result("2", "0.2");
    let out = v.run(&["run", "diff", &a, &b]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    for want in [
        "metric loss",
        "0.1",
        "0.2 *",
        "env SEED",
        "model.txt",
        "code, ",
    ] {
        assert!(out.stdout.contains(want), "{want}: {}", out.stdout);
    }
}

#[cfg(unix)]
#[test]
fn on_a_host_the_laptop_drives_a_checkout_there_over_ssh() {
    let (v, id, _) = reproducible_lab();
    // "oppy": a clone of the notebook in another home, reached through an ssh that runs the
    // command here; yajna is not on its PATH
    let home = empty();
    let calls = home.root.join("ssh.log");
    let nix_calls = home.root.join("nix.log");
    git(
        &home.root,
        &["clone", "-q", v.root.to_str().unwrap(), "my lab"],
    );
    let (_bin, path) = fake_bin(&[
        (
            "ssh",
            &format!(
                "echo \"$*\" >> '{}'\n\
                 while [ $# -gt 0 ]; do case \"$1\" in -t|-T|-A) shift;; -o|-J|-p) shift 2;; *) break;; esac; done\n\
                 shift\nexec sh -c \"$*\"",
                calls.display()
            ),
        ),
        (
            "nix",
            &format!(
                "echo \"nix $*\" >> '{}'\n\
                 if [ \"$3\" = -c ]; then shift 3; exec \"$@\"; else exec \"${{SHELL:-sh}}\"; fi",
                nix_calls.display()
            ),
        ),
    ]);
    let cache = empty();
    let env = [
        ("PATH", path.as_str()),
        ("HOME", home.root.to_str().unwrap()),
        ("YAJNA_CACHE", cache.root.to_str().unwrap()),
        ("SHELL", "/bin/sh"),
    ];
    // the run's commit is newer than that checkout: --on fetches it; it has a flake
    fs::write(v.root.join("notes/projects/PRJ-0001-toy/extra.txt"), "x\n").unwrap();
    fs::write(v.root.join("flake.nix"), "{ }\n").unwrap();
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "after the clone"]);
    let head = git(&v.root, &["rev-parse", "HEAD"]).trim().to_string();
    let page = v
        .root
        .join(format!("notes/projects/PRJ-0001-toy/runs/{id}.md"));
    set_field(&page, "commit", &head);

    let shell = |extra: &[&str]| {
        let mut args = vec![
            "run",
            "shell",
            id.as_str(),
            "-c",
            "echo \"at $YAJNA_RUN_COMMIT\"; pwd; ls \"$YAJNA_RUN_DIR\"",
        ];
        args.extend_from_slice(extra);
        v.run_with(&args, None, &env)
    };
    let out = shell(&["--on", "oppy"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr
            .contains("oppy has no checkout in .yajna/hosts.toml"),
        "{}",
        out.stderr
    );
    fs::create_dir_all(v.root.join(".yajna")).unwrap();
    fs::write(
        v.root.join(".yajna/hosts.toml"),
        "[oppy]\nroot = \"~/my lab\"\nssh = \"-o BatchMode=yes\"\n",
    )
    .unwrap();
    let out = shell(&["--on", "oppy", "--ssh", "-J bastion -A"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains(&format!("at {head}\n")),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("/.cache/yajna/runs/"), "{}", out.stdout);
    assert!(
        out.stdout.contains("run.sh\n"),
        "the run's directory went over: {}",
        out.stdout
    );
    assert!(
        out.stderr.contains("on oppy, in the checkout at ~/my lab"),
        "{}",
        out.stderr
    );
    // the file's ssh options, then --ssh, on every ssh
    let ssh_log = v.read(&calls);
    assert!(
        ssh_log.contains("-o BatchMode=yes -J bastion -A -T oppy "),
        "{ssh_log}"
    );
    assert!(
        !ssh_log
            .lines()
            .any(|l| l.starts_with("-T ") || l.starts_with("-t ")),
        "an ssh without the options: {ssh_log}"
    );
    assert!(ssh_log.contains(" -T oppy "), "{ssh_log}");
    // a shell starts in the run's directory, in nix's interactive bash: no -c
    let out = v.run_with(
        &["run", "shell", &id, "--on", "oppy", "--ssh", "-A"],
        Some("pwd\n"),
        &env,
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .trim_end()
            .ends_with(&format!("PRJ-0001-toy/runs/{id}")),
        "{}",
        out.stdout
    );
    let nix_log = v.read(&nix_calls);
    let last = nix_log.lines().last().unwrap();
    assert!(
        last.starts_with("nix develop ") && !last.contains(" -c"),
        "{nix_log}"
    );
    let ssh_log = v.read(&calls);
    assert!(
        ssh_log.lines().last().unwrap().contains(" -t oppy "),
        "{ssh_log}"
    );

    // alone, --on is the run's host; the new run's page and outputs land here
    set_field(&page, "host", "oppy");
    let out = v.run_with(&["run", "reproduce", &id, "--on"], None, &env);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains(": reproduced"), "{}", out.stdout);
    let new = v.path(&out);
    assert!(new.starts_with(&v.root), "{}", new.display());
    let text = v.read(&new);
    assert!(
        text.contains("\nhost: oppy\n") && text.contains("verdict: reproduced\n"),
        "{text}"
    );
    assert!(new.with_extension("").join("out.txt").is_file());
    assert!(new.with_extension("").join("stdout.log").is_file());

    // and its worktrees there are removed from here
    let out = v.run_with(&["run", "clean", "--on", "oppy"], None, &env);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains(&format!("{id} on oppy")),
        "{}",
        out.stdout
    );
    let left: Vec<_> = fs::read_dir(home.root.join(".cache/yajna/runs"))
        .unwrap()
        .flatten()
        .flat_map(|d| fs::read_dir(d.path()).unwrap().flatten())
        .filter(|e| e.path().join(".git").exists())
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn ids_complete_from_the_notebook_with_their_titles() {
    let (v, id, _) = reproducible_lab();
    // the shell calls back with the words typed so far; the notebook is the one it is in
    let complete = |index: &str, words: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_yajna"))
            .current_dir(&v.root)
            .env("COMPLETE", "zsh")
            .env("_CLAP_IFS", "\n")
            .env("_CLAP_COMPLETE_INDEX", index)
            .env("XDG_STATE_HOME", v.root.join(".cache/state"))
            .env("YAJNA_REMEMBER_TEMP", "1")
            .arg("--")
            .args(words)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let runs = complete("3", &["yajna", "run", "shell", "RUN-"]);
    assert_eq!(runs, format!("{id}:done: seed 1, loss 0.5"));
    let projects = complete("4", &["yajna", "new", "experiment", "--project", ""]);
    assert!(projects.starts_with("PRJ-0001:"), "{projects}");
    let experiments = complete("2", &["yajna", "runs", "EXP"]);
    assert!(
        experiments.starts_with("EXP-20261021-000001:"),
        "{experiments}"
    );
    let any = complete("2", &["yajna", "show", ""]);
    for want in ["PRJ-0001:", "EXP-20261021-000001:", &format!("{id}:")] {
        assert!(any.contains(want), "{want}: {any}");
    }
    // and the hook a shell sources
    let out = Command::new(env!("CARGO_BIN_EXE_yajna"))
        .env("COMPLETE", "zsh")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("#compdef yajna"));
}

#[test]
fn a_run_on_another_machine_is_recorded_with_its_host_and_values() {
    let v = git_lab();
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
    let out = v.run_with(
        &[
            "run",
            "record",
            &id,
            "--host",
            "oppy",
            "--env",
            "VPI_DATA=/data/vpi",
            "HF_HUB_OFFLINE",
        ],
        None,
        &[("HF_HUB_OFFLINE", "1"), ("VPI_DATA", "/laptop/copy")],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let text = v.read(&page);
    assert!(text.contains("\nhost: oppy\n"), "{text}");
    assert!(
        text.contains("env:\n  VPI_DATA: /data/vpi\n  HF_HUB_OFFLINE: '1'\n"),
        "the given value, not this machine's: {text}"
    );
    // --host replaces one already recorded; a credential is refused in either form
    assert_eq!(v.run(&["run", "record", &id, "--host", "rogue"]).code, 0);
    assert!(v.read(&page).contains("\nhost: rogue\n"));
    let out = v.run(&["run", "record", &id, "--env", "API_TOKEN=x"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("looks like a credential"),
        "{}",
        out.stderr
    );
}

#[cfg(unix)]
#[test]
fn on_a_host_without_the_checkout_it_is_cloned_from_origin() {
    let (v, id, _) = reproducible_lab();
    git(
        &v.root,
        &["remote", "add", "origin", v.root.to_str().unwrap()],
    );
    let home = empty();
    let (_bin, path) = fake_bin(&[(
        "ssh",
        "while [ $# -gt 0 ]; do case \"$1\" in -t|-T) shift;; *) break;; esac; done\nshift\nexec sh -c \"$*\"",
    )]);
    let cache = empty();
    let env = [
        ("PATH", path.as_str()),
        ("HOME", home.root.to_str().unwrap()),
        ("YAJNA_CACHE", cache.root.to_str().unwrap()),
    ];
    fs::create_dir_all(v.root.join(".yajna")).unwrap();
    fs::write(
        v.root.join(".yajna/hosts.toml"),
        "[oppy]\nroot = \"~/repos/lab\"\n[gpu2]\nroot = \"~/elsewhere\"\n",
    )
    .unwrap();
    // nothing to clean on a host without the checkout
    let out = v.run_with(&["run", "clean", "--on", "gpu2"], None, &env);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("no checkout at ~/elsewhere on gpu2"),
        "{}",
        out.stdout
    );
    assert!(!home.root.join("elsewhere").exists());

    let out = v.run_with(
        &[
            "run",
            "shell",
            &id,
            "--on",
            "oppy",
            "-c",
            "echo \"at $YAJNA_RUN_COMMIT\"",
        ],
        None,
        &env,
    );
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stderr
            .contains("no checkout at ~/repos/lab on oppy; cloning"),
        "{}",
        out.stderr
    );
    assert!(home.root.join("repos/lab/yajna.toml").is_file());
    let page = v.read(
        &v.root
            .join(format!("notes/projects/PRJ-0001-toy/runs/{id}.md")),
    );
    let commit = page
        .lines()
        .find_map(|l| l.strip_prefix("commit: "))
        .unwrap();
    assert!(
        out.stdout.contains(&format!("at {commit}\n")),
        "{}",
        out.stdout
    );
    // the next time it is there, and is not cloned again
    let out = v.run_with(
        &["run", "shell", &id, "--on", "oppy", "-c", "true"],
        None,
        &env,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!out.stderr.contains("cloning"), "{}", out.stderr);
}

#[test]
fn a_project_repos_worktree_is_named_by_its_topic_alone() {
    // a project repo in the bare layout: <container>/.bare and <container>/main
    let src = empty();
    let out = src.run(&[
        "init",
        "project",
        "Toy",
        "--namespace",
        "toy",
        "--author",
        "tester",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    git(&src.root, &["init", "-q", "-b", "main"]);
    git(&src.root, &["add", "-A"]);
    git(&src.root, &["commit", "-q", "-m", "toy"]);
    let container = empty();
    git(
        &container.root,
        &["clone", "-q", "--bare", src.root.to_str().unwrap(), ".bare"],
    );
    git(
        &container.root.join(".bare"),
        &["worktree", "add", "-q", "../main", "main"],
    );
    let main = Vault {
        _dir: tempfile::tempdir().unwrap(),
        root: container.root.join("main"),
    };
    let out = main.run(&["worktree", "PRJ-0001", "Aero map"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("branch   toy/aero-map"),
        "{}",
        out.stdout
    );
    assert!(
        container.root.join("aero-map/.yajna/author").is_file(),
        "{}",
        out.stdout
    );
    assert!(
        !container.root.join("toy").exists(),
        "not nested under the namespace"
    );
    // and beside a plain checkout, <repo>-<topic>
    let out = src.run(&["worktree", "PRJ-0001", "Wind tunnel"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let name = src.root.file_name().unwrap().to_string_lossy().to_string();
    assert!(
        src.root
            .with_file_name(format!("{name}-wind-tunnel"))
            .is_dir(),
        "{}",
        out.stdout
    );
    let _ = fs::remove_dir_all(src.root.with_file_name(format!("{name}-wind-tunnel")));
}

#[test]
fn the_plugin_carries_the_cli_version() {
    // one skill, shipped in the binary and in the plugin: their versions say which CLI it
    // describes, so they move together
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../plugins/yajna/.claude-plugin/plugin.json");
    let plugin: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&manifest).unwrap()).unwrap();
    assert_eq!(
        plugin["version"],
        env!("CARGO_PKG_VERSION"),
        "plugins/yajna/.claude-plugin/plugin.json carries the CLI's version"
    );
    // and so does everything else this repo builds: the crates inherit the workspace's
    // version, the flake reads it, yajna-protocol carries it
    let pyproject = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../yajna-protocol/pyproject.toml"),
    )
    .unwrap();
    assert!(
        pyproject
            .lines()
            .any(|l| l == format!("version = \"{}\"", env!("CARGO_PKG_VERSION"))),
        "tools/yajna-protocol/pyproject.toml carries the CLI's version"
    );
}

#[test]
fn each_command_completes_what_it_can_act_on_and_the_picker_searches_all() {
    let (v, id, _) = reproducible_lab();
    // another experiment with a run that has no commit yet
    let out = v.run(&["new", "experiment", "Second", "--project", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let exp2 = v.path(&out).file_stem().unwrap().to_str().unwrap()[..19].to_string();
    fill_experiments(&v.root);
    let out = v.run(&["new", "run", "--experiment", &exp2, "--kind", "compute"]);
    let fresh = v
        .path(&out)
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let complete = |index: &str, words: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_yajna"))
            .current_dir(&v.root)
            .env("COMPLETE", "zsh")
            .env("_CLAP_IFS", "\n")
            .env("_CLAP_COMPLETE_INDEX", index)
            .env("XDG_STATE_HOME", v.root.join(".cache/state"))
            .env("YAJNA_REMEMBER_TEMP", "1")
            .arg("--")
            .args(words)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let ids = |s: String| -> Vec<String> {
        s.lines()
            .map(|l| l.split(':').next().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        ids(complete("3", &["yajna", "run", "shell", "RUN-"])),
        vec![id.clone()]
    );
    assert_eq!(
        ids(complete("3", &["yajna", "run", "reproduce", "RUN-"])),
        vec![id.clone()]
    );
    assert_eq!(
        ids(complete("3", &["yajna", "run", "record", "RUN-"])),
        vec![fresh.clone()]
    );
    assert!(
        complete("3", &["yajna", "run", "clean", "RUN-"]).is_empty(),
        "no worktrees yet"
    );
    // the second run of a diff: the first one's experiment
    assert_eq!(
        ids(complete("4", &["yajna", "run", "diff", &id, "RUN-"])),
        vec![id.clone()]
    );
    assert_eq!(
        ids(complete("4", &["yajna", "run", "diff", &fresh, "RUN-"])),
        vec![fresh.clone()]
    );

    // the ID left out: picked from every run, here the one shell's completion leaves out
    let out = v.run_with(
        &["run", "record", "--host", "rogue"],
        None,
        &[("YAJNA_ANSWERS", "seed 1")],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.starts_with(&format!("{id}: host rogue")),
        "{}",
        out.stdout
    );
    let out = v.run_with(&["show"], None, &[("YAJNA_ANSWERS", "second")]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains(&exp2), "{}", out.stdout);
    // without a terminal it says what is missing
    let out = v.run(&["run", "shell", "-c", "true"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("which run? give its ID"),
        "{}",
        out.stderr
    );
}

#[test]
fn phases_are_pages_migrated_from_progress_started_finished_and_reviewed() {
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    let commit = |msg: &str| {
        git(&root, &["add", "notes"]);
        git(&root, &["commit", "-q", "-m", msg]);
        git(&root, &["rev-parse", "HEAD"]).trim().to_string()
    };
    let out = lab.run(&["new", "project", "Toy model"]);
    let prj = lab.path(&out);
    // a new project's Progress starts empty, ready for its phases
    assert!(!lab.read(&prj).contains("- [ ]"), "{}", lab.read(&prj));
    git(&root, &["init", "-q", "-b", "main"]);
    let c0 = commit("lab");
    let text = lab.read(&prj).replace(
        "items with the rest.\n",
        &format!(
            "items with the rest.\n- [x] Phase 0: setup of the model\n\
             - [ ] Phase 0 verified: it runs end to end\n\
             - [ ] Speed it up (since {})\n\
             - [ ] Phase 1: steps\n  \
               - [x] 1. the first step,\n    \
                 wrapped\n  \
               - [ ] 2. the second\n",
            &c0[..7]
        ),
    );
    fs::write(&prj, &text).unwrap();
    let c1 = commit("progress");

    // a dry run says what it would make and writes nothing
    let out = lab.run(&["phase", "migrate", "PRJ-0001", "--dry-run"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("Phase 0 [active]\n")
            && out.stdout.contains("Speed it up [active, since ")
            && out
                .stdout
                .contains("Phase 1: steps [active]\n  goal: Phase 1: steps\n")
            && out.stdout.contains("3 phase(s) from 4 item(s)"),
        "{}",
        out.stdout
    );
    assert_eq!(lab.read(&prj), text);

    // items with one label make one phase; Progress keeps one line per phase, in place
    let out = lab.run(&["phase", "migrate", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = lab.read(&prj);
    let ids: Vec<String> = page
        .lines()
        .filter_map(|l| l.strip_prefix("- [ ] [["))
        .map(|l| l[..l.find("]]").unwrap()].to_string())
        .collect();
    assert_eq!(ids.len(), 3, "{page}");
    assert!(
        page.contains(&format!(
            "- [ ] [[{}]] Phase 0\n- [ ] [[{}]] Speed it up\n- [ ] [[{}]] Phase 1: steps\n",
            ids[0], ids[1], ids[2]
        )) && !page.contains("the first step"),
        "{page}"
    );
    let phase_file = |id: &str| {
        fs::read_dir(prj.parent().unwrap().join("phases"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .find(|p| p.file_name().unwrap().to_string_lossy().starts_with(id))
            .unwrap()
    };
    let p0 = lab.read(&phase_file(&ids[0]));
    assert!(
        p0.contains("status: active")
            && p0.contains("since: null")
            && p0.contains(
                "- [x] Phase 0: setup of the model\n- [ ] Phase 0 verified: it runs end to end\n"
            ),
        "{p0}"
    );
    let p1 = lab.read(&phase_file(&ids[1]));
    assert!(p1.contains(&format!("since: {c0}\n")), "{p1}");
    let p2 = lab.read(&phase_file(&ids[2]));
    assert!(
        p2.contains("## Goal\nPhase 1: steps\n")
            && p2.contains("- [x] 1. the first step,\n  wrapped\n- [ ] 2. the second\n"),
        "{p2}"
    );
    let out = lab.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(lab
        .run(&["phase", "migrate", "PRJ-0001"])
        .stdout
        .contains("nothing to migrate"));
    let c2 = commit("migrated");

    // a new phase is listed on Progress; start and done set its commits and tick it
    let out = lab.run(&["new", "phase", "Phase 2", "--project", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let p3_path = lab.path(&out);
    let p3 = p3_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    assert!(lab
        .read(&prj)
        .contains(&format!("- [ ] [[{p3}]] Phase 2\n")));
    let c3 = commit("phase 2");
    let out = lab.run(&["phase", "start", &p3]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(lab
        .read(&p3_path)
        .contains(&format!("status: active\nsince: {c3}\n")));
    assert_eq!(lab.run(&["phase", "start", &p3]).code, 1);
    let c4 = commit("started");

    let open = |args: &[&str]| {
        let mut all = vec!["review", "open"];
        all.extend(args);
        let out = lab.run(&all);
        assert_eq!(out.code, 0, "{}", out.stderr);
        let path = lab.path(&out);
        let page = lab.read(&path);
        fs::remove_file(path).unwrap();
        page
    };
    let page = open(&[&p3]);
    assert!(
        page.contains("kind: phase")
            && page.contains(&format!("ref: {p3}\n"))
            && page.contains(&format!("base: {c3}\nhead: {c4}\n")),
        "{page}"
    );
    // a new phase's work is its commits (ADR-0047): the one that started it, not the one
    // that created its page before its start; a migrated one is still its since..until
    assert!(lab.read(&p3_path).contains("\ncommits: [] "));
    assert!(!lab.read(&phase_file(&ids[1])).contains("commits:"));
    // --phase on a migrated project finds the page
    let page = open(&["PRJ-0001", "--phase", "Phase 2"]);
    assert!(page.contains(&format!("ref: {p3}\n")), "{page}");
    let page = open(&[&ids[1]]);
    assert!(page.contains(&format!("base: {c0}\n")), "{page}");
    // a phase without `since` says how to give it one
    let out = lab.run(&["review", "open", &ids[0]]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("--at <commit>"), "{}", out.stderr);
    let out = lab.run(&["phase", "start", &ids[0], "--at", &c1]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(lab
        .read(&phase_file(&ids[0]))
        .contains(&format!("since: {c1}\n")));
    let _ = c2;

    let out = lab.run(&["phase", "done", &p3]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(lab
        .read(&p3_path)
        .contains(&format!("status: done\nsince: {c3}\nuntil: {c4}\n")));
    assert!(lab
        .read(&prj)
        .contains(&format!("- [x] [[{p3}]] Phase 2\n")));
    // closed again by mistake: refused, saying how to move the end instead
    let out = lab.run(&["phase", "done", &p3]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("--at <commit>"), "{}", out.stderr);
    // closed before its last commit: --at moves `until` to it, and it stays done
    let c5 = commit("the last of phase 2");
    let out = lab.run(&["phase", "done", &p3, "--at", &c5]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(lab
        .read(&p3_path)
        .contains(&format!("status: done\nsince: {c3}\nuntil: {c5}\n")));
    // started late: --at sets the start to the commit before its work
    let out = lab.run(&["phase", "start", &p3]);
    assert!(
        out.code == 1 && out.stderr.contains("--at <commit>"),
        "{}",
        out.stderr
    );
    // closed without ever being started: --at gives it a start, still done
    let out = lab.run(&["new", "phase", "Phase 3", "--project", "PRJ-0001"]);
    let p4_path = lab.path(&out);
    let p4 = p4_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    assert_eq!(lab.run(&["phase", "done", &p4]).code, 0);
    let out = lab.run(&["phase", "start", &p4]);
    assert!(
        out.code == 1 && out.stderr.contains("done already"),
        "{}",
        out.stderr
    );
    let out = lab.run(&["phase", "start", &p4, "--at", &c4]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        lab.read(&p4_path)
            .contains(&format!("status: done\nsince: {c4}\nuntil: {c5}\n")),
        "{}",
        lab.read(&p4_path)
    );
    let out = lab.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
}

#[test]
fn a_new_artifact_page_validates_with_run_and_hash_still_null() {
    let lab = vault();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    assert_eq!(
        lab.run(&["new", "artifact", "Plain", "--project", "PRJ-0001"])
            .code,
        0
    );
    let out = lab.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
}

#[test]
fn data_add_and_get_draw_a_progress_bar_on_a_terminal_and_none_in_a_pipe() {
    let lab = vault();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    let outside = tempfile::tempdir().unwrap();
    let mut x = 11u64;
    let a: Vec<u8> = (0..3_000_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect();
    let a_path = outside.path().join("a.bin");
    fs::write(&a_path, &a).unwrap();
    let bar = [("YAJNA_PROGRESS", "1")];

    // in a pipe, as here, no bar: the lines saying what was done are all there is
    let out = lab.run(&[
        "data",
        "add",
        a_path.to_str().unwrap(),
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!out.stderr.contains('\r'), "{:?}", out.stderr);
    let id = &lab.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string();

    // drawn (YAJNA_PROGRESS=1 stands in for a terminal), ending full, then cleared
    let out = lab.run_with(
        &[
            "data",
            "add",
            a_path.to_str().unwrap(),
            "--project",
            "PRJ-0001",
            "--title",
            "Again",
        ],
        None,
        &bar,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stderr.contains("\rstoring ["), "{:?}", out.stderr);
    assert!(
        out.stderr.contains("100% 3.0 MB of 3.0 MB"),
        "{:?}",
        out.stderr
    );
    assert!(out.stderr.contains("\r\x1b[K"), "{:?}", out.stderr);

    // another machine pulls from the lab store, then writes the file out
    let store = lab.root.join(".cache/data/yajna/store");
    fs::create_dir_all(lab.root.join(".cache/config/yajna")).unwrap();
    fs::write(
        lab.root.join(".cache/config/yajna/config.toml"),
        format!("[stores]\nlab = {:?}\n", store.to_str().unwrap()),
    )
    .unwrap();
    let other = lab.root.join(".cache/other").to_str().unwrap().to_string();
    let out = lab.run_with(
        &["data", "get", id],
        None,
        &[("XDG_DATA_HOME", other.as_str()), bar[0]],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read(lab.root.join(format!("data/{id}/a.bin"))).unwrap(),
        a
    );
    assert!(out.stderr.contains("\rlab → local ["), "{:?}", out.stderr);
    assert!(
        out.stderr.contains("\rwriting [") && out.stderr.contains(" of 3.0 MB"),
        "{:?}",
        out.stderr
    );
    // the bar is off the line before the line saying what was written
    assert!(
        out.stderr
            .contains(&format!("\r\x1b[K{id}: data/{id}/a.bin from local")),
        "{:?}",
        out.stderr
    );

    // YAJNA_PROGRESS=0 turns it off
    fs::remove_file(lab.root.join(format!("data/{id}/a.bin"))).unwrap();
    let out = lab.run_with(&["data", "get", id], None, &[("YAJNA_PROGRESS", "0")]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!out.stderr.contains('\r'), "{:?}", out.stderr);
}

#[test]
fn data_add_stores_deduplicated_get_rebuilds_and_status_reports_where() {
    let lab = vault();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    let outside = tempfile::tempdir().unwrap();
    let mut x = 7u64;
    let a: Vec<u8> = (0..3_000_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect();
    let mut b = a.clone();
    b.splice(1_000_000..1_000_000, *b"a small edit");
    fs::write(outside.path().join("a.bin"), &a).unwrap();
    fs::write(outside.path().join("b.bin"), &b).unwrap();
    let a_path = outside.path().join("a.bin");
    let out = lab.run(&[
        "data",
        "add",
        a_path.to_str().unwrap(),
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = lab.read(&lab.path(&out));
    assert!(page.contains("store: xet"), "{page}");
    assert!(page.contains("size: 3000000\n"), "{page}");
    let id = &lab.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string();
    assert!(page.contains(&format!("path: data/{id}/a.bin")), "{page}");
    assert!(lab.read(&lab.root.join(".gitignore")).contains("/data/\n"));
    let store = lab.root.join(".cache/data/yajna/store");
    assert!(store.join("store.toml").is_file());

    // the second version finds the first's chunks and stores little
    let b_path = outside.path().join("b.bin");
    let out = lab.run(&["data", "add", b_path.to_str().unwrap(), "--title", "Edited"]);
    assert!(
        out.code != 0 && out.stderr.contains("--project"),
        "{}",
        out.stderr
    );
    assert_eq!(
        walk(&store.join("shards")).len(),
        1,
        "nothing stored for a refused add"
    );
    let out = lab.run(&[
        "data",
        "add",
        b_path.to_str().unwrap(),
        "--title",
        "Edited",
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stderr.contains("of it already there"), "{}", out.stderr);
    let xorb_bytes: u64 = walk(&store.join("xorbs"))
        .iter()
        .map(|p| fs::metadata(p).unwrap().len())
        .sum();
    assert!(
        xorb_bytes < 3_000_000 + 500_000,
        "{xorb_bytes} bytes of xorbs for two versions"
    );
    let out = lab.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    // get writes it where the page says, status says so
    let out = lab.run(&["data", "status", id]);
    assert!(
        out.stdout.contains("missing") && out.stdout.contains("local: whole"),
        "{}",
        out.stdout
    );
    let out = lab.run(&["data", "get", id]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read(lab.root.join(format!("data/{id}/a.bin"))).unwrap(),
        a
    );
    assert!(lab
        .run(&["data", "status"])
        .stdout
        .contains(&format!("data/{id}/a.bin  3.0 MB  here")));
    assert!(lab
        .run(&["data", "get", &format!("data/{id}/a.bin")])
        .stderr
        .contains("here already"));

    // another machine: empty `local`, the first one's store configured as `lab`
    fs::remove_file(lab.root.join(format!("data/{id}/a.bin"))).unwrap();
    fs::create_dir_all(lab.root.join(".cache/config/yajna")).unwrap();
    fs::write(
        lab.root.join(".cache/config/yajna/config.toml"),
        format!("[stores]\nlab = {:?}\n", store.to_str().unwrap()),
    )
    .unwrap();
    let other = [(
        "XDG_DATA_HOME",
        lab.root.join(".cache/other").to_str().unwrap().to_string(),
    )];
    let other: Vec<(&str, &str)> = other.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let out = lab.run_with(&["data", "status", id], None, &other);
    assert!(
        out.stdout.contains("local: -, lab: whole"),
        "{}",
        out.stdout
    );
    let out = lab.run_with(&["data", "get", id, "--from", "lab"], None, &other);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read(lab.root.join(format!("data/{id}/a.bin"))).unwrap(),
        a
    );

    // a damaged xorb is caught, not written out
    fs::remove_file(lab.root.join(format!("data/{id}/a.bin"))).unwrap();
    for p in walk(&store.join("xorbs")) {
        let mut bytes = fs::read(&p).unwrap();
        bytes[100] ^= 0xff;
        fs::write(&p, bytes).unwrap();
    }
    let out = lab.run(&["data", "get", id]);
    assert_ne!(out.code, 0);
    assert!(!lab.root.join(format!("data/{id}/a.bin")).exists());

    // a file inside the repo keeps its path; a folder waits for bundles
    fs::create_dir_all(lab.root.join("raw")).unwrap();
    fs::write(lab.root.join("raw/c.bin"), b"inside the repo").unwrap();
    let out = lab.run(&[
        "data",
        "add",
        lab.root.join("raw/c.bin").to_str().unwrap(),
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(lab.read(&lab.path(&out)).contains("path: raw/c.bin"));
    assert!(lab
        .read(&lab.root.join(".gitignore"))
        .contains("/raw/c.bin\n"));
}

#[cfg(unix)]
#[test]
fn data_push_and_pull_reach_a_store_over_ssh_and_zstd_is_an_option() {
    let lab = vault();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    // "oppy": a store reached through an ssh that runs the command here; nothing but sh and
    // tar on its side, and a space in its path
    let far = empty();
    let calls = far.root.join("ssh.log");
    let (_bin, path) = fake_bin(&[(
        "ssh",
        &format!(
            "echo \"$*\" >> '{}'\n\
             while [ $# -gt 0 ]; do case \"$1\" in -t|-T) shift;; -o) shift 2;; *) break;; esac; done\n\
             shift\nexec sh -c \"$*\"",
            calls.display()
        ),
    )]);
    let store = far.root.join("yajna store");
    fs::create_dir_all(lab.root.join(".cache/config/yajna")).unwrap();
    fs::write(
        lab.root.join(".cache/config/yajna/config.toml"),
        format!(
            "[stores]\noppy = {{ ssh = \"oppy\", path = {:?} }}\n",
            store.to_str().unwrap()
        ),
    )
    .unwrap();
    let here = |data: &str| -> Vec<(&'static str, String)> {
        vec![
            ("PATH", path.clone()),
            (
                "XDG_DATA_HOME",
                lab.root
                    .join(".cache")
                    .join(data)
                    .to_str()
                    .unwrap()
                    .to_string(),
            ),
        ]
    };
    let run = |args: &[&str], data: &str| {
        let env = here(data);
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        lab.run_with(args, None, &env)
    };
    let outside = tempfile::tempdir().unwrap();
    let a: Vec<u8> = (0..2_000_000u32)
        .flat_map(|i| (i % 251).to_le_bytes())
        .collect();
    fs::write(outside.path().join("a.bin"), &a).unwrap();

    // add --to pushes at once
    let out = run(
        &[
            "data",
            "add",
            outside.path().join("a.bin").to_str().unwrap(),
            "--project",
            "PRJ-0001",
            "--to",
            "oppy",
        ],
        "laptop",
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("pushed 1 file(s) to oppy"),
        "{}",
        out.stderr
    );
    let id = lab.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string();
    assert!(store.join("store.toml").is_file());
    assert!(!walk(&store.join("xorbs")).is_empty());
    assert!(!store.join(".incoming").exists() || walk(&store.join(".incoming")).is_empty());
    let out = run(&["data", "status", &id], "laptop");
    assert!(
        out.stdout.contains("local: whole, oppy: whole"),
        "{}",
        out.stdout
    );

    // another machine with an empty local store: get pulls from oppy, then writes the file
    let out = run(&["data", "get", &id], "other");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("pulled 1 file(s) from oppy"),
        "{}",
        out.stderr
    );
    assert_eq!(
        fs::read(lab.root.join(format!("data/{id}/a.bin"))).unwrap(),
        a
    );
    assert!(run(&["data", "status", &id], "other")
        .stdout
        .contains("local: whole"));

    // push with [data] push, and a second push sends nothing
    let mut cfg = lab.read(&lab.root.join("yajna.toml"));
    cfg.push_str("\n[data]\npush = [\"oppy\"]\ncompression = \"zstd\"\n");
    fs::write(lab.root.join("yajna.toml"), cfg).unwrap();
    let text = "a line of a table, again and again\n".repeat(60_000);
    fs::write(outside.path().join("t.csv"), &text).unwrap();
    let out = run(
        &[
            "data",
            "add",
            outside.path().join("t.csv").to_str().unwrap(),
            "--project",
            "PRJ-0001",
        ],
        "laptop",
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let t_id = lab.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string();
    // zstd, the scheme outside the Xet spec, in the new xorb
    let zstd_xorbs = walk(&lab.root.join(".cache/laptop/yajna/store/xorbs"))
        .into_iter()
        .filter(|p| fs::read(p).unwrap()[4] == 0x80)
        .count();
    assert_eq!(zstd_xorbs, 1);
    let out = run(&["data", "push"], "laptop");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("pushed 1 file(s) to oppy"),
        "{}",
        out.stderr
    );
    assert!(run(&["data", "push"], "laptop")
        .stderr
        .contains("holds them all already"));

    // pull into a third machine without writing anything out, then get from local alone
    let out = run(&["data", "pull", &t_id, "--from", "oppy"], "third");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!lab.root.join(format!("data/{t_id}/t.csv")).exists());
    fs::write(lab.root.join(".cache/config/yajna/config.toml"), "").unwrap();
    let out = run(&["data", "get", &t_id], "third");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read_to_string(lab.root.join(format!("data/{t_id}/t.csv"))).unwrap(),
        text
    );
    fs::write(
        lab.root.join(".cache/config/yajna/config.toml"),
        format!(
            "[stores]\noppy = {{ ssh = \"oppy\", path = {:?} }}\n",
            store.to_str().unwrap()
        ),
    )
    .unwrap();
    // the laptop holds t whole, so oppy may let it go; its xorbs go, a's stay
    let out = run(&["data", "drop", &t_id, "--from", "oppy"], "laptop");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr
            .contains("dropped 1 page(s) from oppy: 1 file(s), 1 xorb(s)"),
        "{}",
        out.stderr
    );
    assert!(!store.join("locks/drop").exists());
    let out = run(&["data", "status"], "laptop");
    let line = |id: &str| {
        out.stdout
            .lines()
            .find(|l| l.starts_with(id))
            .unwrap_or_default()
            .to_string()
    };
    assert!(
        line(&t_id).contains("local: whole, oppy: -  (1 copy)"),
        "{}",
        out.stdout
    );
    assert!(
        line(&id).contains("local: whole, oppy: whole  (2 copies)"),
        "{}",
        out.stdout
    );
    // a store that is not configured is named in the error
    let out = run(&["data", "push", "--to", "nowhere"], "laptop");
    assert!(
        out.code != 0 && out.stderr.contains("no store nowhere"),
        "{}",
        out.stderr
    );
    // the far side saw only sh commands, no yajna
    let log = fs::read_to_string(&calls).unwrap();
    assert!(log.contains("tar -cf - -T -"), "{log}");
    assert!(
        log.lines()
            .filter(|l| l.starts_with("-T oppy "))
            .all(|l| l.starts_with("-T oppy cd ") || l.starts_with("-T oppy mkdir -p ")),
        "{log}"
    );
}

#[test]
fn data_drop_keeps_copies_and_shared_xorbs_and_free_keeps_what_no_store_holds() {
    let lab = vault();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    let lab_store = lab.root.join(".cache/lab-store");
    fs::create_dir_all(lab.root.join(".cache/config/yajna")).unwrap();
    fs::write(
        lab.root.join(".cache/config/yajna/config.toml"),
        format!("[stores]\nlab = {:?}\n", lab_store.to_str().unwrap()),
    )
    .unwrap();
    let local = lab.root.join(".cache/data/yajna/store");
    let outside = tempfile::tempdir().unwrap();
    let mut x = 11u64;
    let a: Vec<u8> = (0..3_000_000)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 24) as u8
        })
        .collect();
    let mut b = a.clone();
    b.splice(2_000_000..2_000_000, *b"b differs here");
    fs::write(outside.path().join("a.bin"), &a).unwrap();
    fs::write(outside.path().join("b.bin"), &b).unwrap();
    let add = |name: &str| {
        let out = lab.run(&[
            "data",
            "add",
            outside.path().join(name).to_str().unwrap(),
            "--project",
            "PRJ-0001",
        ]);
        assert_eq!(out.code, 0, "{}", out.stderr);
        lab.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string()
    };
    let a_id = add("a.bin");
    let b_id = add("b.bin");

    // only local holds a: refused, nothing removed
    let xorbs = |s: &Path| walk(&s.join("xorbs")).len();
    let before = xorbs(&local);
    let out = lab.run(&["data", "drop", &a_id, "--from", "local"]);
    assert!(
        out.code != 0
            && out
                .stderr
                .contains("0 other store(s) hold it whole, 1 needed"),
        "{}",
        out.stderr
    );
    assert_eq!(xorbs(&local), before);

    // once lab holds a, local may let it go; b, which shares most of a's chunks, stays whole
    assert_eq!(lab.run(&["data", "push", &a_id, "--to", "lab"]).code, 0);
    let out = lab.run(&["data", "drop", &a_id, "--from", "local"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = lab.run(&["data", "status"]);
    assert!(
        out.stdout.contains(&format!(
            "{a_id}  data/{a_id}/a.bin  3.0 MB  missing  local: -, lab: whole  (1 copy)"
        )),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains(&format!(
            "{b_id}  data/{b_id}/b.bin  3.0 MB  missing  local: whole, lab: -  (1 copy)"
        )),
        "{}",
        out.stdout
    );
    let out = lab.run(&["data", "get", &b_id, "--from", "local"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read(lab.root.join(format!("data/{b_id}/b.bin"))).unwrap(),
        b
    );
    // and a comes back from lab
    let out = lab.run(&["data", "get", &a_id]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read(lab.root.join(format!("data/{a_id}/a.bin"))).unwrap(),
        a
    );

    // with copies = 2, one other store is not enough
    let mut cfg = lab.read(&lab.root.join("yajna.toml"));
    cfg.push_str("\n[data]\ncopies = 2\n");
    fs::write(lab.root.join("yajna.toml"), &cfg).unwrap();
    assert_eq!(lab.run(&["data", "push", &b_id, "--to", "lab"]).code, 0);
    let out = lab.run(&["data", "drop", &b_id, "--from", "local"]);
    assert!(
        out.code != 0
            && out
                .stderr
                .contains("1 other store(s) hold it whole (lab), 2 needed"),
        "{}",
        out.stderr
    );
    fs::write(
        lab.root.join("yajna.toml"),
        cfg.replace("copies = 2", "copies = 1"),
    )
    .unwrap();

    // a drop in progress holds off writers, and a writer holds off a drop
    let wait = [("YAJNA_LOCK_WAIT", "0")];
    fs::create_dir_all(local.join("locks/drop")).unwrap();
    let out = lab.run_with(
        &[
            "data",
            "add",
            outside.path().join("a.bin").to_str().unwrap(),
            "--project",
            "PRJ-0001",
        ],
        None,
        &wait,
    );
    assert!(
        out.code != 0 && out.stderr.contains("being dropped from"),
        "{}",
        out.stderr
    );
    fs::remove_dir(local.join("locks/drop")).unwrap();
    fs::create_dir_all(local.join("locks/write-123-abc")).unwrap();
    let out = lab.run_with(&["data", "drop", &b_id, "--from", "local"], None, &wait);
    assert!(
        out.code != 0 && out.stderr.contains("in use by another yajna"),
        "{}",
        out.stderr
    );
    assert!(
        !local.join("locks/drop").exists(),
        "the drop lock is released on giving up"
    );
    fs::remove_dir(local.join("locks/write-123-abc")).unwrap();

    // `get` pulled a back into local; both dropped from it, local holds no xorb any more
    let out = lab.run(&["data", "drop", &a_id, &b_id, "--from", "local"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(xorbs(&local), 0);
    assert!(walk(&local.join("files")).is_empty() && walk(&local.join("shards")).is_empty());

    // free: the copy goes when unchanged and held, stays when changed
    let out = lab.run(&["data", "free", &a_id]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(!lab.root.join(format!("data/{a_id}")).exists());
    fs::write(
        lab.root.join(format!("data/{b_id}/b.bin")),
        b"edited by hand",
    )
    .unwrap();
    let out = lab.run(&["data", "free", &b_id]);
    assert!(
        out.code != 0 && out.stderr.contains("differs from what the page names"),
        "{}",
        out.stderr
    );
    assert!(lab.root.join(format!("data/{b_id}/b.bin")).exists());
}

#[test]
fn data_add_stores_a_folder_as_one_bundle_get_only_writes_part_and_drop_keeps_files_another_bundle_names(
) {
    let lab = vault();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    let lab_store = lab.root.join(".cache/lab-store");
    fs::create_dir_all(lab.root.join(".cache/config/yajna")).unwrap();
    fs::write(
        lab.root.join(".cache/config/yajna/config.toml"),
        format!("[stores]\nlab = {:?}\n", lab_store.to_str().unwrap()),
    )
    .unwrap();
    let outside = tempfile::tempdir().unwrap();
    let mut x = 7u64;
    let mut noise = |n: usize| -> Vec<u8> {
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect()
    };
    // two imaging sessions sharing a calibration frame
    let dark = noise(400_000);
    let files: Vec<(&str, &str, Vec<u8>)> = vec![
        ("s1", "frames/t0001.tif", noise(300_000)),
        ("s1", "frames/t0002.tif", noise(300_000)),
        ("s1", "calib/dark.tif", dark.clone()),
        ("s1", "acquisition notes.txt", b"objective 63x\n".to_vec()),
        ("s1", "empty.log", Vec::new()),
        ("s2", "frames/t0001.tif", noise(300_000)),
        ("s2", "calib/dark.tif", dark.clone()),
    ];
    for (s, rel, bytes) in &files {
        let p = outside.path().join(s).join(rel);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, bytes).unwrap();
    }
    let add = |s: &str| {
        let out = lab.run(&[
            "data",
            "add",
            outside.path().join(s).to_str().unwrap(),
            "--project",
            "PRJ-0001",
        ]);
        assert_eq!(out.code, 0, "{}", out.stderr);
        let page = lab.path(&out);
        (
            page.file_name().unwrap().to_string_lossy()[..19].to_string(),
            out.stderr,
            lab.read(&page),
        )
    };
    let (s1, err, page) = add("s1");
    assert!(
        err.contains(&format!(
            "{s1}: s1/ stored in local as a bundle of 5 file(s)"
        )),
        "{err}"
    );
    assert!(
        page.contains("kind: bundle\nfiles: 5\n") && page.contains("size: 1000014\n"),
        "{page}"
    );
    assert!(page.contains(&format!("path: data/{s1}/s1\n")), "{page}");
    let (s2, err, _) = add("s2");
    assert!(
        err.contains("bundle of 2 file(s) (700.0 kB, 400.0 kB of it already there)"),
        "the shared calibration frame is stored once: {err}"
    );
    assert_eq!(lab.run(&["validate"]).code, 0);

    // part of a bundle, then the rest
    let out = lab.run(&["data", "get", &s1, "--only", "frames/*"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr
            .contains(&format!("{s1}: 2 file(s) under data/{s1}/s1 from local")),
        "{}",
        out.stderr
    );
    let under = lab.root.join(format!("data/{s1}/s1"));
    assert!(under.join("frames/t0002.tif").is_file() && !under.join("calib").exists());
    let out = lab.run(&["data", "status", &s1]);
    assert!(
        out.stdout
            .contains("2 of 5 here  local: whole, lab: -  (1 copy)"),
        "{}",
        out.stdout
    );
    let out = lab.run(&["data", "get", &s1]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("2 of 5 file(s)") && out.stderr.contains("3 file(s) under"),
        "{}",
        out.stderr
    );
    for (s, rel, bytes) in files.iter().filter(|f| f.0 == "s1") {
        assert_eq!(&fs::read(under.join(rel)).unwrap(), bytes, "{s}/{rel}");
    }
    let out = lab.run(&["data", "get", &s1, "--only", "*.nothing"]);
    assert!(
        out.stderr
            .contains(&format!("{s1}: no file matches --only")),
        "{}",
        out.stderr
    );

    // pushed, s1 may leave local; the calibration frame stays, s2 names it
    assert_eq!(lab.run(&["data", "push", &s1, "--to", "lab"]).code, 0);
    let out = lab.run(&["data", "status", &s1]);
    assert!(
        out.stdout
            .contains("here  local: whole, lab: whole  (2 copies)"),
        "{}",
        out.stdout
    );
    let out = lab.run(&["data", "drop", &s1, "--from", "local"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = lab.run(&["data", "get", &s2, "--from", "local"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        fs::read(lab.root.join(format!("data/{s2}/s2/calib/dark.tif"))).unwrap(),
        dark
    );

    // free takes the copies and the folders they leave; an edited file stays
    fs::write(under.join("acquisition notes.txt"), b"edited").unwrap();
    let out = lab.run(&["data", "free", &s1]);
    assert!(
        out.code != 0 && out.stderr.contains("acquisition notes.txt differs"),
        "{}",
        out.stderr
    );
    assert!(out.stderr.contains("4 file(s) under"), "{}", out.stderr);
    assert!(!under.join("frames").exists() && under.join("acquisition notes.txt").is_file());
    fs::remove_file(under.join("acquisition notes.txt")).unwrap();
    let out = lab.run(&["data", "get", &s1]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("from local"),
        "pulled back from lab through local: {}",
        out.stderr
    );
    assert_eq!(lab.run(&["data", "free", &s1]).code, 0);
    assert!(!lab.root.join(format!("data/{s1}")).exists());

    // a manifest travels alone: reading it on a machine with an empty local fetches one
    // small xorb, not the session's last one
    fs::remove_dir_all(lab.root.join(".cache/data/yajna/store")).unwrap();
    let out = lab.run(&["data", "status", &s1]);
    assert!(
        out.stderr
            .contains("pulled 1 file(s) from lab: 1 xorb(s), ")
            && out.stderr.contains(" B\n"),
        "{}",
        out.stderr
    );
    assert!(
        out.stdout
            .contains("missing  local: 0 of 5 file(s), lab: whole  (1 copy)"),
        "{}",
        out.stdout
    );

    // a folder in the notebook keeps its path; a symlink is refused
    let inside = lab.root.join("raw/session");
    fs::create_dir_all(&inside).unwrap();
    fs::write(inside.join("a.tif"), noise(10_000)).unwrap();
    let out = lab.run(&[
        "data",
        "add",
        inside.to_str().unwrap(),
        "--project",
        "PRJ-0001",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(lab.read(&lab.path(&out)).contains("path: raw/session\n"));
    assert!(lab
        .read(&lab.root.join(".gitignore"))
        .contains("/raw/session\n"));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(inside.join("a.tif"), inside.join("b.tif")).unwrap();
        let out = lab.run(&[
            "data",
            "add",
            inside.to_str().unwrap(),
            "--project",
            "PRJ-0001",
        ]);
        assert!(
            out.code != 0 && out.stderr.contains("is a symlink"),
            "{}",
            out.stderr
        );
    }
}

#[test]
fn run_outputs_over_outputs_min_are_stored_data_get_run_brings_them_back_and_add_art_converts_a_path_page(
) {
    let v = git_lab();
    fill_experiments(&v.root);
    let lab_store = v.root.join(".cache/lab-store");
    fs::create_dir_all(v.root.join(".cache/config/yajna")).unwrap();
    fs::write(
        v.root.join(".cache/config/yajna/config.toml"),
        format!("[stores]\nlab = {:?}\n", lab_store.to_str().unwrap()),
    )
    .unwrap();
    let mut cfg = v.read(&v.root.join("yajna.toml"));
    cfg.push_str("\n[data]\noutputs_min = \"100 kB\"\ngit_max = \"1 MB\"\n");
    fs::write(v.root.join("yajna.toml"), &cfg).unwrap();
    let mut x = 5u64;
    let mut noise = |n: usize| -> Vec<u8> {
        (0..n)
            .map(|_| {
                x ^= x << 13;
                x ^= x >> 7;
                x ^= x << 17;
                (x >> 24) as u8
            })
            .collect()
    };

    // a run with a checkpoint in its directory, a log too small to store, and a model
    // under a recorded variable
    let out = v.run(&[
        "new",
        "run",
        "--experiment",
        "EXP-20261021-000001",
        "--kind",
        "compute",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let run = v.path(&out);
    let id = run.file_stem().unwrap().to_str().unwrap().to_string();
    let dir = run.with_extension("");
    fs::create_dir_all(&dir).unwrap();
    let ckpt = noise(300_000);
    fs::write(dir.join("checkpoint.bin"), &ckpt).unwrap();
    fs::write(dir.join("train.log"), "loss 0.1\n").unwrap();
    let data = empty();
    let model = noise(200_000);
    fs::write(data.root.join("model.bin"), &model).unwrap();
    let env = [("VPI_DATA", data.root.to_str().unwrap())];
    let head = git(&v.root, &["rev-parse", "HEAD"]).trim().to_string();
    let out = v.run_with(
        &[
            "run",
            "record",
            &id,
            "--commit",
            &head,
            "--env",
            "VPI_DATA",
            "--outputs",
            dir.join("checkpoint.bin").to_str().unwrap(),
            dir.join("train.log").to_str().unwrap(),
            data.root.join("model.bin").to_str().unwrap(),
        ],
        None,
        &env,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("stored 2 output(s) in local (500.0 kB"),
        "{}",
        out.stderr
    );
    let page = v.read(&run);
    let rel_dir = dir
        .strip_prefix(&v.root)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let block = |name: &str| {
        page.split(&format!("  - path: {name}\n"))
            .nth(1)
            .unwrap_or("")
            .lines()
            .take(2)
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert!(
        block(&format!("{rel_dir}/checkpoint.bin")).contains("    xet: "),
        "{page}"
    );
    assert!(block("$VPI_DATA/model.bin").contains("    xet: "), "{page}");
    assert!(
        !block(&format!("{rel_dir}/train.log")).contains("xet"),
        "{page}"
    );
    assert!(v
        .read(&v.root.join(".gitignore"))
        .contains(&format!("/{rel_dir}/checkpoint.bin\n")));
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let out = v.run(&["data", "status", &id]);
    assert!(
        out.stdout.contains(&format!(
            "{id}  2 output(s)  here  local: whole, lab: -  (1 copy)"
        )),
        "{}",
        out.stdout
    );

    // pushed, gone from disk, back from the store; a changed output is never written over
    assert_eq!(v.run(&["data", "push", &id, "--to", "lab"]).code, 0);
    assert_eq!(v.run(&["data", "drop", &id, "--from", "local"]).code, 0);
    fs::remove_file(dir.join("checkpoint.bin")).unwrap();
    fs::remove_file(data.root.join("model.bin")).unwrap();
    let out = v.run(&["data", "get", &id]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr
            .contains(&format!("{id}: 2 output(s) from local")),
        "{}",
        out.stderr
    );
    assert_eq!(fs::read(dir.join("checkpoint.bin")).unwrap(), ckpt);
    assert_eq!(fs::read(data.root.join("model.bin")).unwrap(), model);
    fs::write(dir.join("checkpoint.bin"), b"a later run's").unwrap();
    let out = v.run(&["data", "get", &id]);
    assert!(
        out.code != 0
            && out
                .stderr
                .contains("checkpoint.bin differs from the recorded output; kept"),
        "{}",
        out.stderr
    );
    assert_eq!(
        fs::read(dir.join("checkpoint.bin")).unwrap(),
        b"a later run's"
    );
    // on a machine whose VPI_DATA is elsewhere, the output goes there, not to the recorded path
    let elsewhere = empty();
    let out = v.run_with(
        &["data", "get", &id],
        None,
        &[("VPI_DATA", elsewhere.root.to_str().unwrap())],
    );
    assert!(
        out.stderr
            .contains(&format!("{id}: 1 output(s) from local")),
        "{}",
        out.stderr
    );
    assert_eq!(fs::read(elsewhere.root.join("model.bin")).unwrap(), model);

    // result --outputs stores too
    let out = v.run_with(
        &[
            "result",
            "--experiment",
            "EXP-20261021-000001",
            "--outputs",
            data.root.join("model.bin").to_str().unwrap(),
            "--env",
            "VPI_DATA",
        ],
        Some("===RESULT=== {\"loss\": 0.1}\n"),
        &env,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        v.read(&v.path(&out)).contains("    xet: "),
        "{}",
        v.read(&v.path(&out))
    );

    // --art: a store: path page whose file is in the repo, then one whose folder is elsewhere
    let art = |title: &str, path: &str, hash: &str| {
        let out = v.run(&["new", "artifact", title, "--project", "PRJ-0001"]);
        let page = v.path(&out);
        let text = v
            .read(&page)
            .replace("path: \"\"", &format!("path: {path:?}"))
            .replace("hash: null", &format!("hash: {hash}"));
        fs::write(&page, text).unwrap();
        (
            page.file_name().unwrap().to_string_lossy()[..19].to_string(),
            page,
        )
    };
    fs::create_dir_all(v.root.join("raw")).unwrap();
    let scan = noise(50_000);
    fs::write(v.root.join("raw/scan.bin"), &scan).unwrap();
    let sha = format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(&scan));
    let (wrong, _) = art(
        "Wrong",
        "raw/scan.bin",
        &format!("sha256:{}", "0".repeat(64)),
    );
    let out = v.run(&["data", "add", "--art", &wrong]);
    assert!(
        out.code != 0 && out.stderr.contains("does not match the page's hash"),
        "{}",
        out.stderr
    );
    let (a1, p1) = art("Scan", "raw/scan.bin", &format!("sha256:{sha}"));
    let out = v.run(&["data", "add", "--art", &a1]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let text = v.read(&p1);
    assert!(
        text.contains("store: xet\n")
            && text.contains("path: raw/scan.bin\n")
            && text.contains("kind: file\n")
            && text.contains("size: 50000\n"),
        "{text}"
    );
    assert!(v
        .read(&v.root.join(".gitignore"))
        .contains("/raw/scan.bin\n"));
    let (a2, p2) = art("E1c maps", "VPI_DATA/results/E1c (on oppy)", "null");
    let out = v.run(&["data", "add", "--art", &a2]);
    assert!(
        out.code != 0
            && out
                .stderr
                .contains(&format!("yajna data add --art {a2} <path>")),
        "{}",
        out.stderr
    );
    let out = v.run(&["data", "add", "--art", &a2, data.root.to_str().unwrap()]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let text = v.read(&p2);
    let name = data.root.file_name().unwrap().to_str().unwrap();
    assert!(
        text.contains("kind: bundle\nfiles: 1\n")
            && text.contains(&format!("path: data/{a2}/{name}\n")),
        "{text}"
    );
    assert!(v
        .run(&["data", "add", "--art", &a2])
        .stderr
        .contains("in a data store already"));
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    // step 8: a large file staged is caught before it is committed, and validate warns
    // about one in git
    fs::write(v.root.join("raw/big.bin"), noise(1_500_000)).unwrap();
    git(&v.root, &["add", "-f", "raw/big.bin"]);
    let out = v.run(&["data", "check", "--staged"]);
    assert_eq!(out.code, 1, "{}", out.stderr);
    assert!(
        out.stdout.contains(
            "raw/big.bin  1.5 MB  git rm --cached raw/big.bin && yajna data add raw/big.bin"
        ),
        "{}",
        out.stdout
    );
    assert!(
        out.stderr
            .contains("1 file(s) staged over [data] git_max (1000.0 kB)"),
        "{}",
        out.stderr
    );
    git(&v.root, &["commit", "-q", "-m", "big"]);
    assert_eq!(v.run(&["data", "check", "--staged"]).code, 0);
    assert_eq!(v.run(&["data", "check"]).code, 1);
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    assert!(
        out.stderr
            .contains("warning: raw/big.bin is 1.5 MB in git, over [data] git_max"),
        "{}",
        out.stderr
    );
}

/// A new build validates as written: a lab-wide one has no project, and none produces
/// equipment until it is deployed.
#[test]
fn a_new_build_validates_with_no_project_and_nothing_produced() {
    let v = vault();
    assert_eq!(v.run(&["new", "project", "Rig"]).code, 0);
    let out = v.run(&["new", "build", "Shared stage"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(v.read(&v.path(&out)).contains("project: null\n"));
    let out = v.run(&["new", "build", "Rig stage", "--project", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
}

/// Processes allocating counter IDs at once (two `yajna new`, the CLI and the service) get
/// distinct numbers and leave every counter in place: unlocked, 20 trials of 16 at once all
/// went wrong (EXP-20261128-qdp45p).
#[test]
fn concurrent_new_pages_get_distinct_ids_and_keep_the_counters() {
    let v = vault();
    fs::write(
        v.root.join("notes/counters.yaml"),
        "PRJ: 0\nEXP: 0\nPRO: 0\nMAT: 0\nANA: 0\nEQP: 3\nBLD: 0\n",
    )
    .unwrap();
    let spawn = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_yajna"))
            .arg("--root")
            .arg(&v.root)
            .args(args)
            .env_remove("YAJNA_AUTHOR")
            .env("YAJNA_CACHE", v.root.join(".cache"))
            .env("XDG_STATE_HOME", v.root.join(".cache/state"))
            .env("YAJNA_REMEMBER_TEMP", "1")
            .env("XDG_CONFIG_HOME", v.root.join(".cache/config"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    };
    let children: Vec<_> = (0..8)
        .flat_map(|i| {
            [
                spawn(&["new", "protocol", &format!("Prep {i}")]),
                spawn(&[
                    "new",
                    "material",
                    &format!("Strain {i}"),
                    "--kind",
                    "strain",
                ]),
            ]
        })
        .collect();
    let mut ids: Vec<String> = Vec::new();
    for c in children {
        let out = c.wait_with_output().unwrap();
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let path = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let name = Path::new(&path)
            .file_name()
            .unwrap()
            .to_string_lossy()
            .to_string();
        ids.push(name[..8].to_string());
    }
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), 16, "{ids:?}");
    let counters = fs::read_to_string(v.root.join("notes/counters.yaml")).unwrap();
    for want in ["PRO: 8\n", "MAT: 8\n", "EQP: 3\n"] {
        assert!(counters.contains(want), "{counters}");
    }
}

/// `yajna serve --review` started on `root`: the child and its address and token.
fn serve_writable(root: &Path) -> (std::process::Child, String, String) {
    use std::io::BufRead;
    let mut child = Command::new(env!("CARGO_BIN_EXE_yajna"))
        .arg("--root")
        .arg(root)
        .args(["serve", "--review", "--port", "0", "--out"])
        .arg(root.join("site"))
        .env("YAJNA_CACHE", root.join(".cache"))
        .env("XDG_STATE_HOME", root.join(".cache/state"))
        .env("XDG_CONFIG_HOME", root.join(".cache/config"))
        // started from an agent's shell: what the owner writes is still the owner's
        .env("YAJNA_AUTHOR", "agent:claude")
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

/// An agent's session page says which session of which harness on which machine it was,
/// and a review of the agent's branch names that session, so it can be sent back to it.
#[test]
fn an_agent_session_records_its_harness_session_and_its_review_names_it() {
    let v = indexed_lab();
    git(&v.root, &["init", "-q", "-b", "main"]);
    fs::write(v.root.join(".gitignore"), "/.cache/\n/site/\n").unwrap();
    git(&v.root, &["add", "."]);
    git(&v.root, &["commit", "-q", "-m", "the lab"]);
    git(
        &v.root,
        &["checkout", "-q", "-b", "archaeal-division/plates"],
    );
    let out = v.run_with(
        &["new", "agent", "Plate layout", "--author", "agent:claude"],
        None,
        &[(
            "CLAUDE_CODE_SESSION_ID",
            "98b826a5-8997-48d7-8bb1-ef05b362666e",
        )],
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = v.read(&v.path(&out));
    assert!(page.contains("harness: claude-code\n"), "{page}");
    assert!(
        page.contains("session_id: 98b826a5-8997-48d7-8bb1-ef05b362666e\n"),
        "{page}"
    );
    assert!(
        page.lines()
            .any(|l| l.starts_with("host: ") && l != "host: \"\""),
        "{page}"
    );
    // another harness names itself
    let out = v.run_with(
        &["new", "agent", "Other"],
        None,
        &[("YAJNA_HARNESS", "codex"), ("YAJNA_SESSION_ID", "run 7")],
    );
    let other = v.read(&v.path(&out));
    assert!(
        other.contains("harness: codex\n") && other.contains("session_id: \"run 7\"\n"),
        "{other}"
    );
    fs::remove_file(v.path(&out)).unwrap();
    // none known: left empty
    let out = v.run(&["new", "agent", "By hand"]);
    let none = v.read(&v.path(&out));
    assert!(
        none.contains("session_id: \"\"\n") && none.contains("host: \"\"\n"),
        "{none}"
    );
    fs::remove_file(v.path(&out)).unwrap();
    let out = v.run(&["validate"]);
    assert!(
        !out.stdout.contains("session_id") && !out.stdout.contains("host"),
        "{}",
        out.stdout
    );

    git(&v.root, &["add", "."]);
    git(&v.root, &["commit", "-q", "-m", "plates"]);
    let out = v.run(&["review", "open", "archaeal-division/plates"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let rev = v.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string();
    let (mut child, addr, _) = serve_writable(&v.root);
    let (status, review) = api_json(&addr, &format!("/api/reviews/{rev}"));
    assert!(status.contains("200"), "{status}");
    let s = &review["sessions"][0];
    assert_eq!(
        s["session_id"], "98b826a5-8997-48d7-8bb1-ef05b362666e",
        "{review}"
    );
    assert_eq!(s["harness"], "claude-code");
    assert_eq!(review["sessions"].as_array().unwrap().len(), 1, "{review}");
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

/// ADR-0046: an agent's phase work goes under the phase's review, which `phase start` opens
/// and `phase done` moves; another agent pre-reviews it and settles only its own threads;
/// the inbox shows it as one to sign; approving signs the conclusion its diff changed, and
/// several reviews are approved together or not at all.
#[test]
fn phase_reviews_pre_review_inbox_and_approving_several() {
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    let agent = [("YAJNA_AUTHOR", "agent:claude")];
    let reviewer = [("YAJNA_AUTHOR", "agent:claude-reviewer")];
    let commit = |msg: &str| {
        git(&root, &["add", "-A", "notes"]);
        git(&root, &["commit", "-q", "-m", msg]);
    };
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    git(&root, &["init", "-q", "-b", "main"]);
    let out = lab.run(&["new", "phase", "Phase 1: speed", "--project", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let phs = out
        .stdout
        .lines()
        .last()
        .unwrap()
        .rsplit('/')
        .next()
        .unwrap()[..19]
        .to_string();
    commit("lab");

    // an agent starting the phase opens its review; a human's start would not
    let out = lab.run_with(&["phase", "start", &phs], None, &agent);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let line = out
        .stdout
        .lines()
        .find(|l| l.contains("/reviews/REV-"))
        .expect(&out.stdout);
    let rev_path = root.join(line.trim());
    let rev = rev_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    let page = lab.read(&rev_path);
    assert!(
        page.contains("kind: phase") && page.contains(&format!("ref: {phs}")),
        "{page}"
    );
    assert!(page.contains("author: agent:claude\n"), "{page}");
    commit("start");

    // the phase's work: an experiment the agent concluded, waiting for a signature
    let out = lab.run_with(
        &[
            "new",
            "experiment",
            "Is it faster?",
            "--project",
            "PRJ-0001",
        ],
        None,
        &agent,
    );
    let exp_path = lab.path(&out);
    let exp = exp_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    let text = lab
        .read(&exp_path)
        .replace("status: planned  ", "status: concluded")
        .replace("outcome: null  ", "outcome: positive")
        .replacen("\n---\n", "\nreview: pending\n---\n", 1);
    fs::write(&exp_path, text).unwrap();
    commit("the experiment");
    // the commit did not change the phase's page, so the agent claims it (ADR-0047)
    let out = lab.run_with(&["phase", "claim", &phs], None, &agent);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = lab.run_with(&["phase", "done", &phs], None, &agent);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains(&format!("{rev}: head ")),
        "{}",
        out.stdout
    );
    // only one review of the phase
    let reviews = fs::read_dir(rev_path.parent().unwrap()).unwrap().count();
    assert_eq!(reviews, 1);
    commit("done");

    // the author cannot pre-review its own work, nor can a human pre-review
    let out = lab.run_with(&["review", "pre-review", &rev], None, &agent);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("wrote"), "{}", out.stderr);
    assert_eq!(lab.run(&["review", "pre-review", &rev]).code, 1);
    // the reviewer raises a thread and settles it; a human's thread is not its to resolve
    let out = lab.run_with(
        &["review", "comment", &rev, "say how much faster"],
        None,
        &reviewer,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(
        lab.run(&["review", "comment", &rev, "and on which data"])
            .code,
        0
    );
    let out = lab.run_with(&["review", "resolve", &rev, "T2"], None, &reviewer);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr
            .contains("only a human resolves a thread tester started"),
        "{}",
        out.stderr
    );
    // nor may the author resolve the reviewer's
    assert_eq!(
        lab.run_with(&["review", "resolve", &rev, "T1"], None, &agent)
            .code,
        1
    );
    let out = lab.run_with(
        &["review", "resolve", &rev, "T1", "it says 2x now"],
        None,
        &reviewer,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = lab.run_with(
        &[
            "review",
            "pre-review",
            &rev,
            "read the diff; the data question is for ank",
        ],
        None,
        &reviewer,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = lab.read(&rev_path);
    assert!(
        page.contains("agent:claude-reviewer pre-reviewed at ")
            && page
                .contains(": 1 thread(s) raised, 1 settled, left for the human: T2; read the diff"),
        "{page}"
    );
    // validate accepts the reviewer's resolution of its own thread
    let out = lab.run(&["validate"]);
    assert!(
        !out.stdout.contains("only a human resolves"),
        "{}",
        out.stdout
    );

    // the inbox: to sign, with what it signs, its threads and the pre-review
    let out = lab.run(&["review", "inbox"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.starts_with("To sign: ")
            && out.stdout.contains(&format!("  {rev}  "))
            && out.stdout.contains(&format!("signs {exp}\n"))
            && out
                .stdout
                .contains("threads: 1 open, 0 addressed, 0 outdated, 1 resolved")
            && out
                .stdout
                .contains("pre-reviewed by agent:claude-reviewer at "),
        "{}",
        out.stdout
    );
    let out = lab.run(&["review", "inbox", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    assert_eq!(json["reviews"][0]["group"], "sign", "{json}");
    assert_eq!(json["reviews"][0]["pre_review"]["current"], true, "{json}");
    assert_eq!(json["reviews"][0]["approvable"], false, "{json}");
    // the same for the web app
    let (mut child, addr, _) = serve_writable(&lab.root);
    let (status, served) = api_json(&addr, "/api/inbox");
    child.kill().unwrap();
    let _ = child.wait();
    assert!(status.contains("200"), "{status}");
    assert_eq!(served["reviews"][0]["id"], rev.as_str(), "{served}");
    assert_eq!(served["reviews"][0]["project"], "PRJ-0001", "{served}");
    assert!(served["reviews"][0]["version"].is_string(), "{served}");

    // a second review, ready; approving both waits for the first, so neither is approved
    let out = lab.run(&["review", "open", "HEAD~1..HEAD", "--title", "The close"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let other_path = lab.path(&out);
    let other = other_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    // its start is kept as a commit, so the page says where the range began
    let start = git(&root, &["rev-parse", "--short", "HEAD~1"]);
    assert!(lab
        .read(&other_path)
        .contains(&format!("ref: {}..HEAD\n", start.trim())));
    // a range of a project's work is limited to the project, not everyone's commits
    let out = lab.run(&[
        "review",
        "open",
        "HEAD..HEAD",
        "--project",
        "PRJ-0001",
        "--title",
        "More",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let more = lab.read(&lab.path(&out));
    assert!(
        more.contains("paths: [\"notes/projects/PRJ-0001-toy-model\"]"),
        "{more}"
    );
    fs::remove_file(lab.path(&out)).unwrap();
    let out = lab.run(&["review", "approve", &other, &rev, "fine"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("nothing approved"), "{}", out.stderr);
    assert!(lab.read(&exp_path).contains("review: pending"));
    // an agent approves nothing
    assert_eq!(
        lab.run_with(&["review", "approve", &other], None, &agent)
            .code,
        1
    );
    assert_eq!(
        lab.run(&["review", "resolve", &rev, "T2", "the toy data"])
            .code,
        0
    );
    let out = lab.run(&["review", "approve", &other, &rev, "fine"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout
            .contains(&format!("{exp}: review: approved in {rev}")),
        "{}",
        out.stdout
    );
    let page = lab.read(&exp_path);
    assert!(
        page.contains("approval: {by: tester, on: ") && page.contains(&format!(", in: {rev}}}")),
        "{page}"
    );
    assert!(lab.read(&rev_path).contains("tester approved: fine"));
    // the approval is covered by the phase's diff, which validate accepts
    let out = lab.run(&["validate"]);
    assert!(!out.stdout.contains("neither reviews"), "{}", out.stdout);
    assert_eq!(lab.run(&["review", "inbox"]).stdout, "no open reviews\n");
}

/// ADR-0046: `[review] sign` says which pages an agent wrote wait for a human.
#[test]
fn review_sign_policy_decides_what_waits_for_a_human() {
    let v = vault();
    let agent = [("YAJNA_AUTHOR", "agent:claude")];
    assert_eq!(v.run(&["new", "project", "Toy"]).code, 0);
    let out = v.run_with(
        &["new", "experiment", "Is it?", "--project", "PRJ-0001"],
        None,
        &agent,
    );
    let exp_path = v.path(&out);
    let exp = exp_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    let out = v.run_with(&["new", "agent", "work"], None, &agent);
    let ags = v.path(&out);
    let text = v.read(&ags).replace(
        "created_entities: []",
        &format!("created_entities: [{exp}]"),
    );
    fs::write(&ags, text).unwrap();
    let pending = |v: &Vault| {
        v.run(&["validate"])
            .stdout
            .contains("has no `review: pending`")
    };
    // by default a planned experiment needs no signature; a concluded one does
    assert!(!pending(&v));
    let concluded = v
        .read(&exp_path)
        .replace("outcome: null  ", "outcome: positive");
    fs::write(&exp_path, &concluded).unwrap();
    assert!(pending(&v));
    // a notebook that signs only protocols
    let cfg = v.read(&v.root.join("yajna.toml"));
    fs::write(
        v.root.join("yajna.toml"),
        format!("{cfg}\n[review]\nsign = [\"protocol\"]\n"),
    )
    .unwrap();
    assert!(!pending(&v));
    // and one that signs every experiment page
    fs::write(
        &exp_path,
        concluded.replace("outcome: positive", "outcome: null  "),
    )
    .unwrap();
    fs::write(
        v.root.join("yajna.toml"),
        format!("{cfg}\n[review]\nsign = [\"experiment\", \"pages\"]\n"),
    )
    .unwrap();
    let out = v.run(&["validate"]);
    assert!(
        out.stdout.contains("has no `review: pending`"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("[review] sign: unknown \"pages\""),
        "{}",
        out.stdout
    );
}

#[test]
fn the_inbox_asks_git_once_per_review_for_what_a_phase_changed() {
    // what a phase's review covers comes from one `git diff-tree --stdin`, not a few
    // processes per commit and per file asked twice (the report of 2026-12-16): each
    // further claimed commit costs the inbox at most its two checks, and a page changed
    // and restored within the phase is not signed, as its review shows it no diff
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    let agent = [("YAJNA_AUTHOR", "agent:claude")];
    let commit = |msg: &str| {
        git(&root, &["add", "-A", "notes"]);
        git(&root, &["commit", "-q", "-m", msg]);
        git(&root, &["rev-parse", "HEAD"]).trim().to_string()
    };
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    git(&root, &["init", "-q", "-b", "main"]);
    let id_of = |out: &Out| {
        out.stdout
            .lines()
            .last()
            .unwrap()
            .rsplit('/')
            .next()
            .unwrap()[..19]
            .to_string()
    };
    let phs = id_of(&lab.run(&["new", "phase", "Phase A", "--project", "PRJ-0001"]));
    // two concluded experiments waiting for a signature
    let pending = |title: &str| {
        let out = lab.run_with(
            &["new", "experiment", title, "--project", "PRJ-0001"],
            None,
            &agent,
        );
        let path = lab.path(&out);
        let text = lab
            .read(&path)
            .replace("status: planned  ", "status: concluded")
            .replace("outcome: null  ", "outcome: positive")
            .replacen("\n---\n", "\nreview: pending\n---\n", 1);
        fs::write(&path, &text).unwrap();
        (
            path.file_name().unwrap().to_string_lossy()[..19].to_string(),
            path,
            text,
        )
    };
    let (kept, kept_path, kept_text) = pending("Is it kept?");
    let (restored, restored_path, restored_text) = pending("Is it restored?");
    commit("lab");
    let out = lab.run_with(&["phase", "start", &phs], None, &agent);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let line = out
        .stdout
        .lines()
        .find(|l| l.contains("/reviews/REV-"))
        .expect(&out.stdout);
    let rev = line.trim().rsplit('/').next().unwrap()[..19].to_string();
    commit("start");

    let dir = root.join("notes/projects/PRJ-0001-toy-model");
    let mut n = 0;
    let mut step = |extra: &dyn Fn()| {
        n += 1;
        fs::write(dir.join(format!("f{n}.md")), format!("work {n}\n")).unwrap();
        extra();
        commit(&format!("work {n}"));
        let out = lab.run_with(&["phase", "claim", &phs], None, &agent);
        assert_eq!(out.code, 0, "{}", out.stderr);
        commit(&format!("notes {n}"));
    };
    step(&|| fs::write(&kept_path, format!("{kept_text}\nMore.\n")).unwrap());
    step(&|| fs::write(&restored_path, format!("{restored_text}\nFor a while.\n")).unwrap());
    step(&|| fs::write(&restored_path, &restored_text).unwrap());
    assert_eq!(lab.run(&["review", "update", &rev]).code, 0);
    commit("review");

    // git, counted: a wrapper first on PATH
    let shim = tempfile::tempdir().unwrap();
    let calls = shim.path().join("calls");
    let real = String::from_utf8(
        Command::new("sh")
            .args(["-c", "command -v git"])
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    fs::write(
        shim.path().join("git"),
        format!(
            "#!/bin/sh\necho \"$*\" >> {}\nexec {} \"$@\"\n",
            calls.display(),
            real.trim()
        ),
    )
    .unwrap();
    std::os::unix::fs::PermissionsExt::set_mode(
        &mut fs::metadata(shim.path().join("git")).unwrap().permissions(),
        0o755,
    );
    fs::set_permissions(
        shim.path().join("git"),
        std::os::unix::fs::PermissionsExt::from_mode(0o755),
    )
    .unwrap();
    let path = format!(
        "{}:{}",
        shim.path().display(),
        std::env::var("PATH").unwrap()
    );
    let inbox = || {
        let _ = fs::remove_file(&calls);
        let out = lab.run_with(
            &["review", "inbox", "--json"],
            None,
            &[("PATH", path.as_str())],
        );
        assert_eq!(out.code, 0, "{}", out.stderr);
        let spawned = fs::read_to_string(&calls)
            .unwrap_or_default()
            .lines()
            .count();
        (
            serde_json::from_str::<serde_json::Value>(&out.stdout).unwrap(),
            spawned,
        )
    };
    let (json, before) = inbox();
    let signs = json["reviews"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == rev.as_str())
        .unwrap()["signs"]
        .to_string();
    assert!(signs.contains(&kept), "{json}");
    assert!(!signs.contains(&restored), "{json}");
    let diff_trees = fs::read_to_string(&calls)
        .unwrap()
        .lines()
        .filter(|l| l.contains("diff-tree"))
        .count();
    assert_eq!(diff_trees, 1, "{}", fs::read_to_string(&calls).unwrap());
    // asked again with nothing moved, what git said is kept by object ID (ADR-0051): no
    // walk and no diff runs again
    let (again_json, again) = inbox();
    assert_eq!(again_json, json);
    let asked = fs::read_to_string(&calls).unwrap();
    assert!(
        !asked.contains("diff-tree") && !asked.contains("rev-list"),
        "{again} processes:\n{asked}"
    );
    assert!(
        again < before,
        "{before} git processes, then {again} with nothing moved"
    );

    // eight more claimed commits, each with its own file, and the review moved to them:
    // no more processes than the first time, whatever the number of claims
    for _ in 0..8 {
        step(&|| {});
    }
    assert_eq!(lab.run(&["review", "update", &rev]).code, 0);
    commit("review moved");
    let (_, after) = inbox();
    assert!(
        after <= before,
        "{before} git processes, then {after} with eight more claimed commits:\n{}",
        fs::read_to_string(&calls).unwrap()
    );
}

#[test]
fn a_claimed_merge_commit_signs_the_pages_it_brings_in() {
    // a merge a phase claims is its change against its first parent, as `git diff c^ c`
    // shows it: 0.54.1 asked `diff-tree --first-parent` without `-m`, which says nothing
    // about a merge, and left its pages unsigned
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    let agent = [("YAJNA_AUTHOR", "agent:claude")];
    let commit = |msg: &str| {
        git(&root, &["add", "-A", "notes"]);
        git(&root, &["commit", "-q", "-m", msg]);
    };
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    git(&root, &["init", "-q", "-b", "main"]);
    let id_of = |out: &Out| {
        out.stdout
            .lines()
            .last()
            .unwrap()
            .rsplit('/')
            .next()
            .unwrap()[..19]
            .to_string()
    };
    let phs = id_of(&lab.run(&["new", "phase", "Phase A", "--project", "PRJ-0001"]));
    let out = lab.run_with(
        &[
            "new",
            "experiment",
            "Is it merged?",
            "--project",
            "PRJ-0001",
        ],
        None,
        &agent,
    );
    let path = lab.path(&out);
    let exp = path.file_name().unwrap().to_string_lossy()[..19].to_string();
    let text = lab
        .read(&path)
        .replace("status: planned  ", "status: concluded")
        .replace("outcome: null  ", "outcome: positive")
        .replacen("\n---\n", "\nreview: pending\n---\n", 1);
    fs::write(&path, &text).unwrap();
    commit("lab");
    let out = lab.run_with(&["phase", "start", &phs], None, &agent);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let rev = out
        .stdout
        .lines()
        .find(|l| l.contains("/reviews/REV-"))
        .expect(&out.stdout)
        .trim()
        .rsplit('/')
        .next()
        .unwrap()[..19]
        .to_string();
    commit("start");

    // the experiment changes on a side branch; main moves on; the merge brings it in
    git(&root, &["checkout", "-q", "-b", "side"]);
    fs::write(&path, format!("{text}\nFrom the side.\n")).unwrap();
    commit("side");
    git(&root, &["checkout", "-q", "main"]);
    fs::write(
        root.join("notes/projects/PRJ-0001-toy-model/other.md"),
        "other\n",
    )
    .unwrap();
    commit("main moves");
    git(
        &root,
        &["merge", "-q", "--no-ff", "-m", "merge side", "side"],
    );
    let out = lab.run_with(&["phase", "claim", &phs], None, &agent);
    assert_eq!(out.code, 0, "{}", out.stderr);
    commit("claim the merge");
    assert_eq!(lab.run(&["review", "update", &rev]).code, 0);
    commit("review");

    let out = lab.run(&["review", "inbox", "--json"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let json: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let signs = json["reviews"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == rev.as_str())
        .unwrap()["signs"]
        .to_string();
    assert!(signs.contains(&exp), "{json}");
    let out = lab.run(&["review", "show", &rev, "--diff"]);
    assert!(out.stdout.contains("From the side."), "{}", out.stdout);
}

#[test]
fn a_phase_is_its_commits_and_its_review_reads_them() {
    // ADR-0047: two phases worked on in turn; each one's work is the commits that change
    // its page and those it claims, and its review reads those, not since..until
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    let agent = [("YAJNA_AUTHOR", "agent:claude")];
    let commit = |msg: &str| {
        git(&root, &["add", "-A", "notes"]);
        git(&root, &["commit", "-q", "-m", msg]);
        git(&root, &["rev-parse", "HEAD"]).trim().to_string()
    };
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    git(&root, &["init", "-q", "-b", "main"]);
    let id = |out: &Out| {
        out.stdout
            .lines()
            .last()
            .unwrap()
            .rsplit('/')
            .next()
            .unwrap()[..19]
            .to_string()
    };
    let a = id(&lab.run(&["new", "phase", "Phase A", "--project", "PRJ-0001"]));
    let b = id(&lab.run(&["new", "phase", "Phase B", "--project", "PRJ-0001"]));
    let dir = root.join("notes/projects/PRJ-0001-toy-model");
    assert!(lab
        .read(
            &dir.join("phases")
                .read_dir()
                .unwrap()
                .next()
                .unwrap()
                .unwrap()
                .path()
        )
        .contains("commits: []"));
    commit("lab");
    let review_of = |out: &Out| {
        let line = out
            .stdout
            .lines()
            .find(|l| l.contains("/reviews/REV-"))
            .expect(&out.stdout);
        line.trim().rsplit('/').next().unwrap()[..19].to_string()
    };
    let ra = review_of(&lab.run_with(&["phase", "start", &a], None, &agent));
    let rb = review_of(&lab.run_with(&["phase", "start", &b], None, &agent));
    commit("start both");

    // the work, switching between the phases; shared.md is changed by both
    let write = |f: &str, t: &str| fs::write(dir.join(f), t).unwrap();
    write("a.md", "a one\n");
    write("shared.md", "one\n");
    let c1 = commit("A: first");
    write("b.md", "b one\n");
    let exp = lab.run_with(
        &["new", "experiment", "Does B hold?", "--project", "PRJ-0001"],
        None,
        &agent,
    );
    let exp_path = lab.path(&exp);
    let exp_id = exp_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    let text = lab
        .read(&exp_path)
        .replace("status: planned  ", "status: concluded")
        .replace("outcome: null  ", "outcome: positive")
        .replacen("\n---\n", "\nreview: pending\n---\n", 1);
    fs::write(&exp_path, text).unwrap();
    let c2 = commit("B: first, with its experiment");
    write("shared.md", "one\nB\n");
    let c3 = commit("B: shared");
    write("shared.md", "one\nB\nA\n");
    write("a.md", "a one\na two\n");
    let c4 = commit("A: second");

    // the notes commit claims the code commits before it
    let out = lab.run_with(&["phase", "claim", &a, &c1[..7], &c4], None, &agent);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("A: first") && out.stdout.contains("2 commit(s) claimed"),
        "{}",
        out.stdout
    );
    let page_a = commit("notes: A");
    let out = lab.run_with(&["phase", "claim", &b, &c2, &c3], None, &agent);
    assert_eq!(out.code, 0, "{}", out.stderr);
    commit("notes: B");
    // a commit that changes the page, or one claimed already, is not claimed again
    let out = lab.run_with(&["phase", "claim", &a, &page_a, &c1], None, &agent);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("changes") && out.stdout.contains("already"),
        "{}",
        out.stdout
    );

    // phase log: A's own commits, never B's, nor the commit that planned it before its start
    let out = lab.run(&["phase", "log", &a]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("A: second  (claimed)")
            && out.stdout.contains("notes: A  (page)")
            && out.stdout.contains("start both  (page)")
            && !out.stdout.contains("B:")
            && !out.stdout.contains(" lab "),
        "{}",
        out.stdout
    );

    // A's review followed the claims: its diff holds A's files, shared.md per commit since
    // B changed it in between, and nothing of B's
    let out = lab.run(&["review", "update", &ra]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = lab.run(&["review", "show", &ra, "--diff"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.contains("+a two")
            && out
                .stdout
                .contains("b/notes/projects/PRJ-0001-toy-model/a.md"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains(&format!("shared.md at {} A: first", &c1[..7])),
        "{}",
        out.stdout
    );
    assert!(!out.stdout.contains("b one"), "{}", out.stdout);

    // approving A's review signs what A's commits changed, not B's experiment
    let out = lab.run(&["review", "inbox", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let signs = |rev: &str| {
        json["reviews"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["id"] == rev)
            .map(|r| r["signs"].to_string())
            .unwrap_or_default()
    };
    assert!(!signs(&ra).contains(&exp_id), "{json}");
    assert!(signs(&rb).contains(&exp_id), "{json}");

    // the web app reads the same files, each between its own commits
    let (mut child, addr, _) = serve_writable(&lab.root);
    let (status, served) = api_json(&addr, &format!("/api/reviews/{ra}"));
    let files = served["files"].as_array().cloned().unwrap_or_default();
    let shared: Vec<&serde_json::Value> = files
        .iter()
        .filter(|f| f["path"].as_str().unwrap().ends_with("shared.md"))
        .collect();
    let seg = shared.first().cloned().cloned();
    let (file_status, file) = match &seg {
        Some(s) => api_json(
            &addr,
            &format!(
                "/api/reviews/{ra}/file?path={}&from={}&to={}",
                s["path"].as_str().unwrap(),
                s["from"].as_str().unwrap(),
                s["to"].as_str().unwrap()
            ),
        ),
        None => (String::new(), serde_json::Value::Null),
    };
    child.kill().unwrap();
    let _ = child.wait();
    assert!(status.contains("200"), "{status}");
    // its first commit, which created the page, is the repository's first and so the base
    assert_eq!(
        served["commits"].as_array().map(Vec::len),
        Some(4),
        "{served}"
    );
    assert!(
        !files
            .iter()
            .any(|f| f["path"].as_str().unwrap().ends_with("/b.md")),
        "{served}"
    );
    assert_eq!(shared.len(), 2, "{served}");
    assert_eq!(shared[0]["to"], c1.as_str(), "{served}");
    assert!(file_status.contains("200"), "{file_status}");
    assert_eq!(file["head"], "one\n", "{file}");

    // a claimed commit that is not here fails validation
    let page = dir
        .join("phases")
        .read_dir()
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|p| p.to_string_lossy().contains(&a))
        .unwrap();
    let text = lab.read(&page).replace(
        &format!("commits: [{c1}"),
        "commits: [0123456789abcdef0123456789abcdef01234567",
    );
    fs::write(&page, text).unwrap();
    let out = lab.run(&["validate"]);
    assert!(
        out.stdout
            .contains("commits: 0123456789abcdef0123456789abcdef01234567: not a commit here"),
        "{}",
        out.stdout
    );
}

#[test]
fn proposed_decisions_and_pending_pages_are_signed_and_reviews_opened_from_the_app() {
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    let agent = [("YAJNA_AUTHOR", "agent:claude")];
    assert_eq!(lab.run(&["new", "project", "Toy model", "--code"]).code, 0);
    let dir = root.join("code/toy-model/docs/decisions");
    let adr = |n: &str, title: &str| {
        let name = format!("ADR-{n}-{}.md", title.to_lowercase().replace(' ', "-"));
        fs::write(
            dir.join(&name),
            format!("# ADR-{n}: {title}\n\nStatus: proposed\nDate: 2026-12-14\n\n## Context\n"),
        )
        .unwrap();
        let readme = lab.read(&dir.join("README.md"));
        fs::write(
            dir.join("README.md"),
            format!("{readme}| [{n}]({name}) | {title} | proposed |\n"),
        )
        .unwrap();
        format!("code/toy-model/docs/decisions/{name}")
    };
    let one = adr("0001", "Polars over pandas");
    let two = adr("0002", "One flake per project");

    // the CLI: listed, accepted by a human only, with who and when, and in the README
    let out = lab.run(&["adr", "list"]);
    assert!(
        out.stdout.contains(&one) && out.stdout.contains("PRJ-0001  Polars over pandas"),
        "{}",
        out.stdout
    );
    let out = lab.run_with(&["adr", "accept", &one], None, &agent);
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("only a human accepts a decision"),
        "{}",
        out.stderr
    );
    let out = lab.run(&["adr", "accept", &one]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        lab.read(&root.join(&one))
            .contains("Status: accepted (tester, "),
        "{}",
        lab.read(&root.join(&one))
    );
    assert!(lab
        .read(&dir.join("README.md"))
        .contains("| Polars over pandas | accepted |"));
    assert_eq!(lab.run(&["adr", "accept", &one]).code, 1);
    // the inbox lists what is still proposed
    let out = lab.run(&["review", "inbox"]);
    assert!(
        out.stdout.contains("Decisions proposed")
            && out.stdout.contains(&format!("yajna adr accept {two}")),
        "{}",
        out.stdout
    );

    // a page waiting for a signature, and a phase to review
    let out = lab.run_with(
        &[
            "new",
            "experiment",
            "Is it faster?",
            "--project",
            "PRJ-0001",
        ],
        None,
        &agent,
    );
    let exp_path = lab.path(&out);
    let exp = exp_path.file_name().unwrap().to_string_lossy()[..19].to_string();
    fs::write(
        &exp_path,
        lab.read(&exp_path)
            .replacen("\n---\n", "\nreview: pending\n---\n", 1),
    )
    .unwrap();
    let out = lab.run(&["new", "phase", "Phase 1", "--project", "PRJ-0001"]);
    let phs = lab.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string();
    git(&root, &["init", "-q", "-b", "main"]);
    git(&root, &["add", "-A"]);
    git(&root, &["commit", "-q", "-m", "lab"]);

    let (mut child, addr, token) = serve_writable(&lab.root);
    let origin = format!("http://{addr}");
    let ok = [
        ("Content-Type", "application/json"),
        ("Origin", origin.as_str()),
        ("X-Yajna-Token", token.as_str()),
    ];
    let post = |path: &str, body: &str| http(&addr, "POST", path, &ok, body);
    let (inbox_status, inbox) = api_json(&addr, "/api/inbox");
    let (no_token, _) = http(
        &addr,
        "POST",
        "/api/approve",
        &[("Content-Type", "application/json")],
        &format!(r#"{{"ids":["{exp}"]}}"#),
    );
    let signed = post("/api/approve", &format!(r#"{{"ids":["{exp}"]}}"#));
    let bogus = post("/api/decisions/accept", r#"{"paths":["notes/README.md"]}"#);
    let accepted = post(
        "/api/decisions/accept",
        &format!(r#"{{"paths":["{two}"]}}"#),
    );
    let opened = post(
        "/api/reviews",
        &format!(r#"{{"target":"{phs}","title":"From the app"}}"#),
    );
    child.kill().unwrap();
    let _ = child.wait();

    assert!(inbox_status.contains("200"), "{inbox_status}");
    assert_eq!(inbox["decisions"][0]["path"], two.as_str(), "{inbox}");
    assert_eq!(no_token, 403);
    assert_eq!(signed.0, 200, "{}", signed.1);
    assert!(
        lab.read(&exp_path).contains("review: approved")
            && lab.read(&exp_path).contains("approval: {by: tester, "),
        "{}",
        lab.read(&exp_path)
    );
    assert_eq!(bogus.0, 422, "{}", bogus.1);
    assert_eq!(accepted.0, 200, "{}", accepted.1);
    let after: serde_json::Value = serde_json::from_str(&accepted.1).unwrap();
    assert_eq!(after["decisions"], serde_json::json!([]), "{after}");
    assert!(lab
        .read(&root.join(&two))
        .contains("Status: accepted (tester, "));
    assert_eq!(opened.0, 200, "{}", opened.1);
    let review: serde_json::Value = serde_json::from_str(&opened.1).unwrap();
    assert_eq!(review["title"], "From the app", "{review}");
    assert_eq!(review["ref"], phs.as_str(), "{review}");
}

#[cfg(unix)]
#[test]
fn a_node_serves_every_notebook_with_a_home_page_on_its_socket_and_a_loopback_port() {
    use std::io::{BufRead, Read, Write};
    // a notebook with a project, its active phase, a log line, an agent at work and a
    // page waiting for a signature; running a command registers it (ADR-0032)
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
    let mut child = Command::new(env!("CARGO_BIN_EXE_yajna"))
        .args(["node", "run", "--port", "0", "--socket"])
        .arg(&socket)
        .env_remove("YAJNA_AUTHOR")
        .env("YAJNA_CACHE", lab.root.join(".cache"))
        .env("XDG_STATE_HOME", lab.root.join(".cache/state"))
        .env("XDG_CONFIG_HOME", lab.root.join(".cache/config"))
        .env("XDG_DATA_HOME", lab.root.join(".cache/data"))
        .env("YAJNA_REMEMBER_TEMP", "1")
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
    assert_eq!(info["node"], true, "{info}");
    assert!(
        on_socket.contains(r#""local":true"#) && on_socket.contains(r#""review":true"#),
        "{on_socket}"
    );
    assert_eq!(n_info["notebook"], "yajna", "{n_info}");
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
    let out = Command::new(env!("CARGO_BIN_EXE_yajna"))
        .args(["node", "url"])
        .env("XDG_STATE_HOME", lab.root.join(".cache/state"))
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
    let state = lab.root.join("hub-state");
    let st = state.to_string_lossy().to_string();
    let token = |args: &[&str]| -> String {
        let mut all = vec!["hub", "token", "new"];
        all.extend(args);
        all.extend(["--state", &st]);
        let out = Command::new(env!("CARGO_BIN_EXE_yajna"))
            .args(&all)
            .output()
            .unwrap();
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
        !Command::new(env!("CARGO_BIN_EXE_yajna"))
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
        Command::new(env!("CARGO_BIN_EXE_yajna"))
            .args(args)
            .env("YAJNA_CACHE", lab.root.join(".cache"))
            .env("XDG_STATE_HOME", lab.root.join(".cache/state"))
            .env("XDG_CONFIG_HOME", lab.root.join(".cache/config"))
            .env("YAJNA_REMEMBER_TEMP", "1")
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
    let (_, _, phone_home) = http_req(&addr, "/m/rogue/api/home", &[phone]);
    let (_, _, tablet_home) = http_req(&addr, "/m/rogue/api/home", &[tablet]);
    let (_, _, tablet_nodes) = http_req(&addr, "/api/hub/nodes", &[tablet]);
    // revoking the phone ends its requests at once
    let out = Command::new(env!("CARGO_BIN_EXE_yajna"))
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
    let out = Command::new(env!("CARGO_BIN_EXE_yajna"))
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
        info_status.contains("200") && String::from_utf8_lossy(&info).contains(r#""node":true"#),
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
    assert_eq!(written, 403);
    assert!(other.contains("403"), "{other}");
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

/// ADR-0057: `yajna log` moves the caller's own session's `active:` forward; a pending
/// session quiet for 3 days is stale, listed by `agent stale` and `new agent`, and no longer
/// covers its author's later days in the log-day check; `agent finish` closes a session,
/// dating a stale one from its last activity.
#[test]
fn sessions_are_kept_active_by_the_log_listed_when_stale_and_closed_by_a_command() {
    let v = indexed_lab();
    // a day long after the old session below went quiet, and after the check's first day
    const NOW: (&str, &str) = ("YAJNA_NOW", "2027-01-10T12:00:00Z");
    let me = [
        ("CLAUDE_CODE_SESSION_ID", "s-1"),
        ("YAJNA_AUTHOR", "agent:claude"),
        NOW,
    ];
    let anon = [("YAJNA_AUTHOR", "agent:claude"), NOW];
    let out = v.run_with(&["new", "agent", "Plate layout"], None, &me);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let mine = v.path(&out);
    let mine_id = mine.file_name().unwrap().to_string_lossy()[..19].to_string();
    assert!(v.read(&mine).contains("active: null"), "{}", v.read(&mine));

    // the log moves its own session's active:, and only with the harness's session ID
    assert_eq!(
        v.run_with(&["log", "started on the plates"], None, &me)
            .code,
        0
    );
    let page = v.read(&mine);
    let active = page
        .lines()
        .find(|l| l.starts_with("active: "))
        .unwrap()
        .to_string();
    assert!(
        active.len() > "active: null".len() && !active.contains("null"),
        "{page}"
    );
    assert_eq!(
        v.run_with(&["log", "no session known"], None, &anon).code,
        0
    );
    assert!(v.read(&mine).contains(&active));

    // another session, left open since 22 December
    let out = v.run_with(
        &["new", "agent", "Old task"],
        None,
        &[
            ("CLAUDE_CODE_SESSION_ID", "s-0"),
            ("YAJNA_AUTHOR", "agent:claude"),
            NOW,
        ],
    );
    let old = v.path(&out);
    let old_id = old.file_name().unwrap().to_string_lossy()[..19].to_string();
    let text = v.read(&old);
    let started = text.lines().find(|l| l.starts_with("started: ")).unwrap();
    fs::write(
        &old,
        text.replace(started, "started: 2026-12-22T10:00+00:00"),
    )
    .unwrap();
    let out = v.run_with(&["agent", "stale"], None, &anon);
    assert!(
        out.stdout.contains(&old_id) && !out.stdout.contains(&mine_id),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("last active 2026-12-22"),
        "{}",
        out.stdout
    );
    let out = v.run_with(&["new", "agent", "Next task"], None, &me);
    assert!(
        out.stdout.contains("stale session(s)") && out.stdout.contains(&old_id),
        "{}",
        out.stdout
    );
    fs::remove_file(v.path(&out)).unwrap();

    // a day logged long after it went quiet is not covered by it
    assert_eq!(
        v.run_with(
            &["log", "--date", "2026-12-31", "a day with no session"],
            None,
            &anon
        )
        .code,
        0
    );
    let out = v.run_with(&["validate"], None, &anon);
    assert!(
        out.stdout
            .contains("agent:claude logged on 2026-12-31 but has no session page"),
        "{}",
        out.stdout
    );
    // within 3 days of its last activity it is
    assert_eq!(
        v.run_with(
            &[
                "log",
                "--date",
                "2026-12-24",
                "--time",
                "09:00",
                "still on it"
            ],
            None,
            &anon
        )
        .code,
        0
    );
    let out = v.run_with(&["validate"], None, &anon);
    assert!(
        !out.stdout.contains("logged on 2026-12-24"),
        "{}",
        out.stdout
    );

    // closing the stale one dates it from its last activity
    let out = v.run_with(
        &[
            "agent",
            "finish",
            "--session",
            &old_id,
            "--outcome",
            "aborted",
        ],
        None,
        &anon,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = v.read(&old);
    assert!(
        page.contains("outcome: aborted") && page.contains("finished: 2026-12-22T10:00+00:00"),
        "{page}"
    );
    assert!(!v
        .run_with(&["agent", "stale"], None, &anon)
        .stdout
        .contains(&old_id));
    let out = v.run_with(&["agent", "finish", "--session", &old_id], None, &anon);
    assert_ne!(out.code, 0, "closing it twice: {}", out.stdout);

    // closing your own: found by the session ID, finished now, the closing line names it
    let out = v.run_with(&["agent", "finish", "plates laid out"], None, &me);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = v.read(&mine);
    assert!(
        page.contains("outcome: done") && !page.contains("finished: null"),
        "{page}"
    );
    assert!(
        out.stdout
            .contains(&format!("[[{mine_id}]] plates laid out")),
        "{}",
        out.stdout
    );
    let out = v.run_with(&["agent", "finish"], None, &me);
    assert_ne!(out.code, 0, "no session of mine left open: {}", out.stdout);
    let out = v.run_with(
        &[
            "agent",
            "finish",
            "--session",
            &old_id,
            "--outcome",
            "pending",
        ],
        None,
        &me,
    );
    assert!(
        out.stderr.contains("done, failed or aborted"),
        "{}",
        out.stderr
    );
}

#[test]
fn new_names_the_types_it_creates_and_no_other() {
    let v = vault();
    let help = v.run(&["new", "--help"]).stdout;
    let err = v.run(&["new", "nosuch", "x"]);
    assert_eq!(err.code, 1);
    for t in [
        "project",
        "experiment",
        "phase",
        "run",
        "analysis",
        "artifact",
        "protocol",
        "material",
        "equipment",
        "build",
        "agent",
        "doc",
    ] {
        assert!(help.contains(t), "{t} is not in {help}");
        assert!(err.stderr.contains(t), "{t} is not in {}", err.stderr);
    }
    // a review is opened with `yajna review open`
    assert!(!err.stderr.contains("review"), "{}", err.stderr);
}

#[test]
fn log_refuses_a_date_a_time_and_an_author_that_cannot_be() {
    let v = vault();
    for (args, said) in [
        (["--date", "2026-13-45"], "not a YYYY-MM-DD date"),
        (["--date", "20261021"], "not a YYYY-MM-DD date"),
        (["--time", "25:99"], "not an HH:MM time"),
        (["--time", "9:05"], "not an HH:MM time"),
        (["--author", ""], "not an author handle"),
        (["--author", "Agent Smith"], "not an author handle"),
    ] {
        let out = v.run(&[&["log", "x"][..], &args[..]].concat());
        assert_eq!(out.code, 1, "{args:?}");
        assert!(out.stderr.contains(said), "{args:?}: {}", out.stderr);
    }
    assert_eq!(fs::read_dir(v.root.join("notes/log")).unwrap().count(), 0);
    let out = v.run(&[
        "log",
        "x",
        "--date",
        "2026-10-20",
        "--time",
        "09:05",
        "--author",
        "agent:a-b",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(v
        .root
        .join("notes/log/2026/2026-10-20.agent-a-b.md")
        .is_file());
}

#[test]
fn review_resolve_takes_several_threads_or_none() {
    let v = vault();
    fs::write(v.root.join("a.txt"), "one\n").unwrap();
    git(&v.root, &["init", "-q", "-b", "main"]);
    git(&v.root, &["add", "a.txt", "notes", "yajna.toml"]);
    git(&v.root, &["commit", "-q", "-m", "lab"]);
    let out = v.run(&["review", "open", "HEAD..HEAD"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = v.path(&out);
    let id = page.file_name().unwrap().to_string_lossy()[..19].to_string();
    for t in ["first", "second", "third"] {
        assert_eq!(v.run(&["review", "comment", &id, t]).code, 0);
    }
    // one that cannot be resolved stops all of them
    let out = v.run(&["review", "resolve", &id, "T1", "T9"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("no thread T9"), "{}", out.stderr);
    assert!(v.read(&page).contains("### T1 (open)"));
    let out = v.run(&["review", "resolve", &id, "T1", "T2", "t1", "both", "fixed"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let text = v.read(&page);
    assert!(
        text.contains("### T1 (resolved)") && text.contains("### T2 (resolved)"),
        "{text}"
    );
    assert!(text.contains("### T3 (open)"), "{text}");
    assert_eq!(text.matches("resolved: both fixed").count(), 2, "{text}");
}

#[test]
fn phase_done_help_says_open_items_do_not_stop_it() {
    let v = vault();
    let help = v.run(&["phase", "done", "--help"]).stdout;
    assert!(!help.contains("once every item is ticked"), "{help}");
    assert!(
        help.contains("items still open are named, not refused"),
        "{help}"
    );
}

#[test]
fn validate_compares_decision_records_with_their_index() {
    let v = vault();
    let dir = v.root.join("docs/decisions");
    fs::create_dir_all(&dir).unwrap();
    let adr = |n: &str, status: &str| {
        fs::write(
            dir.join(format!("ADR-{n}-x.md")),
            format!("# ADR-{n}: X\n\nStatus: {status}\nDate: 2026-10-21\n"),
        )
        .unwrap()
    };
    let index = |rows: &str| {
        let head = "# Decision records\n\n| ADR | Decision | Status |\n|---|---|---|\n";
        fs::write(dir.join("README.md"), format!("{head}{rows}")).unwrap()
    };
    adr("0001", "accepted (tester, 2026-10-21)");
    adr("0002", "proposed");
    let row = |n: &str, s: &str| format!("| [{n}](ADR-{n}-x.md) | X | {s} |\n");
    // what a row says after its first word is free
    index(&(row("0001", "accepted, amended by 0002") + &row("0002", "proposed")));
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);

    index(&(row("0001", "proposed") + &row("0003", "accepted")));
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    for said in [
        "docs/decisions/ADR-0001-x.md: its status is \"accepted (tester, 2026-10-21)\", its row in README.md says \"proposed\"",
        "docs/decisions/ADR-0002-x.md: no row in docs/decisions/README.md",
        "docs/decisions/README.md: a row for ADR-0003-x.md, which does not exist",
    ] {
        assert!(out.stdout.contains(said), "{said}\n{}", out.stdout);
    }
}

#[test]
fn validate_notes_what_waits_to_be_closed_and_passes() {
    let v = vault();
    assert_eq!(v.run(&["new", "project", "Toy"]).code, 0);
    let phase = v.path(&v.run(&["new", "phase", "Setup", "--project", "PRJ-0001"]));
    let set = |p: &Path, from: &str, to: &str| {
        let text = v.read(p);
        assert!(text.contains(from), "{from} not in {text}");
        fs::write(p, text.replacen(from, to, 1)).unwrap()
    };
    set(&phase, "status: planned", "status: active");
    set(&phase, "\n## Notes", "- [x] one\n- [ ] two\n\n## Notes");
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(!out.stderr.contains("note:"), "{}", out.stderr);
    set(&phase, "- [ ] two", "- [x] two");
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    assert!(
        out.stderr.contains("close it: yajna phase done PHS-"),
        "{}",
        out.stderr
    );

    // an active experiment, and its last run a month and more ago
    let exp = v.path(&v.run(&["new", "experiment", "Q", "--project", "PRJ-0001"]));
    let id = exp.file_name().unwrap().to_string_lossy()[..19].to_string();
    set(&exp, "status: planned", "status: active");
    assert_eq!(v.run(&["new", "run", "--experiment", &id]).code, 0);
    let at = |now: &str| {
        v.run_with(&["validate"], None, &[("YAJNA_NOW", now)])
            .stderr
    };
    let run = "its last run was";
    // `created` is the day the page was made, on the clock `new` read
    assert!(!at("2026-01-01T12:00:00Z").contains(run));
    assert!(at("2099-01-01T12:00:00Z").contains(run));
}

#[test]
fn a_phase_page_belongs_under_its_projects_directory() {
    let v = vault();
    assert_eq!(v.run(&["new", "project", "Toy"]).code, 0);
    let phase = v.path(&v.run(&["new", "phase", "Setup", "--project", "PRJ-0001"]));
    let astray = v.root.join("notes/phases");
    fs::create_dir_all(&astray).unwrap();
    fs::rename(&phase, astray.join(phase.file_name().unwrap())).unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    assert!(
        out.stdout
            .contains("belongs to PRJ-0001 but is not under its directory"),
        "{}",
        out.stdout
    );
}
