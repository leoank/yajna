---
id: AGS-20261214-cqe7ph
type: agent_session
schema_version: 1
title: "Phase work as a set of commits, and reviews to match: experiment, then build"
model: claude-opus-5-5
harness: claude-code
session_id: 98b826a5-8997-48d7-8bb1-ef05b362666e
host: rogue
started: 2026-12-14T11:35+00:00
finished: 2026-12-14T11:53+00:00
created_entities: [EXP-20261214-cqe8pw, RUN-20261214-cr6kdg]
edited_entities: [PRJ-0001]
outcome: done             # done | failed | aborted | pending
created: 2026-12-14
author: agent:claude
---

## Task
ank moves between phases often, so a phase's `since`..`until` says little about its work.
Find a way to record a phase's work on its page, with reviews that agree with it.
Experiment first, then build.

## What happened
- [[EXP-20261214-cqe8pw]], [[RUN-20261214-cr6kdg]]: I labelled 76 of yajna's own commits by
  hand and measured four approaches against the labels:
  - Ranges: 0.11 to 0.37 precise.
  - Commits that change the phase page: 1.0 precise, 0.45 recall.
  - Also taking the commits just before each notes commit: 0.77 recall at 0.27 to 0.8
    precision.
  - Commits in no phase: 25 %.
  - Files a phase changed that no other commit touched in between: 93 %.

  The conclusion is a draft, `review: pending`.
- Built ADR-0047 in 0.51.0:
  - A phase's work is its commits: those that change its page, plus `commits:`, which
    `phase claim` fills. `phase log` lists them.
  - A phase's review reads only those commits. Each file is one diff, or one per commit when
    other work changed it in between. Rounds, signing and *not in the review yet* follow the
    same rule.
  - `review show --files` lists the files and the commits each is read between. The web app
    and Neovim show the same.
  - `validate` checks claimed commits, and `graduate` remaps them.
  - Pages without `commits:` (migrated or older) keep their range.
  - The skill's Phases section is rewritten around claiming, and the pre-reviewer checks
    that a phase's commits are all claimed.
- Checks:
  - Workspace tests: 87 CLI tests, plus Neovim. The new tests cover two interleaved phases,
    migrate, the ADR-0046 flow and graduate.
  - Clippy: only the old `site.rs` warning.
  - Tried on a scratch lab in the browser at 400 px.
  - manthan validates unchanged with the new binary; read only, none of its phases has
    `commits:`.
- Not done:
  - Work outside phases still goes under range reviews. A `commits:` list on a review is
    a possible follow-up.
  - On the left (base) side of a per-commit file, Neovim's comment guard does not apply.

