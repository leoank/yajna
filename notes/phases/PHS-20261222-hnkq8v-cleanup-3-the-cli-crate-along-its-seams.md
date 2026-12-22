---
id: PHS-20261222-hnkq8v
type: phase
schema_version: 1
title: "Cleanup 3: the CLI crate along its seams"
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
Each module of the CLI crate holds one job and each repeated job has one implementation, with no change
in behaviour. 3.1 and 3.2 come before phases 2 and 4. Phase 3 of `docs/cleanup-plan.md`.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.
- [ ] 3.1 The integration tests split by feature, on one harness
- [ ] 3.2 Moves: `review/`, `pages_api.rs`, `new.rs`, `result.rs`, `user.rs`, `frontmatter.rs`, `git.rs`, `run/`, and one dispatch
- [ ] 3.3 One implementation each: git, frontmatter, sections, the small ones, time
- [ ] 3.4 Names that outlived their reason
- [ ] 3.5 Persisted hash names pinned by a test

## Notes
