---
id: PHS-20261222-hnkrj6
type: phase
schema_version: 1
title: "Cleanup 5: the prose says what is"
project: PRJ-0001
status: done
since: f0df4fcf48385f27c43e9c28798f8dc0bebfa487
until: 15b6f03c0dee9b5c0d7860a9136d1c7449dff5ae
commits: [2e9c7174e3f44b93331b4f3c8dc4138332e8d3ae, 9f5c0ee4b065520f997d4ce3d5582290f72860c0, 68c3609aa950e90f4d7a5e386ffce151f8ebfd87, c4d9552dfd83f5651e45eb5941f8414ea2dc0516, a15fb6c169b947f14ad2ffd9825e16d7a0f94e20, 51d1d8e547e1bd202715d9b8ed32eb724de1d502, 5251545590efb2fabf3784b0f38d536ea185e7f7, 623361b5986cf61522c8ad9a28c9323727e32366, 3173584a13df43dd0e2e5b1683b936457ddca2e5, 96f2e4d6d79ac76a733d53f0da9d621bcbfcbacb]
created: 2026-12-22
author: agent:claude
tags: []
---

## Goal
The README, the guide, the architecture and the skill describe yajna as it is, each rule is written once,
and no private name is in public text. Phase 5 of `docs/cleanup-plan.md`.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.
- [x] 5.1 The identity paragraph in the README, the guide, the project page and the architecture
- [x] 5.2 Private names out of the public text, and the check that keeps them out
- [x] 5.3 Design documents carry a status; the architecture as built
- [x] X3: do agents follow the procedure as well with the shorter skill
- [x] 5.4 Each rule written once: `docs/rules/`, the conventions, the skill's core and references
- [x] 5.5 The README
- [x] 5.6 The guide around the loop: Sessions, Phases, Decisions, Data

## Notes
- 5.3: the new architecture is 173 lines. The guide publishes ten documents as current (eight and the walkthrough and the
  index), three as proposals. A document without a status stops the build.
- X3 is [[EXP-20261222-ndzkpq]]: concluded as a draft. The headless form of its run waits for `claude auth login`.
- 5.4: fifteen topics in `docs/rules/`, sessions and phases in the core, thirteen as references. Every file of
  `references/` begins with a line that says yajna wrote it, which is how `yajna skill` knows what it may remove.
- 5.6: the output shown on the new pages was taken from a scratch notebook run at this version.
- c4d9552 also carries the rename of the guide's `files.md`, which its *Summary* follows only in the next commit, so
  the guide does not build at c4d9552 alone.
- The pre-review found 17 things, most of them facts: the event route, who may read through a node, two rules lost in the
  move (a person's check, once made, is ticked; a project starts with an interview) and one that had no owner, that an agent may
  build on a decision nobody accepted. That one is out again: it is ank's to give.
- `checks.prose-current` now holds the design documents to the example lab too.
