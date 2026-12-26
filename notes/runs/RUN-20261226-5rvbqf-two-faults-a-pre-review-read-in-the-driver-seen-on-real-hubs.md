---
id: RUN-20261226-5rvbqf
type: run
schema_version: 1
kind: compute               # bench | compute | assembly | calibration
project: PRJ-0001
experiment: EXP-20261225-rpfj9c
asks: Does a teacher that saarthi resumes as another session keep its lesson, and does a running server hear a hub that is upgraded                # what was tried; with found:, its line in lists
found: Neither did before fa7e502, and both do since; the other four scenes hold as before               # what it showed
protocols: []
status: done           # planned | in_progress | done | aborted
created: 2026-12-26
author: agent:claude-saarthi-030
script: notes/runs/RUN-20261225-rphfcf/run.sh           # executable that re-creates this run, relative to the repo root
commit: 23bcceea2270bb4387a1244e1c680d88dbe5ce5c
host: rogue
outputs:
  - path: notes/runs/RUN-20261226-5rvbqf/out/result.json
    sha256: eddcd814cfc2cc1882557c47f49535fd6c7c62bc667071c93effea83250dd789
  - path: notes/runs/RUN-20261226-5rvbqf/before/result.json
    sha256: 2acd68d1c762688035373e1b32df8f07db2931d1e90860ca79f1e7ba58cec1b7
---

## Notes
Two threads of [[REV-20261225-ryenhe]] were read out of the sources, so they were seen first and mended after. The script got a scene, `apart`: the
last line of an ended teacher's transcript is changed at the node, so that the hub resumes its own copy as another session. And `older`
goes on: the hub and the node of 0.29 are replaced by those of 0.30 under a `yajna serve` that runs on.

- **Before the fix** (be07eaf): in `apart` the new session was refused `wait` and `post`, and the lesson stood still, *stopped*. In `older` the
  server said to the end that the hub is older than it, and left the first answer unread. `before/result.json` has it: this
  script with `ONLY="apart older"` and `YAJNA_BIN` the yajna of be07eaf, `nix build "git+file://$PWD?rev=<be07eaf, whole>#yajna"`.
- **Since fa7e502** both hold; `apart` was run six times more, at once, and held each time.

The hub and the node are those of the tag v0.30.0. A lesson can still be refused to a forked teacher whose first command comes before its
page is written, a moment after the hub has answered; it was not seen.

## Reproduce
Run `script` from the repo root in the project's dev shell at `commit`; it must produce the
same outputs. Note here what it cannot control.

## Checklist
- [x] result.json says that every scene held 
