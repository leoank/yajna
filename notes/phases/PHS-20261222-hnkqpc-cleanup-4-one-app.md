---
id: PHS-20261222-hnkqpc
type: phase
schema_version: 1
title: "Cleanup 4: one app"
project: PRJ-0001
status: done
since: 2ab5d52051edd8fd4aa045ef8fa90c71a6fdc6c2
until: 306c1a53f01f3cc1a0f8037e38ef91cfdded91d4
commits: [faa87abfc0097051748374db2b7925c7aa15517a, c6f438c1d6fd4e9eea419d7414b652b847a85fcd, 82da89beaa873af9c4b1f8f696455c160e06bb27, b305e25166080c14dc6603ec685fa00ac3f4b584, 306c1a53f01f3cc1a0f8037e38ef91cfdded91d4, 92abbb3306416a6e3d0b8d6dba98bf08b86a0eea, bd3f0821703c5a47ba0e33b53dc473ec6354b018, 639ce6d4971be168bacd84bd88a93080648ca1aa, 8cb7cd6883604f395eb0037da88e0191fc1ea840, dc36297e81325df73b308c671af40212747e69bf, 764218302b171530fa4f976f6aa07741291b4775, b0652a783fe0a5e319087360472bff8666231da9, a15fb6c169b947f14ad2ffd9825e16d7a0f94e20, bf37f7a6d555fad0825322ee5a6294e27ecab9c3]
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
- [x] 4.0 The browser check (D14) over the listed screens, in `nix flake check`
- [x] X5: pictures of every screen before the refactor ([[EXP-20261222-mhw4m8]])
- [x] 4.1 One response and one auth layer in `yajna-serve`; the handoff note for saarthi
- [x] X4: the cost of a first load through the hub, before and after cached assets ([[EXP-20261222-mw81y7]])
- [x] 4.2 One API surface: windows, commits, assets, routes listed once
- [x] 4.3 Shared parts and a scale of tokens
- [x] 4.4 One link form; the classic addresses redirect to the app (D4)
- [x] 4.5 One palette
- [x] 4.6 Copy and detail
- [x] 4.7 Stale text in this slice

## Notes
- The decision is [ADR-0059](../../docs/decisions/ADR-0059-a-page-has-one-address-on-a-server.md); what a
  client of the API has to change is in
  [the handoff for saarthi](../../docs/reports/2026-12-22-saarthi-handoff.md).
- `checks.screens` opens 34 screens at 390 and 1280 px, light and dark, and makes one comment with the
  keyboard alone. `nix run .#screens -- --shots <dir>` keeps the pictures; they were compared by eye with
  those of [[EXP-20261222-mhw4m8]].
- The table of what a status means as a colour is CSS (`tokens.css`, by the word itself in `data-is`), not
  sent by the server as the plan had it: the app, the static site and the tree read the same rules, and no
  answer of the API grows. The names of page types do come from the server.
- `postJson` now says in words that the server could not be reached (audit D1.6).
- On a phone a drafted experiment's three chips go on a line of their own under its ID.
- `yajna serve --out` has no effect now and says so; it served other files beside the classic pages.
- `/api/hub/tick` and `/api/hub/bytes` stay: they are [[EXP-20261214-g3c206]]'s instruments.
- Not done here, found on the way: another notebook of one node fetches the app's files again, since they
  have another address there ([[EXP-20261222-mw81y7]]).
- `checks.screens` passed on x86_64-linux too, through the remote builder: 136 screens, 0 wrong, in 9 s. `nix flake check` passed
  whole on aarch64-darwin at 0.68.0.
- The pre-review found two regressions the browser check did not look for: a review that cannot be read was still a 404, and
  a link to `files/data.csv` beside a page opened a route. Both are tests now, with file names that hold a `%` or a `#`.
