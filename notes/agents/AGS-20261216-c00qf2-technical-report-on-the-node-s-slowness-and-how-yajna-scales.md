---
id: AGS-20261216-c00qf2
type: agent_session
schema_version: 1
title: Technical report on the node's slowness and how yajna scales to kernel-sized notebooks
model: claude-opus-5-5
harness: claude-code
session_id: 98b826a5-8997-48d7-8bb1-ef05b362666e
host: rogue
started: 2026-12-16T10:55+00:00
finished: null
created_entities: [EXP-20261216-c00qxp, RUN-20261216-c0e283, RUN-20261216-c0e34y]
edited_entities: []
outcome: pending          # done | failed | aborted | pending
created: 2026-12-16
author: agent:claude
---

## Task
Write a technical report on why the node's pages are slow, for a senior developer and a
frontier model to review the architecture against notebooks of Linux-kernel size, before
the small fix to the inbox is made.

## What happened
- Profiled `/api/home/waiting` (11 s on rogue): the review inbox; yajna's starts 654 `git`
  processes for two phase reviews (`covered` → `changed_pages` → `segments`, twice).
- Ran [[EXP-20261216-c00qxp]] on synthetic notebooks: [[RUN-20261216-c0e283]] (1 k to
  100 k pages) and [[RUN-20261216-c0e34y]] (1 k to 1 M commits); conclusion drafted.
- Profiled warm `show` (reads every page through `canonical_id`) and `validate` (quadratic
  in `conventions::links`).
- Wrote `docs/reports/2026-12-16-scaling.md`: results, causes with code locations, the
  options A to H and the questions for the reviewers. Artifacts were unavailable in this
  session, so the report is a file only.
- The fix to the inbox (0.54.1) waits, as asked.
