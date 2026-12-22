---
id: EXP-20261222-mhw4m8
type: experiment
schema_version: 1
title: What does the app look like before the refactor, and what does the browser check find?
asks: what the app looks like before the refactor, and what the browser check finds
found: two faults in 33 screens, a review's header that scrolls sideways on a phone and files the keyboard cannot open, so 4.3 stays one step
project: PRJ-0001
status: concluded          # planned | active | paused | concluded | abandoned
outcome: positive           # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-12-22
author: agent:claude
protocols: []
materials: []
tags: []
review: approved
approval: {by: ank, on: 2026-12-22, in: REV-20261222-m83bq4}
---

## Question
Phase 4 ([[PHS-20261222-hnkqpc]]) rebuilds the app's shared parts, and no test looks at a screen. What does
every screen of 4.0's list look like before that, and which are broken by the measures the browser check uses
(`tools/yajna-serve/web/check/screens.py`)? X5 of `docs/cleanup-plan.md`.

## Hypothesis and predictions
Phase 0 repaired the two screens the audit saw break on a phone, so:

- at most three screens scroll sideways or squeeze their text at 390 px, and none at 1280 px;
- none throws, and none is stuck on its skeletons;
- the keyboard cannot open a file of a review, whose rows are `<div onClick>` (audit D5).

If more than five screens break, 4.3 is split into a repair first and the shared parts after.

## Plan
1. The check makes a notebook with one of everything, its text as long as real text gets, and serves it
   writable, read-only, on a node and through a hub.
2. It opens 33 screens at 390 and 1280 px, light and dark, measures each and keeps a picture.
3. The pictures go into the data store, to compare the refactor with by eye.

## Success criteria
A picture of every screen, and a list of what is wrong that names the element.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude, 2026-12-22): [[RUN-20261222-mjd72t]] opened 33 screens in four settings. On a phone the four
screens of a review scroll sideways, all through one element, the chip that holds the range's full commit. That
is four screens against the three predicted, and one cause. No screen scrolls at 1280 px, none squeezes its
text, throws or stays on its skeletons. The keyboard cannot open a file of a review, as predicted. So 4.3 is
not split, and the check is kept as `checks.screens` once it passes.
