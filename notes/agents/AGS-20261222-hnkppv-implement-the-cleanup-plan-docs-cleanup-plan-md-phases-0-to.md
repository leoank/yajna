---
id: AGS-20261222-hnkppv
type: agent_session
schema_version: 1
title: Implement the cleanup plan (docs/cleanup-plan.md), phases 0 to 6
model: "claude-opus-5-6"
harness: claude-code
session_id: 917e0e11-9f1e-44f4-b7d1-0431c7b86c92
host: rogue
started: 2026-12-22T16:05+00:00
active: 2026-12-22T19:45+00:00
finished: null
created_entities: []
edited_entities: []
outcome: pending          # done | failed | aborted | pending
created: 2026-12-22
author: agent:claude
---

## Task
ank asked for `docs/cleanup-plan.md` to be built, with questions where something is unclear or his to
decide. Seven phases, [[PHS-20261222-hnkpg8]] to [[PHS-20261222-hnkrhf]].

## What happened
- Asked ank the plan's decisions before starting (2026-12-22). His answers: commit each step on `main`,
  do not push; D1 lead with agents, the draft paragraph as written; D2 defer all five tracks, D3 drop MCP;
  D5 to D8 accepted; D4 the classic addresses redirect to the app; D14 a browser check on Linux and macOS;
  D9 shrink the skill if X3 holds; D10 to D13 accepted, the release prepared but not tagged.
- Checked before asking: saarthi's code links to no `.html` page and pins `yajna-serve` by revision, so D4
  breaks nothing there; nixpkgs has Playwright browsers for macOS too, which the plan did not know.
- Phase 0 ([[PHS-20261222-hnkpg8]]) built and closed, 0.65.1. Two mistakes of mine on the way, both from a
  script that staged parts of files: b18fbfa carries a test whose code is in fc2e474, and five commits
  first had a bundle with the wrong chunk names. ank allowed those five, unpushed, to be redone.
- Phase 2 ([[PHS-20261222-hnkqrr]]) built and closed, 0.67.0. Decided without asking: an unfinished menu exits
  1 but a wrong line in it does not; a lab inside a notebook cannot be made off a terminal; an agent's review
  of a page or run says that page as what it is about. Two mistakes of mine, both undone: a test made a lab in
  the source tree, and the quickstart script ran once in this checkout and put `mylab` on ank's list of
  notebooks.
