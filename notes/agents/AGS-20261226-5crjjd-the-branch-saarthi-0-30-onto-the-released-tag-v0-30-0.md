---
id: AGS-20261226-5crjjd
type: agent_session
schema_version: 1
title: The branch saarthi-0.30 onto the released tag v0.30.0
model: claude-opus-5-6
harness: claude-code
session_id: 3fb01a58-864f-4468-9fe3-47a43668f48e
host: rogue
started: 2026-12-26T04:54+00:00
active: 2026-12-26T05:08+00:00
finished: null
created_entities: [RUN-20261226-5ker7s, RUN-20261226-5rvbqf]
edited_entities: [PHS-20261225-rpecqm, EXP-20261225-rpfj9c, REV-20261225-ryenhe, RUN-20261225-rphfcf]
outcome: pending          # done | failed | aborted | pending
created: 2026-12-26
author: agent:claude-saarthi-030
---

## Task
ank, 2026-12-26: once saarthi's v0.30.0 is tagged, the branch `saarthi-0.30` onto it from GitHub, the lock, `main` taken in, tried on a hub and
a node built from the tag, and what changed since afef828 looked at. All ready, and not merged into `main`.

## What happened
- `main` merged without a conflict. While the tag was waited for, all was rehearsed on saarthi's `main`, which then became the tag, e3099c86.
- **Between afef828 and the tag**: saarthi's client did not change, so neither did the driver. A session resumed as soon as it is over waits for
  its old process, and a killed node's session keeps its account and mode.
- The first rehearsal failed by a wrong name of the tried program, not by saarthi ([[RUN-20261226-5ker7s]]).
- **The pre-review raised seven threads**, two of them faults of the driver, seen on real hubs and mended ([[RUN-20261226-5rvbqf]]).
- Left as it is, and said in the code: a resume that brings a conversation to the node first can take saarthi 4 minutes, and the other
  lessons of the checkout wait. Cut short, the ID of a session that went on as another would be lost.
- Chosen without asking: the script of [[RUN-20261225-rphfcf]] builds saarthi from GitHub, no more from ank's local repository; the branch is committed and not
  pushed.
