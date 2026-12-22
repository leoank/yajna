---
id: EXP-20261218-b9azzq
type: experiment
schema_version: 1
title: Under Nix, how long does yajna take to build as it is, without the server, and with crane, cold and after a change to yajna?
asks: under Nix, how long yajna takes to build as it is, with the server unreachable, and with crane, cold and after a change to yajna
found: "neither helps with lto = true and one codegen unit: a CLI-only build saves about 1 % and crane after a change 14 %; the profile is the lever"
project: PRJ-0001
status: concluded           # planned | active | paused | concluded | abandoned
outcome: negative             # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261218-0jm6ws]
created: 2026-12-18
author: agent:claude
protocols: []
materials: []
tags: [build]
review: approved
approval: {by: ank, on: 2026-12-22}
---

## Question
EXP-20261218-0jm6ws found that 99 of yajna's 127 s cold build is the final yajna unit (LTO,
one codegen unit), with dependency-only builds that could not show how much of that unit
the server's code accounts for. ank asks, under Nix as every host and dev shell builds it:
would a CLI-only build (no serve, node, hub) shorten the build, and what does crane
(dependencies in a derivation of their own) give, cold and after a change to yajna?

## Hypothesis and predictions
H1: with the server's code unreachable, link-time optimisation drops it and the final unit
shortens in proportion to the code removed: predicted 15 to 30 % of the whole build
(tokio, hyper, axum, rustls and the embedded web app are a large share of what is linked).
H2: crane costs about the same cold (the dependencies once, then yajna) and, after a change
to yajna alone, only the final unit: predicted under 40 % of a cold build.

## Plan
1. One scripted run on rogue (RUN-20261218-b9azkp): a scratch flake on the repo's nixpkgs
   builds, each cold in the store, `now` (as the repo's package), `stub` (serve, node and
   hub made unreachable by `stub.py`), `crane-deps`, `crane` on them, and `crane-touched`
   (a one-line change to yajna) on the same dependencies; wall times and binary sizes.

## Success criteria
Each build's wall time and the binary's size, each build cold or (crane-touched) reusing
only the dependencies, started on a quiet machine (1-minute load under 3).

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056).

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude): H1 and H2 are both false with the release profile as it is
([[RUN-20261218-b9azkp]]). Under Nix yajna builds in 133.6 s cold; with the server made
unreachable, 131.8 s and a binary 40 KB smaller: a CLI-only build saves about 1 % (with the
2 to 3 s its dependencies cost in parallel, EXP-20261218-0jm6ws, a few percent in all).
crane builds the dependencies in 79.7 s and yajna on them in 117 s, and after a one-line
change to yajna in 114.5 s: the cached dependencies save almost nothing, because
`lto = true` with one codegen unit optimises the whole program, dependencies included, in
one serial step every time. The lever is that profile: thin LTO or none and more codegen
units make the final step parallel, and only then do cached dependencies (crane) pay. A
next run measures those profiles cold and after a change, with the binary's size and
speed, before the repo's profile is changed.
