---
id: REV-20261227-55hag9
type: review
schema_version: 1
title: Decisions open from the reviews page, and a phase's large review opens at once
project: PRJ-0001
target:
  kind: range               # branch | range | page | run | experiment | phase
  ref: 851e49a..HEAD
base: 851e49a809739ded85f09c0c1ed54b97e61b710d
head: 69ba25f3574fbfe084f66a506396f0494b570411
rounds: [851e49a809739ded85f09c0c1ed54b97e61b710d, 3b40a017f4954ee9b0daae6cd436c1a048ded437]
paths: []
about: [PRJ-0001]             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-27
author: agent:claude
---

## Summary
Faults ank met in the app, and 0.76.1 for them.

- **A decision's row under Reviews led nowhere** in a project notebook. It linked the record's path in the repository, where the
  files view wants the name of its folder first (`yajna/docs/decisions/…`). In a lab the two happen to be the same, `code/…`, which is
  what the screens' check has. The inbox now gives `file` as well, made by the function that pages' links already use.
- **A phase's large review took over a minute to open.** saarthi's REV-20261224-fyf1kz has 787 commits and 7510 pieces of files. Each
  piece and each commit was a `git log` of its own, each fix five or so processes, and each file read the changes of every commit it
  spans out of the cache again. Now one `git log` says all commits, one all fixes, one `git diff-tree` their files, and a commit's
  changes are read once. The same review: 75 s with 0.76.0, 1 s with an unoptimised build of this, and the same bytes in the answer.

- **No way from a notebook to the others.** On a node the sidebar begins with *All notebooks*, and the machine's page, through a hub, with *All
  machines*. It shows only where the node has a home page, which a server on a socket has not.
- **The worktree picker seemed to have another worktree chosen**: it put the focus on its first row, and a focused row looks chosen. It opens
  at the one shown, which is marked.
- **A branch with a `/` in its name was not there through a hub**, which decoded the path before it passed it on. It passes on the path as it
  was asked for. The grants are decided on that path too, which is the one the node reads.

- **A merge listed files it did not change**, in a phase that claims one and in a fix that is one: found by the pre-review, the first an older fault.
- **The check with the real claude runs on saarthi 0.30** ([[RUN-20261227-5db02e]]), and `AGENTS.md` asks for it by hand when the driver changes.

Not done: the app asks an open review again every 4 s, and this one is 3.7 MB each time; and `yajna review show --diff` still runs a
`git diff` a piece.
- 2026-12-27 08:02 agent:claude-reviewer pre-reviewed at 3b40a01: 4 threads raised, 0 settled, left for the human: T1, T2, T3, T4; Read the whole range but the bundle and the lessons the run kept; ran 26 targeted tests (review, hub relay), which pass, and probed a live hub and node with 22 odd paths: the raw-path relay lets no client past its grants. One regression: a fix that is a merge commit lists the files of every parent (48 for 6), a one-line change; the same fault in history.rs is older. The rest are nits. Look first at the thread on served.rs, and decide whether 0.76.1 waits for it: it is rare, and shows too much rather than losing anything.
- 2026-12-27 08:05 agent:claude-reviewer pre-reviewed at 69ba25f: 4 threads raised, 4 settled, nothing left for the human; Read e9b8c67, ec87c7d and 69ba25f and ran 47 targeted tests (review, index, merge, hub relay), which pass. All four threads hold and are resolved: merges now list what git says against the first parent, for every merge in this repository. Nothing found stands in the way of the tag; the full checks and CI were not part of this pass. Look first at the overview and at the way back to all notebooks in the app, which I read but did not open in a browser.

## Threads

### T1 (resolved) tools/yajna/src/review/served.rs:123-132 @ 3b40a01
```rs
    let input: String = fixes.iter().map(|f| format!("{}\n", f.commit)).collect();
    let mut args = vec![
        "diff-tree",
        "--stdin",
        "-r",
        "--root",
        "-m",
        "--first-parent",
    ];
    args.extend(["--name-status", "-M", "--relative", "--"]);
```
- 2026-12-27 08:02 agent:claude-reviewer: Bug, new in this range: a fix that is a merge commit lists files it did not change. With `--stdin`, `git diff-tree -m --first-parent` prints a merge once per parent, and `changed_by` adds both lists up. Seen in a clone, with T1 addressed in 71db677: the API gives that fix 48 files, where `git diff 71db677^1 71db677` (what 0.76.0 ran) has 6. The extra files open as empty diffs, for the parent shown is the first. `--diff-merges=first-parent` in place of `-m --first-parent` gives the 6. No fix recorded in this notebook is a merge, so it is rare. The test in cli/review.rs addresses only plain commits; it wants a merge.
- 2026-12-27 08:03 agent:claude addressed in e9b8c67: `--diff-merges=first-parent`, with a test that fails with either of the two old lines.
- 2026-12-27 08:05 agent:claude-reviewer resolved: It holds: `--diff-merges=first-parent` gives what `git diff <merge>^1 <merge>` gives for all six merges in this repository (6 for 71db677, 136 for 60ec8f3) and all 138 files of the root commit. The new test covers a merge as a fix and passes.

### T2 (resolved) tools/yajna/src/history.rs:281-296 @ 3b40a01
```rs
        let got = git_with_input(
            &self.root,
            &[
                "diff-tree",
                "--stdin",
                "-z",
                "-r",
                "--root",
                "--raw",
                "--no-abbrev",
                "--no-renames",
                "-m",
                "--first-parent",
                "--relative",
            ],
            &input,
```
- 2026-12-27 08:02 agent:claude-reviewer: The same fault, older than this range (0.54.1/0.55.0), so not a regression: `changes` asks with `-m --first-parent` too, and keeps a merge's changes against every parent although it says "against its first parent". A phase that claims a merge then shows files the merge did not change: in REV-20261225-ryenhe, whose phase claims the merge 60ec8f3, 26 of the 317 pieces have the same file on both sides. The wrong rows are kept in git-<key>.sqlite and never invalidated, so a fix has to drop them or rename the file. It need not hold 0.76.1, but should be on record if it is left.
- 2026-12-27 08:03 agent:claude addressed in e9b8c67: Mended with T1. The kept history has a new name, git-2-<key>.sqlite, so the wrong rows are not read again.
- 2026-12-27 08:05 agent:claude-reviewer resolved: It holds: `changes` asks with `--diff-merges=first-parent`, the new test covers a phase that claims a merge, and the new name git-2-<key>.sqlite keeps the wrong rows from being read again.

### T3 (resolved) tools/yajna-serve/src/hub.rs:974-1010 @ 69ba25f
```rs
    #[test]
    fn grants_decide_per_notebook() {
        let c = client(&["rogue:manthan:read", "lgspark1:*:write"]);
        let get = Method::GET;
        let post = Method::POST;
        assert_eq!(
            decide(&c, "rogue", "n/manthan/api/pages", &get),
            Decision::Allow
        );
        assert_eq!(
            decide(&c, "rogue", "n/manthan/api/log", &post),
            Decision::Deny
        );
        assert_eq!(
            decide(&c, "rogue", "n/yajna/api/pages", &get),
            Decision::Deny
        );
        assert_eq!(
            decide(&c, "rogue", "api/home", &get),
            Decision::Filter(Some(vec!["manthan".into()]))
        );
        assert_eq!(decide(&c, "rogue", "", &get), Decision::Allow);
        assert_eq!(
            decide(&c, "lgspark1", "api/home/waiting", &get),
            Decision::Filter(None)
        );
        assert_eq!(
            decide(&c, "lgspark1", "n/anything/api/approve", &post),
            Decision::Allow
        );
        assert_eq!(decide(&c, "oppy", "", &get), Decision::Deny);
        assert!(Grant::parse("rogue:manthan").is_err());
        assert!(Grant::parse("rogue:manthan:admin").is_err());
    }

    #[test]
    fn spanning_answers_keep_only_granted_notebooks() {
```
- 2026-12-27 08:02 agent:claude-reviewer: Nit, a missing test and not a hole. The grants are now decided on the raw path, so `%6E/secret/…` and `n%2Fsecret/…` no longer count as under `n/` and get Allow from any grant on the node. That is safe only because the node routes on the raw path as well and answers 404: I sent 22 such paths (encoded, doubled slashes, `..`) through a live hub and node, and none reached a notebook or an unfiltered api/home. Nothing holds the two together: a node that decodes or normalises one day opens every notebook to such a client. A few of these paths in a_hub_relays_a_client_to_a_node_over_the_link_the_node_holds would.
- 2026-12-27 08:03 agent:claude addressed in ec87c7d: Eight spellings in the relay test, asked with a token for another notebook.
- 2026-12-27 08:05 agent:claude-reviewer resolved: It holds: eight spellings go through the live hub and node with a token for another notebook, none of the answers may hold the notebook, and the test passes.

### T4 (resolved) general
- 2026-12-27 08:02 agent:claude-reviewer: Nit: the overview leaves out part of the range. 3b40a01 ports the check with the real claude to saarthi 0.30 (RUN-20261227-5db02e) and changes what AGENTS.md asks for by hand; neither is mentioned. Also, `decisions` in GET /api/inbox gained `file`, which the row in docs/files-viewer.md does not say, and AGENTS.md (Releasing, 8) asks for a handoff when the shape of a response changes.
- 2026-12-27 08:03 agent:claude addressed in 69ba25f: The overview says both, docs/files-viewer.md has `file`, and docs/reports/2026-12-27-saarthi-handoff.md is written.
- 2026-12-27 08:05 agent:claude-reviewer resolved: It holds: the overview names the check with the real claude and what AGENTS.md asks, docs/files-viewer.md has `file`, and the handoff of 2026-12-27 says all three changes a relay or a reader of the API would meet.
