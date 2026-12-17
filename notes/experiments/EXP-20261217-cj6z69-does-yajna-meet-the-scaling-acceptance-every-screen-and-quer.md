---
id: EXP-20261217-cj6z69
type: experiment
schema_version: 1
title: "Does yajna meet the scaling acceptance: every screen and query command under 300 ms warm and 1 s after an edit at 100 k pages and 1 M commits, with a server running?"
asks: does PHS-20261216-dh6v39 meet the handoff's acceptance at 100 k pages and 1 M commits, and what is still linear at 1 M pages
found: null               # what came of it, written when it is concluded
project: PRJ-0001
status: active           # planned | active | paused | concluded | abandoned
outcome: null             # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261216-c00qxp]
created: 2026-12-17
author: agent:claude
protocols: []
materials: []
tags: [scale, acceptance]
review: pending
---

## Question
The handoff of `docs/reports/2026-12-16-scaling-handoff.md` (section 1, *Acceptance*) judges
the scaling work on rogue with the report's two runs made again: at 100 k pages and at 1 M
commits, with the node running, every screen of the app and every query command answers in
under 300 ms warm and under 1 s for the first request after one page was edited; the node's
`/api/home/waiting` on rogue's real notebooks under 300 ms warm; one run at 1 M pages,
reported, where anything still linear in pages is a finding. Does 0.64.0 meet it?

## Hypothesis and predictions
H1: with a server keeping the notebook (`yajna serve`; the node runs the same code per
notebook, ADR-0055), every screen meets both budgets at 100 k pages and 1 M commits.
Predictions from the measurements made while building (PHS-20261216-dh6v39's notes): the
API 0.02 to 0.25 s warm and under 0.1 s after an edit at 100 k pages; the inbox and a review
at 1 M commits about 30 ms.

H2 (expected to fail): CLI query commands do not meet 300 ms warm at 100 k pages, because a
CLI command walks the vault (about 0.4 s) whether or not a node runs; the handoff accepts
that floor without a node, and D3's step 2 (the CLI asking a running node) was left out
(ADR-0055). A pass here would mean the walk is cheaper than measured.

At 1 M pages: the walk, the first build of the index and `validate` are linear in pages by
design; the prediction is that every server screen stays under 1 s warm, and that anything
else linear is a finding.

## Plan
1. RUN A, pages: the report's generator (`RUN-20261216-c0e283/gen.py`, seed 7) at 1 k, 10 k
   and 100 k pages; the CLI's query commands, then `yajna serve` with its watcher: every
   screen's endpoint warm and the page and the overview after one page changed.
2. RUN B, commits: the report's history (`RUN-20261216-c0e34y/history.py`) at 1 k, 100 k and
   1 M commits, the same phase, claims and review; the CLI's inbox, phase log and review
   diff, then the server's inbox, review, overview and pages, warm and after an edit.
3. RUN C, the node's home on rogue's real notebooks: a second node on its own socket and
   port, state and cache in the run's directory, `/api/home` and `/api/home/waiting` warm.
4. RUN D, 1 M pages: RUN A's script at one size.

Binaries are timed by path (`YAJNA_BIN`), never through the dev shell's `cargo run` wrapper
(the mistake of RUN-20261216-fmvh9s).

## Success criteria
H1 holds when every server screen's median is under 0.3 s warm and under 1 s after an edit
at 100 k pages (RUN A) and 1 M commits (RUN B), and `/api/home/waiting` is under 0.3 s warm
(RUN C). H2 is judged against 0.3 s too and reported either way. RUN D does not gate.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.
