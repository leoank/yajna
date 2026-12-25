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
head: 4449e735df5ebab1ee57dc1bb715bc79962e12c5
rounds: [1523b1901578d5e456d096380ff7aa50a6a554d7]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-25
author: agent:claude-saarthi-030
---

## Summary
yajna's teacher driver moved to the client of saarthi 0.30, on the branch `saarthi-0.30`. In 0.30 a session has an ID of the
hub's beside its harness's own. yajna 0.74.1 there starts a teacher and never wakes it again; this one finds a session by
either ID and goes on giving a lesson the harness's.

**Where to look**
- `tools/yajna/src/learn/driver/saarthi.rs`: `named`, `called` and `id_at_hub` are the whole matching of the two IDs. The rest is
  saarthi's client called plainly; its own watch replaced ours.
- `tools/yajna/src/learn/driver.rs`: `find` now takes the session to leave out.
- `tools/yajna/Cargo.toml`: the dependency is **ank's local repository** and must be the tag before this is merged or released.

**Tried**: real hubs and nodes of both versions on loopback with a stand-in for claude, the evening of the switch among it
([[EXP-20261225-rpfj9c]], whose conclusion is a draft). **Not tried**: the real claude on 0.30, and Windows.

## Threads
