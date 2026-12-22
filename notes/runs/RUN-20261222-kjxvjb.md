---
id: RUN-20261222-kjxvjb
type: run
schema_version: 1
kind: compute               # bench | compute | assembly | calibration
project: PRJ-0001
experiment: EXP-20261222-kjxt4k
asks: every capture, pipe and spawn of yajna in the tracked files of the eight notebooks on rogue
found: new through tail -1 in every skill; in this repo two captures of new doc, one of adopt, pipes of repos and sync, and Neovim's plugin
protocols: []
status: done              # planned | in_progress | done | aborted
created: 2026-12-22
author: agent:claude
script: notes/runs/RUN-20261222-kjxvjb/run.sh           # executable that re-creates this run, relative to the repo root
commit: 18966cbf991e712e63b07d5d26444ff030b36464
host: rogue
outputs:
  - path: notes/runs/RUN-20261222-kjxvjb/consumers.tsv
    sha256: d788c0db21ff09824ce47e292f68fd6975c4c2d9662749ab74155793db5d8ac8
---

## Notes
The first pass also counted the `a | b` of the skill's synopses as pipes; only pipes into a program that reads
text are counted now. The two spawns in `code` are the Neovim plugin's (`review.lua`), read by hand: one parses
`review show --files`, the other shows an error's stderr. The one in a run script starts servers.

## Reproduce
`notes/runs/RUN-20261222-kjxvjb/run.sh` from the repo root. It reads the notebooks of the machine it runs on, as they are.

## Checklist
- [x] searched, and the spawning programs read
