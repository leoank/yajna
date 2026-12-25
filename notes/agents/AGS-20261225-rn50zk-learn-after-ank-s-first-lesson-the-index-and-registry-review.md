---
id: AGS-20261225-rn50zk
type: agent_session
schema_version: 1
title: Learn after ank's first lesson, the index and registry, reviews without a summary, rejecting decisions, AGENTS.md, IDs, and saarthi 0.30
model: claude-opus-5-6
harness: claude-code
session_id: 3fb01a58-864f-4468-9fe3-47a43668f48e
host: rogue
started: 2026-12-25T22:26+00:00
active: 2026-12-25T23:14+00:00
finished: 2026-12-25T23:43+00:00
created_entities: [PHS-20261225-rn5am7, PHS-20261225-rn6dvd, REV-20261225-rnchr0, REV-20261225-rncm8v, EXP-20261225-rnewsb, RUN-20261225-rnmen7, RUN-20261225-sfcx6a]
edited_entities: []
outcome: done
created: 2026-12-25
author: agent:claude
---

## Task
ank's list after their first lesson: reviews without an overview, decisions that cannot be rejected, guidance on `AGENTS.md`, two handoffs in the
scratch folder (saarthi 0.30; the index and the registry), IDs given twice; and of the lesson the graph that did not always render, answers
told late, the slider, two boxes for one thing, **tangents**, the layout, and a look at links without leaving the page.

## What happened
- Asked ank four things before building: a tangent works like the fork of a session, has all of the context, joins the graph when it grew, and the
  main teacher may be told; the probe stays silent and is recapped; saarthi 0.30 goes on a branch in a worktree; commit, no push.
- Asked the real hub what a fork knows before designing on it ([[EXP-20261225-rnewsb]]), then built tangents ([[PHS-20261225-rn5am7]], ADR-0065)
  and tried one in a real lesson ([[RUN-20261225-sfcx6a]]).
- The rest is [[PHS-20261225-rn6dvd]], with ADR-0066 and ADR-0067.
- The driver for saarthi 0.30 was done by a fork of this session on the branch `saarthi-0.30`, in a worktree beside this one, with a session and a
  phase of its own there.

Chosen without asking:
- The side question stays beside the tangent, for a word that needs a sentence.
- In a lesson a click on a link opens it beside the lesson; elsewhere it goes where it did, and a card shows on hover.
- A clone in which nothing names the default branch is no longer written to from elsewhere; before, the current branch was taken.
- `pre-review` refuses a review without an overview, rather than warn.
- The lesson's teacher is told of a tangent on the plan with the next answer, and is not woken for it.
- Both reviews were read by agents with a fresh context, in three and four passes: 17 threads, all settled. What they found that mattered: damage
  that only a query meets was not said, a pinned clone could not be written to, a look at a log scrolled the page under it, and a check that
  could not fail. Writing one of the tests found that a lesson took up to three of a browser's six connections.
- `cd8ec53` holds three files of the lesson screen beside its own fix, by a slip of mine; it is in both reviews.
