---
id: REV-20261225-rnchr0
type: review
schema_version: 1
title: "PHS-20261225-rn5am7 Learn 3b: what ank found in their first lesson: tangents, the graph, the layout, peeking"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261225-rn5am7
base: 1523b1901578d5e456d096380ff7aa50a6a554d7
head: 7101437906eb12d4c755a4dd9f2f1665e2f92737
rounds: [1523b1901578d5e456d096380ff7aa50a6a554d7]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-25
author: agent:claude
---

## Summary
A lesson can now be left for a question of your own and come back to. *Go off on a tangent* opens a talk beside the lesson, with a fork of the lesson's teacher that knows all that was said; the lesson stays where it was. One that grew becomes a branch of the map. The lesson screen is laid out anew around that, and the faults you met are mended: the map that turned into text, results of the first questions far above, the slider, the doubled question.

**Look at first**

- How it feels: open your index lesson, which goes on where you left it, and go off on something.
- ADR-0065, above all that a tangent is a lesson of its own with a session of its own, which costs what a session costs; and that the lesson's teacher is told only with your next answer, not woken.
- `plugins/yajna/skills/learn/method/35-tangent.md`: how its teacher is told to answer, and when it puts a tangent on the plan by itself.

**Checked**: the CLI and the server in tests, every screen in a browser on two sizes and both themes, a diagram that survives a render, and one real lesson with a tangent on the real hub: the fork answered in 22 s while the lesson's question stayed open.

**Not checked**: a fork of a long lesson; whether a teacher puts a tangent on the plan unasked; a phone in the hand. **Left for you**: that last one, and ADR-0065.

## Threads
