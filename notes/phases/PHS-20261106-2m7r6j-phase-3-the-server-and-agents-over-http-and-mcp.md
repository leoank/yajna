---
id: PHS-20261106-2m7r6j
type: phase
schema_version: 1
title: "Phase 3: the server and agents over HTTP and MCP"
project: PRJ-0001
status: planned
since: null               # the commit it started at: yajna phase start
until: null               # the commit it finished at: yajna phase done
created: 2026-11-06
author: agent:claude
tags: []
---

## Goal
Agents and people reach the notebook over HTTP and MCP, not only through a checkout.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.
- [ ] The server and agents over HTTP and MCP
- [x] `yajna serve --socket`: one per-user service for every registered notebook, `/api/notebooks` and `/n/<namespace>/` (ADR-0036): the viewer takes its API's base from its URL, writes to reviews on the socket need no token, sites are rendered in the background from the start; checked behind saarthi's relay ([[AGS-20261116-d9akqc]])
- [x] A lock on counter IDs, taken by the CLI and the service, with a test of both allocating at once (ADR-0036, ADR-0044; [[EXP-20261128-qdp45p]])
- [x] The write API over the socket: log lines, todos, new pages, review threads, run-sheet events; appends and new pages only, idempotent by a client's id (ADR-0036, ADR-0045: `POST /api/log`, `/api/tasks`, `/api/pages`, ids kept in a ledger in the state directory, boxes on the app's Log and Tasks; run-sheet events wait for phase 2b)
- [x] The session id of the agent that made a branch on its `AGS` page, so a review can be sent back to that session from saarthi's app: `harness`, `session_id` and `host` filled by `yajna new agent` from the harness's environment (`CLAUDE_CODE_SESSION_ID`, or `YAJNA_SESSION_ID`), and `sessions` in a review's API answer
- [ ] An always-on user service from neusis once run sheets exist (phase 2b; ADR-0036)

## Notes
Migrated from PRJ-0001's Progress by `yajna phase migrate`.
