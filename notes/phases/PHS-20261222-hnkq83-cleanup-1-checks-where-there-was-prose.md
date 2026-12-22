---
id: PHS-20261222-hnkq83
type: phase
schema_version: 1
title: "Cleanup 1: checks where there was prose"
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
A rule that `AGENTS.md` states with "must" is held by a check, so nothing the later phases fix drifts
again. Phase 1 of `docs/cleanup-plan.md`.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.
- [ ] 1.1 clippy and formatting in `nix flake check`; `cargo fmt` as one commit; `neovim` in the dev shell
- [ ] 1.2 `yajna __tree` and `checks.prose-current`: the prose names what the binary has
- [ ] X2: how many new failures each new or tightened `validate` rule gives on this machine's notebooks
- [ ] 1.4 One registry of page types, and a test that the copies agree
- [ ] 1.5 `validate` checks decision records against their index
- [ ] 1.6 No pinned tag in the docs; tagless download names
- [ ] 1.7 `validate` notes what waits to be closed
- [ ] 1.8 `AGENTS.md` names the check beside each rule

## Notes
