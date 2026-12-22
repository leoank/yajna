---
id: PHS-20261222-hnkqrr
type: phase
schema_version: 1
title: "Cleanup 2: one voice on the command line"
project: PRJ-0001
status: done
since: fdb6958cfd9865b832f88694667851ff0f94641c
until: 83fdfff55143e3faf43ee3950cda9ff55db21f67
commits: [4bf2485e0dbc3d939ca093a9f2eff3d5ea7bfd5a, bfb0a556205f933e816c476e5acdc2d0099f29ea, 18966cbf991e712e63b07d5d26444ff030b36464, ea7dbe3611f0c572248331f28bfebfd9119a8f74, 5cb9c21db984f5777542bf73aeaab6ba78a5bd7a, a01146f2dcd3ca6e114e0ede746e6b34c9d0fbc1, fe12630e61f71b301f046845f65bcf2ad93607fe, 7744f21ff2d34cc8f5826a3ded3e8f9f73e7d17a, abe4b322d55de4e2c3831b0ef6ca7ca43460a599, 6b09fa8e5fa3b0831494f742175a615fc721ff3d, 0dead7aeb4ea9f2f5ad3b91fca07c7ce84cbc932, 83fdfff55143e3faf43ee3950cda9ff55db21f67, 767349877cbdcc7a5bdabeca69a021f6c957b516, 86a347ac16184886ead72fbb0442405eac64f852, 246f7a0766adcdb93aa6282f10d6930be4ee561f]
created: 2026-12-22
author: agent:claude
tags: []
---

## Goal
Every command's help, output, errors, exit codes and shared flags follow one written standard,
`docs/style.md`, and tests hold what tests can. Phase 2 of `docs/cleanup-plan.md`.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.
- [x] 2.1 `docs/style.md`, and the decision record for the command line's contract (D5 to D8)
- [x] 2.2 Help rewritten, grouped, with examples, and the test that holds it
- [x] 2.3 Shared flags: `--author` global, `--json` on lists, `--dry-run`
- [x] 2.4 Arguments checked where they enter
- [x] X1: who reads yajna's stdout
- [x] 2.5 The output contract: the result on stdout, the conversation on stderr
- [x] 2.6 Errors: exit codes, one resolver, paths in io errors, `validate` by file
- [x] 2.7 Words: notebook, page, plurals, articles
- [x] 2.8 The menu offers the groups and accepts any command
- [x] 2.9 Completion for what lacks it
- [x] 2.10 The quickstart is checked (`checks.quickstart`)
- [x] 2.11 Smaller repairs (audit B5)
- [x] 2.12 `yajna result` writes through `templates/run.md`

## Notes
- The contract is [ADR-0058](../../docs/decisions/ADR-0058-one-contract-for-the-command-line.md) and
  `docs/style.md`; the vocabulary and the names of the help's groups are ank's to change.
- X1 is [[EXP-20261222-kjxt4k]]: whoever reads yajna's stdout reads its result, so notes could move.
- X2 has a third run, [[RUN-20261222-ky621k]], for the two rules of 2.6. Malformed links count from
  2026-12-22 on: seven older ones are in two notebooks, some in a log that is not rewritten.
- `adr list --json` and `checkrefs --json` still print a bare array, as before: D6 adds and breaks
  nothing. Every other list prints the window the app's API answers.
- Results are printed with `println!`; `out.rs` has no `result()`, which would be the same call.
- Errors: `Result<T, String>` stays, and a usage error carries a mark that `main` turns into exit 2.
- An unfinished menu (its input ends, or a prompt fails) exits 1; `quit` and Ctrl-C exit 0, whatever the
  lines before them did.
- Completion keeps the letters typed when an ID is typed in lower case, since every command reads it so.
- `todo done <Tab>` offers the numbers of the last `yajna tasks`, not the todos themselves: a text with
  spaces does not survive every shell.
- A repeated `review approve` still acts when a page the review covers has come to wait since.
- A lab inside a notebook is refused off a terminal, with no flag to allow it.
- By mistake the quickstart script ran once in this checkout: the folder `mylab/`, its entry in the
  machine's list of notebooks and its index were removed again.
