---
id: PHS-20261222-hnkqrr
type: phase
schema_version: 1
title: "Cleanup 2: one voice on the command line"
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
Every command's help, output, errors, exit codes and shared flags follow one written standard,
`docs/style.md`, and tests hold what tests can. Phase 2 of `docs/cleanup-plan.md`.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.
- [ ] 2.1 `docs/style.md`, and the decision record for the command line's contract (D5 to D8)
- [ ] 2.2 Help rewritten, grouped, with examples, and the test that holds it
- [ ] 2.3 Shared flags: `--author` global, `--json` on lists, `--dry-run`
- [ ] 2.4 Arguments checked where they enter
- [ ] X1: who reads yajna's stdout
- [ ] 2.5 The output contract: the result on stdout, the conversation on stderr
- [ ] 2.6 Errors: exit codes, one resolver, paths in io errors, `validate` by file
- [ ] 2.7 Words: notebook, page, plurals, articles
- [ ] 2.8 The menu offers the groups and accepts any command
- [ ] 2.9 Completion for what lacks it
- [ ] 2.10 The quickstart is checked (`checks.quickstart`)
- [ ] 2.11 Smaller repairs (audit B5)
- [ ] 2.12 `yajna result` writes through `templates/run.md`

## Notes
