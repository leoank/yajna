---
id: EXP-20261106-3t3nn2
type: experiment
schema_version: 1
title: "Does tools/yajna-xet reproduce xet-core byte for byte: chunk boundaries, chunk, xorb and file hashes, serialized xorbs and shards?"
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
asks: does our own Xet crate match xet-core byte for byte
found: yes, all 88 fields of 11 cases match xet-core 1.8.0, and Hugging Face's reference xorb and four shards are rebuilt byte for byte
---

## Question
`docs/data.md` (ADR-0035) implements the Xet format in our own crate, `tools/yajna-xet`,
written from the specification rather than depending on xet-core. Data written by it is only
portable to Hugging Face, Shardline or xet-core if every chunk boundary, hash, xorb and shard
is identical. Is it?

## Hypothesis and predictions
H1: an implementation written from the spec (huggingface.co/docs/xet v1.1.0, cross-read
with `draft-denis-xet`) produces exactly what xet-core 1.8.0 produces. If H1 is true, every
case below matches byte for byte. If false, the first difference names a place where the
spec is ambiguous or wrong (the draft already notes one: `MIN_CHILDREN` against the cut
rule in the Merkle grouping), and we follow xet-core there and record it.

## Plan
1. Build `tools/yajna-xet` step 1: gear table, chunker, chunk/xorb/file/verification
   hashes, the hash string form, xorb and shard serialization and parsing.
2. A throwaway harness in the run's directory (its own Cargo project and flake, not a yajna
   dependency) uses xet-core 1.8.0 to write, for each case, chunk boundaries and hashes,
   the xorb hash and bytes, and the file hash.
3. Cases: an empty file; 1 byte; 8191 and 8192 bytes; 128 KiB of zeros; 300 MB of
   seeded random bytes; that file with 1 byte inserted, 1 MB deleted and 64 KiB
   overwritten at known offsets; Hugging Face's `xet-team/xet-spec-reference-files`
   (a CSV, its xorb and shards with and without footer).
4. Compare; serialized xorbs are compared with the footer's nonce bytes zeroed, as the hash
   excludes them. Write each case's expected values out as test vectors.

## Success criteria
Every case identical, or each difference explained and resolved in our crate. The vectors
are committed as `tools/yajna-xet` tests, so step 3 of `docs/data.md` starts on a
verified format.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv.

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude, 2026-12-22, asked for by ank): yes. In
[[RUN-20261106-4a78zt]] all 88 fields of the 11 cases are the same through xet-core 1.8.0 and through
`tools/yajna-xet`: chunk boundaries and hashes, file hashes, and serialized xorbs and shards with the
per-upload nonce zeroed. Our xorb for Hugging Face's reference CSV is byte-identical to theirs once
theirs has its footer, and their four reference shards serialize back byte for byte. The places where
the spec and the files differ are in the crate's tests, so the data stores rest on a checked format.

It holds for xet-core 1.8.0. A new version, or a change to the crate, runs the comparison again.
