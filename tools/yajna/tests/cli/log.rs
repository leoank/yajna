use std::fs;

use crate::common::*;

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
    assert!(out.stderr.contains("nothing added"), "{}", out.stderr);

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
        &["new", "agent", "Other", "--author", "agent:codex"],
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
    let out = v.run(&["new", "agent", "By hand", "--author", "agent:claude"]);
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
    let out = v.run(&[
        "review",
        "open",
        "archaeal-division/plates",
        "--about",
        "PRJ-0001",
    ]);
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
        out.stderr.contains("left open with nothing for 3 days") && out.stderr.contains(&old_id),
        "{}",
        out.stderr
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
        out.stderr.contains("done, failed, aborted"),
        "{}",
        out.stderr
    );
}

#[test]
fn log_refuses_a_date_a_time_and_an_author_that_cannot_be() {
    let v = vault();
    for (args, said) in [
        (["--date", "2026-13-45"], "a day is YYYY-MM-DD"),
        (["--date", "20261021"], "a day is YYYY-MM-DD"),
        (["--time", "25:99"], "a time is HH:MM"),
        (["--time", "9:05"], "a time is HH:MM"),
    ] {
        let out = v.run(&[&["log", "x"][..], &args[..]].concat());
        assert_eq!(out.code, 2, "{args:?}");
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

/// `--author` is one option of `yajna`, wherever it stands and whatever the command writes.
#[test]
fn author_is_one_option_of_every_command() {
    let v = vault();
    let by = |args: &[&str]| {
        let out = v.run(args);
        assert_eq!(out.code, 0, "{args:?}: {}", out.stderr);
        out
    };
    let page = v.path(&by(&["--author", "ada", "new", "project", "Toy"]));
    assert!(v.read(&page).contains("author: ada\n"));
    let page = v.path(&by(&[
        "new",
        "phase",
        "Setup",
        "--project",
        "PRJ-0001",
        "--author",
        "agent:x",
    ]));
    assert!(v.read(&page).contains("author: agent:x\n"));
    by(&["log", "one", "--author", "agent:x"]);
    by(&["--author", "agent:x", "log", "two"]);
    let log = v.root.join("notes/log/2026/2026-10-21.agent-x.md");
    let log = if log.is_file() {
        log
    } else {
        first_md(&v.root.join("notes/log"))
    };
    let text = v.read(&log);
    assert!(text.contains(" one\n") && text.contains(" two\n"), "{text}");
    // a subcommand after the option is still the subcommand
    by(&["todo", "water the plates"]);
    by(&["todo", "--author", "ada", "done", "water"]);
    assert!(v
        .read(&v.root.join("notes/tasks.md"))
        .contains("- [x] water the plates"));
    // the review a phase opens is its starter's
    git(&v.root, &["init", "-q", "-b", "main"]);
    git(&v.root, &["add", "notes", "yajna.toml"]);
    git(&v.root, &["commit", "-q", "-m", "lab"]);
    let id = page.file_name().unwrap().to_string_lossy()[..19].to_string();
    by(&["phase", "start", &id, "--author", "agent:x"]);
    let reviews = page.parent().unwrap().with_file_name("reviews");
    assert!(v.read(&first_md(&reviews)).contains("author: agent:x\n"));
    // what is no handle is a mistake on the command line
    for bad in ["", "Agent Smith", "agent:"] {
        let out = v.run(&["log", "x", "--author", bad]);
        assert_eq!(out.code, 2, "{bad:?}");
        assert!(
            out.stderr.contains("a handle is lowercase letters"),
            "{}",
            out.stderr
        );
    }
}

#[test]
fn tasks_mark_what_is_done_and_line_up() {
    let v = vault();
    v.run(&[
        "new",
        "project",
        "A project with a long enough name to push the column",
    ]);
    v.run(&["todo", "order plates"]);
    v.run(&["todo", "order tips"]);
    v.run(&["tasks"]);
    v.run(&["todo", "done", "plates"]);
    let page = first_md(&v.root.join("notes/projects"));
    let text = v.read(&page) + "\n- [ ] on the page\n";
    fs::write(&page, text).unwrap();
    let out = v.run(&["tasks", "--done"]);
    let lines: Vec<&str> = out.stdout.lines().collect();
    let of = |what: &str| *lines.iter().find(|l| l.contains(what)).unwrap();
    assert!(of("order plates")
        .trim_start()
        .split(' ')
        .next()
        .unwrap()
        .ends_with('x'));
    let at = |what: &str| of(what).find(what).unwrap();
    assert_eq!(at("order plates"), at("order tips"), "{}", out.stdout);
    let label = of("on the page").find("[PRJ-0001]").unwrap();
    assert!(of("order tips")[..label]
        .trim_end()
        .ends_with(|c: char| c.is_ascii_digit()));
}

/// A notebook in a temporary directory is in no list; the lists that leave it out say so.
#[test]
fn a_temporary_notebook_says_why_it_is_not_listed() {
    let v = vault();
    for args in [&["repos"][..], &["tasks", "--all"]] {
        let mut cmd = v.command();
        cmd.env_remove("YAJNA_REMEMBER_TEMP");
        cmd.arg("--root").arg(&v.root).args(args);
        let out = cmd.output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(
            said.contains("is in a temporary directory, so it is not"),
            "{args:?}: {said}"
        );
    }
}

/// A todo is overdue by the notebook's calendar, as its due date is, not by the machine's.
#[test]
fn overdue_is_by_the_notebooks_own_day() {
    let v = vault();
    let cfg = v.root.join("yajna.toml");
    let zone = regex::Regex::new(r#"(?m)^timezone = .*$"#).unwrap();
    let text = v.read(&cfg);
    // noon in London is the next day on Kiritimati, fourteen hours ahead
    let text = zone.replace(&text, "timezone = \"Pacific/Kiritimati\"");
    assert!(text.contains("Kiritimati"), "{text}");
    fs::write(&cfg, text.as_ref()).unwrap();
    let now = [
        ("YAJNA_NOW", "2026-12-22T12:00:00Z"),
        ("YAJNA_FIXED_TIME", ""),
    ];
    let out = v.run_with(
        &["todo", "water the plates", "--due", "2026-12-22"],
        None,
        &now,
    );
    assert_eq!(out.code, 0, "{}", out.stderr);
    let out = v.run_with(&["tasks"], None, &now);
    assert!(out.stdout.contains("1! "), "{}", out.stdout);
}

/// A heading in a code block of tasks.md belongs to the code: the todo after it is the project's.
#[test]
fn a_todo_after_a_code_block_is_still_its_projects() {
    let v = vault();
    v.run(&["new", "project", "Plates"]);
    assert_eq!(v.run(&["todo", "first", "--in", "PRJ-0001"]).code, 0);
    let tasks = v.root.join("notes/tasks.md");
    fs::write(&tasks, v.read(&tasks) + "```sh\n## a comment\n```\n").unwrap();
    assert_eq!(v.run(&["todo", "after", "--in", "PRJ-0001"]).code, 0);
    let out = v.run(&["tasks", "--in", "PRJ-0001"]);
    assert!(
        out.stdout.contains("after"),
        "{}\n{}",
        out.stdout,
        v.read(&tasks)
    );
}

#[test]
fn a_notebook_with_several_checkouts_is_written_where_it_can_and_where_it_is_told() {
    let home = Home::new();
    let lab = vault();
    let real = lab.root.canonicalize().unwrap();
    git(&real, &["init", "-q", "-b", "main"]);
    git(&real, &["add", "-A"]);
    git(&real, &["commit", "-q", "-m", "lab"]);
    let near = empty();
    let near = near.root.canonicalize().unwrap();
    let clone = near.join("clone");
    let to = clone.to_str().unwrap();
    git(&real, &["clone", "-q", real.to_str().unwrap(), to]);
    // a clone of a branch alone, where nothing says which branch is the notebook's own
    git(&clone, &["switch", "-q", "-c", "side"]);
    git(&clone, &["branch", "-q", "-D", "main"]);
    git(&clone, &["remote", "set-head", "origin", "--delete"]);
    let run = |at: &std::path::Path, args: &[&str]| home.run(at, args, &[]);
    let line = |root: &std::path::Path| git(root, &["log", "-1", "--format=%s"]).trim().to_string();

    assert_eq!(run(&clone, &["validate"]).code, 0);
    let out = run(&near, &["log", "--in", "yajna", "x"]);
    assert!(
        out.code == 1
            && out
                .stderr
                .contains("nothing says which branch is its default"),
        "{}",
        out.stderr
    );
    assert!(run(&near, &["repos"])
        .stderr
        .contains("cannot be written to from elsewhere"));
    // the other can be written to, so it is used though it came second
    let out = run(&real, &["validate"]);
    assert!(
        out.stderr
            .contains(&format!("yajna uses {}", real.display())),
        "{}",
        out.stderr
    );
    assert_eq!(run(&near, &["log", "--in", "yajna", "x"]).code, 0);
    assert_eq!(
        (line(&real), line(&clone)),
        ("docs(notes): log".into(), "lab".into())
    );
    assert!(run(&near, &["repos"])
        .stderr
        .contains(&format!("is at {to} too")));

    // chosen, it is written to as it is
    let out = run(&near, &["repos", "use", to]);
    assert_eq!(out.code, 0, "{}", out.stderr);
    assert_eq!(run(&near, &["log", "--in", "yajna", "y"]).code, 0);
    assert_eq!(line(&clone), "docs(notes): log");
    let out = run(&near, &["repos", "--json"]);
    let v: serde_json::Value = serde_json::from_str(&out.stdout).unwrap();
    let row = v.as_array().map_or(&v["items"][0], |a| &a[0]);
    assert_eq!(
        (&row["source"], &row["shut"]),
        (&serde_json::json!("chosen"), &serde_json::Value::Null),
        "{v}"
    );

    // one whose branch was changed since gives way to one that can be written to
    let recorded = home.dir.path().join("state/yajna/repos.toml");
    let unchosen = lab.read(&recorded).replace("chosen = true\n", "");
    fs::write(&recorded, unchosen).unwrap();
    let out = run(&near, &["log", "--in", "yajna", "w"]);
    assert!(
        out.code == 0 && out.stderr.contains("cannot be written to at"),
        "{}",
        out.stderr
    );
    assert!(run(&near, &["repos"])
        .stdout
        .contains(real.to_str().unwrap()));
    // and one the config pins is as good as chosen
    home.config(&format!("[repos]\nyajna = {to:?}\n"));
    let before = line(&clone);
    assert_eq!(run(&near, &["log", "--in", "yajna", "p"]).code, 0);
    assert_eq!(
        (
            before.as_str(),
            git(&clone, &["rev-list", "--count", "HEAD"]).trim()
        ),
        ("docs(notes): log", "3")
    );
    home.config("");
    assert_eq!(run(&near, &["repos", "use", to]).code, 0);

    // gone, the one that is left takes its place, and only then is the name forgotten
    fs::rename(&clone, near.join("gone")).unwrap();
    let out = run(&near, &["log", "--in", "yajna", "z"]);
    assert!(
        out.code == 0 && out.stderr.contains("is no longer at"),
        "{}",
        out.stderr
    );
    assert!(run(&near, &["repos", "prune"])
        .stderr
        .contains("every notebook is where it was"));

    // a file somebody broke is not written over
    let state = home.dir.path().join("state/yajna/repos.toml");
    let broken = lab.read(&state) + "[repos.x\n";
    fs::write(&state, &broken).unwrap();
    let out = run(&near, &["repos"]);
    assert!(
        out.stderr.contains("mend it, or remove it"),
        "{}",
        out.stderr
    );
    assert_eq!(run(&real, &["validate"]).code, 0);
    assert_eq!(lab.read(&state), broken);
}

#[test]
fn notebooks_recorded_at_once_are_all_recorded() {
    let home = Home::new();
    let labs: Vec<Vault> = (0..12).map(|_| vault()).collect();
    for (i, lab) in labs.iter().enumerate() {
        let toml = lab.root.join("yajna.toml");
        let text = lab.read(&toml);
        let at = text.find("namespace = ").unwrap();
        let end = at + text[at..].find('\n').unwrap();
        fs::write(
            &toml,
            format!("{}namespace = \"lab{i}\"{}", &text[..at], &text[end..]),
        )
        .unwrap();
    }
    std::thread::scope(|s| {
        for lab in &labs {
            s.spawn(|| assert_eq!(home.run(&lab.root, &["tasks"], &[]).code, 0));
        }
    });
    let state = fs::read_to_string(home.dir.path().join("state/yajna/repos.toml")).unwrap();
    assert_eq!(state.matches("[repos.").count(), 12, "{state}");
}
