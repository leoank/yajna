---
id: PHS-20261222-hnkrhf
type: phase
schema_version: 1
title: "Cleanup 6: the edges"
project: PRJ-0001
status: planned           # planned | active | done | abandoned
since: null               # the commit it started at: yajna phase start
until: null               # the commit it finished at: yajna phase done
commits: []               # its work besides commits that change this page: yajna phase claim
created: 2026-12-22
author: agent:claude
tags: []
---

## Goal
The parts around the CLI and the app (Neovim, Zotero and corpus scripts, the protocol package, the flake
and releases) are brought in line. Phase 6 of `docs/cleanup-plan.md`.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.
- [ ] 6.1 Neovim: backlinks for a namespace with `-`, runs by `asks:` in `:YajnaFind`, the README
- [ ] 6.2 `tools/zotero` and `tools/corpus` as flake apps
- [ ] 6.3 `tools/yajna-protocol`: `notes/`, and `render.py` against `schema/step.json`
- [ ] 1.6's docs: the README and the install page download `releases/latest/download/yajna-<target>`, landed with the release
- [ ] 6.4 The release workflow runs in the flake's environment; the release prepared for ank to tag
- [ ] 6.5 The flake: unused inputs, CI's second build

## Notes
