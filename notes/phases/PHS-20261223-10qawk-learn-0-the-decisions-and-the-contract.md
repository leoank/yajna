---
id: PHS-20261223-10qawk
type: phase
schema_version: 1
title: "Learn 0: the decisions and the contract"
project: PRJ-0001
status: done
since: affb942ae8fc3a5e663e03809fb72b346466af5f
until: 60733c075a1c641eeee76f134cdda30b709ea4a1
commits: [60733c075a1c641eeee76f134cdda30b709ea4a1]
created: 2026-12-23
author: agent:claude
tags: []
---

## Goal
The records exist, and a lesson is a page type nothing yet writes. *Done when*: `yajna validate` reads a hand-made lesson page and fails on a field its schema refuses.

Phase 0 of `docs/learn-plan.md`, whose section 7 the items are from; the design is its section 4.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.

- [x] Decision records, `Status: proposed`, each with its row: one for D1, D2, D3, D6 and D7 (a lesson is a page
      and a file of blocks, written by an agent session through `yajna learn`, its order held by the CLI, its
      method printed by it; the learner's side only appends, which keeps ADR-0036, and *Abandon* is the one
      write to the page, as an approval is); one for D4 and D9 (the driver: yajna as an app of saarthi's hub, on the machine's
      node, answering no permission request by itself; it says that a node inside yajna was measured and not
      taken); one for D5 (claims are lines, the map is
      the index's); D8 and D10 are lines of the first. Each names the experiment of section 5 it rests on.
- [x] `lesson` in `ENTITIES` (`LSN`, dated, any home; opened by `yajna learn start`, as a review by `review
      open`, so not one of `new`'s types), `schema/lesson.json`, `templates/lesson.md` as in 4.1.
- [x] Nothing this phase publishes names a `yajna learn` command in a code span: the command comes in phase 1,
      and `checks.prose-current` refuses one the binary does not have. That holds for `templates/lesson.md` too.
- [x] A pull request on neusis (github.com/leoank/neusis; its checkout here is
      `/Users/ank/workspace/hub/leoank/neusis`) with the sentence of 4.4 for the global file,
      `modules/homeModules/agent-harness/AGENTS.md`, as ank asked on 2026-12-23. Read that repository's
      `AGENTS.md` first; the sentence names a command that does not exist until phase 1, so it says so or
      waits for it. Merging and the rebuild are ank's, and nothing here waits for them.
- [x] `docs/style.md`: `lesson` among the words (not "session", which is the agent's; a lesson of kind practice
      is "a practice lesson"), and a lesson among the pages listed by `asks:`. `lesson` in every page
      `checks.prose-current` holds to the registry.
- [x] This document's place: `learn-plan.md` is in `NOT_DESIGN` of `docs/guide/build.py`, where the brief
      `learn-harness.md` is too, and in `OURS_TO_READ` of `docs/guide/prose.py` already, as the cleanup's plan is: it names commands that do not exist yet, and
      ours by name.

## Notes
- One page type had to give way: a session page kept as evidence in `RUN-20261223-01wyme` named the mock's lesson, and
  `LSN` made that a link to nothing. It is renamed to `.md.txt`, its bytes unchanged.
- The neusis pull request is https://github.com/leoank/neusis/pull/101, open; merging and the rebuild are ank's. It names
  `yajna learn brief`, which is there from 0.72.0, and says so.
- The plan's 4.1 gives a claim's block a field `at` and every block a time called `at`. A claim is posted with `at`, and the
  file keeps its places as `anchors`.
- This repository ignores its own lessons, `notes/lessons/method/` apart: ank's answer before the work (open question 2 of the
  plan), in [[AGS-20261223-10pjfc]].
