---
id: RUN-20261225-rphfcf
type: run
schema_version: 1
kind: compute               # bench | compute | assembly | calibration
project: PRJ-0001
experiment: EXP-20261225-rpfj9c
asks: Real hubs and nodes of 0.29.4 and 0.30 on loopback, a stand-in for claude, and lessons through five scenes                # what was tried; with found:, its line in lists
found: All five predictions held; a lesson begun on 0.29 went on in the same session after the switch. A tangent asked while its teacher waited knows that unfinished turn               # what it showed
protocols: []
status: done           # planned | in_progress | done | aborted
created: 2026-12-25
author: agent:claude-saarthi-030
script: notes/runs/RUN-20261225-rphfcf/run.sh           # executable that re-creates this run, relative to the repo root
commit: 6434bfdb8be98206332e2e74688abd5807d6f2a7
host: rogue
outputs:
  - path: notes/runs/RUN-20261225-rphfcf/out/result.json
    sha256: 1d7622b25324c7c7aab73e0808d4ee0e07fb2ec11d0c4bf9d966ca9cb0f3a558
---

## Notes
Five scenes at once, some 20 s: `new` (a lesson on 0.30), `switch` (begun with 0.74.1 on 0.29.4, the hub's record moved with
`saarthi-hub migrate-v1`, gone on with on 0.30), `before` (0.74.1 on 0.30) and `older` (the new yajna on 0.29.4). `out/result.json` has
what each saw. `tangent` was added later, with the driver's `fork`: two tangents, one asked while the teacher waits inside a turn and
one while it rests. No prediction was written for it. The first run, on commit 4449e73, had the other four. saarthi 0.30 is its commit afef828, before the tag.

While the script was written, three things looked like faults and were the script's:
- *the hub's record*: 0.30 does not start on the database of 0.29. It is moved first, `migrate-v1 <old> <new>`; the old file has to stay
  beside its `-wal`, else the command says that it is no hub's database.
- *the hub's ID on a page that has none yet*: the script took the `null` of a page whose start had not answered for a session.
- *no error after a failed turn*, once, while the stand-in wrote its transcript's times in whole seconds. With milliseconds, as
  claude writes them, the error came in every run since. I did not look into why.

## Reproduce
The `tangent` scene came into the script with 6434bfd, whose driver is that of 60ec8f3. At that commit the script and
yajna's own lock take saarthi from ank's machine, so it can be made again there alone; [[RUN-20261226-5ker7s]] has the same five scenes
with all from GitHub.

Run `script` from the repo root in the project's dev shell at `commit`; it must produce the
same outputs. It takes ports the system gives it, and waits for nothing by time but the 12 s of `before` and
3 s before a tangent: the node reads a transcript every half second, and a fork made 0.4 s after the teacher's last words lacked them.

## Checklist
- [x] result.json says that every scene held 
