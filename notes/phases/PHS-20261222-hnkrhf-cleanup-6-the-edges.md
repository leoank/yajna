---
id: PHS-20261222-hnkrhf
type: phase
schema_version: 1
title: "Cleanup 6: the edges"
project: PRJ-0001
status: done
since: 7952bf82dd64e54f751c7b87b5c0a3b8a704f25a
until: e78f435dbed8b6bf2e7ec5e2ce1eb6ad1e59c0a9
commits: [43885d61e4da9870b44030aba889b095ca062b58, 181548cdcf471c7b4b40f6a9106b48fc6b5ce8de, f8c6e9b9aecb2b5faae0b516a94febbb7aca79cd, 0d7faf8dc989861dea644d959b901af2483574cb, 535527457e68fb36450160ee7671d618c9f748fe, f51a3e8441768e7fbe598ad08c54637579717d51, 9eb1ef04d795d9aa1f5a507e924025482ab10f70, eb3246cccbe1885e1d6b9276708992bb094ec68b, a78f9b47df702c2729dea9e235b5437a99b69114, 3a5c5689839c3ba1586c7df5246c0428a0b0f9e9, d4a5740e72b712a7b335850d826c30470d8bde43]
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
- [x] 6.1 Neovim: backlinks for a namespace with `-`, runs by `asks:` in `:YajnaFind`, the README
- [x] 6.2 `tools/zotero` and `tools/corpus` as flake apps
- [x] 6.3 `tools/yajna-protocol`: `notes/`, and `render.py` against `schema/step.json`
- [x] 1.6's docs: the README and the install page download `releases/latest/download/yajna-<target>`, landed with the release
- [x] 6.4 The release workflow runs in the flake's environment; the release prepared for ank to tag
- [x] 6.5 The flake: unused inputs, CI's second build

## Notes
Phase 6 of `docs/cleanup-plan.md`.

- 6.1: the optional part, `review.lua` reading `yajna review show --json` instead of its own parser, is not done: it would
  give up reading a review with git alone, which is ank's to decide (`review show --json` is there since phase 2).
- 6.2: apps, not packages: `nix run github:leoank/yajna#zotero-export` from a lab's root. The export was started, not run
  against a Zotero.
- 6.4: 0.70.0 is ready to tag and is not tagged. The workflow passes actionlint; it has not run since 0.19, and its new steps
  (the tests first, in the flake; the archives under names without the tag) never. The install page's addresses exist
  once it has: push `main` and the tag together.
- 6.5: neither library was linked before either: `rusqlite` and `zstd` build their own.
- The pre-review found that a release would have been the latest before it had a binary, and that the flake offered Intel macOS,
  which nixpkgs dropped. The item on 1.6's docs: the README points to the install page, which has the addresses.
