---
id: EXP-20261225-rnewsb
type: experiment
schema_version: 1
title: What does a session forked from a lesson's teacher know, and what may it do
asks: "When a teacher is forked in the middle of a turn, does the fork know the lesson so far, may it run commands, and does the teacher go on?"
found: "Yes to all three: it knows the unfinished turn too, keeps the mode auto, and the teacher does not notice"               # what came of it, written when it is concluded
project: PRJ-0001
status: concluded           # planned | active | paused | concluded | abandoned
outcome: positive             # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261223-e8g2m9]
created: 2026-12-25
author: agent:claude
protocols: []
materials: []
tags: [learn]
review: pending
---

## Question
ank wants to follow a tangent in a lesson without disturbing the lesson, and wants it to work like the fork of a session: a teacher
that has all of the lesson's context, beside the one that goes on. saarthi's hub has `Fork` (0.29, the version yajna is pinned to). A
teacher is seldom at rest when somebody asks: for as long as a question is open it sits in `yajna learn wait`, in the middle of a turn
that may hold the whole lesson so far. Nobody has forked a session that is in the middle of a command.

## Hypothesis and predictions
Written before the first run.

- **P1.** A fork of a session that is inside a command is taken, and it knows what was said and what commands printed earlier in that same
  unfinished turn.
- **P2.** The forked session does not notice: its command ends, and it finishes its turn.
- **P3.** `ForkRequest` has no permission mode, so the fork runs in the person's default and not in `auto`: a command nobody has allowed is
  held for an answer. If so, yajna needs another way to let a tangent's teacher run `yajna learn`.
- **P4.** The fork is the client's own in the watch (`launched_by`), and carries the labels of the session it came from. So `find` by the
  lesson's label would take a tangent's teacher for the lesson's.
- **P5.** `CLAUDE_CODE_SESSION_ID` in the fork is the ID the hub answered with.
- **P6.** The fork's first command runs within 30 s of the request.

If P1 fails, a tangent's teacher has to be told the lesson by `yajna learn brief`, and a fork is worth little. P3 decides how it is started,
P4 how it is labelled.

## Plan
1. As yajna's own client, start a session as a teacher is started (model `opus`, mode `auto`) in a scratch directory. It is told a word, then
   runs a command that prints a second one, then a command that waits 45 s.
2. During the wait, fork it with a prompt that asks for both words, by a command that writes them to a file with the time and the
   session's ID. Then a command of another kind, to see whether it is held.
3. When the first session is at rest, fork it again with the same prompt.
4. Record each session's mode, labels, launcher and parent as the hub gives them, and what is held. End every session.

## Success criteria
P1 and P2 are answered; P3 to P6 are measured either way.

## Runs
Listed from each run's `asks:` and `found:`; metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
A draft by agent:claude, for ank to approve. From [[RUN-20261225-rnmen7]] and [[RUN-20261225-sfcx6a]].

**A tangent can be a fork of the lesson's teacher, made at any moment.**

1. P1 and P2 held. A fork made while the first session was inside a command knew the word it was told and the one a command had
   printed earlier in the same turn, and not the one that was to come. The first session's command ended 40 s later and it finished its turn.
2. **P3 was wrong**: the forks ran in `auto`, though `ForkRequest` cannot ask for it and the person's default here is `acceptEdits`. A
   fork keeps the mode of the session it came from. Setting the mode afterwards works too, and took 8 s for nothing.
3. **P4 held**: a fork is the client's own in the watch, and carries the labels of the session it came from. `SetLabels` changes them. So a
   tangent's teacher is given its own `yajna.lesson` label right after the fork, or a start would take it for the lesson's.
4. P5 and P6 held: the ID is the fork's own, and the first post came 5 to 17 s after the request.

5. **In a lesson it works as it does in the probe** ([[RUN-20261225-sfcx6a]]): asked while the lesson's first question was open, the fork
   answered after 22 s from code it had tried, the lesson went on beside it, and neither took the other's lesson.

What it does not show: a teacher with a long transcript, where a fork has more to copy and to read; and saarthi 0.30, whose fork cuts at the
end of the last *finished* turn unless it is told a point. There a teacher that waits inside a long turn would be forked without that turn,
so yajna has to name the point or rely on `yajna learn brief`.
