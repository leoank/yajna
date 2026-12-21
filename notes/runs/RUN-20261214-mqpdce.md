---
id: RUN-20261214-mqpdce
type: run
schema_version: 1
kind: compute               # bench | compute | assembly | calibration
project: PRJ-0001
experiment: EXP-20261214-g3c206
protocols: []
status: done              # planned | in_progress | done | aborted
created: 2026-12-14
author: agent:claude
script: notes/runs/RUN-20261214-mqpdce/run.sh           # executable that re-creates this run, relative to the repo root
commit: 5528b120199eb31060aa1c0fd2315c0d491992cf
host: rogue
outputs:
  - path: notes/runs/RUN-20261214-mqpdce/run.log
    sha256: 4b363b8914a486e35ee55ae9c36e4530416fe1d4d59775fff152eb2c92e4d43c
asks: 'link cuts: a node restart back in 0.29 s'
found: a hub restart up to 24 s, the backoff's bug
---

## Notes
Link cuts at 0.53.1: the hub on ghost001, rogue's node linked over sandhi.
- **First link:** answering through the hub after 0.77 s.
- **Node killed and started again (5 times):** answering again in 0.29 s each time.
- **Hub killed and started again after 5 s (5 times):** back in 1.81, 2.33, 10.49, 24.28
  and 24.14 s. The node's backoff doubles from 1 s and resets only after a link that held
  30 s, so cuts 7 s apart keep it growing to its 30 s cap. That is a bug: the backoff
  should reset once a link is made.

## Reproduce
Run `script` from the repo root in the project's dev shell at `commit`; it must produce the
same outputs. Note here what it cannot control.

## Checklist
- [x] run, run.log kept 
