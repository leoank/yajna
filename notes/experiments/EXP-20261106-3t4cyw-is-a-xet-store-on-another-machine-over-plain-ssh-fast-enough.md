---
id: EXP-20261106-3t4cyw
type: experiment
schema_version: 1
title: Is a Xet store on another machine over plain ssh fast enough for add, push, get and dedup lookups?
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive         # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-11-06
author: agent:claude
protocols: []
materials: []
tags: [data, xet]
review: approved
approval: {by: ank, on: 2026-12-22, in: REV-20261222-hnwd1j}
asks: is a store on another machine over plain ssh fast enough
found: 'yes once batched: a push 2.4 times faster than scp to oppy on a slow link, 16k existence checks in 1.9 s; tried with 0.56 GB, not 10'
---

## Question
`docs/data.md` reaches stores on other machines with plain ssh commands, nothing
installed there. Is that fast enough to push and get tens of gigabytes and to answer dedup
lookups during `data add`, or does it need a helper on the far side?

## Hypothesis and predictions
H1: with one multiplexed ssh connection and batched commands, bulk transfer is bounded by
the network, not by the protocol, and lookups are cheap enough to run during `add`.
Predictions: push and get of 10 GB reach at least 80% of `scp`'s throughput for the same
bytes; existence checks for 16k objects (one eligible chunk every 64 MB of 1 TB) take under
30 s batched, against minutes one by one. If false, `add` consults only `local`'s index and
remote lookups move to `push`, or a `yajna data serve --stdio` helper is reconsidered.

## Plan
1. A store on oppy at a scratch path; the laptop reaches it over the usual ssh config.
2. Push and get 10 GB (checkpoints from [[EXP-20261106-3t40bg]]) through the step 4
   prototype; the same bytes with `scp` and `rsync` as baselines.
3. Existence checks for 1k, 16k and 100k objects one per round trip, batched in one
   remote command, and with `ls` of the fan-out directories.
4. Repeat from the lab network and from home, recording latency.

## Success criteria
Throughputs and lookup times for each case in `results.tsv`, and the choice for
`data add`'s remote lookups written into `docs/data.md` section 4.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv.

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude, 2026-12-22, asked for by ank): yes, with batched commands. In
[[RUN-20261106-5z2189]], from rogue to oppy over a slow link, a push took 198 s where scp of the same 59
files took 482 s, and a get came back whole at 3.9 MB/s. Both are bounded by the link, and dedup and
compression shrink what crosses it. 16 000 existence checks took 1.9 s in one command, where one ssh
each would take about 4 hours. Nothing needs to be installed on the far side.

`data add` still looks for duplicates in `local` only, since a remote lookup costs a round trip of about
a second here. The run used 0.56 GB, not the planned 10, and one slow link: the lab's network and a
store of terabytes are untested.
