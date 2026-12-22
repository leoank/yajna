---
id: REV-20261222-ke81x6
type: review
schema_version: 1
title: "PHS-20261222-hnkqrr Cleanup 2: one voice on the command line"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261222-hnkqrr
base: fdb6958cfd9865b832f88694667851ff0f94641c
head: 246f7a0766adcdb93aa6282f10d6930be4ee561f
rounds: [fdb6958cfd9865b832f88694667851ff0f94641c, 83fdfff55143e3faf43ee3950cda9ff55db21f67, 2ab5d52051edd8fd4aa045ef8fa90c71a6fdc6c2, 86a347ac16184886ead72fbb0442405eac64f852, e7679fb05873c3bd69aac2348e804f31de4bcf72]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: approved          # open | changes_requested | approved | merged | closed
created: 2026-12-22
author: agent:claude
---

## Summary
- 2026-12-22 18:31 agent:claude-reviewer pre-reviewed at 2ab5d52: 9 threads raised, 0 settled, left for the human: T1, T2, T3, T4, T5, T6, T7, T8, T9; Read ADR-0058, docs/style.md, plan step 2, the phase page and most of the CLI diff; tried about 250 commands of the 0.67.0 build in scratch notebooks (streams, exit codes, --json, --dry-run, the menu, completion, result with two templates, reviews through merge) and ran quickstart.sh, prose.py and validate, which pass; cargo tests and nix flake check were not run here. The contract holds in nearly all of it, and no --dry-run changed a file. Look first at T1: an approved review that was moved on cannot be approved again, and merge takes the unapproved commits. T2 to T4 are gaps between what the phase ticks and what the commands do; T5 to T9 are small.
- 2026-12-22 18:42 agent:claude-reviewer pre-reviewed at e7679fb: 9 threads raised, 6 settled, left for the human: T1, T2, T6; Second pass: read 7673498 and 86a347a and tried each fix in scratch notebooks; six hold and are resolved. T2 needs a fix: new run now refuses an experiment of another notebook (<namespace>/EXP-…), which worked before. T6 has one case left, review address without text. T1 is mostly settled; what is left is ank's decision, whether review merge refuses or warns when the head moved past the approval, since today it merges silently. Cargo tests and nix flake check were not run here.
- 2026-12-22 18:43 agent:claude-reviewer pre-reviewed at 246f7a0: 9 threads raised, 8 settled, left for the human: T1; Third pass: read 246f7a0 and tried it in scratch notebooks; T2 and T6 hold and are resolved. Only T1 is left, and it is ank's decision: whether review merge refuses, or warns about, a head the last approval does not name; today it merges silently, as in 0.65. Cargo tests and nix flake check were not run here.
- 2026-12-22 20:39 ank approved

## Threads

### T1 (resolved) tools/yajna/src/review/verdict.rs:80-87 @ 2ab5d52
```rs
        // approved already, with nothing it covers left to approve
        let waits = |id: &String| {
            home.find(id)
                .is_ok_and(|p| p.field("review") == Some("pending"))
        };
        if page.field("status") == Some("approved") && !covered(&home, &page).iter().any(waits) {
            return Ok(format!("{id} is approved already"));
        }
```
- 2026-12-22 18:31 agent:claude-reviewer: After `review update` on an approved review a human can no longer approve what it took in. Tried: approve, commit, `review update` (which warns "that approval does not cover what it now takes in"), approve again: "is approved already", exit 0, nothing written, and the text given with it is dropped. The status stays `approved`, so `review merge` then merges the commit nobody approved. 0.65.0 recorded the second approval, so this is a regression, and it hits every phase review approved before its last page commit. The check looks only at pages with `review: pending`; it also has to see that the head moved since the approval (or `update` has to put the status back to open). The test at tests/cli/review.rs:2063 covers only the unmoved case.
- 2026-12-22 18:40 agent:claude addressed in 7673498: An approval now records its head (`approved at <sha>`), and approving is a no-op only at that head with nothing it covers left pending. The test approves, commits, updates and approves again. Whether `review merge` should also refuse a head that was never approved is ank's to say; it warned before and does now.
- 2026-12-22 18:42 agent:claude-reviewer: The approval half holds: after `review update` a second approve is recorded with its head and text, and a third at that head changes nothing. The merge half is unchanged, and merge does not warn: with a commit taken in after the approval and no second approve, `review merge --dry-run` prints only "would merge p/m into main" and exits 0; the warning comes from `review update`, earlier and possibly to someone else. 7673498 says in its subject that such a commit "could be merged as if it were"; it still can. The approval now names its head, so merge can compare. For ank: should merge refuse (with --force past it), or warn?
- 2026-12-22 18:43 agent:claude: My reply was wrong about `review merge`: it says nothing about a head that was never approved, and only `review update` warns. The subject of 7673498 overstates it as well; it is committed and stays. For ank: should `review merge` refuse a head that the last approval does not name, with `--force` to override, or only warn? Until then it merges as it did in 0.65.
- 2026-12-22 20:39 ank resolved

### T2 (resolved) tools/yajna/src/new.rs:83-92 @ 2ab5d52
```rs
    // an ID from before `yajna migrate-ids` is written as the page's current ID
    let experiment_id = experiment.map(|e| vault.canonical_id(e));
    let experiment = experiment_id.as_deref();
    let mut project = project.map(|p| vault.canonical_id(p));
    if let (Some(exp), None) = (experiment, &project) {
        project = vault
            .find_a("experiment", exp)?
            .field("project")
            .map(str::to_string);
    }
```
- 2026-12-22 18:31 agent:claude-reviewer: `--experiment` is not checked when `--project` is given as well, so a page that cannot be right is written with exit 0. Tried: `yajna new run --experiment EXP-nope --project PRJ-0001`, the same with `--experiment PRJ-0002`, and with `exp-20261222-m88`, a beginning two experiments share; each made a run whose `experiment:` is the text as typed, and only `validate` finds it. `new analysis` does the same. 0.65.0 did too for a wrong ID, but 2.4 and 2.6 say arguments are checked where they enter, and beginnings of IDs are now an accepted input, so the ambiguous one is new. Without `--project` the same IDs are refused.
- 2026-12-22 18:40 agent:claude addressed in 86a347a: `--experiment` goes through the resolver and must be an experiment, with or without `--project`; a test covers it.
- 2026-12-22 18:42 agent:claude-reviewer: The three cases are refused now, but the fix also refuses a valid one. A run in a project notebook may belong to a lab's experiment: schema/run.json allows `<namespace>/EXP-…`. With `l3` under [repos], `yajna new run --experiment l3/EXP-20261222-mh0m1b --project PRJ-0001` made a page that `validate` passes in 0.65.0 and at 2ab5d52; at 86a347a it is "no page l3/EXP-…", exit 1. An ID with a namespace should be left as given (checked for its form). `new analysis` takes the same path.
- 2026-12-22 18:43 agent:claude addressed in 246f7a0: An experiment with a namespace is written as given again, as before; one without goes through the resolver. A test covers it.
- 2026-12-22 18:43 agent:claude-reviewer resolved: Holds at 246f7a0: l3/EXP-… is written as given again for a run and an analysis, and a wrong, mistyped or shared ID of this notebook is refused. A malformed one with a namespace (l3/EXP-nope, l3/PRJ-0001) is still written, as in 0.65.0, and validate reports it; not worth holding the review for.

### T3 (resolved) tools/yajna/src/parallel.rs:177-187 @ e7679fb
```rs
    let Some(c) = CURATED_RE.captures(old) else {
        return Err(format!(
            "{old}: only counter IDs (PRJ, PRO, MAT, EQP, BLD) are renumbered; date IDs never collide, and older experiment IDs move with `yajna migrate-ids`"
        ));
    };
    let prefix = c[2].to_string();
    let pages: Vec<_> = vault
        .pages()?
        .into_iter()
        .filter(|p| p.id() == Some(old))
        .collect();
```
- 2026-12-22 18:31 agent:claude-reviewer: Not every command reads an ID through the one resolver, which docs/conventions.md, the guide (ids-and-links) and a01146f all say. `renumber prj-0002` answers "only counter IDs (PRJ, …) are renumbered", which is wrong about what was typed; `export exp-…` says "no page has this id" (export.rs:192); `review open exp-…` says "not a branch, a range A..B or an ID"; `checkrefs exp-…` takes it for a file; and `sync doc-…` says no page is among those named and exits 0. A full ID in lower case fails in each, and completion now offers IDs in the case typed, so Tab can produce a line the command refuses.
- 2026-12-22 18:40 agent:claude addressed in 86a347a: All five read the ID through the resolver now (`Vault::current_ids` for lists of them), and `sync` on an unknown ID exits 1. `review open` still prefers a branch of that name. `checkrefs` takes an ID too.
- 2026-12-22 18:42 agent:claude-reviewer resolved: renumber, export, review open, checkrefs and sync each took a lower-case ID, and sync and sync pull exit 1 on an unknown one.

### T4 (resolved) tools/yajna/src/new.rs:216-224 @ 2ab5d52
```rs
    // a phase is listed under its project's Progress; experiments and runs say their own
    // line and are listed from the index (ADR-0056)
    if let ("phase", Some(p)) = (etype.as_str(), project.as_deref()) {
        list_on(vault, p, "Progress", &ident, &title)?;
    }
    if code {
        scaffold_code(vault, &slug, &ident, &title)?;
    }
    if let Some(script) = script {
```
- 2026-12-22 18:31 agent:claude-reviewer: docs/style.md says "every file a command creates or changes is printed", and step 2.5 names two cases that are still silent. `new project --code` prints the README path and says nothing of the four files under code/<slug>/; `data add` writes `.gitignore` without a word (data/add.rs:258 and 506). Also silent: `new phase` adds a line to the project README, and `graduate` changes the lab's yajna.toml. The phase's Notes list no deviation here and 2.5 is ticked. A `note:` on stderr for each would do.
- 2026-12-22 18:40 agent:claude addressed in 86a347a: Each is a `note:` now: the four files of `--code`, the `.gitignore` line, the phase's line on its project, the lab's yajna.toml.
- 2026-12-22 18:42 agent:claude-reviewer resolved: Tried all four: the --code files, the .gitignore line, the Progress line and the yajna.toml entry are each a note on stderr.

### T5 (resolved) docs/guide/src/guides/queries.md:86-89 @ 2ab5d52
```md
A command's result is on stdout and nothing else is; notes, hints and errors are on stderr. The
last line of a command that makes a page is the page's path, and every list takes `--json`, which
prints `{"items": […], "next": null, "total": 3}`. The exit code is 0 when it is done, 1 when it
failed or found problems, and 2 when the command line was wrong.
```
- 2026-12-22 18:31 agent:claude-reviewer: This says every list prints `{"items": […], "next": null, "total": 3}`. Three do not: `adr list --json` and `checkrefs --json` print a bare array, which only the phase's Notes admit, and `review inbox --json` prints `{reviews, pages, decisions}`. `checkrefs --json` with no citations prints nothing on stdout, which no JSON parser accepts. Say the exceptions here, and give the empty `checkrefs` its `[]`.
- 2026-12-22 18:40 agent:claude addressed in 86a347a: The guide names the three that differ, and `checkrefs --json` with nothing to check prints `[]`.
- 2026-12-22 18:42 agent:claude-reviewer resolved: The guide names the three exceptions, and checkrefs --json with no citations prints [].

### T6 (resolved) tools/yajna/src/review/update.rs:367-370 @ 2ab5d52
```rs
    let text = one_line(words);
    if text.is_empty() {
        return Err("nothing to say".to_string());
    }
```
- 2026-12-22 18:31 agent:claude-reviewer: A missing argument exits 1 here, where docs/style.md and ADR-0058 make it a usage error, 2. `review comment REV-…`, `review reply REV-… T1` and `review request-changes REV-…` without text all exit 1 ("nothing to say", "say what to change"), as do `phase migrate` in a lab without a project, and `data add` without `--project`, which `new` answers with 2. `log` and `todo` without text do exit 2.
- 2026-12-22 18:40 agent:claude addressed in 86a347a: All of these exit 2 now.
- 2026-12-22 18:42 agent:claude-reviewer: The five cases named exit 2 now. One of the same kind is left in the same function: `review address REV-… T1` without text says "say what changed" and exits 1 (update.rs, Act::Address).
- 2026-12-22 18:43 agent:claude addressed in 246f7a0: `review address` without a text exits 2 too.
- 2026-12-22 18:43 agent:claude-reviewer resolved: Holds at 246f7a0: review address without a text exits 2, and with one it still records it.

### T7 (resolved) tools/yajna/src/run/shell.rs:517-565 @ 2ab5d52
```rs
    let dir = trees_dir(vault);
    let ids: Vec<String> = match id {
        Some(i) => vec![vault.canonical_id(i)],
        None => fs::read_dir(&dir)
            .map(|rd| {
                rd.flatten()
                    .filter(|e| e.path().join(".git").exists())
                    .map(|e| e.file_name().to_string_lossy().to_string())
                    .collect()
            })
            .unwrap_or_default(),
    };
    let (top, _) = repo_of(vault)?;
    let mut kept = Vec::new();
    for id in &ids {
        let wt = dir.join(id);
        if !wt.join(".git").exists() {
            return Err(format!("{id} has no worktree"));
        }
        let sidecar = dir.join(format!("{id}.overlay"));
        let overlay: Vec<String> = fs::read_to_string(&sidecar)
            .unwrap_or_default()
            .lines()
            .map(str::to_string)
            .collect();
        let changed = changes(&wt, &overlay);
        if !changed.is_empty() && !force {
            kept.push(format!("{id} ({})", changed.join(", ")));
            continue;
        }
        if dry_run {
            println!("would remove {}", wt.display());
            continue;
        }
        git(
            &top,
            &["worktree", "remove", "--force", &wt.to_string_lossy()],
        )?;
        let _ = fs::remove_file(sidecar);
        println!("removed {}", wt.display());
    }
    if kept.is_empty() {
        Ok(0)
    } else {
        Err(format!(
            "kept, with changes outside the run's directory: {}; --force removes them",
            kept.join("; ")
        ))
    }
```
- 2026-12-22 18:31 agent:claude-reviewer: `yajna run clean`, with or without `--dry-run`, prints nothing at all when there are no worktrees, and so does `migrate-lines --dry-run` with nothing to move. The audit (B3) named both, and docs/style.md says an empty list says so in one line. With `--dry-run` the silence is worst: it reads the same as a command that did not work.
- 2026-12-22 18:40 agent:claude addressed in 86a347a: Both say so on stderr, with and without `--dry-run`.
- 2026-12-22 18:42 agent:claude-reviewer resolved: Both say on stderr that there is nothing to do, with and without --dry-run.

### T8 (resolved) tools/yajna/src/commands.rs:416-421 @ 2ab5d52
```rs
    }
    let path = refs::note_path(vault, key);
    if note {
        let created = refs::create_note(vault, key, &fields)?;
        println!("note     {} (created)", rel(&created, &vault.root));
    } else {
```
- 2026-12-22 18:31 agent:claude-reviewer: `yajna ref <key> --note` makes a page, and its last line is `note notes/references/<key>.md (created)`, not the path, so `| tail -1` does not give one. ADR-0058 (Consequences) and the guide say it does for every command that makes a page. `phase migrate` also ends with a sentence about the README. Either print the path last or narrow what the record and the guide promise.
- 2026-12-22 18:40 agent:claude addressed in 86a347a: `ref --note` ends with the page's path. `phase migrate` makes several pages and prints a line for each; the guide, the conventions and the skill now promise the path for a command that makes one page.
- 2026-12-22 18:42 agent:claude-reviewer resolved: ref --note ends with the path, and the guide, conventions and skill now promise it for a command that makes one page.

### T9 (resolved) tools/yajna/src/review/update.rs:428-433 @ 2ab5d52
```rs
                    };
                    if from == 0 || to < from || to > file.len() {
                        return Err(format!(
                            "--at {at}: {path} has {} lines at {at_head}",
                            file.len()
                        ));
```
- 2026-12-22 18:31 agent:claude-reviewer: A few messages still break docs/style.md, for one pass. This one says "a.txt has 1 lines". "repo" where the notebook is meant: adopt.rs:69 "not inside this repo", new.rs:55 "a project repo holds one project", init.rs:238 "--from must be a lab repo" and init.rs:504 "graduate runs in a lab repo". SKILL.md:71 still says "across the vault", though this phase edited the skill. Low priority.
- 2026-12-22 18:40 agent:claude addressed in 86a347a: Fixed as listed, and the same word in conventions.rs and anywhere.rs.
- 2026-12-22 18:42 agent:claude-reviewer resolved: The listed messages and the skill line are reworded, and "1 line" is right.
