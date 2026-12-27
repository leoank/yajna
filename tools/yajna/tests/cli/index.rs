use std::fs;
use std::io::{Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use crate::common::*;

#[test]
fn the_index_follows_the_files_and_indexes_an_invalid_vault() {
    let v = indexed_lab();
    let out = v.run(&["index"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("11 pages"), "{}", out.stdout);
    assert!(
        out.stdout.contains("3 runs results") || out.stdout.contains("6 run results"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("2 log lines"), "{}", out.stdout);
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
        out.stderr.contains("; the site is rendered with them"),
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
        // each with a cache and a site of its own, so the two are made side by side
        let new = v.root.join(format!(".fresh-{step}"));
        let (kept, fresh) = std::thread::scope(|t| {
            let kept = t.spawn(|| render(&v.root.join(".cache"), &v.root.join(".site-kept")));
            let fresh = render(&new, &v.root.join(".site-fresh"));
            (kept.join().unwrap(), fresh)
        });
        let differ: Vec<&String> = kept
            .keys()
            .chain(fresh.keys())
            .filter(|k| kept.get(*k) != fresh.get(*k))
            .collect();
        assert!(differ.is_empty(), "after ops {ops:?}: {differ:?}");
        let _ = fs::remove_dir_all(new);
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
        yajna(&v.root.join(".cache"))
            .arg("--root")
            .arg(root)
            .args(["show", id])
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
    assert!(rows[0].ends_with("  done    0.31  0.001"), "{}", out.stdout);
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
    assert!(out.stdout.contains(" pages"), "{}", out.stdout);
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
        project.contains("<circle data-is=\"positive\""),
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
fn ids_complete_from_the_notebook_with_their_titles() {
    let (v, id, _) = reproducible_lab();
    // the shell calls back with the words typed so far; the notebook is the one it is in
    let complete = |index: &str, words: &[&str]| {
        let out = yajna(&v.root.join(".cache"))
            .current_dir(&v.root)
            .env("COMPLETE", "zsh")
            .env("_CLAP_IFS", "\n")
            .env("_CLAP_COMPLETE_INDEX", index)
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
    let out = yajna(&v.root.join(".cache"))
        .env("COMPLETE", "zsh")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stdout).starts_with("#compdef yajna"));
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
        let out = yajna(&v.root.join(".cache"))
            .current_dir(&v.root)
            .env("COMPLETE", "zsh")
            .env("_CLAP_IFS", "\n")
            .env("_CLAP_COMPLETE_INDEX", index)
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
    assert_eq!(out.code, 2);
    assert!(
        out.stderr.contains("which run? give its ID"),
        "{}",
        out.stderr
    );
}

/// ADR-0058: a list as JSON is the window the app's API answers, on stdout alone.
#[test]
fn every_list_is_a_window_as_json() {
    let v = indexed_lab();
    git(&v.root, &["init", "-q", "-b", "main"]);
    git(&v.root, &["add", "notes", "references", "yajna.toml"]);
    git(&v.root, &["commit", "-q", "-m", "lab"]);
    let exp = "EXP-20261021-000001";
    assert_eq!(v.run(&["review", "open", exp]).code, 0);
    let json = |args: &[&str]| -> serde_json::Value {
        let out = v.run(&[args, &["--json"]].concat());
        let v = serde_json::from_str(&out.stdout);
        v.unwrap_or_else(|e| panic!("{args:?}: {e}: {}{}", out.stdout, out.stderr))
    };
    for args in [
        &["tasks"][..],
        &["repos"],
        &["timeline", exp],
        &["tree", "PRJ-0001"],
        &["runs", exp],
        &["validate"],
        &["review", "list"],
        &["review", "todo"],
        &["agent", "stale"],
        &["data", "status"],
        &["data", "check"],
        &["hub", "token", "list"],
    ] {
        let l = json(args);
        let n = l["items"]
            .as_array()
            .unwrap_or_else(|| panic!("{args:?}: {l}"))
            .len();
        assert_eq!(l["total"], n, "{args:?}: {l}");
        assert!(l["next"].is_null(), "{args:?}: {l}");
    }
    let runs = json(&["runs", exp]);
    let run = &runs["items"][0];
    assert_eq!(
        (&run["type"], &run["experiment"]),
        (&"run".into(), &exp.into()),
        "{runs}"
    );
    assert!(
        run["metrics"].as_object().is_some_and(|m| !m.is_empty()),
        "{runs}"
    );
    let tree = json(&["tree", "PRJ-0001"]);
    let named = |t: &serde_json::Value| t["id"] == exp && t["runs"].is_u64();
    assert!(
        tree["items"].as_array().unwrap().iter().any(named),
        "{tree}"
    );
    // a page and a review are as the app reads them
    let page = json(&["show", exp]);
    assert_eq!(
        (&page["id"], &page["type"]),
        (&exp.into(), &"experiment".into())
    );
    assert!(
        page["fields"].is_array() && page["backlinks"].is_array(),
        "{page}"
    );
    let review = json(&["review", "list"])["items"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(json(&["review", "show", &review])["threads"].is_array());
    // an empty list is for the reader to hear of, not the pipe
    let out = v.run(&["adr", "list"]);
    assert_eq!(out.stdout, "");
    assert_eq!(out.stderr, "no proposed decisions\n");
}

/// One resolver from an ID to a page: any case, a beginning that is one page's alone, the
/// nearest when there is one, and what a page is when it is not what the command takes.
#[test]
fn an_id_is_read_the_same_by_every_command() {
    let v = indexed_lab();
    let exp = "EXP-20261021-000001";
    let show = |id: &str| v.run(&["show", id]);
    assert!(show("exp-20261021-000001").stdout.starts_with(exp));
    assert!(show("prj-0001").stdout.starts_with("PRJ-0001"));
    assert!(show("PRO").stderr.contains("error: no page PRO\n"));
    let out = show("EXP-20261021-00000");
    assert_eq!((out.code, out.stdout.as_str()), (1, ""));
    assert!(
        out.stderr
            .contains("EXP-20261021-00000 is the beginning of EXP-20261021-000001, "),
        "{}",
        out.stderr
    );
    for args in [
        &["show", "EXP-20261021-900001"][..],
        &["timeline", "EXP-20261021-900001"],
        &["runs", "EXP-20261021-900001"],
        &["approve", "EXP-20261021-900001"],
        &["phase", "log", "EXP-20261021-900001"],
        &["review", "show", "EXP-20261021-900001"],
        &["result", "--experiment", "EXP-20261021-900001"],
    ] {
        let out = v.run_with(args, Some("===RESULT=== {\"a\": 1}\n"), &[]);
        assert_eq!(out.code, 1, "{args:?}");
        assert_eq!(
            out.stderr,
            format!("error: no page EXP-20261021-900001; the nearest is {exp}\n"),
            "{args:?}"
        );
    }
    for (args, said) in [
        (
            &["tree", exp][..],
            "EXP-20261021-000001 is an experiment, not a project",
        ),
        (
            &["runs", "PRJ-0001"],
            "PRJ-0001 is a project, not an experiment",
        ),
        (
            &["phase", "log", "PRJ-0001"],
            "PRJ-0001 is a project, not a phase",
        ),
        (
            &["review", "show", exp],
            "EXP-20261021-000001 is an experiment, not a review",
        ),
        (
            &["run", "record", exp],
            "EXP-20261021-000001 is an experiment, not a run",
        ),
        (
            &["new", "experiment", "Q", "--project", exp],
            "is an experiment, not a project",
        ),
        (
            &[
                "new",
                "run",
                "--project",
                "PRJ-0001",
                "--experiment",
                "PRJ-0001",
            ],
            "PRJ-0001 is a project, not an experiment",
        ),
    ] {
        let out = v.run(args);
        assert_eq!(out.code, 1, "{args:?}");
        assert!(out.stderr.contains(said), "{args:?}: {}", out.stderr);
    }
}

/// ADR-0058: 1 is failed, 2 is a command line that cannot be right, whoever noticed; an error
/// begins `error:` and names the file it is about.
#[test]
fn errors_say_what_and_exit_codes_say_whose() {
    let v = vault();
    for args in [
        &["nosuch"][..],
        &["new", "nosuch", "x"],
        &["new"],
        &["new", "project", ""],
        &["new", "project", "X", "--kind", "code"],
        &["new", "protocol", "X", "--kind", "nosuch"],
        &["todo", "x", "--due", "nextyear"],
        &["log", "x", "--time", "25:99"],
        &["show"],
        &["tree"],
        &["runs"],
        &["result", "--experiment", "EXP-1", "--kind", "bogus"],
        &["validate", "--since", "2026-13-99"],
    ] {
        let out = v.run(args);
        assert_eq!(out.code, 2, "{args:?}: {}", out.stderr);
        assert!(
            out.stderr.starts_with("error: "),
            "{args:?}: {}",
            out.stderr
        );
        assert_eq!(out.stdout, "", "{args:?}");
    }
    let out = v.run(&["show", "PRJ-0001"]);
    assert_eq!(
        (out.code, out.stderr.as_str()),
        (1, "error: no page PRJ-0001\n")
    );
    // an io error with its path
    fs::remove_file(v.root.join("notes/tasks.md")).unwrap();
    fs::create_dir(v.root.join("notes/tasks.md")).unwrap();
    let out = v.run(&["todo", "x"]);
    assert_eq!(out.code, 1);
    assert!(out.stderr.contains("notes/tasks.md: "), "{}", out.stderr);
}

#[test]
fn completion_offers_what_each_argument_takes_in_any_case() {
    let v = indexed_lab();
    v.run(&["todo", "order plates"]);
    v.run(&["new", "agent", "A task"]);
    let out = v.run(&["new", "phase", "A phase", "--project", "PRJ-0001"]);
    let phase = v.path(&out).file_stem().unwrap().to_string_lossy()[..19].to_string();
    v.run(&["tasks"]);
    let complete = |words: &[&str]| {
        let out = yajna(&v.root.join(".cache"))
            .current_dir(&v.root)
            .env("COMPLETE", "zsh")
            .env("_CLAP_IFS", "\n")
            .env("_CLAP_COMPLETE_INDEX", (words.len() - 1).to_string())
            .arg("--")
            .args(words)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).into_owned()
    };
    let ids = |words: &[&str]| -> Vec<String> {
        complete(words)
            .lines()
            .filter(|l| !l.starts_with('-'))
            .map(|l| l.split(':').next().unwrap().to_string())
            .collect()
    };
    assert_eq!(ids(&["yajna", "phase", "log", ""]), [phase.as_str()]);
    assert_eq!(
        ids(&["yajna", "show", "phs-"]),
        [phase.replace("PHS", "phs")]
    );
    let experiments = ids(&["yajna", "result", "--experiment", ""]);
    assert!(experiments.iter().all(|e| e.starts_with("EXP-")) && !experiments.is_empty());
    let todo = complete(&["yajna", "todo", "done", ""]);
    assert!(todo.contains(":order plates"), "{todo}");
    let sessions = ids(&["yajna", "agent", "finish", "--session", ""]);
    assert!(
        !sessions.is_empty() && sessions.iter().all(|s| s.starts_with("AGS-")),
        "{sessions:?}"
    );
    assert!(complete(&["yajna", "log", "--in", ""]).contains(&v.root.display().to_string()));
    assert!(ids(&["yajna", "approve", ""]).is_empty());
    let mut pages = walk(&v.root.join("notes/projects")).into_iter();
    let exp = pages
        .find(|p| {
            p.file_name()
                .is_some_and(|n| n.to_string_lossy().starts_with("EXP-20261021-000001"))
        })
        .unwrap();
    set_field(&exp, "review", "pending");
    assert_eq!(ids(&["yajna", "approve", ""]), ["EXP-20261021-000001"]);
}

/// The menu runs what the command line runs, asks for what is missing, and says its errors on
/// stderr; left by an error it exits 1.
#[test]
fn the_menu_runs_any_command() {
    let v = indexed_lab();
    let menu = |answers: &str| v.run_with(&[], None, &[("YAJNA_ANSWERS", answers)]);
    let out = menu("index\nrepos\nquit");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("pages"), "{}", out.stdout);
    // what is missing is asked for: a required argument, a page to pick, a log line
    let out = menu("approve\nEXP-20261021-900001\nquit");
    assert!(
        out.stderr.contains("error: no page EXP-20261021-900001"),
        "{}",
        out.stderr
    );
    let out = menu("tree\nPRJ-0001\nruns\nEXP-20261021-000001\nlog\nFrom the menu\nquit");
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert!(out.stdout.contains("PRJ-0001  "), "{}", out.stdout);
    assert!(out.stdout.contains("From the menu"), "{}", out.stdout);
    // a wrong line is an error on stderr, and the menu goes on
    let out = menu("nosuch\nshow PRJ-0999\nnew nosuch x\n\nhelp\nquit");
    assert_eq!(out.code, 0);
    for said in [
        "unrecognized subcommand 'nosuch'",
        "error: no page PRJ-0999",
        "error: invalid",
    ] {
        assert!(out.stderr.contains(said), "{said}: {}", out.stderr);
    }
    assert!(
        out.stdout.starts_with("A notebook for work"),
        "{}",
        out.stdout
    );
    // each line names its author; a new notebook is made as from the shell
    let out = menu("log --author agent:menu said\ninit project Inner\nquit");
    assert!(
        out.stdout.contains("agent-menu.md"),
        "{}{}",
        out.stdout,
        out.stderr
    );
    // the answers end: that is an error, not a quiet end
    assert_eq!(menu("tasks").code, 1);
}

/// Every command that takes an ID reads it as typed: in lower case, or by its beginning.
#[test]
fn ids_in_lower_case_work_where_a_page_is_no_argument_of_its_own() {
    let v = indexed_lab();
    git(&v.root, &["init", "-q", "-b", "main"]);
    git(&v.root, &["add", "notes", "yajna.toml"]);
    git(&v.root, &["commit", "-q", "-m", "lab"]);
    for args in [
        &["renumber", "prj-0001", "--dry-run"][..],
        &["review", "open", "exp-20261021-000001"],
        &["sync", "prj-0001", "--dry-run"],
    ] {
        let out = v.run(args);
        assert_eq!(out.code, 0, "{args:?}: {}", out.stderr);
    }
    let out = v.run(&["sync", "DOC-20261021-900001"]);
    assert_eq!((out.code, out.stderr.contains("no page DOC-")), (1, true));
}

/// A run may belong to an experiment of another notebook, which is not looked for here.
#[test]
fn a_run_of_another_notebooks_experiment_keeps_its_namespace() {
    let v = vault();
    v.run(&["new", "project", "P"]);
    let exp = "l3/EXP-20261021-000001";
    let out = v.run(&["new", "run", "--experiment", exp, "--project", "PRJ-0001"]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    let line = format!("\nexperiment: {exp}\n");
    assert!(v.read(&v.path(&out)).contains(&line));
}

/// Every file a command writes is named, and nothing to do is said (docs/style.md).
#[test]
fn what_is_written_is_named_and_nothing_to_do_is_said() {
    let v = vault();
    let out = v.run(&["new", "project", "Toy model", "--code"]);
    for file in [
        "flake.nix",
        "README.md",
        "docs/architecture.md",
        "docs/decisions/README.md",
    ] {
        let said = format!("note: created code/toy-model/{file}\n");
        assert!(out.stderr.contains(&said), "{file}: {}", out.stderr);
    }
    let out = v.run(&["new", "phase", "P", "--project", "PRJ-0001"]);
    assert_eq!(out.stderr, "note: listed under PRJ-0001's Progress\n");
    git(&v.root, &["init", "-q"]);
    for (args, said) in [
        (
            &["run", "clean", "--dry-run"][..],
            "no worktrees of runs here\n",
        ),
        (&["migrate-lines", "--dry-run"], "no lines to move\n"),
    ] {
        let out = v.run(args);
        assert_eq!((out.code, out.stderr.as_str()), (0, said), "{args:?}");
    }
    // no citations are an empty array to who reads JSON
    let out = v.run(&["checkrefs", "prj-0001", "--json"]);
    assert_eq!((out.code, out.stdout.trim()), (0, "[]"), "{}", out.stderr);
    fs::create_dir_all(v.root.join("references")).unwrap();
    let bib = v.root.join("references/library.bib");
    fs::write(bib, "@article{lee2024, title={Heat}, year={2024}}\n").unwrap();
    let out = v.run(&["ref", "lee2024", "--note"]);
    assert_eq!(
        out.stdout.lines().last(),
        Some("notes/references/lee2024.md")
    );
}

/// The cache files of a notebook whose name begins so.
fn caches(v: &Vault, begins: &str) -> Vec<std::path::PathBuf> {
    let all = walk(&v.root.join(".cache")).into_iter();
    let its = |p: &std::path::PathBuf| {
        let name = p.file_name().unwrap().to_string_lossy().into_owned();
        name.starts_with(begins) && name.ends_with(".sqlite")
    };
    let mut all: Vec<_> = all.filter(its).collect();
    // the one used last is last: before the vault was in git its index had another name
    all.sort_by_key(|p| fs::metadata(p).unwrap().modified().unwrap());
    all
}

/// Write over a page that opening the database does not touch: the root of `table`.
fn damage(path: &std::path::Path, table: &str) {
    let conn = rusqlite::Connection::open(path).unwrap();
    conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()))
        .unwrap();
    let size: i64 = conn
        .query_row("PRAGMA page_size", [], |r| r.get(0))
        .unwrap();
    let find = "SELECT rootpage FROM sqlite_master WHERE name = ?1";
    let root: i64 = conn.query_row(find, [table], |r| r.get(0)).unwrap();
    drop(conn);
    let mut f = fs::OpenOptions::new().write(true).open(path).unwrap();
    f.seek(SeekFrom::Start(((root - 1) * size) as u64)).unwrap();
    f.write_all(&vec![0xff; size as usize]).unwrap();
}

#[test]
fn a_damaged_index_is_started_again_and_one_that_is_locked_is_left() {
    let v = git_lab();
    let tree = v.run(&["tree", "PRJ-0001"]).stdout;
    let index = caches(&v, "index-").pop().unwrap();
    // by whichever command meets it
    for (table, args) in [
        ("manifest", &["tree", "PRJ-0001"][..]),
        ("manifest", &["index"]),
        // which an update does not read, so only the command that looks at all of it finds it
        ("pcitation", &["index"]),
    ] {
        damage(&index, table);
        let out = v.run(args);
        assert_eq!(out.code, 0, "{table}: {}", out.stderr);
        assert!(
            out.stderr.contains("was damaged and is started again"),
            "{table}: {}",
            out.stderr
        );
        assert_eq!(v.run(&["tree", "PRJ-0001"]).stdout, tree);
    }
    // damage that a query meets after the update: nobody is told less than there is without a word
    damage(&index, "plink");
    let out = v.run(&["show", "PRJ-0001"]);
    assert!(
        out.code == 1 && out.stderr.contains("run it again"),
        "{}{}",
        out.stdout,
        out.stderr
    );
    assert_eq!(v.run(&["show", "PRJ-0001"]).code, 0);
    fs::write(&index, "this is no database, and is longer than a header of one hundred bytes would be, so that it is read").unwrap();
    assert_eq!(v.run(&["tree", "PRJ-0001"]).stdout, tree);

    // somebody writes for longer than anybody waits: that is an error, and the file is theirs still
    let conn = rusqlite::Connection::open(&index).unwrap();
    conn.execute_batch("CREATE TABLE mine(x); BEGIN IMMEDIATE; INSERT INTO mine VALUES (1);")
        .unwrap();
    let page = first_md(&v.root.join("notes/projects/PRJ-0001-toy"));
    fs::write(&page, v.read(&page) + "\nmore\n").unwrap();
    let out = v.run(&["tree", "PRJ-0001"]);
    assert!(
        out.code == 1 && out.stderr.contains("locked"),
        "{}{}",
        out.stdout,
        out.stderr
    );
    conn.execute_batch("COMMIT").unwrap();
    let kept: i64 = conn
        .query_row("SELECT count(*) FROM mine", [], |r| r.get(0))
        .unwrap();
    assert_eq!(kept, 1);
    assert_eq!(v.run(&["tree", "PRJ-0001"]).code, 0);
}

#[test]
fn a_damaged_history_is_started_again() {
    let v = git_lab();
    let phase = v.run(&["new", "phase", "A curve", "--project", "PRJ-0001"]);
    let name = Path::new(phase.stdout.trim()).file_name().unwrap();
    let id = name.to_string_lossy()[.."PHS-20261021-000001".len()].to_string();
    assert_eq!(v.run(&["phase", "start", &id]).code, 0);
    git(&v.root, &["add", "-A"]);
    git(&v.root, &["commit", "-q", "-m", "a phase"]);
    let log = v.run(&["phase", "log", &id]).stdout;
    assert!(log.contains("a phase"), "{log}");
    let Some(history) = caches(&v, "git-").pop() else {
        panic!("no history was kept")
    };
    // one an earlier version kept goes once nobody has used it for a day; one of another repository stays
    let name = history.file_name().unwrap().to_string_lossy();
    let old = history.with_file_name(name.replace("git-2-", "git-"));
    let others = history.with_file_name("git-0123456789abcdef.sqlite");
    let fresh = history.with_file_name(name.replace("git-2-", "git-1-"));
    let before = std::time::SystemTime::now() - std::time::Duration::from_secs(2 * 86_400);
    for (path, at) in [
        (&old, before),
        (&others, before),
        (&fresh, std::time::SystemTime::now()),
    ] {
        fs::write(path, "").unwrap();
        let f = fs::File::options().write(true).open(path).unwrap();
        f.set_modified(at).unwrap();
    }
    assert_eq!(v.run(&["index"]).code, 0);
    assert_eq!(
        [&old, &others, &fresh].map(|p| p.exists()),
        [false, true, true]
    );
    fs::remove_file(&others).unwrap();
    fs::remove_file(&fresh).unwrap();
    damage(&history, "commit_info");
    // what cannot be read of it is asked of git
    let out = v.run(&["phase", "log", &id]);
    assert_eq!((out.code, out.stdout), (0, log));
    assert!(
        out.stderr.contains("was damaged and is started again"),
        "{}",
        out.stderr
    );
    // and it is kept anew, and looked over by the command that looks
    assert_eq!(v.run(&["phase", "log", &id]).code, 0);
    damage(&history, "commit_info");
    let out = v.run(&["index"]);
    assert!(
        out.code == 0 && out.stderr.contains("was damaged and is started again"),
        "{}",
        out.stderr
    );
}
