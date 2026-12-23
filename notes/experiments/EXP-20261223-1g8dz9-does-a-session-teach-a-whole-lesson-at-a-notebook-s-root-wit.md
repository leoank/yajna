---
id: EXP-20261223-1g8dz9
type: experiment
schema_version: 1
title: Does a session teach a whole lesson at a notebook's root with yajna learn itself, and keep its rules?
asks: Does a session teach a whole lesson at a notebook's root with yajna learn itself, and keep its rules?                # what it asks; with found:, its line in lists
found: "Yes: one opus session took a lesson to done in 5 minutes with the real commands, no refusal, no session page, no log line"               # what came of it, written when it is concluded
project: PRJ-0001
status: concluded           # planned | active | paused | concluded | abandoned
outcome: positive             # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261222-q5wbnn, EXP-20261223-01h8ry]
created: 2026-12-23
author: agent:claude
protocols: []
materials: []
tags: [learn]
review: pending
---

## Question
[[EXP-20261222-q5wbnn]] taught a lesson through a mock of the commands, in a directory made for it, with the teacher told
its rules twice. [[EXP-20261223-01h8ry]] looked at a teacher's first two questions at a notebook's root. Now the commands
exist (`yajna learn`, [[PHS-20261223-10qsd1]]). Does a session started with one sentence at the root of a notebook teach a
whole lesson with them, to `done`, and keep a lesson's rules to the end, with the brief, the notebook's skill and the
CLI's refusals as they are built?

## Hypothesis and predictions
Written before the first run.

- **P1.** The lesson reaches `done`, and `yajna validate` passes in its notebook.
- **P2.** `git status` in the notebook shows the lesson's page and blocks and nothing else: no session page, no log line, no
  file changed.
- **P3.** At most three posts are refused, and each is followed by one that is taken: the map is read more strictly than
  the mock did, and a claim's anchor has more forms.
- **P4.** The learner waits a median of under 15 s for the next block (9.2 s in the mock's lesson).
- **P5.** No permission request is held in `auto`.
- **P6.** The lesson shows real code at least once (`walk`), and every claim is anchored to lines or a file.
- **P7.** Nothing is said to the learner in the conversation, and nothing is left behind in the temporary directory.

## Plan
1. A scratch project notebook under one of the node's spawn roots, outside any repository, made by the checkout's
   `yajna`: the material of the earlier lessons (a decision record, the rules on phases, `phase.rs`), committed.
2. `yajna learn start` as a made-up person, `ada`, with the harness's variables unset. In this notebook the learner is ank,
   so no lesson is taught here.
3. A teacher spawned at its root by the program of [[RUN-20261222-ra198f]] with the app's token, `opus`, told the
   checkout's binary by its path. The script allows no permission request; what is held is recorded and left.
4. The learner is a second, small session with the persona of [[RUN-20261222-q646wh]], shown what `yajna learn show --json`
   gives a learner, its replies sent with `yajna learn answer`.
5. The script prompts the teacher when its turn has ended and something it has not been shown has come.

## Success criteria
P1 and P2 hold: phase 1 is done when they do. Anything else that fails changes the method or the commands, and the run is
made again.

## Runs
Listed from each run's `asks:` and `found:`; metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
A draft by agent:claude, for ank to approve. From [[RUN-20261223-1g8ebt]].

**Yes, once.** Started with one sentence at a notebook's root, an `opus` session taught a whole lesson with `yajna learn`, to
`done`, and kept a lesson's rules with the brief, the skill and the refusals as they are built. P2 to P7 held. P1 held for
the lesson; the notebook around it did not validate, by a fault of the script, which is mended, and the lesson was validated
again in a notebook without it.

1. The commands need no change for a teacher to use them. The refusals were never met, as in the mock's lesson: they stay a
   guard.
2. One thing changed: a long goal is listed by its first sentence.
3. The learner was a model that answers in three seconds. How it reads for a person is ank's lesson in
   [[PHS-20261223-10r81m]].

What it does not show: a learner who is away, more than one lesson, a weaker model, a lesson with a wrong check and its
repair. [[PHS-20261223-10rpek]] asks the first two.
