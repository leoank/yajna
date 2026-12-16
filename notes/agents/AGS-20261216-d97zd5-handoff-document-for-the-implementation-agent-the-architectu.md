---
id: AGS-20261216-d97zd5
type: agent_session
schema_version: 1
title: "Handoff document for the implementation agent: the architecture decisions that fix yajna's scaling"
model: claude-fable-5-2
harness: claude-code
session_id: 414264e1-32c4-4a7b-85ef-10c7fd59e211
host: rogue
started: 2026-12-16T12:05+00:00
finished: 2026-12-16T12:13+00:00
created_entities: []
edited_entities: []
outcome: done             # done | failed | aborted | pending
created: 2026-12-16
author: agent:claude
---

## Task
Read the scaling report (`docs/reports/2026-12-16-scaling.md`, [[EXP-20261216-c00qxp]]) and
the guide, then write a handoff document for an implementation agent: the architecture
decisions that fix the scaling, not the details.

## What happened
- Read the report, the guide, the architecture and ADR-0019, 0036, 0039, 0043, 0047, 0049.
- Asked ank four questions; ank chose: a shared on-disk index updated by whoever opens it
  (the CLI is not the node's client); `git` kept, batched and cached by object ID, no
  library; acceptance at 100 k pages and 1 M commits (300 ms warm, 1 s after an edit);
  queries work on an invalid vault, `serve` renders on demand, a project's experiment
  list is derived. A phase's `commits:` stay in frontmatter.
- Wrote `docs/reports/2026-12-16-scaling-handoff.md`: decisions D1 to D9, each marked as
  ank's or as my design recommendation, the order of work, four experiments to run first,
  and what stays ank's to settle.
- Decided without asking: pages stored by content hash with a manifest per worktree (D2),
  the three sources of change detection with `stat` as the arbiter (D3), SQLite as the
  only store, lists as queries (D6), summaries held by the node (D9). They are marked
  *design* in the document for ank and the implementer to challenge.
- No ADR written and no code changed: the implementer records the ADRs as `proposed`.
