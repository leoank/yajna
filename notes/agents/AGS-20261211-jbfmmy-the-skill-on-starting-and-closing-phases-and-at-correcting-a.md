---
id: AGS-20261211-jbfmmy
type: agent_session
schema_version: 1
title: The skill on starting and closing phases, and --at correcting a phase's commits
model: claude-opus-5-5
harness: claude-code
session_id: 98b826a5-8997-48d7-8bb1-ef05b362666e
host: rogue
started: 2026-12-11T16:42+00:00
finished: 2026-12-11T16:42+00:00
created_entities: []
edited_entities: []
outcome: done             # done | failed | aborted | pending
created: 2026-12-11
author: agent:claude
---

## Task

ank (2026-12-11): agents using yajna often do not record a phase's start and end commits,
and do not close phases whose work is complete. Make the skills clear on it.

## What happened

- In this repo and manthan, 15 phases were `done` with `since: null`, so none of them can
  be reviewed; the skill said only that start and done "record the commits a review of it
  spans", not when to run them.
- The skill gained a *Phases* section (start before the first change; `--at <first sha>~1`
  when late; close after the last commit once every item is ticked; a human's check is
  theirs, reported as ready to close), the two commands in its list and a step in
  *Finishing*; `docs/conventions.md` and the guide say the same.
- Writing it showed the repairs were impossible: `phase start` refused a done phase and
  `phase done` a done one. An explicit `--at` now corrects `since` on a started or closed
  phase and `until` on a closed one; without it they still refuse, naming `--at`. 0.49.1.
