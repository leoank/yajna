---
id: AGS-20261128-qcn52y
type: agent_session
schema_version: 1
title: "Next work: the build template fails its schema, a lock on counter IDs, the app's theme setting and desktop density"
model: claude-opus-5-5
harness: claude-code
started: 2026-11-28T21:17+00:00
finished: 2026-11-28T21:30+00:00
created_entities: [EXP-20261128-qdp45p, RUN-20261128-qe2zgs, RUN-20261128-qezf69]
edited_entities: [PRJ-0001, PHS-20261106-2m7r6j, PHS-20261118-k4kfg6]
outcome: done             # done | failed | aborted | pending
created: 2026-11-28
author: agent:claude
---

## Task
ank asked what to work on next and took the suggestions: fix new `build` pages failing
their own schema, the lock on counter IDs (Phase 3, [[PHS-20261106-2m7r6j]]), then the
app's dark and light setting and a denser desktop layout ([[PHS-20261118-k4kfg6]]).

## What happened
- `schema/build.json` allows `null` for `project` (a lab-wide build) and `produces`, as
  `artifact.json` does for `run` and `hash`; the open question on PRJ-0001 is gone; a test
  creates both kinds and validates (0.46.1).
- [[EXP-20261128-qdp45p]]: unlocked allocation was wrong in 20 of 20 trials of 16 `yajna
  new` at once ([[RUN-20261128-qe2zgs]]); with an exclusive lock on `counters.yaml` held
  from read to write, 0 of 20 ([[RUN-20261128-qezf69]]). ADR-0044; draft conclusion
  under `review: pending`.
- The app's appearance ([[PHS-20261118-k4kfg6]]): System, Light, Dark and, on a desktop,
  Comfortable and Compact at the foot of the sidebar, kept in `localStorage`; an inline
  script in `index.html` sets `data-theme` and `data-density` before the first paint;
  the code view's highlighting and mermaid diagrams follow a switch without reloading
  (0.47.0). Tried in a browser on this notebook at 1360 and 390 px.
