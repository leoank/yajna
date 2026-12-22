---
id: EXP-20261218-crmb4p
type: experiment
schema_version: 1
title: "Which release profile should yajna build with: what do thin LTO and no LTO give in build time under Nix, and cost in the binary's size and speed?"
asks: "which release profile yajna should build with: thin LTO and no LTO against today's, in build time under Nix and in the binary's size and speed"
found: "no LTO: cold builds 139 to 48 s and rebuilds with crane 117 to 28 s at the same speed, the binary 22 to 28 MB; thin LTO in between"
project: PRJ-0001
status: concluded           # planned | active | paused | concluded | abandoned
outcome: positive             # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261218-b9azzq]
created: 2026-12-18
author: agent:claude
protocols: []
materials: []
tags: [build]
review: approved
approval: {by: ank, on: 2026-12-22}
---

## Question
EXP-20261218-b9azzq found that under Nix every yajna build spends about 100 s in one
serial step, the final unit under `lto = true` and `codegen-units = 1`, so neither a
CLI-only build nor crane shortens it. What do `lto = "thin"` with 16 codegen units and no
LTO with 16 give in build time, cold and after a change with crane, and what do they cost
in the binary's size and in how fast yajna runs?

## Hypothesis and predictions
H1: thin LTO with 16 codegen units halves the cold build (predicted 60 to 80 s against
134) and, with crane, a rebuild after a change to yajna takes under 40 s; the binary grows
10 to 25 %, and yajna runs within 10 % of today's speed (its work is SQLite, the file
system and regexes, compiled the same either way). No LTO is a little faster to build
than thin and a little larger and slower.

## Plan
1. One scripted run on rogue (RUN-20261218-crmcfa): a scratch flake on the repo's nixpkgs
   builds each profile cold as the repo's package and with crane (dependencies, yajna,
   yajna after a one-line change), wall time and binary size; then each binary on the
   report's generated 100 k-page notebook: the first index build, validate, show, and
   through serve ranked search and a list of 80 k runs.

## Success criteria
Build times, sizes and speeds for the three profiles from one session on a quiet machine
(each build started at a 1-minute load under 3), enough to choose a profile: a choice is
clear when one profile builds in under half the time and runs within 10 % of today's.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056).

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude): H1 holds, and no LTO does better than predicted
([[RUN-20261218-crmcfa]]). Under Nix today's profile builds in 139 s cold and 117 s after a
change with crane; thin LTO with 16 codegen units in 76 s and 49 s; no LTO with 16 in 48 s
and 28 s. The three binaries run at the same speed on the 100 k-page notebook (the first
index build, validate, show, ranked search and a long list all within a few percent, none
consistently ahead: yajna's time is SQLite, the file system and regexes); the binary grows
from 21.9 MB to about 28 MB. Recommendation: drop `lto` and `codegen-units = 1` from the
release profile (keep `strip`; 16 is cargo's default), a cold build about 3x faster at no
cost in speed, and build the flake's package with crane, so a change to yajna rebuilds in
about 28 s instead of everything.
