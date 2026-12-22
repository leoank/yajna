---
id: EXP-20261222-kjxt4k
type: experiment
schema_version: 1
title: Who reads yajna's stdout, and what does each expect of it?
asks: who reads yajna's stdout, and what each expects of it
found: 'few, and each wants the result: the path on the last line of new and adopt, the columns of repos, the summary of sync, show --files; nobody reads a note or a hint'
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive         # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-12-22
author: agent:claude
protocols: []
materials: []
tags: [cli]
review: approved
approval: {by: ank, on: 2026-12-22, in: REV-20261222-ke81x6}
---

## Question
ADR-0058 puts a command's result alone on stdout and everything else on stderr, which changes what a script
that captures or pipes yajna reads. Which scripts, documents and programs read its stdout today, and what does
each expect of it?

## Hypothesis and predictions
H1: every reader wants the result (a path, a list), none a note or a hint, so moving the notes breaks nothing.
If true, no reader parses a line that would move. If false, that command keeps its line, or its reader
changes in the same commit.

## Plan
1. Search the tracked files of every notebook `yajna repos` lists on rogue for yajna captured in `$(…)`, piped
   into another program, or spawned by one. Print the command and what follows, not the lines, since some
   repos are private.
2. Read each spawning program for what it does with the output.

## Success criteria
A list of readers with what each expects. The contract applies as decided when no reader expects a line that
moves.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv.

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude, 2026-12-22): H1 holds in what could be searched. In [[RUN-20261222-kjxvjb]] the readers are few, and each wants
the result:

- the skill, in all eight notebooks, takes the page's path from `yajna new … | tail -1`;
- three run scripts take the whole output of `new doc` and `adopt`, which is one path;
- two scripts read the columns of `repos`, and four lines the last line of `sync`, its summary;
- the Neovim plugin reads the tab-separated lines of `review show --files`, and only on failure anything
  else, preferring stderr;
- CI reads the address `serve --review` prints, which is that command's result.

So `new`, `adopt`, `repos`, `sync`'s last line, `review show --files` and `serve`'s addresses stay on stdout
as they are, and the rest can move. Not searched: scripts outside these repos, and what agents do in their own
sessions, where the skill is the only instruction they have.
