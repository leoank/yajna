---
id: EXP-20261222-jthe4q
type: experiment
schema_version: 1
title: How many new failures and notes do the tightened validate rules give on this machine's notebooks?
asks: how many new failures and notes do the tightened `validate` rules give on this machine's notebooks
found: no new failure on eight notebooks, so the rules apply from the start, but for malformed links, which begin on 2026-12-22; the note on quiet experiments fired 11 times in one and is dropped
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive         # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-12-22
author: agent:claude
protocols: []
materials: []
tags: [cli, validate]
review: approved
approval: {by: ank, on: 2026-12-22, in: REV-20261222-jnpf4s}
---

## Question
[[PHS-20261222-hnkq83]] adds rules to `yajna validate`. Four can fail a notebook that passed before:

- a phase page outside its project's directory (the placement check left phases out);
- a date in the frontmatter that is not a real day (first meant for a reference's `created` alone);
- a decision record with no row in its index, or a row whose status starts with another word;
- a row in that index whose record does not exist.

Three are notes that never fail it: an active phase with every item ticked, an open review of a phase that
is done, and an active experiment whose newest run is over 30 days old. On the notebooks this machine has,
how many new failures does each rule give, and how many notes?

## Hypothesis and predictions
H1: the rules are true of the notebooks already, so they can apply from the start.

- The two rules on pages give no new failure anywhere.
- The decision rules give none here (the index was corrected in [[PHS-20261222-hnkpg8]]) and at most a few
  in other notebooks with their own `docs/decisions/`.
- Each note fires at most five times in a notebook.

If a rule fails a notebook that passed, it starts on a date, as the check of log days does, or is dropped.
A note that fires on more than a handful is dropped, as the plan says.

## Plan
1. Build the CLI with the rules. Run its `validate` and 0.65.1's on every notebook `yajna repos` lists that
   is on this disk, each with a cache of its own, so nothing is written in the notebooks.
2. Compare the two lists of problems per notebook, and count the notes by kind.

## Success criteria
A count for every rule and notebook. A rule is kept as it is when it gives no new failure; a note is kept
when it gives five or fewer in every notebook.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

Draft (agent:claude, 2026-12-22): H1 holds for the rules. None of them gives a new failure on the eight
notebooks of rogue, so they apply from the start, with no date to begin on. The count rests on
[[RUN-20261222-k4v4d9]]. The first, [[RUN-20261222-jvq8yr]], also said zero, but one of its zeros meant nothing: the
date rule did not fire at all, which the pre-review found and e70cc9e fixes. Only the notebooks of one person
on one machine were tried.

The prediction for the notes fails in one of three. The note on an active experiment with no run for 30 days
fired 11 times in manthan, against five allowed, and is dropped. The other two fire at most four times and
stay.

Two rules came later, with step 2.6 ([[RUN-20261222-ky621k]]). A file without frontmatter among the pages is
found nowhere and fails from the start. A malformed link would fail two notebooks, on seven older links, some of
them in a log that is not rewritten; so that rule begins on 2026-12-22, as the Hypothesis says such a rule
should, and with its day it fails none.
