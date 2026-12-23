---
id: AGS-20261223-e8fyqb
type: agent_session
schema_version: 1
title: A lesson says why its teacher stopped; ank's learn.toml checked
model: claude-opus-5-6
harness: claude-code
session_id: 3fb01a58-864f-4468-9fe3-47a43668f48e
host: rogue
started: 2026-12-23T12:59+00:00
active: 2026-12-23T13:08+00:00
finished: 2026-12-23T13:22+00:00
created_entities: [EXP-20261223-e8g2m9, RUN-20261223-e8g4f4]
edited_entities: [PHS-20261223-10rpek, RUN-20261223-21xy9x, REV-20261223-2fcgc3, REV-20261223-1y99vg]
outcome: done
created: 2026-12-23
author: agent:claude
---

## Task
ank wrote `~/.config/yajna/learn.toml`, asked for it to be checked, and answered the question left open: a lesson should say why its
teacher stopped.

## What happened
- The file names the node `yajna-rogue`, which is yajna's client at the hub; the node is `rogue`. Told to ank, not changed.
- [[EXP-20261223-e8g2m9]] before the change: the hub says *idle* before it has the last reply, so the error is read from the
  transcript a second later. Built in 0.74.1, under [[PHS-20261223-10rpek]].
- Another agent read it, and the five fixes nobody had read: those hold. It found that a *Nudge* clicked while the node was away
  led to a second teacher, and two smaller things; fixed in 4279ab7 and resolved by it.
- Phase 3's script again, against the real hub: what it does to the lessons went well, and two simulated learners were stopped by a
  safety classifier, so two lessons did not reach their end.

## Decided without asking
- Only what the harness marks as an error is shown, never a teacher's own last words: they may be the answer.
- The learner's prompt in `drive.py` was left as it is, and so was the script's wait for a turn that never ends.
