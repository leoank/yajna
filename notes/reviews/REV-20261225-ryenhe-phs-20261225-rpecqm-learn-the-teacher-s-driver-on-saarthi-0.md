---
id: REV-20261225-ryenhe
type: review
schema_version: 1
title: "PHS-20261225-rpecqm Learn: the teacher's driver on saarthi 0.30"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261225-rpecqm
base: 1523b1901578d5e456d096380ff7aa50a6a554d7
head: be07eaf46adc3cbc0af20516a2cfc4b7e72466b2
rounds: [1523b1901578d5e456d096380ff7aa50a6a554d7, 4449e735df5ebab1ee57dc1bb715bc79962e12c5, 60ec8f316c4320b7b9ed6e3e21b0c0237f430b5a, a6d9cae0d2fbd2ecde5d7948f28fb45b2511a47b]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-25
author: agent:claude-saarthi-030
---

## Summary
yajna's teacher driver moved to the client of saarthi 0.30, on the branch `saarthi-0.30`, with `main` at 0.75.0 merged in. In 0.30 a
session has an ID of the hub's beside its harness's own. yajna 0.74.1 there starts a teacher and never wakes it again; this one finds
a session by either ID and goes on giving a lesson the harness's. A tangent's teacher is forked at the last thing the lesson's
teacher did, since 0.30 otherwise leaves out the turn a teacher waits in.

**Where to look**
- `tools/yajna/src/learn/driver/saarthi.rs`: `named`, `called` and `id_at_hub` are the whole matching of the two IDs, `latest` and
  `fork` the point of a fork. The rest is saarthi's client called plainly; its own watch replaced ours.
- `tools/yajna/src/learn/teacher.rs`, `start`: `find` is given every session a lesson names, to leave out.
- `tools/yajna/Cargo.toml`: the dependency is saarthi on GitHub, at the commit of the tag `v0.30.0`.

**Tried**: real hubs and nodes of both versions on loopback with a stand-in for claude, the evening of the switch and two tangents
among it ([[EXP-20261225-rpfj9c]], whose conclusion is a draft; the tangents had no prediction), and once more on the tag ([[RUN-20261226-5ker7s]]). **Not tried**: the real claude on
0.30, and Windows. **Left for ank**: whether a teacher is held to bounds.

## Threads
