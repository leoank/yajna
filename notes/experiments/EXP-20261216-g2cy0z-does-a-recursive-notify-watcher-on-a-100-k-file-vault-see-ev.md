---
id: EXP-20261216-g2cy0z
type: experiment
schema_version: 1
title: Does a recursive notify watcher on a 100 k-file vault see every change, and how late, for editor saves, a git checkout of thousands of files and appends to an open file?
project: PRJ-0001
status: active            # planned | active | paused | concluded | abandoned
outcome: null             # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261216-c00qxp, EXP-20261023-kjtrwp]
created: 2026-12-16
author: agent:claude
protocols: []
materials: []
tags: [scale, serve]
---

## Question
D3 of the handoff (`docs/reports/2026-12-16-scaling-handoff.md`) has the node watch each
served vault and apply changes as they arrive, so that its requests never walk, and
reconcile by walking at start and at a slow interval because a watcher is not proof.
How good a hint is the watcher at 100 k files? For the changes a notebook sees (editor
saves, a `git checkout` that rewrites thousands of files, a process appending to a file
it keeps open), which ones arrive, how late, and when does the watcher itself say it lost
track (a rescan flag)? The answer sets the reconcile interval and whether open files need
their own polling, as `yajna serve`'s files view found ([[EXP-20261023-kjtrwp]]: FSEvents
reported 2 000 lines written through one handle only at open and close).

## Hypothesis and predictions
H1: the `notify` crate's recommended watcher (8.2.0, as `yajna-serve` uses), watching the
vault recursively, reports every closed write and rename within 1 s, and the only gap is
writes through a handle kept open.

- FSEvents (macOS, rogue), 100 k files: ready in under 1 s (one stream for the tree).
- Editor saves (2 000 in 20 s, half written in place, half written to a temporary file and
  renamed over): none missed, delay p99 under 1 s.
- `git checkout` of a branch that differs in 5 000 files, and back: none missed, or a
  rescan flag, within 2 s of the checkout's end.
- Appends to a file kept open (one every 100 ms for 10 s): FSEvents reports few of them
  before the close, as [[EXP-20261023-kjtrwp]] found.
- inotify (aarch64-linux): ready in under 1 s for the vault's few hundred directories,
  every save and append reported within 100 ms; a checkout of 5 000 files within the
  default queue (16 384 events), or an overflow flagged as a rescan.

## Plan
1. The 100 k-page notebook from [[RUN-20261216-c0e283]]'s `gen.py` (seed 7), a git repo;
   before watching, a branch `other` that changes 5 000 random runs.
2. `watchprobe`, a Rust program on `notify` 8.2.0, watches `notes/` recursively and
   writes every event (time, kind, rescan flag, path) to a file; it is built offline from
   the crates the workspace already uses.
3. `watch.py` runs the three scenarios one after the other with 5 s to settle between
   them, records when each change was done, and matches every changed path to its first
   event after that moment: missed paths, delays (p50, p99, max), events, rescan flags.
4. The same on Linux (inotify), on an aarch64 machine of ank's; the run page says which.

Not tested here: network and container filesystems, and FSEvents' history after a
restart.

## Success criteria
No change missed without a rescan flag, and delays within the predictions: the node can
apply events as they come and reconcile by walking every few minutes. Missed changes or
late ones set the reconcile interval from the worst delay seen, and open files get
polled, as in the files view.

## Runs
One line per run after its link, what was tried and what it showed; `yajna validate`
rejects a bare link here. Metric runs also land in results.tsv.

- [[RUN-20261216-g2cy6d]] FSEvents at 100 k files: no save or checkout change missed, no rescan flag; saves reported in 11 ms (max 24), a checkout of 6 686 files fully reported before it returned; appends through an open handle not reported until the close; inotify still to run
- [[RUN-20261216-g2cy6d]] compute run, not yet described

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.
