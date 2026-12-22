---
id: AGS-20261222-psypje
type: agent_session
schema_version: 1
title: Release 0.70.0, with ank's three answers and the release steps in AGENTS.md
model: "claude-opus-5-6"
harness: claude-code
session_id: 917e0e11-9f1e-44f4-b7d1-0431c7b86c92
host: rogue
started: 2026-12-22T20:45+00:00
active: 2026-12-22T20:48+00:00
finished: 2026-12-22T21:40+00:00
created_entities: []
edited_entities: []
outcome: done
created: 2026-12-22
author: agent:claude
---

## Task
Commit ank's approvals, push `main` and release 0.70.0, put the release steps into AGENTS.md, bring saarthi's handoff up to
date, and build his three answers.

## What happened
- ank's answers: `review merge` refuses what came after the approval (ADR-0061); an agent may build on a decision it proposed
  (ADR-0060); the check behind [[EXP-20261023-kjvkas]] was made in the app, with no shell.
- [[REV-20261222-psyqqs]] was pre-reviewed before the tag, which waited for it: merge did not see changes outside a notebook kept
  in a subdirectory. One rare case, a rebase whose old commits are gone, was mended after the tag, for the next release.
- v0.70.0 is 2405275. The workflow's first run since 0.19 passed on every job; the six archives were downloaded from the
  addresses of the install page and their checksums hold; the macOS one made and validated a notebook. The others were
  not run.
- Decided without asking: `main` was pushed before the tag, so that CI built Windows first; a release needs a green `ci`.
