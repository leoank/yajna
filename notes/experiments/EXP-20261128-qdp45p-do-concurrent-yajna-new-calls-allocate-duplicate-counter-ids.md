---
id: EXP-20261128-qdp45p
type: experiment
schema_version: 1
title: Do concurrent yajna new calls allocate duplicate counter IDs or lose counters.yaml, and does a lock file taken with std's File::lock stop both?
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive         # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-11-28
author: agent:claude
protocols: []
materials: []
tags: [cli, serve]
review: pending
---

## Question
Counter IDs (`PRJ`, `PRO`, `MAT`, `EQP`, `BLD`, `REV`) come from `notes/counters.yaml`:
`Vault::allocate` reads it, adds one and writes it back, with no lock. ADR-0036 adds a
second writer (the socket service) and asks for a lock that the CLI takes too, with a test
of both allocating at once. Two questions: does the unlocked path actually go wrong when
processes allocate at once (duplicate IDs, or a writer truncating the file while another
reads it and so resetting every counter), and does an exclusive `std::fs::File::lock`
(flock on Unix) held on `counters.yaml` itself for the read, increment and in-place write
stop it, across processes, on this Mac?

## Hypothesis and predictions
H1: the unlocked path races. H2: the lock makes allocation serial.

- If H1 holds: some trials of 16 concurrent `yajna new` (8 protocols, 8 materials) in a
  fresh lab end with fewer distinct IDs than pages, or with a counter in `counters.yaml`
  that does not match the pages of its prefix (the preset `EQP: 3` reset among them).
- If H1 is false: 20 trials show none of that, and the race is too narrow to matter at
  human speed; the lock is still wanted for the service, but not urgent.
- If H2 holds: with the lock, every one of 20 trials gives 8 distinct `PRO` and 8
  distinct `MAT` IDs, numbered 1..8, and `counters.yaml` reads `PRO: 8`, `MAT: 8`, `EQP: 3`.

## Plan
1. RUN 1, the baseline: `run.sh` with the current binary (0.46.1, no lock). 20 trials;
   each makes a fresh lab, creates 3 equipment pages, then starts 16 `yajna new` at once
   and checks the IDs and `counters.yaml`.
2. Build the lock into `Vault::allocate` (and a shared lock in `read_counters`).
3. RUN 2: the same script with the locked binary.

## Success criteria
- H2 is accepted when RUN 2 has 0 bad trials out of 20, the lock is kept, and the Rust
  test runs allocations from several threads and processes at once.
- If RUN 1 also has 0 bad trials, H1 is not shown; the lock goes in for ADR-0036 anyway,
  and the conclusion says the race was not observed.

## Runs
One line per run after its link, what was tried and what it showed; `yajna validate`
rejects a bare link here. Metric runs also land in results.tsv.
- [[RUN-20261128-qe2zgs]] the baseline, unlocked: 20 of 20 trials bad, IDs shared in every one, other prefixes' counters lost in 7
- [[RUN-20261128-qezf69]] with the lock on `counters.yaml`: 0 of 20 bad
- [[RUN-20261128-qe2zgs]] compute run, not yet described
- [[RUN-20261128-qezf69]] compute run, not yet described

## Conclusion
Draft by agent:claude, for ank to approve. Both hypotheses hold. Unlocked, concurrent
`yajna new` is wrong every time it is tried at this rate: 20 of 20 trials gave pages that
share an ID, and 7 lost the counters of other prefixes (the preset `EQP: 3`) because a
reader caught the file truncated mid-write; no command reported an error. An exclusive
`File::lock` on `counters.yaml` itself, held from the read to the write, with the new text
written over the old, gave 0 bad trials of 20. Kept: ADR-0044, `Vault::update_counters`,
and two tests (16 processes at once in `tests/cli.rs`, 8 threads of 25 allocations in
`vault.rs`). Not tried: Linux, NFS.
