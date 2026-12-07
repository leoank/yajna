---
id: AGS-20261130-0649s7
type: agent_session
schema_version: 1
title: Thread events for clients like saarthi, and bib citations in the Neovim plugin
model: claude-opus-5-5
harness: claude-code
session_id: 98b826a5-8997-48d7-8bb1-ef05b362666e
host: rogue
started: 2026-11-30T00:10+00:00
finished: 2026-11-30T00:16+00:00
created_entities: []
edited_entities: [PHS-20261118-j1skx5]
outcome: done             # done | failed | aborted | pending
created: 2026-11-30
author: agent:claude
---

## Task

Two items ank chose (2026-11-30): an event for each new review thread that clients such as
saarthi follow, the open item of [[PHS-20261118-j1skx5]]; and bib citations in the Neovim
plugin, from `notes/tasks.md`. The markdown renderer in floating windows was left out.

## What happened

- saarthi (read only) relays `/api/events` as a held stream and plans "address this"
  prompts, but defines nothing for threads, so the shape was set here: `GET
  /api/events?threads=1` sends `threads` (every thread's review, number, state and entry
  count) and then `thread` with `change` new, reply or state. The server reads the REV
  files of every checkout every two seconds (not every page), so threads written by the
  CLI or an agent are sent too. Documented in `docs/files-viewer.md` 5.2 and
  `docs/review.md` 7.5; an integration test follows a comment, a reply and a resolve.
- The plugin already followed `@citekey` to the notebook's `library.bib`; it now also reads
  the page's own `bibliography` (string, YAML list or inline list, as the CLI does), shows
  the reference under the cursor with `K` in a float (LSP hover or native `K` elsewhere),
  and completes keys after `@` through the buffer's `completefunc` when nothing else set
  it. Plugin 0.3.0, CLI 0.49.0.
