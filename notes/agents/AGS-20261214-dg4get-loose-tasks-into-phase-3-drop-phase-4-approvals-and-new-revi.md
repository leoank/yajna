---
id: AGS-20261214-dg4get
type: agent_session
schema_version: 1
title: "Loose tasks into phase 3: drop phase 4, approvals and new reviews in the app, the always-on node"
model: claude-opus-5-5
harness: claude-code
session_id: 98b826a5-8997-48d7-8bb1-ef05b362666e
host: rogue
started: 2026-12-14T12:17+00:00
finished: 2026-12-14T12:55+00:00
created_entities: []
edited_entities: [PRJ-0001, PHS-20261106-2m7r6j, PHS-20261106-2m7rq5]
outcome: done             # done | failed | aborted | pending
created: 2026-12-14
author: agent:claude
---

## Task
Move ank's three loose tasks in `notes/tasks.md` to a phase and build them in order:
1. Remove phase 4.
2. Approve ADRs and experiments, and open reviews, from the app.
3. Build an always-running node with a home page, and later a hub across machines.

## What happened
- **Phase 4** ([[PHS-20261106-2m7rq5]]) is `abandoned`, with ank's word on it. Two session
  pages link to it, so it was not deleted.
- **Phase 3** ([[PHS-20261106-2m7r6j]]) took the items and is started, with its work as
  commits (ADR-0047).
- **ADR-0047, refined.** A phase's page changes before its `since` are planning, not work.
  Without this, a page converted by its first claim took in all its history.
- **Item 2, ADR-0048:**
  - `yajna adr list` and `yajna adr accept` (human only; they set the status line and the
    README row);
  - proposed decisions in the inbox;
  - `POST /api/approve`, `/api/decisions/accept`, and `/api/reviews {target}`;
  - in the app: *Approve* and *Accept* in the inbox, *Approve* on a pending page, and
    *New review*.
  - A bug from before is fixed: the server's `open` and `approve` printed to a stdout
    nobody read, and the CLI exits on EPIPE.
- **Item 3, ADR-0049:**
  - `yajna node run` serves on the socket and on a loopback port (port writes need the
    token); `yajna node url` prints the address with the token.
  - *This machine* at the root shows every project, what waits, agents at work and recent
    activity. `/api/home` took 7.2 s on ank's eight notebooks, so I split it:
    `/api/home/waiting` takes 5.4 s and the rest 0.9 s.
  - `homeManagerModules.node` gives a launchd agent and a systemd user unit, with an
    evaluation check.
- **Hub:** ank chose a yajna hub. It waits on an experiment about how it reaches nodes.
- **Checks:**
  - 89 CLI tests, Neovim and clippy pass (only the old `site.rs` warning).
  - In the browser at 400 px: the inbox's buttons on a scratch lab, and the node's home
    page on this machine's real registry, read-only.

