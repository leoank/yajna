use std::fs;
use std::path::Path;
use std::process::Stdio;

use crate::common::*;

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
    assert_eq!(out.code, 2);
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
    assert_eq!(v.run(&["new", "protocol", "P", "--code"]).code, 2);
}

#[test]
fn missing_project_is_an_error() {
    let v = vault();
    let out = v.run(&["new", "experiment", "E", "--project", "PRJ-0042"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("PRJ-0042"));
    let out = v.run(&["new", "experiment", "E"]);
    assert_eq!(out.code, 2);
    assert!(out.stderr.contains("--project"));
}

#[test]
fn flags_a_type_has_no_field_for_are_errors() {
    let v = vault();
    // a project has no kind: --kind used to be dropped silently
    let out = v.run(&["new", "project", "P", "--kind", "code"]);
    assert_eq!(out.code, 2);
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
    assert_eq!(out.code, 2);
    assert!(
        out.stderr
            .contains("--kind does not apply to experiment pages"),
        "{}",
        out.stderr
    );
    let out = v.run(&["new", "protocol", "Pr", "--project", "PRJ-0001"]);
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("--project does not apply"),
        "{}",
        out.stderr
    );

    // a kind outside the schema fails here, not at the next validate
    let out = v.run(&["new", "run", "--project", "PRJ-0001", "--kind", "compte"]);
    assert_eq!(out.code, 2);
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
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("[possible values: bench, compute"),
        "{}",
        out.stderr
    );
    let out = v.run(&["import", "benchling", "nothing", "--status", "done"]);
    assert_eq!(out.code, 2);
    assert!(
        out.stderr
            .contains("[possible values: planned, active, paused, concluded, abandoned]"),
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
            && page.contains("script: notes/projects/PRJ-0001-p/runs/run.sh "),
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
        2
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
    assert!(out.stdout.contains("YAJNA_AUTHOR=agent:"));
    let out = v.run(&["skill"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    // the core last, after the references it names
    let skill = v.root.join(".claude/skills/yajna");
    assert_eq!(
        out.stdout.lines().last(),
        Some(".claude/skills/yajna/SKILL.md")
    );
    let core = v.read(&skill.join("SKILL.md"));
    assert!(core.lines().count() < 160, "{} lines", core.lines().count());
    let named = regex::Regex::new(r"`(?:references/)?([a-z-]+\.md)`").unwrap();
    let mut named: Vec<&str> = named
        .captures_iter(&core)
        .map(|c| c.get(1).unwrap().as_str())
        .collect();
    named.sort();
    named.dedup();
    let mut there: Vec<String> = fs::read_dir(skill.join("references"))
        .unwrap()
        .map(|f| f.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    there.sort();
    assert_eq!(named, there, "the core names each reference");
    // again: what changed is written, what this version no longer has goes, what is theirs stays
    let runs = skill.join("references/runs.md");
    let own = v.read(&runs);
    fs::write(&runs, "old").unwrap();
    fs::write(skill.join("references/gone.md"), &own).unwrap();
    fs::write(skill.join("references/theirs.md"), "# Ours\n").unwrap();
    let out = v.run(&["skill"]);
    assert_eq!(
        out.stdout.lines().collect::<Vec<_>>(),
        [
            ".claude/skills/yajna/references/runs.md",
            ".claude/skills/yajna/SKILL.md"
        ]
    );
    assert_eq!(v.read(&runs), own);
    assert!(!skill.join("references/gone.md").exists(), "{}", out.stderr);
    assert!(skill.join("references/theirs.md").exists());
    // a teacher's skill is beside it; how to teach is what the binary prints
    let teaches = v.root.join(".claude/skills/learn");
    assert!(teaches.join("SKILL.md").is_file() && !teaches.join("method").exists());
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
        out.stdout.contains("2 lines moved out") || out.stdout.contains("line moved out"),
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
        out.stdout.contains("3 lines moved into 3 pages"),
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
        out.stdout.contains("0 lines moved into 0 pages"),
        "{}",
        out.stdout
    );
}

fn regex_lite(text: &str, needle: &str) -> bool {
    text.contains(needle) && text.trim().ends_with(".md")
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
    assert_eq!(v.run(&["validate", "--since", "21-10-2026"]).code, 2);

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
        project.contains("<circle class=\"draft\" data-is=\"positive\"")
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
        project.contains("<circle data-is=\"positive\"") && !project.contains(">draft</span>"),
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
        yajna(&v.root.join(".cache"))
            .arg("--root")
            .arg(&v.root)
            .args(args)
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

#[test]
fn new_names_the_types_it_creates_and_no_other() {
    let v = vault();
    let help = v.run(&["new", "--help"]).stdout;
    let err = v.run(&["new", "nosuch", "x"]);
    assert_eq!(err.code, 2);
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

    // nor does the index's or the record's own style matter
    fs::write(
        dir.join("README.md"),
        "| Status | ADR | By |\n|---|---|---|\n| **Accepted** | [1](./ADR-0001-x.md) | a |\n| proposed | [2](ADR-0002-x.md#x) | b |\n",
    )
    .unwrap();
    let record = dir.join("ADR-0002-x.md");
    fs::write(&record, "# ADR-0002: X\n\n- **Status:** proposed\n").unwrap();
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);
    fs::write(&record, "# ADR-0002: X\n\n- **Status:** accepted\n").unwrap();
    assert_eq!(v.run(&["validate"]).code, 1);
    adr("0002", "proposed");

    // a pipe in a cell is text
    let piped = "| [0001](ADR-0001-x.md) | a \\| b | accepted |\n";
    index(&(piped.to_string() + &row("0002", "proposed")));
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 0, "{}", out.stdout);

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

#[test]
fn a_date_in_the_frontmatter_is_a_day_that_exists() {
    let v = vault();
    fs::create_dir_all(v.root.join("references")).unwrap();
    fs::write(v.root.join("references/library.bib"), BIB).unwrap();
    fs::write(
        v.root.join("yajna.toml"),
        "shape = \"lab\"\nauthor = \"tester\"\nvault = \"notes\"\ntimezone = \"UTC\"\nbibliography = \"references/library.bib\"\n",
    )
    .unwrap();
    let out = v.run(&["ref", "shih2015cloning", "--note"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let note = v.root.join("notes/references/shih2015cloning.md");
    assert_eq!(v.run(&["new", "project", "Toy"]).code, 0);
    for page in [
        note,
        v.path(&v.run(&["new", "doc", "Minutes"])),
        v.path(&v.run(&["new", "phase", "Setup", "--project", "PRJ-0001"])),
    ] {
        assert_eq!(v.run(&["validate"]).code, 0);
        let text = v.read(&page);
        let day = text
            .lines()
            .find_map(|l| l.strip_prefix("created: "))
            .unwrap();
        let bad = text.replacen(&format!("created: {day}"), "created: 2026-13-45", 1);
        fs::write(&page, bad).unwrap();
        let out = v.run(&["validate"]);
        assert_eq!(out.code, 1, "{}", page.display());
        assert!(
            out.stdout.contains("created: \"2026-13-45\""),
            "{}",
            out.stdout
        );
        fs::write(&page, text).unwrap();
    }
}

/// A problem is said as a compiler says it, `path:line: what`, a file's together, and counted.
#[test]
fn validate_says_where_each_problem_is() {
    let v = vault();
    let page = v.path(&v.run(&["new", "project", "Toy"]));
    let rel = "notes/projects/PRJ-0001-toy/README.md";
    let links = "\nSee [[EXP-nope]] and\n[[EXP-20261021-zzzzzz]].\n";
    let dated = |day: &str| {
        let text = v.read(&page).replace("status: active", "status: bogus");
        let made = text
            .lines()
            .find(|l| l.starts_with("created: "))
            .unwrap()
            .to_string();
        text.replace(&made, &format!("created: {day}"))
            .replace(links, "")
            + links
    };
    let text = dated("2026-12-23");
    fs::write(&page, &text).unwrap();
    fs::write(v.root.join("notes/protocols/jotted.md"), "# A protocol\n").unwrap();
    let line = |has: &str| text.lines().position(|l| l.contains(has)).unwrap() + 1;
    let out = v.run(&["validate"]);
    assert_eq!(out.code, 1);
    let said: Vec<&str> = out.stdout.lines().collect();
    for want in [
        format!("{rel}:{}: status: \"bogus\" is not one of", line("status:")),
        format!(
            "{rel}:{}: malformed link [[EXP-nope]]",
            line("[[EXP-nope]]")
        ),
        format!(
            "{rel}:{}: link to unknown id EXP-20261021-zzzzzz",
            line("zzzzzz")
        ),
        "notes/protocols/jotted.md: no frontmatter, so it is not a page".to_string(),
    ] {
        assert!(
            said.iter().any(|l| l.starts_with(&want)),
            "{want}\n{}",
            out.stdout
        );
    }
    assert_eq!(said.last(), Some(&"4 problems in 2 files, 1 page checked"));
    let json = v.run(&["validate", "--json"]).stdout;
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(json["total"], 4, "{json}");
    let there = |p: &serde_json::Value| p["path"] == rel && p["line"] == line("zzzzzz");
    assert!(
        json["items"].as_array().unwrap().iter().any(there),
        "{json}"
    );
    // a page from before the rule keeps its malformed link
    fs::write(&page, dated("2026-12-21")).unwrap();
    assert!(!v.run(&["validate"]).stdout.contains("malformed"));
}

/// A page `yajna result` makes is what `yajna new run` makes, filled in: the template's
/// sections, or those of the notebook's own template (cleanup 2.12).
#[test]
fn a_result_fills_the_run_template() {
    let v = vault();
    v.run(&["new", "project", "P"]);
    v.run(&["new", "experiment", "E", "--project", "PRJ-0001"]);
    let result = |text: &str| {
        let args = ["result", "--experiment", "exp-20261021-000001", "--note"];
        v.run_with(&[&args[..], &["three plates"]].concat(), Some(text), &[])
    };
    let one = "===RESULT=== {\"loss\": 0.5}\n";
    let out = result(&format!("{one}{one}"));
    assert_eq!(out.code, 1);
    assert!(
        out.stderr.contains("a run has one result"),
        "{}",
        out.stderr
    );
    let page = v.read(&v.path(&result(one)));
    for want in [
        "\nexperiment: EXP-20261021-000001\n",
        "\nasks: null ",
        "\nfound: loss 0.5\n",
        "\nstatus: done\n",
        "\n## Result\n\n| Key | Value |\n|-----|-------|\n| loss | 0.5 |\n\n## Notes\nthree plates\n",
        "\n## Reproduce\n",
    ] {
        assert!(page.contains(want), "{want}: {page}");
    }
    let own = v.root.join(".yajna/templates");
    fs::create_dir_all(&own).unwrap();
    let text = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../templates/run.md"
    ));
    let text = text.unwrap();
    let (head, _) = text.split_once("\n## Notes").unwrap();
    fs::write(own.join("run.md"), format!("{head}\n## Ours\n")).unwrap();
    let page = v.read(&v.path(&result(one)));
    assert!(page.contains("\n## Ours\n\n## Result\n"), "{page}");
    assert!(page.ends_with("\n## Notes\nthree plates\n"), "{page}");
}

#[test]
fn a_title_already_taken_and_a_session_of_a_human_are_said_at_once() {
    let v = vault();
    v.run(&["new", "project", "Toy model"]);
    let out = v.run(&["new", "project", "toy model"]);
    assert_eq!(out.code, 0);
    assert!(
        out.stderr.contains("warning: PRJ-0001 has this title too"),
        "{}",
        out.stderr
    );
    // another type, or another project's, is no duplicate
    let out = v.run(&["new", "material", "Toy model"]);
    assert_eq!(out.stderr, "");
    let out = v.run(&["new", "agent", "A task"]);
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("a session page is an agent's"),
        "{}",
        out.stderr
    );
}
