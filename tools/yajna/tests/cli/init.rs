use std::fs;
use std::io::Write;
use std::path::Path;

use crate::common::*;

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
        out.stderr.contains("branch   toy/aero-map"),
        "{}",
        out.stderr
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
        dry.stdout.contains("4 pages would be migrated"),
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
    assert!(out.stderr.contains("nothing to migrate"), "{}", out.stderr);
    let text = v.read(&note);
    assert!(
        text.contains(&format!(
            "\nEXP-0002 became a date ID; data in `experiments/{n2}/results.tsv`.\n"
        )),
        "{text}"
    );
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

#[test]
fn a_notebook_in_the_temporary_directory_is_not_remembered() {
    let home = Home::new();
    let lab = vault();
    let state = home.dir.path().join("state/yajna/repos.toml");
    // as a user runs yajna: no opt-in, the notebook under the temporary directory
    let mut cmd_env = yajna(home.dir.path());
    let out = cmd_env
        .current_dir(&lab.root)
        .arg("validate")
        .env("YAJNA_CACHE", home.dir.path().join("cache"))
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
                .contains("PRO-0001 is a shared page edited on this branch; edit it on main"),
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
        out.stderr
            .contains("no split commit has the code of: RUN-20261021-000004"),
        "{}",
        out.stderr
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
        out.stderr.contains("branch   toy/aero-map"),
        "{}",
        out.stderr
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

/// ADR-0058: `--dry-run` says what would change and changes nothing.
#[test]
fn renumber_says_what_it_would_do() {
    let v = vault();
    assert_eq!(v.run(&["new", "project", "Toy"]).code, 0);
    let exp = v.path(&v.run(&["new", "experiment", "Q", "--project", "PRJ-0001"]));
    let before = snapshot(&v.root);
    let out = v.run(&["renumber", "PRJ-0001", "--dry-run"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout
            .contains("would rename notes/projects/PRJ-0001-toy -> notes/projects/PRJ-0002-toy")
            && out
                .stdout
                .contains("PRJ-0001 -> PRJ-0002: 2 files would be rewritten"),
        "{}",
        out.stdout
    );
    assert_eq!(snapshot(&v.root), before);
    let real = v.run(&["renumber", "PRJ-0001"]);
    assert!(
        real.stdout
            .contains("PRJ-0001 -> PRJ-0002: 2 files rewritten"),
        "{}",
        real.stdout
    );
    assert!(!exp.exists() && v.root.join("notes/projects/PRJ-0002-toy").is_dir());
}

#[test]
fn a_lab_inside_a_notebook_is_asked_for() {
    let v = vault();
    let inner = v.root.join("inner");
    let inner = inner.to_str().unwrap();
    let out = v.run(&["init", "lab", inner]);
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("is inside the notebook"),
        "{}",
        out.stderr
    );
    let no = v.run_with(&["init", "lab", inner], None, &[("YAJNA_ANSWERS", "n")]);
    assert_eq!((no.code, no.stderr.as_str()), (1, "error: no lab made\n"));
    assert!(!v.root.join("inner").exists());
    let yes = v.run_with(&["init", "lab", inner], None, &[("YAJNA_ANSWERS", "y")]);
    assert_eq!(yes.code, 0, "{}", yes.stderr);
    assert!(v.root.join("inner/yajna.toml").is_file());
}
