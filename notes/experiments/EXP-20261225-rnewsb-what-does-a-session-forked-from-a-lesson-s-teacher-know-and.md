---
id: EXP-20261225-rnewsb
type: experiment
schema_version: 1
title: What does a session forked from a lesson's teacher know, and what may it do
asks: "When a teacher is forked in the middle of a turn, does the fork know the lesson so far, may it run commands, and does the teacher go on?"
found: null               # what came of it, written when it is concluded
project: PRJ-0001
status: planned           # planned | active | paused | concluded | abandoned
outcome: null             # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261223-e8g2m9]
created: 2026-12-25
author: agent:claude
protocols: []
materials: []
tags: [learn]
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
