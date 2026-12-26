---
id: RUN-20261226-5ker7s
type: run
schema_version: 1
kind: compute               # bench | compute | assembly | calibration
project: PRJ-0001
experiment: EXP-20261225-rpfj9c
asks: The five scenes of RUN-20261225-rphfcf on a hub and a node built from the tag v0.30.0 of saarthi                # what was tried; with found:, its line in lists
found: All five held, with nothing different from the commit before the tag but ports and random IDs               # what it showed
protocols: []
status: done           # planned | in_progress | done | aborted
created: 2026-12-26
author: agent:claude-saarthi-030
script: notes/runs/RUN-20261225-rphfcf/run.sh           # executable that re-creates this run, relative to the repo root
commit: be07eaf46adc3cbc0af20516a2cfc4b7e72466b2
host: rogue
outputs:
  - path: notes/runs/RUN-20261226-5ker7s/out/result.json
    sha256: 340848af78aac0635f1ced417507b8e5733b687ea8a21c163b73d7e739982b09
---

## Notes
The tag is saarthi's e3099c860e5ca5b41929a1ee76788cdd2c45877b; [[RUN-20261225-rphfcf]] was on afef828, 113 commits before it. saarthi's client is
the same in both, its protocol gained fields that yajna does not read, and hub and node changed a good deal. The prediction is the
experiment's: that all five hold. The hub and the node, and those of 0.29.4, were built from GitHub by the script. It ran in the working
tree that became `commit`, and its results were moved here from the directory of the first run, which has its own again.

A rehearsal on the same commit, before it was tagged, failed in the four scenes with a new teacher, by a fault of mine: the yajna that was tried was named
`yajna-rehearse`, and the stand-in for claude knows its command by the name `yajna`. `YAJNA_BIN` has to end in `/yajna`.

## Reproduce
Run `script` from the repo root in the project's dev shell at `commit`; it must produce the
same outputs. Note here what it cannot control.

## Checklist
- [x] result.json says that every scene held
