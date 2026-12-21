---
id: RUN-20261214-mzdjpc
type: run
schema_version: 1
kind: compute               # bench | compute | assembly | calibration
project: PRJ-0001
experiment: EXP-20261214-g3c206
protocols: []
status: done              # planned | in_progress | done | aborted
created: 2026-12-14
author: agent:claude
script: notes/runs/RUN-20261214-mzdjpc/run.sh           # executable that re-creates this run, relative to the repo root
commit: 719fd5392af3ccd378e3d48958e347761065569c
host: rogue
outputs:
  - path: notes/runs/RUN-20261214-mzdjpc/run.log
    sha256: f5f995e8a20693d0cc94ce6c8172fd67b55ba5071b2dc104850e55f94d81216f
asks: 'link cuts after the fix: a hub restart back in 1.2–1.75 s'
found: null
---

## Notes
The link cuts again at 0.53.2 (719fd53): the node's backoff now resets once a link is
made. The hub is still 0.53.1 on ghost001; the fix is on the node's side.
- **First link:** 1.10 s.
- **Hub killed and started again after 5 s:** back in 1.74, 1.45, 1.49, 1.75 and 1.17 s
  (before the fix: up to 24 s).
- **Node killed and started again:** back in 0.29–0.30 s.


## Reproduce
Run `script` from the repo root in the project's dev shell at `commit`; it must produce the
same outputs. Note here what it cannot control.

## Checklist
- [x] run, run.log kept 
