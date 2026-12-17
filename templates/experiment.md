---
id: $id
type: experiment
schema_version: 1
title: $title
asks: $asks                # what it asks; with found:, its line in lists
found: null               # what came of it, written when it is concluded
project: $project
status: planned           # planned | active | paused | concluded | abandoned
outcome: null             # null | positive | negative | inconclusive | infra
influenced_by: []
created: $created
author: $author
protocols: []
materials: []
tags: []
---

## Question

## Hypothesis and predictions
If H1 is true we expect ... ; if false we expect ...

## Plan
1. 

## Success criteria

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.
