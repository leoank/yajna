---
id: EXP-20261023-kjtrwp
type: experiment
schema_version: 1
title: Does file watching see what runs write, on the storage they write to?
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: inconclusive     # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-10-23
author: agent:claude
protocols: []
materials: []
tags: [serve]
review: approved
approval: {by: ank, on: 2026-12-22, in: REV-20261222-hnwd1j}
asks: does filesystem watching see what runs write, per filesystem and host
found: on the laptop events take 0.27 s and polling 0.5 s with nothing missed, once open files are looked at every second; network storage, the half that decides `auto`, not measured
---

## Question
Do filesystem events reach `yajna serve` for the files runs write, on the filesystems they
write to, and does `watch = "auto"` choose polling exactly where they do not
(`docs/files-viewer.md` 5.5, ADR-0028)?

## Hypothesis and predictions
- On local filesystems (APFS, ext4, tmpfs) notify delivers a change within 100 ms, and the
  250 ms debounce turns a log written a line per millisecond into at most four events a
  second.
- On NFS, Lustre or GPFS, writes made on the same host are seen and writes from a compute
  node are not; `statfs` names those filesystems reliably, so `auto` polls there.
- A realistic session (a dozen open files, a few dozen expanded directories) holds under
  100 inotify watches.

If writes from other hosts do arrive on some network filesystem, `auto` can watch there; if
writes from the same host are missed too, polling is the only option on it.

## Plan
1. A probe built on notify (in the run's directory) watches a directory and prints each
   event with its delay; a writer script appends lines at set rates, creates, renames,
   truncates and deletes files.
2. Writers on the same host and, where the storage is shared, on another node.
3. Filesystems: the laptop's APFS, rogue's local disk, a tmpfs, and the cluster's shared
   storage (ank to name which).
4. Record per filesystem: delivery delay, missed events, `statfs` magic, watch count; one
   RUN per machine.

## Success criteria
- A table of what each filesystem delivers, from which host.
- The `auto` rule in `docs/files-viewer.md` 5.5 confirmed or changed, before step 4 is
  built on it.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv.

  1.5 s polled, none missed; but a log written through one open handle produced events
  only when opened and closed, so a running job's log would have waited 30 s.
  about once a second, polled appends arrive in 0.5 s. The cluster's storage, from the
  login node and from a compute node, is still to run.

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude, 2026-12-22): half answered. On APFS every append that opened and closed
its file arrived in 0.27 s through events and 0.5 s polled, none missed. macOS reported a log written
through one open handle only when it was opened and closed ([[RUN-20261024-p44p6z]]), so open files are
now looked at every second ([[RUN-20261024-p68f0e]]). [[EXP-20261216-g2cy0z]] later found the same at
100 000 files, on FSEvents and on inotify: nothing missed, and the same gap for open handles on macOS.

What the question was mainly about is not answered: whether events from another host arrive on NFS,
Lustre or GPFS, and so whether `watch = "auto"` polls in the right places. No network filesystem was
measured. A run that needs it starts a new experiment on that storage.
