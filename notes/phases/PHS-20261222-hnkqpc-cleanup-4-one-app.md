---
id: PHS-20261222-hnkqpc
type: phase
schema_version: 1
title: "Cleanup 4: one app"
project: PRJ-0001
status: active
since: 2ab5d52051edd8fd4aa045ef8fa90c71a6fdc6c2
until: null               # the commit it finished at: yajna phase done
commits: [faa87abfc0097051748374db2b7925c7aa15517a, c6f438c1d6fd4e9eea419d7414b652b847a85fcd, 82da89beaa873af9c4b1f8f696455c160e06bb27, b305e25166080c14dc6603ec685fa00ac3f4b584]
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
- [x] X5: pictures of every screen before the refactor ([[EXP-20261222-mhw4m8]])
- [x] 4.1 One response and one auth layer in `yajna-serve`; the handoff note for saarthi
- [x] X4: the cost of a first load through the hub, before and after cached assets ([[EXP-20261222-mw81y7]])
- [x] 4.2 One API surface: windows, commits, assets, routes listed once
- [ ] 4.3 Shared parts and a scale of tokens
- [ ] 4.4 One link form; the classic addresses redirect to the app (D4)
- [ ] 4.5 One palette
- [ ] 4.6 Copy and detail
- [ ] 4.7 Stale text in this slice

## Notes
