---
id: EXP-20261216-c00qxp
type: experiment
schema_version: 1
title: How does each operation's time grow with a notebook's pages and commits, toward kernel scale?
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive         # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-12-16
author: agent:claude
protocols: []
materials: []
tags: [serve, scale, performance]
review: pending
---

## Question
The node's `/api/home/waiting` takes 11 s on rogue's 8 notebooks, and yajna's own inbox
5 s for two open phase reviews (654 `git` processes). Before the report on the
architecture, measure how the time of each operation grows with the two sizes that matter:
the pages in the vault and the commits in the history. Which operations are linear (or
worse) in either, and where does each cross what a screen may take (300 ms), toward a
notebook the size of the Linux kernel's history (about 1.3 M commits) and beyond 100 k
pages?

## Hypothesis and predictions
H1: every read through the server is at least linear in pages, because each request walks
the vault to decide whether the SQLite index is stale and then loads every entity, and any
change rebuilds the whole index after validating every page; and a phase review is linear
in commits, because `phase_commits` lists the whole history (`rev-list --topo-order HEAD`).

- If true: a warm `GET /api/pages/<id>` grows about tenfold from 10 k to 100 k pages and
  passes 300 ms by 100 k; a request after one page changed takes seconds at 10 k and tens
  of seconds at 100 k; `yajna show <id>` (which parses every page to find one) grows the
  same way; and the inbox with one phase review passes 1 s at 100 k commits and 10 s at
  1 M.
- If false: some of these stay flat (the operating system's caches hide the walk, or git
  stops early), and the report names only the ones that grow.

## Plan
1. RUN A, pages: generate project notebooks of 1 k, 10 k and 100 k pages (experiments,
   runs, a log line each, one commit) with a seeded generator; time, warm and after one
   page is touched: `yajna tasks`, `yajna show`, `yajna validate`, and through
   `yajna serve` `/api/notebook`, `/api/pages/<id>`, `/api/log`, `/api/search`.
2. RUN B, commits: histories of 1 k, 100 k and 1 M commits made with `git fast-import`,
   with a phase whose review covers 20 claimed commits; time `yajna review inbox`, the
   git commands it rests on, and the same with a commit-graph written.
3. The release `yajna` 0.54.0 on PATH, on rogue (M3 Max, APFS), each timing the median of
   five after one warm-up.

## Success criteria
Medians at every size for every operation, so each has a measured growth (slope between
sizes). The hypothesis holds where the predictions above are met; the report rests on
these numbers, not on extrapolation from the 8 real notebooks.

## Runs
One line per run after its link, what was tried and what it showed; `yajna validate`
rejects a bare link here. Metric runs also land in results.tsv.
- [[RUN-20261216-c0e283]] pages axis, 1 k to 100 k pages: every read and write is linear in pages or worse; validate 213 s at 100 k (quadratic), serve starts in 18.5 min, any change costs 16 s on the next request
- [[RUN-20261216-c0e34y]] commits axis, 1 k to 1 M commits: one phase review costs 472 git processes at any size, 3 s at 1 k and 8 s at 1 M commits; whole-history walks appear from 100 k

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude): H1 holds, and the predictions were too kind. On pages: a warm
`GET /api/pages/<id>` grows 8x from 10 k to 100 k and reaches 0.32 s; after one changed page
a request takes 1.5 s at 10 k and 16 s at 100 k (whole index rebuilt behind a full
validate); `validate` is quadratic (2.6 s to 213 s), `serve` start 29 s to 18.5 min, and
the unpaginated `tasks` and the inbox 13 s. On commits: the inbox with one phase review
passes 1 s at every size, because its cost is 472 git processes regardless of the
history (3.0 s at 1 k); the history adds about 5 s at 1 M (whole-history walks), which a
commit-graph does not remove. Every operation that reads the notebook is at least linear
in its pages per request, and every review linear in its commits in processes. The
report (`docs/reports/2026-12-16-scaling.md`) rests on these two runs.
