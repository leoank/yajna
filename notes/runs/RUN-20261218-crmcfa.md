---
id: RUN-20261218-crmcfa
type: run
schema_version: 1
kind: compute               # bench | compute | assembly | calibration
project: PRJ-0001
experiment: EXP-20261218-crmb4p
asks: "three release profiles under Nix (today's, thin LTO, none): builds cold and with crane after a change, binary size, speed at 100 k pages"
found: "no LTO builds in 48 s cold and 28 s after a change with crane, thin LTO 76 s and 49 s, today's profile 139 s and 117 s; all three run at the same speed; the binary 27.8, 28.0 and 21.9 MB"
protocols: []
commit: 9c24769
status: done
created: 2026-12-18
author: agent:claude
script: notes/runs/RUN-20261218-crmcfa/run.sh
---

## Notes
On rogue (14 cores, aarch64-darwin), nixpkgs f4a03c0, yajna's source at 9c24769, each build
cold in the store and started at a 1-minute load under 3; `run.log` (the builds) and
`speed.log` (the speed). Profiles: fat `lto = true, codegen-units = 1` (today's), thin
`lto = "thin", codegen-units = 16`, off `lto = false, codegen-units = 16`; `strip` in all.

| profile | cold, as the repo's package | crane deps | crane yajna | crane, after a one-line change | binary (package / crane) |
|---|---|---|---|---|---|
| fat | 139.0 s | 49.4 s* | 122.0 s | 117.2 s | 21.9 / 21.8 MB |
| thin | 75.6 s | 47.8 s | 52.9 s | 49.4 s | 28.0 / 25.6 MB |
| off | 47.7 s | 50.1 s | 26.8 s | 27.9 s | 27.8 / 25.3 MB |

\* run.sh timed 3 130 s, an outlier (the machine stalled, probably asleep); `speed.sh`
built the same derivation again as a fresh one (`nix build --rebuild` refused: crane's
dependency archive is not reproducible, `speed-rebuild-check-failed.log`). run.sh's speed
step failed because the `--no-link` outputs were garbage-collected before it;
`speed.sh` builds them with out-links (GC roots) and times them.

On the report's generated 100 k-page notebook, medians of five:

| | fat | thin | off |
|---|---|---|---|
| first index build | 45.7 s | 44.3 s | 43.0 s |
| validate | 2.78 s | 2.77 s | 2.64 s |
| show | 0.447 s | 0.452 s | 0.401 s |
| ranked search, through serve | 0.234 s | 0.253 s | 0.228 s |
| 80 k runs, through serve | 0.122 s | 0.123 s | 0.135 s |

## Reproduce
Run `script` from the repo root in the project's dev shell at `commit`; it must produce the
same outputs. Note here what it cannot control.

## Checklist
- [ ] 
