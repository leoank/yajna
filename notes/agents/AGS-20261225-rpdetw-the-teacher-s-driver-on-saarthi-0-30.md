---
id: AGS-20261225-rpdetw
type: agent_session
schema_version: 1
title: The teacher's driver on saarthi 0.30
model: claude-opus-5-6
harness: claude-code
session_id: 3fb01a58-864f-4468-9fe3-47a43668f48e
host: rogue
started: 2026-12-25T22:28+00:00
active: 2026-12-25T22:51+00:00
finished: 2026-12-25T22:51+00:00
created_entities: [PHS-20261225-rpecqm, EXP-20261225-rpfj9c, RUN-20261225-rphfcf, REV-20261225-ryenhe]
edited_entities: []
outcome: done
created: 2026-12-25
author: agent:claude-saarthi-030
---

## Task
saarthi's handoff of 2026-12-25 for ank: yajna's teacher driver moved to saarthi 0.30 before the switch, on a branch of its own,
checked on a hub of its own. A part of `AGS-20261225-rn50zk`'s session, by a fork of it.

## What happened
The driver was rewritten on the new client from saarthi's example, and an experiment run on real hubs and nodes of both
versions ([[EXP-20261225-rpfj9c]]). Chosen without asking: the pinned commit is the handoff's afef828, since saarthi's main has changed
only its terminal app after it; `Driver::find` leaves out the session it is given, in place of a second look-up in `teacher.rs`; the
watch is always on, as the client has no driver without one.
