---
id: REV-20261227-55hag9
type: review
schema_version: 1
title: Decisions open from the reviews page, and a phase's large review opens at once
project: PRJ-0001
target:
  kind: range               # branch | range | page | run | experiment | phase
  ref: 851e49a..HEAD
base: 851e49a809739ded85f09c0c1ed54b97e61b710d
head: 3b40a017f4954ee9b0daae6cd436c1a048ded437
rounds: [851e49a809739ded85f09c0c1ed54b97e61b710d]
paths: []
about: [PRJ-0001]             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-27
author: agent:claude
---

## Summary
Faults ank met in the app, and 0.76.1 for them.

- **A decision's row under Reviews led nowhere** in a project notebook. It linked the record's path in the repository, where the
  files view wants the name of its folder first (`yajna/docs/decisions/…`). In a lab the two happen to be the same, `code/…`, which is
  what the screens' check has. The inbox now gives `file` as well, made by the function that pages' links already use.
- **A phase's large review took over a minute to open.** saarthi's REV-20261224-fyf1kz has 787 commits and 7510 pieces of files. Each
  piece and each commit was a `git log` of its own, each fix five or so processes, and each file read the changes of every commit it
  spans out of the cache again. Now one `git log` says all commits, one all fixes, one `git diff-tree` their files, and a commit's
  changes are read once. The same review: 75 s with 0.76.0, 1 s with an unoptimised build of this, and the same bytes in the answer.

- **No way from a notebook to the others.** On a node the sidebar begins with *All notebooks*, and the machine's page, through a hub, with *All
  machines*. It shows only where the node has a home page, which a server on a socket has not.
- **The worktree picker seemed to have another worktree chosen**: it put the focus on its first row, and a focused row looks chosen. It opens
  at the one shown, which is marked.
- **A branch with a `/` in its name was not there through a hub**, which decoded the path before it passed it on. It passes on the path as it
  was asked for. The grants are decided on that path too, which is the one the node reads.

Not done: the app asks an open review again every 4 s, and this one is 3.7 MB each time; and `yajna review show --diff` still runs a
`git diff` a piece.

## Threads
