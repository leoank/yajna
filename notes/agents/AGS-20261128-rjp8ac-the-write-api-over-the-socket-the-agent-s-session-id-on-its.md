---
id: AGS-20261128-rjp8ac
type: agent_session
schema_version: 1
title: The write API over the socket, the agent's session id on its AGS page, docs for the changes-view actions, and the Neovim plugin's dated IDs and checkrefs
model: claude-opus-5-5
harness: claude-code
session_id: 98b826a5-8997-48d7-8bb1-ef05b362666e
host: rogue
started: 2026-11-28T22:22+00:00
finished: 2026-11-28T23:05+00:00
created_entities: []
edited_entities: [PHS-20261106-2m7r6j, PHS-20261118-j1skx5]
outcome: done             # done | failed | aborted | pending
created: 2026-11-28
author: agent:claude
---

## Task
ank asked what to work on next and took the list: the write API over the socket and the
agent's session id on its `AGS` page (Phase 3, [[PHS-20261106-2m7r6j]]), the docs of the
changes view's actions ([[PHS-20261118-j1skx5]]), and two of ank's own tasks: dated IDs in
the Neovim plugin and checkrefs from g2a.

## What happened
- The write API (ADR-0045, 0.48.0): `POST /api/log`, `/api/tasks`, `/api/pages` through
  the code of `yajna log`, `todo` and `new`, never committed, the owner's; each applied once
  per client `id`, kept in a ledger in the state directory so a retry after a restart is
  still recognised; composers on the app's Log and Tasks. saarthi fixes no write shapes
  (its app shows yajna's web app), so no experiment was needed for the ledger: it survives
  any restart. `yajna log` now appends, and todos are added under a lock on `tasks.md`.
- Sessions: `CLAUDE_CODE_SESSION_ID` is set in Claude Code's commands and matches the
  transcript's id (checked in this session); `yajna new agent` records `harness`,
  `session_id` and `host`; a review's API answer lists `sessions`.
- Docs: a round with an agent step by step in the guide, `docs/review.md` 7.5.
- Neovim: the installed plugin is this repo's 0.2.0 and resolves every ID form in this
  notebook (dated `PHS`, `AGS`, `REV`, ...); nothing was missing, the tests now cover them.
  ank's task left for ank.
- `yajna checkrefs`, ported from g2a's: `--update` keeps keys and entries without a DOI
  (g2a's swapped keys and dropped them), no email sent unless `--mailto`. Live against
  doi.org it caught that the test fixture's `shih2015cloning` DOI is another paper.
