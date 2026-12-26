---
id: REV-20261226-6371f5
type: review
schema_version: 1
title: "0.76.0: the version, and an index made by several commands at once"
project: PRJ-0001
target:
  kind: range               # branch | range | page | run | experiment | phase
  ref: 1c880cd6ab2b3bad50626cbf0acf5748d80aba6f..HEAD
base: 1c880cd6ab2b3bad50626cbf0acf5748d80aba6f
head: 26fa6a17820dd9e37f1f6df7cd4d3ac60c9ac397
paths: []
about: [AGS-20261226-5wh169]             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-26
author: agent:claude
---

## Summary
What the release 0.76.0 has beyond the merge of `saarthi-0.30` ([[REV-20261225-ryenhe]]): the version, a line of the guide, and one fix.

**The fix** is in `Index::connect` (`tools/yajna/src/index/mod.rs`). A Linux check of 0.76.0 failed once with *database is locked* as sixteen `yajna new` ran
at once. While one command makes a new index a write-ahead database, SQLite refuses the others at once and does not keep to the busy timeout. It is
asked again for as long as any lock is waited for, 5 s. Each version begins an index of its own, so it could meet whoever ran several commands after an upgrade.

**Checked**: a test with eight threads on a new file failed in one of its first three runs before the fix, and in none of 25 runs of 100 rounds since.
**Not pre-reviewed.**

## Threads
