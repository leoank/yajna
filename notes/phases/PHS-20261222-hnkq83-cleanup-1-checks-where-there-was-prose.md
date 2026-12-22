---
id: PHS-20261222-hnkq83
type: phase
schema_version: 1
title: "Cleanup 1: checks where there was prose"
project: PRJ-0001
status: done
since: 4ba8d98679073fa06607a032e03d2dfa5492f24f
until: bd401f8fe6bb73cc600bf1bb7e9ec5fb5e465156
commits: [bd401f8fe6bb73cc600bf1bb7e9ec5fb5e465156, dee37ed8a08dc34c6abe6a47b9be7eb28c16fe69, d4fb73f8e2c67cbd2ef9cd3fabbfcee0dab50d53, f83fb7e4d3aac130cba4ddd3589ee2e101a119a6, a4bc79d9191d1db08c332d81083bd0bc5dc78e3b, 207e9346c42b93e443e8f67f524b727c9008b816, d76fdb74b323021ccbe67efe0446c80088d4e967, b27a76a2429870672c6f43ab8c784e6535dd9f82, 099a73fe65e57897604606eb912982d411fbaef3, ee98caf2622c726067982c7542ae70ee9e466b62, 70c40fbc6548b38bdf51cb1c3109bae67e1cd481, 4846e85407a6635f61e076c0264ac7698fc257e0, 1c1cd1507f1f391296206f06bc994ee3e77b02a0, d2334e96c4bd1a09d2e4d3934712a4be7f1be8b3, 0bcccf529a361044d77b90db9f46938afbf11f8f, 8de613b11011adf4053bcd681689b630b6e972b6, acefad5f0837d3e50500016abebb6a5e04b76d97, e70cc9e0ba05a01d43c163f1e5bed902f4e45941, 634e0da7d94332fb462daefb8b6008fceceb7475, 408283ef5d62fce350bd10eb0365b1f4ad2263c6]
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
- [x] 1.1 clippy and formatting in `nix flake check`; `cargo fmt` as one commit; `neovim` in the dev shell
- [x] 1.2 `yajna __tree` and `checks.prose-current`: the prose names what the binary has
- [x] X2: how many new failures each new or tightened `validate` rule gives on this machine's notebooks
- [x] 1.4 One registry of page types, and a test that the copies agree
- [x] 1.5 `validate` checks decision records against their index
- [x] 1.6 The release workflow checks the tag and attaches archives under names without it; the docs use them from the next release (6.4)
- [x] 1.7 `validate` notes what waits to be closed
- [x] 1.8 `AGENTS.md` names the check beside each rule

## Notes
Phase 1 of `docs/cleanup-plan.md`, done on 2026-12-22 (0.66.0).

- 1.1: width 100, 8 694 changed lines against 9 818 at 120. The formatting commit is in
  `.git-blame-ignore-revs`.
- 1.2: the check found twelve things, all fixed. Pinned tags are left to 1.6. It reads the design documents
  named in the plan; step 5.3 changes that list to those marked `current`.
- 1.4: `template` left the registry, since every template has its type's name.
- 1.6 is half here. The docs' snippets change in [[PHS-20261222-hnkrhf]] with the release, because the
  addresses without a tag do not exist before it. The workflow itself has not run: only its two shell
  snippets were tried, on made-up files.
- 1.7: the note on experiments with no run for 30 days was built and dropped ([[EXP-20261222-jthe4q]]).
- Seen to fail on purpose: an unformatted file, a guide page naming a command that does not exist, a link to
  a heading that does not exist, a template comment with a status the schema lacks, and a decision record
  whose row says another status. Clippy failed on the two warnings it had before they were fixed.
- The pre-review found that the date rule of 1.4 never fired: the validator ignores `format` unless asked. It
  now holds for every date field, with a test, and X2 was counted again. A zero in a count of failures says
  nothing until the rule has been seen to fail.
