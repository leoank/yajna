use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::common::*;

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
    let out = yajna(&lab.root.join(".cache"))
        .args(["--root", wt.to_str().unwrap(), "validate"])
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
    assert_eq!(out.code, 2);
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
    assert!(out.stderr.contains("already"), "{}", out.stderr);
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
            "{id} reviews toy-model/speedup and is changes_requested with 1 thread unsettled"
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
        .stderr
        .contains("no open threads"));
    assert_eq!(lab.run(&["review", "resolve", &id, "T1"]).code, 0);
    assert_eq!(lab.run(&["review", "update", &id]).code, 0);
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
    // what lands after the approval is not merged on its strength; what comes from main, and
    // the review's own page, is not the branch's work
    let plan = ["review", "merge", &id, "--dry-run"];
    git(&root, &["commit", "-q", "--allow-empty", "-m", "on main"]);
    fs::write(root.join("code/y.py"), "c = 3\n").unwrap();
    git(&root, &["add", "code/y.py"]);
    git(&root, &["commit", "-q", "-m", "also on main"]);
    git(&wt, &["merge", "-q", "--no-edit", "main"]);
    let out = home.run(&root, &plan, &[]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    fs::write(wt.join("code/x.py"), "a = 1\nb = 30\n").unwrap();
    git(&wt, &["commit", "-q", "-am", "one more thing"]);
    let out = home.run(&root, &["review", "merge", &id], &[]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stderr
            .contains("code/x.py changed after it was approved at ")
            && out
                .stderr
                .contains(&format!("`yajna review update {id}` and approve"))
            && out.stderr.contains("--force"),
        "{}",
        out.stderr
    );
    fs::write(wt.join("code/x.py"), "a = 1\nb = 20  # measured\n").unwrap();
    git(&wt, &["commit", "-q", "-am", "back"]);
    assert_eq!(home.run(&root, &plan, &[]).code, 1);
    assert_eq!(lab.run(&["review", "update", &id]).code, 0);
    let out = lab.run(&["review", "approve", &id, "good"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    git(&wt, &["commit", "-q", "-am", "approved again"]);
    let tip = git(&wt, &["rev-parse", "HEAD"]).trim().to_string();
    let out = home.run(&root, &["review", "merge", &id], &[]);
    assert_eq!(out.code, 0, "{}{}", out.stdout, out.stderr);
    let rel_page = rev_path.strip_prefix(&wt).unwrap();
    let merged = fs::read_to_string(root.join(rel_page)).unwrap();
    assert!(
        merged.contains("status: merged            # open | ")
            && merged.contains(&format!("merge: {tip}\n"))
            && merged.contains(" tester approved at ")
            && merged.contains(": good\n- ")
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
    assert!(out.stderr.contains("already"), "{}", out.stderr);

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
                .contains("Phase 1: steps [active]\n  goal: Phase 1: steps\n"),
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
        .stderr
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

    // the phase's work: an experiment the agent concluded, waiting for a human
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
    assert!((out.stdout + &out.stderr).contains(&format!("{rev}: head ")));
    // only one review of the phase
    let reviews = fs::read_dir(rev_path.parent().unwrap()).unwrap().count();
    assert_eq!(reviews, 1);
    commit("done");

    // the author cannot pre-review its own work, nor can a human pre-review
    let out = lab.run_with(&["review", "pre-review", &rev], None, &agent);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("wrote"), "{}", out.stderr);
    assert_eq!(lab.run(&["review", "pre-review", &rev]).code, 1);
    // a review that does not say what it is is read by nobody before it does
    let out = lab.run_with(&["review", "pre-review", &rev, "read"], None, &reviewer);
    assert!(
        out.stderr.contains(&format!("yajna review overview {rev}")),
        "{}",
        out.stderr
    );
    let out = lab.run_with(&["review", "todo"], None, &agent);
    assert!(
        out.stdout.contains(&format!("{rev} has no overview")),
        "{}",
        out.stdout
    );
    assert!(lab
        .run(&["review", "inbox"])
        .stdout
        .contains("no overview: its author"));
    let said = "The fit is faster.\n\n## Look first\n- `fit.py`\n";
    for text in ["An older one", said] {
        let out = lab.run_with(&["review", "overview", &rev, "-"], Some(text), &agent);
        assert_eq!(out.code, 0, "{}", out.stderr);
    }
    let out = lab.run_with(&["review", "overview", &rev, "mine"], None, &reviewer);
    assert!(
        out.code == 1 && out.stderr.contains("comment on it instead"),
        "{}",
        out.stderr
    );
    let page = lab.read(&rev_path);
    assert!(
        page.contains("## Summary\nThe fit is faster.\n\n### Look first\n- `fit.py`\n\n## Threads"),
        "{page}"
    );
    let out = lab.run_with(&["review", "todo"], None, &agent);
    assert!(!out.stdout.contains("no overview"), "{}", out.stdout);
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
            && page.contains(": 1 thread raised, 1 settled, left for the human: T2; read the diff"),
        "{page}"
    );
    // an overview is changed without what was done to the review
    let out = lab.run_with(&["review", "overview", &rev, "Twice as fast"], None, &agent);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = lab.read(&rev_path);
    assert!(
        page.contains("## Summary\nTwice as fast\n\n- 2026-") && page.contains("; read the diff"),
        "{page}"
    );
    // validate accepts the reviewer's resolution of its own thread
    let out = lab.run(&["validate"]);
    assert!(
        !out.stdout.contains("only a human resolves"),
        "{}",
        out.stdout
    );

    // the inbox: to approve, with the pages it approves, its threads and the pre-review
    let out = lab.run(&["review", "inbox"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stdout.starts_with("To approve: ")
            && out.stdout.contains(&format!("  {rev}  "))
            && out.stdout.contains(&format!("approves {exp}\n"))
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
    assert!(
        lab.read(&rev_path).contains("tester approved at ")
            && lab.read(&rev_path).contains(": fine")
    );
    // the approval is covered by the phase's diff, which validate accepts
    let out = lab.run(&["validate"]);
    assert!(!out.stdout.contains("neither reviews"), "{}", out.stdout);
    assert_eq!(lab.run(&["review", "inbox"]).stderr, "no open reviews\n");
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
    // two concluded experiments waiting for a human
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

    // the app reads the review with one log for its commits and one for its fixes, however many
    // there are: a phase of 787 commits took it 75 s
    let out = lab.run(&["review", "comment", &rev, "Why both?"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let heads = git(
        &root,
        &["log", "--format=%H", "--grep=^work", "-3", "--reverse"],
    );
    for sha in heads.lines() {
        let out = lab.run_with(
            &["review", "address", &rev, "T1", "--commit", sha, "Done."],
            None,
            &agent,
        );
        assert_eq!(out.code, 0, "{}", out.stderr);
    }
    let _ = fs::remove_file(&calls);
    let (mut child, addr, _) = serve_writable_in(&root, &[("PATH", path.as_str())]);
    let (status, served) = api_json(&addr, &format!("/api/reviews/{rev}"));
    child.kill().unwrap();
    let _ = child.wait();
    assert!(status.contains("200"), "{status}");
    let asked = fs::read_to_string(&calls).unwrap();
    let logs = asked.lines().filter(|l| l.contains(" log ")).count();
    assert!(logs <= 2, "{logs} logs:\n{asked}");
    let subjects = |of: &str| -> Vec<String> {
        let of = served[of].as_array().unwrap().iter();
        of.map(|c| c["subject"].as_str().unwrap().to_string())
            .collect()
    };
    assert!(
        subjects("commits").contains(&"work 11".to_string()),
        "{served}"
    );
    assert_eq!(subjects("fixes"), ["work 9", "work 10", "work 11"]);
    for (fix, n) in served["fixes"].as_array().unwrap().iter().zip(9..) {
        let file = format!("notes/projects/PRJ-0001-toy-model/f{n}.md");
        assert_eq!(
            fix["files"],
            serde_json::json!([{ "status": "A", "path": file }])
        );
        assert_eq!(fix["threads"], serde_json::json!([1]));
    }
}

#[test]
fn a_review_asked_for_again_is_sent_only_when_it_changed() {
    // the app asks an open review every 4 s, and one of a long phase is megabytes
    let lab = vault();
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    git(&lab.root, &["init", "-q", "-b", "main"]);
    git(&lab.root, &["add", "notes", "yajna.toml"]);
    git(&lab.root, &["commit", "-q", "-m", "lab"]);
    let out = lab.run(&["review", "open", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let rev = lab.path(&out).file_name().unwrap().to_string_lossy()[..19].to_string();
    let (mut child, addr, _) = serve_writable(&lab.root);
    let at = format!("/api/reviews/{rev}");
    let tag = |headers: &str| {
        let line = headers
            .lines()
            .find(|l| l.to_lowercase().starts_with("etag:"));
        line.unwrap_or_default()[5..].trim().to_string()
    };
    let (first, headers, _) = http_req(&addr, &at, &[]);
    let held = format!("If-None-Match: {}", tag(&headers));
    let (again, _, nothing) = http_req(&addr, &at, &[&held]);
    let out = lab.run(&["review", "comment", &rev, "Why both?"]);
    let (changed, newer, body) = http_req(&addr, &at, &[&held]);
    child.kill().unwrap();
    let _ = child.wait();
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(first.contains("200"), "{first}");
    assert!(again.contains("304") && nothing.is_empty(), "{again}");
    assert!(changed.contains("200"), "{changed}");
    assert!(String::from_utf8_lossy(&body).contains("Why both?"));
    assert_ne!(tag(&newer), tag(&headers));
}

#[test]
fn a_merge_changes_what_it_brought_to_its_first_parent_and_nothing_else() {
    // `diff-tree -m` says a merge once against each parent: a phase that claims one, and a fix that
    // is one, showed the files of the branch it was merged into as well
    let lab = vault();
    let root = lab.root.canonicalize().unwrap();
    let agent = [("YAJNA_AUTHOR", "agent:claude")];
    let as_agent = |args: &[&str]| {
        let out = lab.run_with(args, None, &agent);
        assert_eq!(out.code, 0, "{}", out.stderr);
        out.stdout
    };
    let dir = root.join("notes/projects/PRJ-0001-toy-model");
    let commit = |file: &str| {
        fs::write(dir.join(file), "work\n").unwrap();
        git(&root, &["add", "-A", "notes"]);
        git(&root, &["commit", "-q", "-m", file]);
    };
    assert_eq!(lab.run(&["new", "project", "Toy model"]).code, 0);
    git(&root, &["init", "-q", "-b", "main"]);
    let phs = as_agent(&["new", "phase", "Phase A", "--project", "PRJ-0001"]);
    let phs = phs.trim().rsplit('/').next().unwrap()[..19].to_string();
    commit("lab.md");
    let out = as_agent(&["phase", "start", &phs]);
    let line = out.lines().find(|l| l.contains("/reviews/REV-")).unwrap();
    let rev = line.trim().rsplit('/').next().unwrap()[..19].to_string();
    commit("start.md");
    git(&root, &["checkout", "-q", "-b", "side"]);
    commit("side.md");
    git(&root, &["checkout", "-q", "main"]);
    commit("main.md");
    git(&root, &["merge", "-q", "--no-ff", "-m", "merged", "side"]);
    let merge = git(&root, &["rev-parse", "HEAD"]).trim().to_string();
    as_agent(&["phase", "claim", &phs]);
    as_agent(&["review", "comment", &rev, "Why both?"]);
    as_agent(&["review", "address", &rev, "T1", "--commit", &merge, "Done."]);

    let (mut child, addr, _) = serve_writable(&root);
    let (_, served) = api_json(&addr, &format!("/api/reviews/{rev}"));
    child.kill().unwrap();
    let _ = child.wait();
    assert_eq!(
        served["fixes"][0]["files"],
        serde_json::json!([{ "status": "A", "path": "notes/projects/PRJ-0001-toy-model/side.md" }])
    );
    let files = served["files"].to_string();
    assert!(files.contains("/side.md"), "{served}");
    assert!(!files.contains("/main.md"), "{served}");
}

#[test]
fn a_decision_opens_from_the_reviews_of_a_project_notebook() {
    // its folder in the files view has the notebook's name, which no path in the repository begins with
    let v = empty();
    let out = v.run(&[
        "init",
        "project",
        "Toy model",
        "--namespace",
        "toy",
        "--author",
        "tester",
    ]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    fs::write(
        v.root.join("docs/decisions/ADR-0002-polars.md"),
        "# ADR-0002: Polars over pandas\n\nStatus: proposed\n",
    )
    .unwrap();
    let (mut child, addr, _) = serve_writable(&v.root);
    let (_, inbox) = api_json(&addr, "/api/inbox");
    let decision = inbox["decisions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["number"] == "ADR-0002")
        .cloned()
        .unwrap_or_default();
    let file = decision["file"].as_str().unwrap_or_default();
    let (status, _) = api_json(&addr, &format!("/api/files/stat?path={file}"));
    child.kill().unwrap();
    let _ = child.wait();
    assert_eq!(file, "toy/docs/decisions/ADR-0002-polars.md", "{inbox}");
    assert!(status.contains("200"), "{status}");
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
        out.stdout.contains("A: first") && out.stderr.contains("2 commits claimed"),
        "{}",
        out.stderr
    );
    let page_a = commit("notes: A");
    let out = lab.run_with(&["phase", "claim", &b, &c2, &c3], None, &agent);
    assert_eq!(out.code, 0, "{}", out.stderr);
    commit("notes: B");
    // a commit that changes the page, or one claimed already, is not claimed again
    let out = lab.run_with(&["phase", "claim", &a, &page_a, &c1], None, &agent);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("changes") && out.stderr.contains("already"),
        "{}",
        out.stderr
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
    // a row may say more after its status, and keeps it
    let index = dir.join("README.md");
    let amended = lab.read(&index).replace(
        "| Polars over pandas | proposed |",
        "| Polars over pandas | proposed, amended by 0002 |",
    );
    fs::write(&index, amended).unwrap();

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
        .contains("| Polars over pandas | accepted, amended by 0002 |"));
    assert_eq!(lab.run(&["adr", "accept", &one]).code, 1);
    // rejected with the reason, by a human only; the record stays and the index says so
    let three = adr("0003", "Notes in a database");
    let why = "git is what\n makes them last";
    let out = lab.run_with(&["adr", "reject", &three, why], None, &agent);
    assert!(
        out.stderr.contains("only a human rejects a decision"),
        "{}",
        out.stderr
    );
    assert_eq!(lab.run(&["adr", "reject", &three, " "]).code, 2);
    let out = lab.run(&["adr", "reject", &three, why]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let record = lab.read(&root.join(&three));
    assert!(
        record.contains("\nStatus: rejected (tester, ")
            && record.contains(")\nRejected because: git is what makes them last\nDate: "),
        "{record}"
    );
    assert!(lab
        .read(&index)
        .contains("| Notes in a database | rejected |"));
    assert_eq!(
        lab.run(&["adr", "accept", &three]).code,
        1,
        "answered already"
    );
    assert_eq!(lab.run(&["validate"]).code, 0);
    // the inbox lists what is still proposed
    let out = lab.run(&["review", "inbox"]);
    assert!(
        out.stdout.contains("Decisions proposed")
            && out.stdout.contains(&format!("yajna adr accept {two}")),
        "{}",
        out.stdout
    );

    // a page waiting for a human, and a phase to review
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
    let four = adr("0004", "A service for the notes");
    let unsaid = post("/api/decisions/reject", &format!(r#"{{"path":"{four}"}}"#));
    let rejected = post(
        "/api/decisions/reject",
        &format!(r#"{{"path":"{four}","why":"too much to run"}}"#),
    );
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
    assert_eq!(
        (unsaid.0, rejected.0),
        (422, 200),
        "{}{}",
        unsaid.1,
        rejected.1
    );
    assert!(unsaid.1.contains("say why it is rejected"), "{}", unsaid.1);
    assert!(lab
        .read(&root.join(&four))
        .contains("Rejected because: too much to run"));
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
        help.contains("Items still open are named, not refused"),
        "{help}"
    );
}

#[test]
fn an_approved_review_stays_as_it_was_approved_unless_it_is_said() {
    let lab = git_lab();
    let as_agent = |args: &[&str]| lab.run_with(args, None, &[("YAJNA_AUTHOR", "agent:claude")]);
    let out = as_agent(&["review", "open", "HEAD..HEAD"]);
    assert_eq!(out.code, 2, "{}", out.stdout);
    assert!(out.stderr.contains("--about <"), "{}", out.stderr);
    let out = as_agent(&["review", "open", "HEAD..HEAD", "--about", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = lab.path(&out);
    let rev = page.file_name().unwrap().to_string_lossy()[..19].to_string();
    assert_eq!(lab.run(&["review", "approve", &rev]).code, 0);
    let head = git(&lab.root, &["rev-parse", "--short=7", "HEAD"]);
    let head = head.trim();
    let before = lab.read(&page);
    let out = lab.run(&["review", "approve", &rev]);
    assert_eq!(out.stdout, format!("{rev} is approved at {head} already\n"));
    assert_eq!(lab.read(&page), before);
    let out = lab.run(&["review", "comment", &rev, "late"]);
    assert!(out.stderr.contains("warning: "), "{}", out.stderr);
    fs::write(lab.root.join("more.txt"), "x").unwrap();
    git(&lab.root, &["add", "more.txt"]);
    git(&lab.root, &["commit", "-qm", "more"]);
    let out = lab.run(&["review", "update", &rev, "--to", "HEAD"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("was approved before this"),
        "{}",
        out.stderr
    );
    // what came since can be approved too
    let head = git(&lab.root, &["rev-parse", "--short=7", "HEAD"]);
    lab.run(&["review", "resolve", &rev, "T1"]);
    let out = lab.run(&["review", "approve", &rev, "and this"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let line = format!("tester approved at {}: and this\n", head.trim());
    assert!(lab.read(&page).contains(&line), "{}", lab.read(&page));
}

/// Text above the threads that looks like a fence, or a page that lost its threads, does not make a
/// review ready to approve.
#[test]
fn a_review_whose_threads_are_open_or_lost_is_not_approved() {
    let lab = git_lab();
    let out = lab.run(&["review", "open", "HEAD..HEAD", "--title", "Fences"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let page = lab.path(&out);
    let id = page.file_name().unwrap().to_string_lossy()[..19].to_string();
    assert_eq!(lab.run(&["review", "comment", &id, "why?"]).code, 0);
    let text = lab.read(&page);
    for above in [
        "```sh -c``` runs it",
        "````\n```\n````",
        "```\nnever closed",
    ] {
        let summary = format!("## Summary\n{above}\n");
        fs::write(&page, text.replacen("## Summary\n", &summary, 1)).unwrap();
        let out = lab.run(&["review", "approve", &id]);
        assert_eq!(out.code, 1, "{above}: {}", out.stdout);
        assert!(out.stderr.contains("T1 (open)"), "{above}: {}", out.stderr);
    }
    fs::write(&page, text.replacen("## Threads", "## Thread", 1)).unwrap();
    let out = lab.run(&["review", "approve", &id]);
    assert_eq!(out.code, 1, "{}", out.stdout);
    assert!(
        out.stderr.contains("no ## Threads section"),
        "{}",
        out.stderr
    );
}

/// What `review merge` takes for approved: a page the approval signed, not one edited after it, and
/// nothing outside the notebook, when it is in a subdirectory; an approval that names no commit, or
/// one that is gone, is said.
#[test]
fn merge_takes_only_what_the_approval_covered() {
    let home = Home::new();
    let Vault { _dir, root: top } = empty();
    let lab = Vault {
        _dir,
        root: top.join("nb"),
    };
    let make = [
        "init",
        "lab",
        "nb",
        "--namespace",
        "nb",
        "--author",
        "tester",
    ];
    assert_eq!(home.run(&top, &make, &[]).code, 0);
    let run = |args: &[&str]| home.run(&lab.root, args, &[]);
    assert_eq!(run(&["new", "project", "Toy"]).code, 0);
    let out = run(&["new", "material", "Buffer"]);
    let page = lab.root.join(out.stdout.trim());
    let pending = lab
        .read(&page)
        .replacen("\n---\n", "\nreview: pending\n---\n", 1);
    git(&top, &["init", "-q", "-b", "main"]);
    git(&top, &["add", "nb"]);
    git(&top, &["commit", "-q", "-m", "lab"]);
    git(&top, &["checkout", "-q", "-b", "work"]);
    fs::write(&page, &pending).unwrap();
    git(&top, &["commit", "-q", "-am", "a draft"]);
    let out = run(&["review", "open", "work"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let rev_page = PathBuf::from(out.stdout.lines().last().unwrap());
    let rev_page = lab.root.join(rev_page);
    let id = rev_page.file_name().unwrap().to_string_lossy()[..19].to_string();
    git(&top, &["add", "nb"]);
    git(&top, &["commit", "-q", "-m", "its review"]);
    let approve = || {
        assert_eq!(run(&["review", "update", &id]).code, 0);
        let out = run(&["review", "approve", &id]);
        assert_eq!(out.code, 0, "{}", out.stderr);
        git(&top, &["commit", "-q", "-am", "approved"]);
    };
    // merged into main, which another worktree has out
    let spot = empty();
    let main = spot.root.join("main");
    git(
        &top,
        &["worktree", "add", "-q", main.to_str().unwrap(), "main"],
    );
    let merge = || {
        home.run(
            &main.join("nb"),
            &["review", "merge", &id, "--dry-run"],
            &[],
        )
    };
    approve();
    assert!(
        lab.read(&page).contains(&format!("in: {id}")),
        "{}",
        lab.read(&page)
    );
    let out = merge();
    assert_eq!(out.code, 0, "signed, nothing else: {}", out.stderr);
    let refused = |file: &str| {
        let out = merge();
        assert_eq!(out.code, 1, "{file}: {}", out.stdout);
        let said =
            out.stderr.contains(file) && out.stderr.contains(" changed after it was approved");
        assert!(said, "{file}: {}", out.stderr);
    };
    // a body line that looks like the approval's is a change like any other
    fs::write(&page, lab.read(&page) + "review: twice the salt\n").unwrap();
    git(&top, &["commit", "-q", "-am", "edited"]);
    refused("nb/notes/materials/");
    approve();
    assert_eq!(merge().code, 0, "{}", merge().stderr);
    fs::create_dir_all(top.join("src")).unwrap();
    fs::write(top.join("src/out.py"), "x = 1\n").unwrap();
    git(&top, &["add", "src"]);
    git(&top, &["commit", "-q", "-m", "outside the notebook"]);
    refused("src/out.py");
    // an approval from before approvals named their commit, with words like one that does
    let named = regex::Regex::new(r"approved at [0-9a-f]{7,}").unwrap();
    let text = lab.read(&rev_page);
    let old = named.replace_all(&text, "approved: as bob approved at noon");
    fs::write(&rev_page, old.as_ref()).unwrap();
    git(&top, &["commit", "-q", "-am", "as before"]);
    let out = merge();
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(
        out.stderr.contains("does not name the commit"),
        "{}",
        out.stderr
    );
    let gone = named.replace_all(&text, "approved at 0123abc");
    fs::write(&rev_page, gone.as_ref()).unwrap();
    git(&top, &["commit", "-q", "-am", "rebased"]);
    let out = merge();
    assert_eq!(out.code, 1);
    assert!(
        out.stderr
            .contains("0123abc, where it was approved, is not"),
        "{}",
        out.stderr
    );
    let force = ["review", "merge", &id, "--dry-run", "--force"];
    let out = home.run(&main.join("nb"), &force, &[]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    // the way out the message names: the lost head starts no round, and the page validates
    let head = regex::Regex::new(r"(?m)^head: .*$").unwrap();
    let lost = head.replace(&gone, format!("head: 0123abc{}", "0".repeat(33)));
    fs::write(&rev_page, lost.as_ref()).unwrap();
    approve();
    let out = merge();
    assert_eq!(out.code, 0, "{}\n{}", out.stderr, lab.read(&rev_page));
}
