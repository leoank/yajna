---
id: RUN-20261216-ffbyrd
type: run
schema_version: 1
kind: compute               # bench | compute | assembly | calibration
project: PRJ-0001
experiment: EXP-20261216-fbm01a
protocols: []
status: done                # planned | in_progress | done | aborted
created: 2026-12-16
author: agent:claude
commit: 16ff601
host: rogue
script: notes/runs/RUN-20261216-ffbyrd/run.sh         # executable that re-creates this run, relative to the repo root
asks: 'the fallback on the same database: counts kept per worktree (overview 0.02 ms, equal to the join''s after 50 replaces), the project inside FTS5 (19 to 23 ms) or newest first (0.4 ms), membership per page (0.2 ms)'
found: replace with upkeep 0.9 ms
---

## Notes
D2's fallback for the four readers [[RUN-20261216-fbt1h7]] found over budget, on its
database (the same notebook and worktrees, rebuilt by its script). `fallback.py` adds:
counts kept per worktree (`wt_count(wt, type, project, status, n)` and open tasks per page
and per worktree), updated in the transaction that changes a manifest row; a second FTS5
table with the project as a column; and two ways of asking that do not touch every page.

| reader | first ms | median ms | p95 ms | budget ms |
|---|---|---|---|---|
| overview from the maintained counts, plus the newest 12 log lines | 0.55 | 0.02 | 0.06 | 50 |
| search, a common word, project inside FTS5, by rank | 20 | 19 | 20 | 50 |
| search, two common words, project inside FTS5, by rank | 24 | 23 | 24 | 50 |
| search, a common word, newest first (by rowid) | 3.8 | 0.37 | 1.3 | 50 |
| search, two common words, newest first | 2.0 | 0.46 | 1.4 | 50 |
| membership of one page, from its links | 0.65 | 0.21 | 0.48 | 5 |
| 50 log lines naming one project's pages, newest first | 6.6 | 4.7 | 5.2 | 20 |
| replace, keeping counts and both FTS tables | 1.8 | 0.89 | 10.5 | 100 |

Building the counts from the join takes 1.0 s and the project FTS table 1.2 s, once.
After 50 replaces (25 of which collected the hash they replaced) the maintained counts
still equal the join's on all seven worktrees. Ranking stays linear in the matches:
19 ms for 13 k matches in one project; a scope that holds all 100 k pages would be back
near 56 ms with a word in every page. Membership is never needed for every page at once:
a list or the log in a scope asks it of the rows it shows (D6's limit).

## Reproduce
Run `script` from the repo root in the project's dev shell at `commit`; it must produce the
same outputs. Note here what it cannot control.

## Checklist
- [x] smoke at 1 k pages, then the 100 k run alone on rogue
