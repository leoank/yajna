---
id: RUN-20261223-e8g4f4
type: run
schema_version: 1
kind: compute               # bench | compute | assembly | calibration
project: PRJ-0001
experiment: EXP-20261223-e8g2m9
asks: "Three turns on a model that does not exist, four that end well and two sessions that met the limit, as the hub's watch and lists tell of them; then a lesson whose teacher fails at once"                # what was tried; with found:, its line in lists
found: "The update that says idle had the reply before, 7 of 7; the error was there 250 ms later, marked in the transcript. The lesson said it by itself, a second or two after stopped"               # what it showed
protocols: []
status: done           # planned | in_progress | done | aborted
created: 2026-12-23
author: agent:claude
script: notes/runs/RUN-20261223-e8g4f4/run.sh           # executable that re-creates this run, relative to the repo root
commit: 4279ab74f97836642078fd70f3dcc250c42290b2
host: rogue
env:
  SAARTHI_HUB: http://ghost001:7700
  SAARTHI_NODE: rogue
outputs:
  - path: notes/runs/RUN-20261223-e8g4f4/out/heard.jsonl
    sha256: c232671d5d7f97925c0318a40333ef8c0aee1e960c0d02410265002e9f9a8f79
  - path: notes/runs/RUN-20261223-e8g4f4/out/lesson.jsonl
    sha256: 4b530cd9fc07d5e15647473105f71777a2ba4cc30fc60b8eb9b95f229e9dcc48
---

## Notes
Two scripts: `run.sh` asks the hub (`probe/`, `out/heard.jsonl`), about ten seconds once built; `lesson.sh`, written after the
change it checks, starts a lesson whose teacher's model does not exist (`out/lesson.jsonl`).

| Turn | In the update that says *idle* | Asked 0 ms after | 250 ms after, and later |
|---|---|---|---|
| three on a missing model | nothing | nothing | the error |
| two first ones that ended well | nothing | the reply | the reply |
| two second ones that ended well | the reply before | the reply | the reply |

- The second turns were meant to fail: `SetModel` to the missing model was accepted and the turn was answered by `haiku` all the
  same. The probe names them `then-fails`.
- In no turn did an update come in the five seconds after *idle*.
- `lesson.jsonl` is what an open page gets: *writing*, *stopped*, and *stopped* with the error. The line was looked at in a browser at a
  phone's width, with *Nudge* under the error.
- Every session of the run was ended.

## Reproduce
`run.sh`, then `lesson.sh`, each in the dev shell with `APP_TOKEN_FILE` set. They need the hub and this machine's node. The two sessions
that met the limit are only at this hub, and until somebody deletes them there.
