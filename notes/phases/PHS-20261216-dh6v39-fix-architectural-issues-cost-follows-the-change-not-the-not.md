---
id: PHS-20261216-dh6v39
type: phase
schema_version: 1
title: "Fix architectural issues: cost follows the change, not the notebook"
project: PRJ-0001
status: active
since: 103014a384c5cf417df6020302c681b7a957cf55
until: null               # the commit it finished at: yajna phase done
commits: [8d868d89d718a56792ea85134a9af11546046f8c, 6657f4cd36fd7ed298d06dda9d647344e08f2600]
created: 2026-12-16
author: agent:claude
tags: [scale, serve, index, git]
---

## Goal
The cost of an operation is proportional to what it returns and to what changed since the
last operation, never to the size of the notebook or the length of its history
(`docs/reports/2026-12-16-scaling-handoff.md`, from the report
`docs/reports/2026-12-16-scaling.md` and [[EXP-20261216-c00qxp]]).

Done when, on rogue with the report's run scripts extended: at 100 k pages and 1 M commits
with the node running, every app screen and query command answers under 300 ms warm and
under 1 s after one page was edited; `/api/home/waiting` on rogue's real notebooks under
300 ms warm; the CLI alone stays correct and pays at most one `stat` walk per invocation;
one run at 1 M pages is made and reported.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.

- [x] Stage 0: the inbox fix as 0.54.1: `changed_pages` takes names from one `git diff-tree --stdin` per review, `covered()` once per review
- [x] Stage 1: experiment, the join (D2): content-keyed pages and seven manifests at 100 k pages, each reader under 50 ms, a replace under 100 ms
- [x] Stage 1: experiment, two writers (D1): the node's updater and CLI commands on one index in WAL, no lost update, no reader error, bounded waits
- [x] Stage 1: experiment, the watcher at size (D3): 100 k files under FSEvents and inotify, missed events and delays, the reconcile interval
- [x] Stage 1: experiment, batched git (D5): one phase review at 1 M commits, cold and cached, processes and seconds
- [x] Stage 2: D5, one git module with a typed surface, batched calls, facts remembered by object ID, no whole-history walks; ADR proposed
- [ ] Stage 3: design document and ADR for the index by content (D1 to D4), superseding ADR-0019's rebuild-when-stale and validation gate
- [ ] Stage 3: D1, D2, D3: parsed pages by blob ID, a manifest per worktree, update per file, a full rebuild equal to the incremental one (property test)
- [ ] Stage 3: D4, validation as a query: per-page problems stored, cross-page checks as queries, `validate` output and exit code pinned against the old validator
- [ ] Stage 4: D6, every list a query with a limit: tasks, inbox, search (FTS5, newest first, ranked on request), overview, log; changed API shapes listed for saarthi
- [ ] Stage 4: D7, render on demand: `serve` and the node listen at once, `/{name}` rendered on first request, cached by what it shows; ADR proposed
- [ ] Stage 5: D9, the node watches and serves each notebook's home and inbox summary from memory
- [ ] Stage 6: D8, the experiment's one line moves into its frontmatter and project lists are derived; `yajna migrate`; ADR proposed
- [ ] Acceptance: the report's runs extended (node running, after one edit), at 100 k pages and 1 M commits, and one run at 1 M pages

## Notes
- Stage 0 (0.54.1): `/api/home/waiting` on rogue's eight notebooks 11.1 s to 0.57 s. Three
  changes: what a phase's review covers comes from one `git diff-tree --stdin --raw` (a
  file whose changes chain and end where they began is left out, as its review shows no
  diff); `set_phase` no longer runs `phase_commits` to learn whether `commits:` is there,
  and `covered()` runs once per review (yajna's inbox 654 git processes to 24); the
  inbox reads each checkout's pages once rather than once per covered page, which mattered
  in sandhi, whose `notes/` holds 10 k files of experiment build trees (2.0 s to 0.53 s);
  and the node computes the notebooks' inboxes in parallel. Inbox JSON byte-identical to
  0.54.0 on all eight notebooks. The rest of the 300 ms budget is stages 3 and 5: the
  slowest notebook is still a whole-tree read.
- Stage 1: the join, two writers and batched git concluded as drafts ([[EXP-20261216-fbm01a]],
  [[EXP-20261216-fjqymm]], [[EXP-20261216-fmvhvw]]); the watcher's FSEvents half run
  ([[EXP-20261216-g2cy0z]]), and its inotify half on curiosity: stage 1 done. ank, 2026-12-16: search lists
  newest first, with an option for ranked results (rank costs time linear in the matches
  in scope, 19 ms at 13 k; newest first 0.4 ms).
- Stage 2 (0.55.0, ADR-0051 proposed): a `history` module asks git in batches bounded by
  the phase's `since` and keeps answers by object ID in one cache file per repository. The
  inbox at 1 M commits 1 452 ms and 47 processes to 26.5 ms and 3 ([[RUN-20261216-j5nhnt]]);
  on rogue's eight notebooks the inbox, every phase log and every open review's diff are
  byte-identical to 0.54.1's, cold and warm. Also fixes 0.54.1 leaving out the files of a
  claimed merge commit (`diff-tree --first-parent` without `-m` says nothing about a merge).
