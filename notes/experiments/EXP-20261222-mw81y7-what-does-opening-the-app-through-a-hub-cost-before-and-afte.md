---
id: EXP-20261222-mw81y7
type: experiment
schema_version: 1
title: What does opening the app through a hub cost, before and after its files are kept by the browser?
asks: what opening the app through a hub costs, before and after its files are kept by the browser
found: a reload costs 5 kB instead of 368 kB and half a second less; a first load and another notebook cost the same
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
Step 4.2 of [[PHS-20261222-hnkqpc]] puts a hash of what they hold in the names of the app's files and lets
the browser keep them. Before, each of them was sent whole on every full load. What does opening the app
through a hub cost, in bytes and in time, before and after: the first time, on a reload, and on another
notebook of the same node? X4 of `docs/cleanup-plan.md`.

## Hypothesis and predictions
- A first load costs the same before and after, 0.35 to 0.45 MB.
- A reload costs under 20 kB after, against as much as the first before.
- A reload shows its page at least 0.3 s sooner on a path like the one [[EXP-20261214-g3c206]] measured.
- Another notebook of the node is a first load again: its files have another address (`/n/<name>/assets/`).

If a reload is not at least five times cheaper, the hashed names are not worth a bundle that is renamed at
every build, and 4.2 goes back to an `ETag` alone.

## Plan
1. A hub and a node on this machine, at 82da89b (before) and b305e25 (after), with the notebook of the
   browser check.
2. Chromium at the speed measured to the lab's hub: 0.88 MB/s down, 180 ms for a round trip.
3. For each: open the notebook, reload it, open the second notebook; bytes on the wire from the browser's
   own count, and the time until the first project shows.

## Success criteria
Bytes and milliseconds for the three visits, before and after, three times each.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude, 2026-12-22): all four predictions hold in [[RUN-20261222-mw81ev]]. At the speed of the
lab's hub a reload takes 5 kB instead of 368 kB and shows its page after 1.0 s instead of 1.5 s, seventy
times fewer bytes against the five asked for, so the hashed names stay. A first load is 0.37 MB either way,
and so is another notebook of the same node, whose files have another address. Serving the files once for a
whole node, or compressed, would be the next thing to try; neither is part of the cleanup.
