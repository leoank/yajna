---
id: PHS-20261225-rn6dvd
type: phase
schema_version: 1
title: "0.75: a damaged index, several checkouts, IDs made at once, and what agents leave unsaid"
project: PRJ-0001
status: active
since: 1523b1901578d5e456d096380ff7aa50a6a554d7
until: null               # the commit it finished at: yajna phase done
commits: [8bfaa7125411cb4a604e714edab684f4315cc3a9, 682d94f5dc531041b0e2c13ac45e0fff9851f918, 6af699d6531e1145baffcab359af6d32cde8d392, 95c81873bebad3c84034b5960d1a110de5582538, c10a179c905f2ceec7ab10133a7edc726f5f53be, 987e46d9e912fdf0d96178c985dadca229adf3f8, e03332f292a2f05105495a1f25c3b85e43d2d102, ebb1c41833d94554eb3b4f2d169c00c20ac76646, bf6858eefee259275168af42ed53d26551621e20, cd8ec53bed209681a4c7ca139a22c845eab24707]
created: 2026-12-25
author: agent:claude
tags: []
---

## Goal
What ank and two other agents found wrong in yajna besides lessons: an index that stayed damaged and several checkouts of one notebook
(a report of agent:claude on neusis, 2026-12-25), two pages with one ID, reviews nobody had said a word about, decisions that could only be
accepted, and no word on how an agent keeps a repository's `AGENTS.md`.

## Progress
- [x] A damaged index is started again, by any command that meets it and by `yajna index`; one that is locked is left alone; the
      history cache is looked over with it
- [x] `yajna repos use`, `prune`, and a list that says what is not used and why; no branch that was only guessed is written to (ADR-0067)
- [x] A date ID is taken before it is given (ADR-0066), and no new page is written over another
- [x] `yajna review overview`, asked for by `review todo` and by `pre-review`; the overviews of the four open learn reviews written
- [x] `yajna adr reject` with the reason, and *Reject* in the app
- [x] A rule on `AGENTS.md`: what goes in it, how it is written and how it is kept true
- [ ] Verified: ank says whether `g2a-main` is to count as `manthan`, and chooses with `yajna repos use` on oppy, karkinos and spirit

## Notes
- What damaged the two indexes on rogue is not known. The one path in the code that could have, deleting a file another process had open, is
  gone.
- The seven dead entries of rogue's list come from this repository's own experiments; `yajna repos prune` takes them out.
