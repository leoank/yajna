---
id: AGS-20261216-dh6tme
type: agent_session
schema_version: 1
title: "Fix architectural issues: the scaling work of the handoff, from the inbox fix on"
model: claude-opus-5-5
harness: claude-code
session_id: 98b826a5-8997-48d7-8bb1-ef05b362666e
host: rogue
started: 2026-12-16T12:19+00:00
finished: 2026-12-17T23:56+00:00
created_entities: [PHS-20261216-dh6v39, EXP-20261216-fbm01a, RUN-20261216-fbt1h7, RUN-20261216-ffbyrd, EXP-20261216-fjqymm, RUN-20261216-fjqy7t, EXP-20261216-fmvhvw, RUN-20261216-fmvh9s, EXP-20261216-g2cy0z, RUN-20261216-g2cy6d, RUN-20261216-hf3jzc, RUN-20261216-j5nhnt]
edited_entities: []
outcome: done
created: 2026-12-16
author: agent:claude
---

## Task
From `docs/reports/2026-12-16-scaling-handoff.md`: create the phase *Fix architectural
issues* with its tasks, then build, stage by stage.

## What happened
- Created [[PHS-20261216-dh6v39]] with the handoff's stages 0 to 6 and the acceptance as
  items, and started it (its review opened with it).
- Stage 0, 0.54.1: `/api/home/waiting` 11.1 s to 0.57 s on rogue, inbox answers identical
  to 0.54.0 on every notebook; a test pins one `diff-tree` per review and at most two git
  processes per further claimed commit. Committed as 8d868d8 and claimed, with the report
  (6e936c7) and its experiment (65a839a); pushed.
- Stage 1, four experiments, each concluded as a draft for ank except the watcher:
  [[EXP-20261216-fbm01a]] (D2's join holds for readers that reach few rows; counts kept per
  worktree, the project inside FTS5 and membership per row for the aggregates),
  [[EXP-20261216-fjqymm]] (two writers lose nothing with stat-read-stat and a racy mark),
  [[EXP-20261216-fmvhvw]] (batched git: 5 processes, 83 ms cold at 1 M commits; 1 and 6 ms
  cached), [[EXP-20261216-g2cy0z]] (FSEvents half: nothing missed but appends through an
  open handle; inotify on curiosity, [[RUN-20261216-hf3jzc]]: nothing missed, appends seen).
- Stage 2 as 0.55.0: ADR-0051 proposed, the `history` module, `phase_commits`,
  `segments`, a review's window and the approved-head filter on it; two tests (the inbox
  asks git nothing again when nothing moved, and no more after eight more claims; a
  claimed merge signs its pages). [[RUN-20261216-j5nhnt]] measured it. Found while
  measuring: the dev shell's `yajna` is a `cargo run` wrapper, which inflated the 0.54.1
  times in [[RUN-20261216-fmvh9s]]; corrected there.
- Stage 3, on paper first: `docs/index-by-content.md` and ADR-0052 (proposed), from D1 to
  D4 and the stage 1 results; asked ank which commands should refuse an invalid vault and
  whether SHA-256 may replace D2's git blob ID as the key.
  ank answered: only `export` refuses; the key is git's blob ID, with the `sha1` crate.
- Stages 3 to 6 built and pushed through 0.64.0 (ADR-0052 to ADR-0056: the index by
  content, lists as windows, render on demand, the keeper, an experiment's own `asks:` and
  `found:`), then the acceptance: [[EXP-20261217-cj6z69]] concluded as a draft, outcome
  negative by one screen (opening a review, about 0.5 s), rerun on 0.64.3 with the same
  picture. Closed on 2026-12-21 by [[AGS-20261221-dxn9qe]], which found it still `pending`:
  this page was not kept up after stage 3.
