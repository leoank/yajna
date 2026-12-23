---
id: EXP-20261222-q5wbnn
type: experiment
schema_version: 1
title: Can a headless Claude Code session teach through a lesson CLI while the learner answers elsewhere?
asks: Can a headless Claude Code session teach through a lesson CLI while the learner answers elsewhere?                # what it asks; with found:, its line in lists
found: yes; a session saarthi spawned taught a whole lesson through the CLI with no refusal, the next block 9 s after an answer, and went on after a prompt and after a kill and resume     # what came of it, written when it is concluded
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive         # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-12-22
author: agent:claude
protocols: []
materials: []
tags: [learn]
review: approved
approval: {by: ank, on: 2026-12-23}
---

## Question
ank chose that a lesson's teacher is a Claude Code session, started through saarthi, which reaches the learner only
through `yajna learn …` while the learner reads and answers in the app ([[AGS-20261222-pxjbfy]]). saarthi spawns
`claude -p`. Nobody has run a lesson that way. Three things the design rests on:

1. Does such a session, given the teaching method as a brief the CLI prints, keep to a learnharness-shaped lesson
   (probe, assessment, plan, then predict, teach, check, one step at a time) on a piece of this repo?
2. How long does the learner wait between sending an answer and seeing the teacher's next block?
3. When the teacher's wait runs out and its turn ends, does a prompt from saarthi to the idle session continue the
   lesson where it stood? And when the session has ended in between, does `saarthi ctl resume` with the same line?

## Hypothesis and predictions
Written before the first run. The teacher is a session saarthi spawns with `--model opus`; the learner a second, small
session with a planted misconception.

- **P1, the protocol holds.** Every graded question carries its committed answer, every check follows prose on the
  same plan node, and no two questions are open at once. The mock CLI refuses a call that breaks one of these: I
  expect at most 2 refusals in a lesson, each corrected by the teacher's next call. If false (wrong order kept up, or
  the teacher talks to the learner in its own reply instead of through the CLI), the rules cannot live in the brief
  alone and more of them have to be states the CLI enforces.
- **P2, the wait is bearable.** From a learner's answer to the next block being posted: median under 30 s, 90th
  percentile under 60 s. If the median is over 60 s, a session through a CLI is too slow for a lesson, and the
  design needs partial output or a lighter teacher.
- **P3, a lesson survives its teacher's turn, and its teacher's end.** When `wait` times out the teacher posts nothing
  more and ends its turn. Prompted with one line, the idle session posts the next block within 45 s; killed and
  resumed with the same line, within 90 s; neither repeats or skips a step. If false, the teacher must be rebuilt
  from the page (`learn brief`) each time, not continued from the session's memory.
- **P4, claims rest on the repo.** Every code walk names a file and lines that exist, and each recorded claim an
  anchor that resolves. The CLI checks both, so a failure here is a refusal the teacher could not correct.
- **P5, the probe finds the planted misconception** (the learner believes a phase is the range `since..until`), and the
  assessment names it. If false, the probe doctrine is too weak as written.

## Plan
1. A mock of the lesson CLI, `learn`, in Python: blocks appended to a JSON-lines file, `brief` (the method for the
   lesson's present stage, and its state), `post <kind>` (validated, with the structural refusals of P1 and P4),
   `wait --timeout`, and the learner's side, `pending` and `answer`. Every call is logged with its times.
2. The method, written for this in our own words after learnharness's (its prompts are AGPL and are not copied):
   a fragment each for voice and accuracy, the probe, the plan, the teaching cycle, questions, and the code tools.
3. A simulated learner: a small session shown only what the app would show, told what it knows and the one thing it
   has wrong, answering with its thinking; twice it stays away longer than the teacher's wait.
4. A driver that spawns the teacher through `saarthi ctl spawn` on *why a phase's work is a set of commits and not a
   range* (ADR-0047, `tools/yajna/src/phase.rs`); when the teacher's turn has ended and an answer has come, prompts it
   (`saarthi ctl prompt`) the first time, and kills and resumes it (`saarthi ctl resume`) the second; and computes the
   numbers of P1 to P4 from the logs. The teacher's directory allows it `./learn` and reading; whatever else it asks
   permission for is counted and refused.
5. I read the lesson for what the numbers cannot say: whether it teaches one step at a time, and P5.

## Success criteria
One lesson carried to its end (the teacher posts `done`) with at least three teaching steps, one gap that ended the
teacher's turn, the call log complete, and the numbers of P1 to P4 printed by the script. A lesson that does not end
is a result too, recorded with where it stopped.

## Runs
The plan first named `claude -p` run from the script. A `claude` started inside a session saarthi runs cannot sign in
(the login is the relay's), which was found before any run; the sessions are spawned through saarthi instead, which is
also what the feature will do.

Listed from each run's `asks:` and `found:`; metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
A draft by agent:claude, resting on [[RUN-20261222-q646wh]] (its third attempt for the numbers, its second for a
wrong check and its repair).

**A session can be the teacher.** One lesson, on why a phase's work is a set of commits, was taught to its end in
7.3 minutes: three probe questions, an assessment, a plan the learner agreed to, five steps each with a prediction,
the teaching and a check, two walks over real lines of `tools/yajna/src/phase.rs`, five claims each resting on the
ones before, and `done`. 38 blocks.

| | Predicted | Found |
|---|---|---|
| P1, the protocol | at most 2 refusals, each corrected | **none**, in 38 blocks and in the 20 of the second attempt. Every graded question had its committed answer, every check followed teaching on its node, nothing was said to the learner outside the CLI |
| P2, the wait | median under 30 s, 90th percentile under 60 s | **median 9.2 s, 90th percentile 15.8 s, longest 34.9 s** (10 answers); 10.3 s median in the second attempt |
| P3, the teacher's turn and its end | the next block within 45 s of a prompt, 90 s of a resume; nothing repeated or skipped | **18.4 s after a prompt to the idle session, 18.1 s after a kill and `saarthi ctl resume`**; both went on with the block that settles the prediction left open. When told the learner was away the teacher posted nothing and ended its turn (in the first attempt after one wait more) |
| P4, claims rest on the repo | every walk and anchor resolves | both walks and all five anchors resolved at the first post |
| P5, the planted misconception | found and named | the first question found it; the assessment opens with it, with the learner's own words and confidence |

What the numbers do not say, from reading the lesson:

- **It taught one step at a time, and repaired.** In the second attempt a check was missed; the next block named what
  the learner had counted wrongly, taught the smaller step, and checked it again on another case before recording the
  claim.
- **It verified before it taught, further than it was asked.** It made scratch notebooks in the temporary directory
  and ran the checkout's `yajna` there to see what a forgotten claim does to a review, said in the lesson that it had,
  and corrected a sentence of its own two blocks later. It found what may be a defect: claiming an older commit
  after the phase's review was approved opened an empty review and showed the commit in the approved one. It told the
  learner it did not know whether that is intended and listed it under the lesson's open points. Nobody has checked
  it since.
- **The probe taught by accident.** The mock showed a probe question's explanation under the answer, as it does for
  a check. The learner's next answers began "the lesson said…", and the assessment had to discount them.
- **The lesson's blocks hold nothing of the session's own business.** The teacher's replies in its conversation were
  three status notes, one of them answering an instruction of its harness that had nothing to do with the lesson.

What it means for the design (`docs/learn-plan.md`, section 5): the session-through-a-CLI design stands, without
streaming; the refusals are a guard and the tests' backbone, not something this teacher leaned on; a probe's answer
must show nothing; the method has to say where a teacher may try things, and the plan has to say what a spawned
teacher is allowed; a prompt and a resume both suffice to wake a teacher, because it goes on from `brief`.

Limits: one topic, one model (`opus`), one lesson to the end; a simulated learner who answers in three seconds and
learns what it is told; the mock, not `yajna learn`; a teacher directory of its own, not the notebook's root. No
permission request was held, but the owner's settings allow more than the run's rule, so what a spawned teacher needs
to be allowed is not measured.
