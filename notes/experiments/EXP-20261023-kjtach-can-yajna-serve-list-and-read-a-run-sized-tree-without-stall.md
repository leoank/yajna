---
id: EXP-20261023-kjtach
type: experiment
schema_version: 1
title: Can yajna serve list and read a run-sized tree without stalling?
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
asks: can `yajna serve` list a million-entry directory and read ranges of a 10 GB file fast enough
found: on the laptop, after a fix it found, 0.3 s at 100 000 entries and 4 s at a million (3.5 s of it the disk), ranges 0.2 ms anywhere in 10 GB; network storage not measured
---

## Question
Can `yajna serve` list a directory of 100 000 to 1 000 000 entries, and read a range from
a file of many gigabytes, fast enough for the files viewer (`docs/files-viewer.md` 5.4),
on the disks where runs write?

## Hypothesis and predictions
Reading, stat-ing and sorting a whole directory before handing out its first page is
cheap enough:

- 100 000 entries: first page in under 300 ms on local NVMe, under 2 s on network storage.
- 1 000 000 entries: first page in under 3 s, server memory under 300 MB with ten such
  listings cached.
- A `Range` read anywhere in a 10 GB file: first byte in under 50 ms locally, whatever the
  file size.

If the first two fail, directories above a threshold are streamed unsorted and without a
stat per entry (kinds resolved on demand), and the design changes before step 2 lands.

## Plan
1. A generator script beside the run page builds a synthetic tree: directories of 1 000,
   100 000 and 1 000 000 empty files, a tree of 50 000 nested directories, a 10 GB file of
   random bytes, symlinks out of the tree and a loop.
2. A bench against the step-2 server (`list` first page, full walk of the pages, `stat`,
   `raw` with ranges at the start, middle and end), with server RSS sampled.
3. Run it on the laptop (APFS), on rogue (local disk), and on the storage runs on the
   cluster write to; one RUN per machine, metrics in `results.tsv`.

## Success criteria
- The numbers above, or the threshold where they stop holding, per filesystem.
- The listing design in `docs/files-viewer.md` 5.4 confirmed or changed on the evidence,
  before step 2 is merged.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv.

  at a million, four to five times over; a stat per entry and an allocating sort were to
  blame. Ranges 0.2 ms anywhere in 10 GiB, 1.8 GiB/s streamed.
  where the disk's own directory read takes 3.5 s; cached pages about 1 ms, memory 192 MB.
  Rogue and the cluster's storage are still to run.

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude, 2026-12-22): on the laptop, yes, after a fix this experiment
found. As built, the first page took 1.3 s at 100 000 entries and 14.7 s at a million, four to five times
over the predictions, from a `stat` per entry and a sort that allocated ([[RUN-20261023-pjazct]]). With
both fixed it takes 0.33 s and 4.0 s ([[RUN-20261023-pn80r2]]). That is still slightly over the predicted
0.3 s and 3 s, but reading the million-entry directory alone takes the disk 3.5 s. Ranges anywhere in a
10 GB file take 0.2 ms, and memory stayed at 192 MB. On this evidence
the listing design of `docs/files-viewer.md` 5.4 is kept.

No other machine and no network storage was measured, so the 2 s prediction for network storage is
untested. How the server grows with a notebook, not a directory, was later measured
at 100 k pages in [[EXP-20261216-c00qxp]].
