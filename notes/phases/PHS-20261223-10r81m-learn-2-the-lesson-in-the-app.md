---
id: PHS-20261223-10r81m
type: phase
schema_version: 1
title: "Learn 2: the lesson in the app"
project: PRJ-0001
status: active
since: 02fc83ef9723c03ad6fdb1b32343ad0e194fb2f8
until: null               # the commit it finished at: yajna phase done
commits: [acc40637f06fc1001bdc07f0244d1c5ce337beee, 0ebd3ad3cc2d88e4329566e07f2ce6c9b944fbf2, 1fed17635b87f1537fc42b3244f8d688a0e0e147]
created: 2026-12-23
author: agent:claude
tags: []
---

## Goal
The learner reads and answers in a browser, on a phone and a desk. *Done when*: `checks.screens` passes with the lesson's screens in it.

Phase 2 of `docs/learn-plan.md`, whose section 7 the items are from; the design is its section 4.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.

- [x] `tools/yajna-serve/src/lessons.rs`: the trait `Lessons` and the routes of 4.5 but the map's; the `teacher` action answers with the `none` driver's line until
      phase 3; `lessons` in
      `Config`; the writes under the reviews' rule and the once-per-`id` ledger; `abandon` with the page's
      `version`. `tools/yajna/src/learn/served.rs` implements it; `serve.rs` hands it over, for each worktree
      and each project's scope.
- [x] What the API holds back (4.5), with a test for each case: an open question, a probe before its assessment.
- [x] Rendering on the server: a block's markdown through the renderer pages use; for a lesson's text, a code
      span that is a file's path linked to *Files*, and `ADR-…` to its record; `> [!IMPORTANT]` drawn as a
      callout (pulldown-cmark's GFM option), or the sentence taken out of `50-code.md`.
- [x] Live: `/api/events?lesson=<ID>` and `?lessons=1`, in `live.rs` beside `follow_threads`.
- [x] The app: `learn.tsx` (the list, *Start a lesson*), `lesson.tsx` (the screen, the dock, the plan's panel,
      the teacher's line), `learn/blocks.tsx` (the registry: a renderer for each kind of phase 1, and the
      fallback); the routes; the sidebar item; the shapes in `api.ts`; words in `words.ts`; colours from
      `tokens.css`.
- [x] What 4.5 asks of a question: a predict open, a check behind its button, options in the block's shuffled
      order, thinking, confidence, *I don't know*, what was thought while reading; a probe's answer showing
      nothing.
- [x] Side questions and notes; `reply` allowed while a question is open. *Abandon*.
- [x] *Learn this* on a page and on a file or directory in *Files*: *Start a lesson* with `about` or `sources`
      filled.
- [x] `tools/yajna-serve/web/check/`: a lesson with every kind of block in the notebook the screens are checked
      on; the list, the lesson at each stage, a question answered. `nix run .#web`, the bundle committed.
- [x] `tools/yajna/tests/cli/serve.rs`: the routes; a write applied once per `id`; refused without the token;
      refused as an agent.
- [ ] *Verified: ank takes one lesson through, on a phone and on a desktop, with a teacher started by hand.*

## Notes
- Every item but ank's is done: `nix run .#screens` opens the lesson at each stage with every kind of block, and walks through
  starting one, answering a probe in two windows, asking about selected words and answering a check.
- Settled while building:
  - On a phone the dock is the end of the page while a question is open in it, and stays at the foot otherwise: over the text
    it covered what it asks about.
  - `GET /api/lessons/<ID>?after=<n>` also gives blocks before `n` again when they show more than they did, which an answered
    question and an assessed probe do. A probe's `correct` is held back too.
  - `POST /api/lessons` takes `files`, paths in the files view, for *Learn this* on a file.
  - Callouts are drawn in every page, not only in lessons.
