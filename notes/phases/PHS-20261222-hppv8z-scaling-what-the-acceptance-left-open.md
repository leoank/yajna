---
id: PHS-20261222-hppv8z
type: phase
schema_version: 1
title: "Scaling: what the acceptance left open"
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
What [[EXP-20261217-cj6z69]] measured over its budget and [[PHS-20261216-dh6v39]] left open when it was
closed. Planned, not started: none of it is felt at the size of today's notebooks.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.
- [ ] Opening a review under 0.3 s (0.5 s at every history size)
- [ ] `yajna tasks` at 100 k pages
- [ ] Newest-first lists and search at 1 M pages (2.5 to 3.9 s): a sort that does not read every match
- [ ] The CLI asks a running node instead of walking (D3 step 2, ADR-0055): 0.4 s per command at 100 k pages

## Notes
