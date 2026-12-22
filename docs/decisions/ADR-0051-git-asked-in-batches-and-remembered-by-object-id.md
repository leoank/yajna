# ADR-0051: Git is asked in batches, bounded by what the caller knows, and remembered by object ID

Status: accepted (ank, 2026-12-22)
Date: 2026-12-16
Builds on: ADR-0047 (a phase is its commits)
Rests on: EXP-20261216-fmvhvw (RUN-20261216-fmvh9s), EXP-20261216-c00qxp (RUN-20261216-c0e34y)
Decided by ank in: `docs/reports/2026-12-16-scaling-handoff.md`, D5

## Context
A phase review cost 472 git processes at any history size, and two whole-history walks
added about 5 s at 1 M commits (EXP-20261216-c00qxp). 0.54.1 took the inbox's part to one
`diff-tree` per review, but `phase_commits` still resolves and tests each claim with two
processes, orders the set by `rev-list --topo-order HEAD` over the whole history, and
`segments` (a review's diff) spends two processes per commit and three per file. The
prototype of EXP-20261216-fmvhvw answered the same review at 1 M commits in 5 processes
and 83 ms cold, 1 process and 6 ms from a cache, with equal answers.

## Decision
1. **One module, `history`, for the questions a review asks of git**, each a batch:
   - names to commits, many at once: `cat-file --batch-check`;
   - a walk with its parents: `rev-list --topo-order --parents <tip> --not <bounds>`;
   - what commits changed, file by file with both blob IDs: `diff-tree --stdin --raw`;
   - subjects and dates: `log --no-walk --stdin`.

   It runs the `git` binary, as before; no library.
2. **Every walk is bounded by something the caller holds**: a phase's `since`, a review's
   base, an approved review's head, the parents of a claim older than the phase. Nothing
   asks `rev-list HEAD` or `log HEAD -- <path>` without a lower bound. A phase page's own
   commits are the commits of its walk that change it (no merges), found in the same
   `diff-tree` as everything else, not a separate path-limited `log`.
3. **What is a function of object IDs is kept on disk, per repository, and never
   invalidated**: a commit's parents, subject and date, its changes, and a walk keyed by
   its tip and bounds. The file lives in yajna's cache directory, named after the
   repository's git common directory, so every worktree of a repository shares it. It is
   a cache: deleting it changes no answer, only the time.
4. **What a person reads stays git's own output**: the patches `review show --diff`
   prints are still `git diff`.

## Consequences
- A phase review costs a handful of processes cold, one (`rev-parse HEAD`) when nothing
  moved, and its new commits after a commit; the history's length drops out.
- A file whose changes in the phase chain from its first old blob to its last new one,
  with no other commit between, is one segment, as before, decided from the kept changes
  instead of a `rev-list -- <path>` per file.
- Other git calls (init, sync, export, the files view) stay one-shot through
  `parallel::git`; they run once per command and were not measured to matter. They move
  to the module when a measurement says so.
- A library (libgit2, gitoxide) is reconsidered only if a measurement shows the
  remaining spawns break a budget, as a new experiment.

## Alternatives considered
- **A commit-graph.** It helped none of the walks that remain bounded, and took 113 s to
  write at 1 M commits (RUN-20261216-fmvh9s).
- **A library.** Excluded by the handoff's section 2; the spawns that remain are few.
- **Caching answers keyed by HEAD only.** Any commit empties it; keying by object IDs
  keeps every answer that is still true.
