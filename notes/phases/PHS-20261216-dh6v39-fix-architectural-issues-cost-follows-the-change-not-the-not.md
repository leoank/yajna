---
id: PHS-20261216-dh6v39
type: phase
schema_version: 1
title: "Fix architectural issues: cost follows the change, not the notebook"
project: PRJ-0001
status: done
since: 103014a384c5cf417df6020302c681b7a957cf55
until: 01bdb8e213196119913510ee925aa922e7d3ad55
commits: [8d868d89d718a56792ea85134a9af11546046f8c, 6657f4cd36fd7ed298d06dda9d647344e08f2600, 776dbb0f5cd8a13352ba1b9b90a45a32eb8e336a, 27896760cad0aae975fd58a17f30670c0803d8c2, b3b8a46cc5b7c7380143cf50e67a8c0b22291a3c, 5c90cff88d37c226c9111c7d75f509f63cdd65df, 7d9ec6c0229c6be8a6cc6304a526bf5662df7afb, a4e5ea712abd6e40af32afea5599018c40445f19, 3c4650be2e8582ad6bac94ad90e8f0cddb347dcf, ecd72cf4a407a97fc3fbfde48aa7eea705db603f, 949ecd964ceab86cce78accd7524be81af1c8e43, fa983c9801ee7f57d6ec1a51807e27f857269ad4]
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
- [x] Stage 3: design document and ADR for the index by content (D1 to D4), superseding ADR-0019's rebuild-when-stale and validation gate
- [x] Stage 3: D1, D2, D3: parsed pages by blob ID, a manifest per worktree, update per file, a full rebuild equal to the incremental one (property test)
- [x] Stage 3: D4, validation as a query: per-page problems stored, cross-page checks as queries, `validate` output and exit code pinned against the old validator
- [x] Stage 4: D6, every list a query with a limit: tasks, inbox, search (FTS5, newest first, ranked on request), overview, log; changed API shapes listed for saarthi
- [x] Stage 4: D7, render on demand: `serve` and the node listen at once, `/{name}` rendered on first request, cached by what it shows; ADR proposed
- [x] Stage 5: D9, the node watches and serves each notebook's home and inbox summary from memory
- [x] Stage 6: D8, the experiment's one line moves into its frontmatter and project lists are derived; `yajna migrate`; ADR proposed
- [x] Acceptance: the report's runs extended (node running, after one edit), at 100 k pages and 1 M commits, and one run at 1 M pages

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
- Stage 3 design: `docs/index-by-content.md` and ADR-0052 (proposed). One file per notebook
  per repository, named by the binary's version; parsed content by the hash of the bytes; a
  manifest per worktree with the old tables as views; the walk with the racy rule; problems
  stored and queried. ank, 2026-12-16: only `export` refuses an invalid vault; the key is
  git's blob ID after all (computed in-process with the `sha1` crate), so a later walk can
  take keys from git's index.
- Stage 3 step 1 (0.56.0, not committed): the index by content behind `Index::open`, one
  file per notebook shared by its worktrees, the old tables as views, the walk with the
  racy rule; the gate kept until step 2. The rendered site, `index`, `tasks` and `validate`
  are identical to 0.54.1's on all eight notebooks. A property test (30 random edits, each
  compared with a fresh build) fails within four steps with the racy mark off. At 100 k
  pages `show` warm 12.5 s to 0.6 s (it resolved IDs by parsing every page;
  `Vault::find` and `canonical_id` now ask the index); after an edit 52 s to 14 s, the
  rest being the gate's full validation. Found: stage 2's git cache was keyed per
  worktree directory, so worktrees did not share it; fixed with one `repo_key`.
- Stage 3 steps 2 and 3 (0.57.0, not committed): validation from the index, the gate
  dropped. Each page's content-only problems are computed when it is parsed and kept with
  its frontmatter and body; `validate` adds the path, cross-page and world checks over those
  rows in the old order, and so does `conventions::check`, which held the report's
  quadratic. Every `validate` in the CLI tests runs old and new and fails on a difference;
  the eight notebooks are identical to 0.54.1's. At 100 k pages `yajna validate` 256 s
  (0.54.1) to 3.5 s; `show` after an edit 0.7 s. An invalid vault is indexed: `show` and
  the app answer, `site` renders and prints the problems, `/api/pages/{id}` carries
  `problems` and the app shows them. Step 4 (removing the old validator) is left.
- Stage 3 step 4 (0.57.1): the old validator removed; stage 3 done. Committed as 776dbb0,
  b3b8a46 and the step 4 commit, all claimed.
- Stage 4 (0.58.0 to 0.62.0): every list a window `{items, next, total}` (ADR-0053; ank:
  breaking the API is fine, saarthi follows), pages, tasks, log, search and reviews; counts
  kept per worktree; search on FTS5, newest first, `order=rank` on request; a project's
  scope decided per row; `serve` and the node render a classic page when asked (ADR-0054).
  At 100 k pages every endpoint measured answers in 0.4 to 0.9 s warm, the floor being the
  per-request `stat` walk (0.37 s) that stage 5's watcher removes; `serve` listens after
  1.6 s (before: not within 12 min). Found: SQLite answered a lookup by ID by scanning the
  worktree's manifest (0.22 s each), fixed with `+m.wt` in the views. Left: a project's
  scoped overview still decides membership for every page (labs only), and newest-first
  search sorts every match of a common word.
- Stage 5 (0.63.0, fa983c9; ADR-0055 proposed): a notebook `serve` or the node serves
  is kept by a file watcher, updates take only the reported paths, a walk reconciles at the
  start and every 5 minutes, and each request waits for a cookie's event (watchman's sync
  cookie, in yajna's cache) so it sees every earlier change. The node's home is kept per
  notebook: from the index by generation, from git every 30 s in the background. At 100 k
  pages with `serve` running: the overview 0.02 s, a page 0.03 s, tasks 0.04 s, 80 k runs
  0.13 s, search 0.19 s and 0.24 s ranked, a page after an edit 0.045 s (stage 4: 0.4 to
  0.9 s). The CLI still walks (D3 step 2 left out, said in the ADR).
- Stage 6, ank 2026-12-17: an experiment's line becomes two fields, `asks:` (written by
  `yajna new`) and `found:` (written at its conclusion); runs follow the same way.
- Stage 6 (0.64.0, c26cf69; ADR-0056 proposed): an experiment's and a run's line is
  their own `asks:` and `found:`; `yajna new` no longer lists experiments and runs on their
  parents, `yajna result` and a reproduction write a run's `found:`, lists everywhere are
  derived (a notebook not yet migrated still shows its parents' lines), a concluded
  experiment without `found:` fails validation, and `yajna migrate-lines` moves existing
  lines (dry run: this notebook's four experiments of stage 1, manthan's PRJ-0005 and
  PRJ-0006). Running it on a notebook is the human's call. Also found and fixed during
  stage 6: a deadlock in stage 5's keeper (df1f220, pushed).
- Acceptance ([[EXP-20261217-cj6z69]], concluded as a draft, outcome negative): with a
  server keeping the notebook every screen meets 0.3 s warm and 1 s after an edit at 100 k
  pages and 1 M commits except opening a review (0.5 s at every history size); the node's
  home 0.012 s on rogue's notebooks; the CLI walks (0.4 s per command at 100 k pages, the
  accepted floor; 300 ms with a node needs D3 step 2). At 1 M pages (on curiosity) a page
  0.18 s, after an edit 0.6 s, but newest-first lists and search 2.5 to 3.9 s. Fixed on
  the way and pushed: 934a16f (Linux watcher; node start), b483e4b (inbox, tree, validate),
  889f8aa (flaky sync test), da783f4 (the package built without tests from tools/ only),
  975d585 (the inbox's decisions). Left open: a review's 0.5 s, `yajna tasks`, the
  newest-first sort at 1 M pages, D3 step 2.
- Closed on 2026-12-22 with every item ticked; the four things left open went to [[PHS-20261222-hppv8z]].
