---
id: PHS-20261225-rpecqm
type: phase
schema_version: 1
title: "Learn: the teacher's driver on saarthi 0.30"
project: PRJ-0001
status: active
since: 1523b1901578d5e456d096380ff7aa50a6a554d7
until: null               # the commit it finished at: yajna phase done
commits: [4449e735df5ebab1ee57dc1bb715bc79962e12c5, 60ec8f316c4320b7b9ed6e3e21b0c0237f430b5a, a6d9cae0d2fbd2ecde5d7948f28fb45b2511a47b, be07eaf46adc3cbc0af20516a2cfc4b7e72466b2, fa7e502086b3c10cd26f15be68045e0c02bbcd37, 23bcceea2270bb4387a1244e1c680d88dbe5ce5c, 3b40a017f4954ee9b0daae6cd436c1a048ded437]
created: 2026-12-25
author: agent:claude-saarthi-030
tags: []
---

## Goal
yajna's release for the evening saarthi goes to 0.30: the teacher's driver on its new client, so that lessons keep their
teachers there, those that are open that evening among them. The work is on the branch `saarthi-0.30`, which waited for
the tag `v0.30.0`.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.

- [x] The driver on `saarthi-client` of 0.30, with the two IDs of a session matched in it ([[EXP-20261225-rpfj9c]])
- [x] `protoc` out of the flake, the dev shell and the two workflows; nothing else used it
- [x] Tried on a hub and a node of its own, the switch from 0.29 rehearsed ([[RUN-20261225-rphfcf]])
- [x] `main` merged into the branch, with the driver's `fork` for tangents: made at the last thing the teacher did ([[RUN-20261225-rphfcf]])
- [x] The dependency at the commit of the tag `v0.30.0` on GitHub, and the five scenes on a hub and a node of it ([[RUN-20261226-5ker7s]])
- [x] `ci` green, Windows too: on `main`, before the tag of 0.76.0
- [x] What the pre-review found: a teacher that goes on as another session is on the page, and a server that ran before its hub was changed
  hears the new one ([[REV-20261225-ryenhe]])
- [x] The script with the real claude, [[RUN-20261223-21xy9x]]'s, ported to 0.30 ([[RUN-20261227-5db02e]])
- [x] On the evening, in this order: the hub stopped and its record moved, `saarthi-hub migrate-v1 <old> <new>`, since a hub begun empty knows
  no teacher of an open lesson; hub and node on 0.30; then yajna, and `yajna serve` started again with it, as 0.74.1 wakes no teacher there
- [ ] Verified: on the evening, `yajna learn doctor`, a lesson that was open and a new one, each started, nudged and resumed
  - 2026-12-26, on rogue: `learn doctor` is all ok, and ank answered LSN-20261223-ervyrg, open since 2026-12-23: its teacher of then went on, in the
    same session, with the real claude on 0.30. A new lesson is not tried yet

## Notes
- **What went**: the driver's own watch, its reconnecting, and the reading of transcripts for an error. saarthi's client does the
  first two and the hub the third.
- **`Driver::find` takes the sessions that lessons name** and leaves them out: only the driver can tell that two IDs are one session.
- **Beyond saarthi's example**: a session is given by the harness's ID; `heard` waits for that ID, and does not take a session
  that ended for one at work; a hub that is away is found out within 3 s before a start, where the client alone would wait 20;
  a hub too old or too new has its own sentence.
- **Left for ank**: whether a teacher is held to bounds (no `Edit`, no `Write`), which 0.30 can do. Nothing is forbidden or
  allowed here.
- [[RUN-20261223-21xy9x]]'s script cannot run against 0.30 as it is: its learner is played through the program of
  [[RUN-20261222-ra198f]], which speaks the old protocol.
