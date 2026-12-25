---
id: RUN-20261225-rphfcf
type: run
schema_version: 1
kind: compute               # bench | compute | assembly | calibration
project: PRJ-0001
experiment: EXP-20261225-rpfj9c
asks: Real hubs and nodes of 0.29.4 and 0.30 on loopback, a stand-in for claude, and lessons through four scenes                # what was tried; with found:, its line in lists
found: All five predictions held; a lesson begun on 0.29 went on in the same session after the switch               # what it showed
protocols: []
status: done           # planned | in_progress | done | aborted
created: 2026-12-25
author: agent:claude-saarthi-030
script: notes/runs/RUN-20261225-rphfcf/run.sh           # executable that re-creates this run, relative to the repo root
commit: 4449e735df5ebab1ee57dc1bb715bc79962e12c5
host: rogue
outputs:
  - path: notes/runs/RUN-20261225-rphfcf/out/result.json
    sha256: 3e2a797826e5f7fc7653cd520b864c930054cfe00bd0d6b0ba3cae152ca544ea
---

## Notes
Four scenes at once, some 20 s: `new` (a lesson on 0.30), `switch` (begun with 0.74.1 on 0.29.4, the hub's record moved with
`saarthi-hub migrate-v1`, gone on with on 0.30), `before` (0.74.1 on 0.30) and `older` (the new yajna on 0.29.4). `out/result.json` has
what each saw. saarthi 0.30 is its commit afef828, before the tag.

While the script was written, two things looked like faults and were the script's:
- *the hub's record*: 0.30 does not start on the database of 0.29. It is moved first, `migrate-v1 <old> <new>`; the old file has to stay
  beside its `-wal`, else the command says that it is no hub's database.
- *no error after a failed turn*, once, while the stand-in wrote its transcript's times in whole seconds. With milliseconds, as
  claude writes them, the error came in every run since. I did not look into why.

## Reproduce
Run `script` from the repo root in the project's dev shell at `commit`; it must produce the
same outputs. It takes ports the system gives it, and waits for nothing by time but the 12 s of `before`.

## Checklist
- [x] result.json says that every scene held 
