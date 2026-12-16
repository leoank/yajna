---
id: EXP-20261216-fmvhvw
type: experiment
schema_version: 1
title: Can one batched git module answer a phase review at 1 M commits in under ten processes, and under 300 ms from a cache keyed by object ID?
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive         # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261216-c00qxp]
created: 2026-12-16
author: agent:claude
protocols: []
materials: []
tags: [scale, git]
review: pending
---

## Question
D5 of the handoff (`docs/reports/2026-12-16-scaling-handoff.md`) puts every git call in one
module that batches its questions, walks no whole history, and remembers answers by
object ID, which never change. [[EXP-20261216-c00qxp]] found a phase review costs 472 git
processes at any history size, and two whole-history walks that add about 5 s at 1 M
commits. Stage 0 of [[PHS-20261216-dh6v39]] (0.54.1) took the processes to 24 on yajna,
but the walks remain: `phase_commits` lists the phase page's commits from the whole
history when the page has no `since`, and orders the set by `rev-list --topo-order HEAD`.
How few processes and how little time can a phase review's git facts take at 1 M commits,
cold and from a cache?

## Hypothesis and predictions
H1: a phase review needs only facts bounded by the phase's own span, so the history's
length drops out. Cold: `rev-parse` of HEAD, one `cat-file --batch-check` that resolves
every claimed commit, one `rev-list --topo-order` from HEAD down to the phase's `since`
(which orders the claims and proves them reachable), one path-limited `log` over the
same range for the page's own commits, one `diff-tree --stdin` for the changed files, and
one `diff-tree -p --stdin` for the review's diff. From a cache keyed by object ID (the
claims and HEAD), only HEAD is asked; after one new commit, the walk and the diff run on
`new HEAD ^old HEAD` only.

- Cold, at 1 M commits: under 10 processes and under 300 ms, against 0.54.1's inbox
  (measured in the same run as the baseline).
- From the cache with HEAD unchanged: 1 process, under 300 ms (likely under 20).
- After one more claimed commit: at most 4 processes.
- The same at 1 k commits as at 1 M, within noise.
- The commits, their order and the changed pages equal 0.54.1's (`yajna phase log`, the
  inbox's pages).

## Plan
1. Build the histories of 1 k and 1 M commits with [[RUN-20261216-c0e34y]]'s
   `history.py` and its notebook steps (a phase, 20 claimed code commits, 20 notes
   commits, its review), unchanged.
2. Baseline: `yajna review inbox` (0.54.1) timed, and its git processes counted through a
   shim.
3. `batched.py` computes the review's facts with the batched calls above, and counts its
   processes: cold (no cache), warm (cache, same HEAD), and after one more claimed commit
   plus a notes commit.
4. Compare its ordered commits with `yajna phase log` and its changed pages with the files
   the claimed commits touch under `notes/` per 0.54.1.
5. With and without a commit-graph, since whole-history walks were the only ones that a
   commit-graph helped.

The prototype is Python driving the `git` binary, as the module will (no libgit2 or
gitoxide, per the handoff's section 2). Claims older than `since` would need one
`merge-base --is-ancestor` each; the fixture has none, and the run notes the case.

## Success criteria
At 1 M commits, cold under 10 processes and 300 ms, cached under 300 ms, after one commit
at most 4 processes, and equal answers. Then stage 2 builds D5 as written. Over budget
names the call that is, and whether a commit-graph or a cache fixes it.

## Runs
One line per run after its link, what was tried and what it showed; `yajna validate`
rejects a bare link here. Metric runs also land in results.tsv.

- [[RUN-20261216-fmvh9s]] a phase review's git facts at 1 M commits: cold 5 processes and 83 ms, from the cache 1 process and 6 ms, after one more claimed commit 3 processes and 33 ms, answers equal yajna's; 0.54.1's inbox 47 processes (its times there went through `cargo run`; see the correction); a commit-graph changes neither
- [[RUN-20261216-j5nhnt]] D5 as built in 0.55.0: the inbox at 1 M commits in 26.5 ms and 3 processes against the release 0.54.1's 1 452 ms and 47, the same commits and order
- [[RUN-20261216-fmvh9s]] compute run, not yet described
- [[RUN-20261216-j5nhnt]] compute run, not yet described

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude): H1 holds. Bounded by the phase's span, a review's git facts cost the
same at 1 M commits as at 1 k: 5 processes and 83 ms cold (61 ms at 1 k), 1 process and
6 ms from a cache keyed by HEAD and the claims, and 3 processes and 33 ms after one more
claimed commit, with the commits, their order and the changed pages equal to 0.54.1's.
The 0.54.1 inbox took 47 processes and 1.45 s on the same notebook (0.29 s at 1 k;
corrected from 3.0 and 1.6 s, which timed the dev shell's `cargo run` wrapper), and 0.55.0,
which builds this, 3 processes and 26.5 ms ([[RUN-20261216-j5nhnt]]). A commit-graph is not needed. Stage 2
builds D5 as prototyped: resolve claims with one `cat-file --batch-check`, walk
`HEAD ^since` once for order and reachability, list the page's own commits with one
path-limited `log` over the same range, read files and patch with one `diff-tree --stdin`,
and on a moved HEAD walk only `new ^old` (with `--boundary` proving the old HEAD is still
below). Still to check while building: claims older than `since`, and the order on a
branching history.
