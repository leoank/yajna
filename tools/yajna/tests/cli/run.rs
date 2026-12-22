use std::fs;
use std::process::Command;

use crate::common::*;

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
