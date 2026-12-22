---
id: EXP-20261216-fjqymm
type: experiment
schema_version: 1
title: Can the node's updater and CLI commands update and read one SQLite index in WAL at once with no lost update, no reader error and bounded waits?
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive         # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261216-c00qxp, EXP-20261128-qdp45p, EXP-20261216-fbm01a]
created: 2026-12-16
author: agent:claude
protocols: []
materials: []
tags: [scale, index]
review: approved
approval: {by: ank, on: 2026-12-22, in: REV-20261216-dhaghp}
asks: can the node's updater and CLI commands update and read one SQLite index in WAL at once with no lost update, no reader error and bounded waits
found: 'yes with stat, read, stat and a racy mark for entries written within 1 s of their mtime: 0 lost in 3 trials against 1 to 3 for the control, no reader error, reads p99 0.02 ms; draft conclusion for ank'
---

## Question
D1 of the handoff (`docs/reports/2026-12-16-scaling-handoff.md`) keeps one index per
notebook on disk, brought up to date by whoever opens it: the node's updater and any CLI
command, often at once (a command while the node runs, two agents in two worktrees). Can
they share one SQLite file in WAL mode with short write transactions and lose no update,
give no reader an error, and keep every wait bounded? And what rule decides who applies a
change that two of them saw? [[EXP-20261128-qdp45p]] found that unlocked `yajna new` calls
lost counters 20 times out of 20, so the rule is checked against a control that breaks it.
The schema is [[EXP-20261216-fbm01a]]'s: pages by blob ID, a manifest, counts kept in the
same transaction.

## Hypothesis and predictions
H1: content-keyed rows make a write idempotent, so no process has to own the index. Each
updater stats a file, reads it, stats it again, and keeps the bytes only when the two
stats agree; in its write transaction (`BEGIN IMMEDIATE`) it stats the file a third time
and skips it if it changed since (the next pass or the watcher's event has it). An entry
whose mtime is not older than the moment it is written is marked racy and is hashed
again on the next pass (git's rule for its own index). Then:

- With the rule: after the editors stop and each process ends its pass, the manifest
  holds the true blob ID of every file and no file is missing or extra: 0 lost updates in
  60 s of edits, including same-size rewrites forced into the same mtime.
- Control (read, then stat once; no third stat; no racy mark): at least one lost update,
  so the test can see one.
- No reader gets an error (busy timeout 5 s); reader latency p99 under 50 ms and max under
  200 ms; a writer waits for the write lock under 100 ms at p99.
- Inside one read transaction the kept counts always equal the manifest's (no torn read).
- The WAL stays under 64 MB with readers running all the time (checkpoints are not
  starved).

## Plan
1. A 10 k-page notebook from [[RUN-20261216-c0e283]]'s `gen.py` (seed 7), as files on
   disk; the index in the run's temp directory.
2. `writers.py` starts, for 60 s per arm: two editors (rewrite a file with new text, append
   to one, create one, delete one, and rewrite one twice at the same size with its mtime
   forced to the same nanosecond), all on a working set of 500 files so the updaters
   collide; one node updater walking in a loop; three CLI commands that walk and then read,
   with a random pause; two readers that read a page and the overview without pause.
3. Stop the editors, let every process finish two more passes, stop them, and compare the
   manifest with the true blob ID of each file on disk, with no healing pass in between.
4. Run four arms, three trials each, same seed, each on a fresh copy: the rule; the control; and, to say
   which step matters, the rule without its racy mark and the rule without its third
   stat. (Added after a smoke test at 1 k pages, before the run.)
5. Record lost updates, reader errors, latencies, lock waits, torn reads and WAL size.

The processes are Python with `sqlite3` (SQLite 3.54.0); the CLI's own locking is
SQLite's, so the result carries over, not its timings. APFS on rogue keeps nanosecond
mtimes; the same-tick case is forced with `os.utime` to stand for coarser filesystems.

## Success criteria
The rule arm loses nothing and meets the latency and WAL bounds, and the control arm loses
at least one update. Then D1 needs no owner and no lock beyond SQLite's, and stage 3 adopts
the rule as written. A rule arm that loses an update rejects H1, and the run says which step
let it through.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv.


## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude): H1 holds. A node updater, three CLI commands and two readers shared
one SQLite file in WAL under 12 000 edits a minute with no owner and no lock beyond
SQLite's: no update lost in three trials, no reader error, no torn read of the kept
counts, read latency p99 0.02 ms and max 26 ms, write-lock waits p99 10 ms, the WAL under
5 MB. The control lost updates in every trial, so the check can see one. Of the rule's
steps, the racy mark is the one that matters: without it a same-size rewrite within the
mtime's granularity was lost in two trials of three. The third stat inside the write
transaction changed no outcome; keep it for what this check cannot see (a slow updater
writing older bytes than a faster one did, until the next pass heals it), since it costs
one stat per file written. Two writers that saw the same change both apply it, and the
content key makes that harmless. For stage 3: adopt the rule (stat, read, stat; stat again
in `BEGIN IMMEDIATE`; racy within 1 s), and skip writing an entry whose hash did not
change, since rehashing racy entries made the rule's write transactions three times longer
than the control's.
