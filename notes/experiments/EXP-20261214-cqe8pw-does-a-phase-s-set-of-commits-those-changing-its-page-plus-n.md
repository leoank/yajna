---
id: EXP-20261214-cqe8pw
type: experiment
schema_version: 1
title: Does a phase's set of commits (those changing its page, plus named ones) capture its work better than since..until when work switches between phases?
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive         # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-12-14
author: agent:claude
protocols: []
materials: []
tags: [review, phases]
review: approved
approval: {by: ank, on: 2026-12-22}
asks: does a phase's set of commits capture its work better than since..until when work switches between phases
found: 'yes: ranges were 0.11 to 0.37 precise on yajna''s own history, the page rule always right but 0.45 of the work, so commits are claimed (ADR-0047); draft conclusion for ank'
---

## Question
A phase's work is bounded today by `since..until` (ADR-0034), and its review reads that
range (ADR-0046). ank switches between phases often, so a range takes in other phases'
commits and misses the phase's own work outside it. The proposal: a phase's work is the
set of commits that change its page, plus commits named on the page (`phase claim`), and
its review reads exactly that set. On yajna's own history from 2026-11-17 to 2026-12-12
(76 commits, eleven phases worked on), with every commit labelled by hand with the phase or
phases it served (`labels.tsv`, written before anything was measured):

1. How far off are the ranges? Precision and recall of `since..until` against the labels,
   for the four phases whose range lies inside the window.
2. How much would the page rule catch as the commits stand? Recall of "changes the page",
   and how much of the rest a notes commit right after the work could name.
3. How much work belongs to no phase, and so needs a session's or its own review?
4. Can a phase's review show one combined diff? For each file a phase changed, is any
   other phase's (or no phase's) commit to that file between its first and last?

## Hypothesis and predictions
H1: ranges are wrong in both directions when phases interleave. Expect precision under
0.8 for at least two of the four phases (other phases' commits inside), and recall under
0.9 for at least one (its closing commit is after `until`, since `phase done` records the
head before the commit that closes the page).

H2: the page rule alone catches under half of a phase's commits, because this repo commits
code and its notes separately (`feat(…)` then `docs(notes)`): only the notes commit
changes the page. A rule that also takes the code commits just before a notes commit that
changes the page (back to the previous commit that changed any phase page) gets recall
over 0.8 with precision over 0.9.

H3: a fifth or more of the commits belong to no phase.

H4: most files (over 70 %) a phase changed are not touched by another phase's commit in
between, so a combined diff per file works for most and per-commit diffs are the fallback.

## Plan
1. Label the window's commits by hand from their subjects, files and the phase pages'
   goals and checklists: `labels.tsv`, `<sha>	<phase short ids, comma-separated, or ->`.
2. RUN: `run.sh` computes the four measures with git over this repo and prints one
   `===RESULT===` line.
3. Decide the design from the numbers: what a phase's set is made of, what `phase claim`
   and the skill need to say, and how a phase's review shows its diff.

## Success criteria
- H1 holds: the range is not worth keeping as the definition of a phase's work; the set
  replaces it, for the page and the review alike.
- H2's first half holds: the design must not rely on code commits changing the page; the
  notes commit names its code commits (or yajna fills them in), and the skill says so.
- H4 decides the review's diff: a combined diff per file where no other commit is
  between, per commit otherwise; if it fails, per-commit only.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv.

## Conclusion
Draft by agent:claude, for ank to approve.

H1 holds, more strongly than predicted: the four ranges were 0.11 to 0.37 precise, because
a phase stays open until ank verifies it, weeks after its work, and everything committed
meanwhile falls inside; each also missed the commit that closes it. A range does not say
what a phase's work was, so neither the page nor the review should rest on it.

H2's first half holds (the page rule caught 0.45 of the work, with no false commit), and
its second half fails: taking the commits before a notes commit reached 0.77 recall at
0.27 to 0.8 precision. The two-commit habit (`feat`, then `docs(notes)`) is not going away,
so the notes commit has to name the work it records: `yajna phase claim PHS-… <sha>…`
writes the code commits into the page, and the commit that changes the page is in the set
by itself. H3 holds (0.25 in no phase), so work outside phases needs a review that is
also a set of commits rather than a range. H4 holds (0.93 clean): a phase's review shows
each file's combined diff when no other commit changed it in between, and the file's
commits one by one when one did.
