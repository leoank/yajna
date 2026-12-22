---
id: PHS-20261106-2m7r6j
type: phase
schema_version: 1
title: "Phase 3: the server and agents over HTTP"
project: PRJ-0001
status: active
since: 40a979b711632a9d8b6a5dc6338d36699f591d59
until: null               # the commit it finished at: yajna phase done
commits: [f5a16ec99f219945642ddf214827b7df65638aa3, 0c4a91133bd64a74274797a9d63e9e17abbb1341, 79d8185b42e2bb3b9908b9effe0923aa4703f6f7, b30d1268b0825b377b77e20b23733509bf71f2f5, 4b3fa12a2b0e715ada5418b6465f4d81004bc28c, 719fd5392af3ccd378e3d48958e347761065569c, 049bea7ac39aecd4c8cd3717177cae54e890db31]
created: 2026-11-06
author: agent:claude
tags: []
---

## Goal
Agents and people reach the notebook over HTTP, not only through a checkout.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.
- [ ] The server and agents over HTTP (the MCP half dropped by ank, 2026-12-22)
- [x] `yajna serve --socket`: one per-user service for every registered notebook, `/api/notebooks` and `/n/<namespace>/` (ADR-0036): the viewer takes its API's base from its URL, writes to reviews on the socket need no token, sites are rendered in the background from the start; checked behind saarthi's relay ([[AGS-20261116-d9akqc]])
- [x] A lock on counter IDs, taken by the CLI and the service, with a test of both allocating at once (ADR-0036, ADR-0044; [[EXP-20261128-qdp45p]])
- [x] The write API over the socket: log lines, todos, new pages, review threads, run-sheet events; appends and new pages only, idempotent by a client's id (ADR-0036, ADR-0045: `POST /api/log`, `/api/tasks`, `/api/pages`, ids kept in a ledger in the state directory, boxes on the app's Log and Tasks; run-sheet events wait for phase 2b)
- [x] The session id of the agent that made a branch on its `AGS` page, so a review can be sent back to that session from saarthi's app: `harness`, `session_id` and `host` filled by `yajna new agent` from the harness's environment (`CLAUDE_CODE_SESSION_ID`, or `YAJNA_SESSION_ID`), and `sessions` in a review's API answer
- [x] An always-on user service from neusis once run sheets exist (phase 2b; ADR-0036) — not waiting for run sheets: `homeManagerModules.node` from this flake (ADR-0049, 0.52.0); neusis imports it
- [x] Act on what waits in the app: approve an agent's experiments (its draft conclusion) and its ADRs, and open a review (of a phase, a page, a range or a branch) from the app (ank, 2026-12-14; ADR-0048, 0.52.0: `yajna adr list|accept`, the inbox's *Approve* and *Accept*, *Approve* on a pending page, *New review*)
- [x] An always-running node service that serves every project page on the machine, with a home page in the app, and carries the event streams already planned (ank, 2026-12-14; ADR-0049, 0.52.0: `yajna node run|url`, socket and loopback port, *This machine* at the root)
- [ ] Event streams on the node beyond review threads: a run's metrics as it runs, an agent session's events (ADR-0049)
- [ ] Import `homeManagerModules.node` in neusis and enable it on each machine (ank)
- [ ] saarthi's nodes use yajna nodes instead of the yajna they embed (saarthi's side)
- [x] A hub that serves the notebooks of all of ank's machines by talking to each machine's node (ank, 2026-12-14); first an experiment on how it reaches the nodes and how they know it (ADR-0049) — built as `yajna hub` (ADR-0050, 049bea7; [[EXP-20261214-g3c206]])

## Notes
2026-12-22, ank (cleanup plan, D3): MCP is dropped from this phase; the node and the hub took its
place. If it returns it gets a phase of its own.

Migrated from PRJ-0001's Progress by `yajna phase migrate`.
