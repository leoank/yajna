---
id: EXP-20261216-fbm01a
type: experiment
schema_version: 1
title: Does a content-keyed page store joined with seven worktree manifests answer the heavy readers within 50 ms at 100 k pages?
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive         # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261216-c00qxp]
created: 2026-12-16
author: agent:claude
protocols: []
materials: []
tags: [scale, index]
review: pending
---

## Question
The handoff's D2 (`docs/reports/2026-12-16-scaling-handoff.md`) splits the index into parsed
pages keyed by the git blob ID of their bytes, and one manifest per worktree (path to blob
ID, size, mtime). Every reader becomes a join of one worktree's manifest with the parsed
pages. Does that join stay within budget for the heavy readers at 100 k pages, with seven
manifests (manthan's worktree count) that differ by a few hundred pages each, and what does
FTS5 cost when its rows are keyed by content and filtered by a manifest? Stage 3 of
[[PHS-20261216-dh6v39]] rests on the answer. [[EXP-20261216-c00qxp]] measured today's
index: 0.32 s for a page and 2.4 s for the overview at 100 k pages, warm.

## Hypothesis and predictions
H1: with an index on `manifest(wt, path)` and `manifest(hash, wt)`, the join costs about
what a single-worktree table would, because each reader touches few rows.

- A page by ID with its backlinks: under 5 ms.
- The overview's counts (pages per type, open tasks, the 12 newest log lines, per-project
  status counts): under 50 ms. This is the one at risk: counts scan the manifest.
- A page of the log (50 lines, newest first, at an offset): under 20 ms.
- An FTS5 search within one project's scope, 20 hits: under 50 ms; a common word is the
  risk, since FTS ranks every match before the manifest filters it.
- Project membership of the pages that name no project (from their links): under 50 ms.
- Replacing one page (new hash: rows, FTS row, manifest row, collecting the old hash) in
  one WAL transaction: under 100 ms.

If false, the readers over budget are the facts that need a table maintained per worktree
from manifest changes (D2's fallback), and the run says which.

## Plan
1. Generate the 100 k-page notebook with [[RUN-20261216-c0e283]]'s `gen.py`, seed 7,
   unchanged, so the pages match the report's.
2. Make six more worktrees from it in the prototype only: each edits 300 random pages
   (one sentence appended), adds 50 and removes 20. Give experiments one of seven projects
   (by number modulo 7) so a project scope means something; runs follow their experiment.
   Sessions that name no project are left out: the generator writes none, so membership
   by links is measured on the runs' log lines' links instead (noted).
3. Load a prototype schema in SQLite (WAL): `page` by blob ID with its parsed fields,
   `link`, `task`, `log_entry`, an FTS5 table on title and body keyed by the page's
   rowid, `manifest(wt, path, hash, size, mtime)`. Parse in Python (frontmatter, links,
   tasks, log lines), which is the cost of the parser and not under test.
4. Time each reader 30 times on each of the seven worktrees in a fresh connection: the
   first call (cold cache in the process) and the median and p95 of the rest. Time 50
   replaces. Record the database's size and the load time.
5. Over-budget readers: try the maintained table for that fact in the same run's notes,
   or a second run.

The prototype runs Python's `sqlite3` (SQLite 3.54.0 on rogue); the CLI bundles SQLite
through `libsqlite3-sys` 0.38.2. Query plans are the same engine's; per-row overhead in
Python only adds to the readers' times.

## Success criteria
Every reader's median within its predicted budget on every worktree, and the replace under
100 ms, at 100 k pages on rogue: D2 holds as written. Any reader over budget names a
maintained table for stage 3's design, and D2 holds with that fallback if the table keeps
the reader within budget.

## Runs
One line per run after its link, what was tried and what it showed; `yajna validate`
rejects a bare link here. Metric runs also land in results.tsv.

- [[RUN-20261216-fbt1h7]] D2 as written at 100 k pages and seven manifests: a page with backlinks, the log and a rare search under 0.2 ms, a replace 0.5 ms; whole-worktree aggregates over budget (overview 126 ms, membership of all pages 200 ms, a common word ranked 56 to 66 ms)
- [[RUN-20261216-ffbyrd]] the fallback on the same database: counts kept per worktree (overview 0.02 ms, equal to the join's after 50 replaces), the project inside FTS5 (19 to 23 ms) or newest first (0.4 ms), membership per page (0.2 ms); replace with upkeep 0.9 ms
- [[RUN-20261216-fbt1h7]] compute run, not yet described
- [[RUN-20261216-ffbyrd]] compute run, not yet described

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude): H1 holds for every reader that reaches few rows, and fails for the
ones that aggregate over a whole worktree, so D2 holds with its fallback for those facts
only. At 100 k pages and seven manifests, a page with its backlinks, a page of the log
(even at offset 40 000, 12 ms), a rare-word search and a replace are far inside budget:
the join costs nothing per row it reaches. Counts (the overview, 126 ms), membership of
every page (200 ms) and ranking a word that is in almost every page (56 to 66 ms) are
over. Each has a cheap answer that keeps the content-keyed store: counts kept per
worktree in the transaction that changes the manifest (0.02 ms to read; a replace with
this upkeep and a second FTS table 0.9 ms; equal to the join's after 50 replaces); the project as an FTS5 column
(19 ms at 13 k matches) or newest-first order (0.4 ms); membership asked per row shown,
not of all pages (0.2 ms). Stage 3's design should carry three maintained facts (counts
per type, project and status; open tasks; nothing else measured needs one) and choose a
search order for ank: rank costs linear time in the matches in scope, newest-first does
not. Not measured: a cold disk, the CLI's own SQLite, and a real notebook's vocabulary,
which is larger than the generator's 24 words and makes common words rarer.
