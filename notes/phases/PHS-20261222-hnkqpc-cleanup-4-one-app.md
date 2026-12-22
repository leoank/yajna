---
id: PHS-20261222-hnkqpc
type: phase
schema_version: 1
title: "Cleanup 4: one app"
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
Every screen of the app uses the same parts, reads one shape of API and works at 390 px, and a page has
one address per server. Phase 4 of `docs/cleanup-plan.md`.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.
- [ ] 4.0 The browser check (D14) over the listed screens, in `nix flake check`
- [ ] X5: pictures of every screen before the refactor
- [ ] 4.1 One response and one auth layer in `yajna-serve`; the handoff note for saarthi
- [ ] X4: the cost of a first load through the hub, before and after cached assets
- [ ] 4.2 One API surface: windows, commits, assets, routes listed once
- [ ] 4.3 Shared parts and a scale of tokens
- [ ] 4.4 One link form; the classic addresses redirect to the app (D4)
- [ ] 4.5 One palette
- [ ] 4.6 Copy and detail
- [ ] 4.7 Stale text in this slice

## Notes
