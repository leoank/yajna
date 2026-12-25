---
id: REV-20261225-rncm8v
type: review
schema_version: 1
title: "PHS-20261225-rn6dvd 0.75: a damaged index, several checkouts, IDs made at once, and what agents leave unsaid"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261225-rn6dvd
base: 1523b1901578d5e456d096380ff7aa50a6a554d7
head: 987e46d9e912fdf0d96178c985dadca229adf3f8
rounds: [1523b1901578d5e456d096380ff7aa50a6a554d7]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-25
author: agent:claude
---

## Summary
Six things that went wrong outside of lessons no longer do. An index that is damaged is built again instead of failing for a day. Of several checkouts of a notebook you choose the one that is used, and yajna no longer writes to a branch it only guessed. Two pages made in the same moment never share an ID. A review says what it is before anybody is sent to it. A decision can be rejected, with the reason. And agents have a rule for writing and keeping `AGENTS.md`.

**Look at first**

- ADR-0067: on karkinos and spirit, whose one clone is on `g2a/main`, `yajna log` from elsewhere now fails until you run `yajna repos use <path>`; before, it committed to the g2a branch.
- `docs/rules/agents-md.md`: it is a rule on how agents treat a file of yours.
- `index/mod.rs`, `take_away`: the only place that still deletes an index, under a lock that every user of the file shares.

**Checked**: a test for each, among them a page of the index overwritten with 0xff, a write lock held longer than anybody waits, twelve notebooks recorded at once, and 800 IDs drawn by eight threads.

**Not known**: what damaged the two indexes on rogue. **Left for you**: ADR-0066 and ADR-0067, and whether `g2a-main` is to count as `manthan`.

## Threads
