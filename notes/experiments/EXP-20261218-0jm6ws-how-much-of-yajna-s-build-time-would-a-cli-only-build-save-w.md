---
id: EXP-20261218-0jm6ws
type: experiment
schema_version: 1
title: How much of yajna's build time would a CLI-only build save, without serve, the node and hub, and the data stores?
asks: how much of yajna's cold release build a CLI-only build (no serve, node, hub; optionally no data stores) would save
found: "no: dropping the server saves 2 to 4 % of a cold build; 78 % of it is the yajna binary's one serial LTO unit (99 of 127 s), so the release profile, a binary cache and crane are the levers"
project: PRJ-0001
status: concluded           # planned | active | paused | concluded | abandoned
outcome: negative             # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-12-18
author: agent:claude
protocols: []
materials: []
tags: [build]
review: approved
approval: {by: ank, on: 2026-12-22}
---

## Question
Projects that import yajna's flake need the CLI only, yet build one binary that also
carries `yajna serve`, the node and the hub (the `yajna-serve` crate: axum, tokio, hyper,
the embedded web app; `notify`) and the data stores (`yajna-xet`: BLAKE3, zstd). ank asks
whether to split yajna so the default build is the CLI. How much of a cold release build
(what a dev shell or a host pays when nothing is cached) would that remove?

## Hypothesis and predictions
H1: dropping the server removes a large share of the dependency build (tokio, hyper, axum,
tower, the web app's embedding), predicted 30 to 50 % of the wall time of building
yajna's dependencies; dropping the data stores too removes another 5 to 15 %. What stays
either way: the bundled SQLite C build, jsonschema and its regex stack, rustls (ureq) and
clap; and the yajna crate itself, which with `lto` and one codegen unit is a long serial
step whatever its dependencies (predicted the largest single unit).

If H1 is false (under 20 %), a split buys little compile time, and a binary cache or
building the dependencies separately (crane) is the lever.

## Plan
1. One scripted run: in a scratch directory, three Cargo projects whose `main` is empty and
   whose dependencies are yajna's, as `tools/yajna/Cargo.toml` lists them, with the
   workspace's release profile and lock file: **full** (as now), **cli** (without
   `yajna-serve` and `notify`), **cli-nodata** (without `yajna-xet` too). Each built cold
   (`cargo build --release`, its own target directory), twice, timed; `--timings` kept.
2. The real `yajna` crate built cold the same way, for the whole build's wall time and the
   yajna crate's own share (from `--timings`).
3. Report the shares; recommend.

## Success criteria
A share for each cut, from two cold builds each that agree within 15 %, against the full
build's dependencies, and the yajna crate's own time, so the recommendation rests on what a
split would remove of the whole build.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056).

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude): H1 is false. Cold, yajna's dependencies build in about 30 s on
rogue, in parallel; without the server they take 28 s, without the data stores too about
26 s ([[RUN-20261218-0jrq08]]): 8 to 15 % of the dependencies and 2 to 4 % of the whole
build. The whole build is 127 s, and 99 s of it, 78 %, is one serial unit: the yajna
binary, compiled with `lto = true` and `codegen-units = 1`, which optimises the whole
program, dependencies and all, on one core. Splitting yajna into crates would not change
that unit's shape, so it buys little compile time; what would is the release profile
(thin LTO or none, more codegen units), to be measured against the binary's size and
speed, then a binary cache so most machines do not compile yajna at all, then building
the dependencies apart from yajna (crane) so a yajna change does not rebuild them. A
CLI-only build can still be worth having for a smaller binary and fewer moving parts on
machines that serve nothing, but not for compile time. Not measured: how much shorter the
final unit gets without the server's code, which only matters if the profile stays.
