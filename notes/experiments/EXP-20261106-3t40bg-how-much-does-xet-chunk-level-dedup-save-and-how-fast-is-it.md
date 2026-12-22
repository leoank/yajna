---
id: EXP-20261106-3t40bg
type: experiment
schema_version: 1
title: How much does Xet chunk-level dedup save, and how fast is it, on model checkpoints, imaging stacks, tables and synthetic edits?
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: inconclusive     # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-11-06
author: agent:claude
protocols: []
materials: []
tags: [data, xet]
review: approved
approval: {by: ank, on: 2026-12-22, in: REV-20261222-hnwd1j}
asks: how much chunk-level dedup saves
found: 'dedup pays for appended rows and local edits (0.5 to 1%), not for scattered row edits (22%), deleted rows (96%), full-training checkpoints or a second sample; zstd per chunk beats LZ4; public stand-ins, no lab data'
---

## Question
ADR-0035 makes chunk-level dedup the core of the data strategy. On the lab's real data,
how much space does it save over storing each version whole, and how fast are chunking,
hashing and compression on the laptop and on oppy? Where it saves little, is the store still
worth it for copies and partial fetches?

## Hypothesis and predictions
H1: dedup saves most where versions share bytes, not where they share meaning.
Predictions, stored bytes against the sum of the inputs:
- synthetic edits: original plus at most two chunks (256 KiB) per edit;
- tables: CSV versions with appended or edited rows, under 1.1x of one version; Parquet
  rewrites, little saving, since compression changes every page;
- checkpoints: successive full fine-tuning checkpoints share almost nothing (every weight
  moves); frozen layers, adapters and optimizer-free exports share most; byte grouping
  (BG4) saves 10 to 25% on bf16/fp32 over LZ4 alone;
- imaging: two sessions of different samples share almost nothing; repeated calibration
  or dark frames and unchanged metadata dedup fully.
Throughput: at least 300 MB/s per core for chunk plus hash on the laptop, and ours within
20% of xet-core. If false (dedup well below this on checkpoints or tables), the gain is
safe copies and partial fetches, and the design keeps them but drops dedup-driven features
(remote `chunks/` lookups) from early steps.

## Plan
1. Data, recorded with paths, sizes and sha256 in each run: ten successive checkpoints of
   one training run (rc2s2 or a PRJ-0005 run on oppy); two or three imaging sessions from
   PRJ-0005; a CSV and a Parquet dataset with appended and edited versions; the synthetic
   files from [[EXP-20261106-3t3nn2]].
2. For each set, with our crate and with xet-core: total input, unique chunk bytes, stored
   bytes after compression (LZ4 only and with BG4), xorb count, wall time and MB/s single
   threaded and parallel; on the laptop and on oppy.
3. Baselines: whole-file storage (what git-annex would keep) and `zstd -3` of each file.
4. One row per data set and implementation in `results.tsv`, via `===RESULT===`.

## Success criteria
Numbers for all four kinds, ours against xet-core, and a decision recorded in
`docs/data.md`: whether BG4 is on by default, whether `data add` queries remote `chunks/`
indexes, and what *Risks* says about imaging.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv.

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude, 2026-12-22, asked for by ank): dedup saves where versions share long runs of
bytes, as H1 says, but several predictions missed, and none of the data was the lab's. The numbers are
from [[RUN-20261106-4vftn2]], on public stand-ins and one laptop, as the share of a later version that
had to be stored.

- Paid: 1% of rows appended cost 1%; three edits in 100 MB cost 0.5%; frames of a time-lapse 24 to 66%.
- Did not pay, as predicted: successive checkpoints of full training, and a second sample, cost all of
  themselves.
- Missed: scattered changes to a table were predicted under 1.1x and are not cheap. 100 edited rows cost
  22% of the file and deleting 1% of the rows cost 96%.
- Missed: byte grouping was to save 10 to 25% over LZ4 on weights. It saved 6% on BERT and nothing on
  Pythia. Choosing it automatically cost nothing worth counting.
- Missed narrowly: our chunker, at about 950 MB/s, is well over the 300 needed but 20 to 25% behind
  xet-core's, not within 20%.

Compression mattered as much as dedup. On the images LZ4 kept 43% where zstd -3 on the same chunks
keeps 25% ([[RUN-20261106-5g081k]]), so zstd per chunk became an option of the stores.

The question asked about the lab's real data, and that part is open: no lab imaging, no Parquet and no
run on oppy. For sessions of different samples, expect safe copies and partial fetches, not savings.
