---
id: AGS-20261211-sa563g
type: agent_session
schema_version: 1
title: Fix manthan's three HEAD..HEAD reviews, the inbox in the web app, and the skill read through for consistency
model: claude-opus-5-5
harness: claude-code
session_id: 98b826a5-8997-48d7-8bb1-ef05b362666e
host: rogue
started: 2026-12-11T23:02+00:00
finished: 2026-12-11T23:03+00:00
created_entities: []
edited_entities: []
outcome: done             # done | failed | aborted | pending
created: 2026-12-11
author: agent:claude
---

## Task

ank asked me to commit the phase and review rounds, fix manthan's three `HEAD..HEAD`
reviews, add the review inbox to the web app, and read the skill through for consistency.
I opened this page after the work had started; the commits e9052a3, e290dc7 and bb7f014
came first.

## What happened

- **The manthan reviews.** The three were never empty; they had `paths: []`, so each
  `review update` took in everyone's commits.
  - REV-20261112-0g1yfb and REV-20261114-b0bca5 are now pinned to their own commit ranges
    and their project's paths. b0bca5 kept 26 fbr-sim commits out of 41.
  - REV-20261116-d81jkn is now Phase 1b's review: its base was already the phase's `since`.
  - Each got a dated Summary line saying why. The edits are uncommitted in manthan.
- **The cause, in yajna.**
  - `review open A..B --project PRJ-…` without `--paths` now limits the range to the
    project's code and notes.
  - A symbolic start is stored as its sha (`<sha>..HEAD`).
  - The skill and conventions now tell agents to pass `--project`.
- **The inbox in the web app.**
  - `GET /api/inbox`: `Reviews::inbox` in yajna-serve, served by the CLI's shared
    `inbox_data`, with each review's `project` and `version`.
  - The Reviews screen opens with *Waiting for you*, grouped as the CLI groups it. Where
    the viewer writes, it has Approve on each ready review and *Approve the N ready*.
  - Checked at phone width: read-only on manthan; writable on a scratch lab, where
    Approve signed the experiment through the phase's diff.
- **The skill read-through.**
  - Dropped "curated" from the commands.
  - `review comment` is in the command list.
  - A conclusion is signed by `yajna approve` or the phase's review.
  - The heading "agents answer, not resolve" is gone, since agents resolve their own
    threads.
  - A pre-reviewer sets `YAJNA_AUTHOR` even in a worktree.
  - The same wording is fixed in the pre-reviewer agent, the architecture and the guide's
    introduction.
- **Version** 0.50.1.

