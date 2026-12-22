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
active: 2026-12-22T20:05+00:00
finished: null
created_entities: [EXP-20261222-kjxt4k, EXP-20261222-jthe4q, EXP-20261222-mhw4m8, EXP-20261222-mw81y7, EXP-20261222-ndzkpq, PHS-20261222-hppv8z, ART-20261222-mjzjm6]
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
- Phase 4 ([[PHS-20261222-hnkqpc]]) closed, 0.68.0; phase 5 ([[PHS-20261222-hnkrj6]]), 0.69.0; phases 3
  ([[PHS-20261222-hnkq8v]]) and 6 ([[PHS-20261222-hnkrhf]]), 0.70.0. Each was read by an agent with a fresh context, who found
  things my tests had not: two regressions in the app, a run that had dropped off its project's page, an event route
  described wrongly, two rules lost when they were written once.
- X3 ([[EXP-20261222-ndzkpq]]) was run with twelve agents of this session, not headless as planned: `claude -p` could not
  log in, and logging in is ank's.
- Decided without asking: the skill's core has sessions and phases whole, and the other topics as files; the guide's app page
  moved to `guides/web-app.md`, the old address redirecting; the build orders of design documents that are built were
  removed; `infra` keeps the guide's meaning.
- A rule I had added, that an agent may build on a decision nobody accepted, is out again and is a question for ank.
- A mistake of mine: `git add -N .` marked ank's two untracked files for adding; undone at once.
