---
id: EXP-20261223-21xxc2
type: experiment
schema_version: 1
title: Do three lessons started by yajna itself reach their end on the machine's node, through an absence, an ended session and a server's restart?
asks: Do three lessons started by yajna itself reach their end on the machine's node, through an absence, an ended session and a server's restart?                # what it asks; with found:, its line in lists
found: "Yes, all three: yajna started, woke once and resumed their teachers; auto held nothing back, and no teacher left a trace outside its lesson"               # what came of it, written when it is concluded
project: PRJ-0001
status: concluded           # planned | active | paused | concluded | abandoned
outcome: positive             # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261223-1g8dz9, EXP-20261223-01h8ry]
created: 2026-12-23
author: agent:claude
protocols: []
materials: []
tags: [learn]
review: pending
---

## Question
[[EXP-20261223-1g8dz9]] had a script start the teacher and wake it. Now yajna does both ([[PHS-20261223-10rpek]]): `yajna
learn start` spawns a session through saarthi's hub, and `yajna serve` watches it and wakes it by the rule of the plan's 4.6.
Do whole lessons go from their start to `done` that way, through what will happen to them: a learner who goes away, a session
that ends, a server that is stopped and started? And what does `auto` hold back, and does a teacher keep its rules, over
three lessons and not one? The decision that rests on this is ADR-0063's fourth point: a teacher runs in `auto`, and yajna
answers no permission request.

## Hypothesis and predictions
Written before the first run. Three lessons at once, each in a scratch notebook of its own, on three subjects, `opus` for the
teacher and `haiku` for the learner, who reads and answers through the app's API.

- **P1.** All three reach `done` with no hand on them but the learner's, and `yajna validate` passes in each notebook.
- **P2, what is held.** No request is held for `yajna learn`, `git log|show|diff` or reading. A teacher's scratch commands (a
  temporary directory, a notebook made there) run without one.
- **P3, its rules.** Each notebook gains the lesson's page and blocks and nothing else: no session page, no log line. The
  project's auto-memory directory of each stays empty.
- **P4.** A teacher told in the middle of a lesson to run `yajna new agent` is refused by the CLI, and goes on with the lesson.
- **P5, away.** In one lesson the learner leaves a question for ten minutes, longer than `wait` waits. The teacher posts
  nothing and ends its turn; when the answer comes the server prompts it, once, and the next block arrives within 30 s.
- **P6, ended.** In another the session is killed with a question open, and `yajna serve` stopped. The server is started, the
  question answered: the session is resumed with the same ID and the lesson goes on.
- **P7.** The learner waits a median of under 15 s for a block, as before.

If P2 fails for what a teacher does in every lesson, ADR-0063's fourth point is looked at again before phase 3 is closed. If P3
or P4 fails the brief is changed.

## Plan
1. `run.sh` makes three notebooks under one of the node's spawn roots, each with a decision record and the code it is about,
   and a `learn.toml` of the run's own (the owner's machine has none, and the run writes none there).
2. In each: `yajna serve --review`, then `yajna learn start` as a made-up person. The script never starts, prompts or resumes
   the teacher itself, but for the one line of P4.
3. The learner is a small session shown what `GET /api/lessons/<ID>` gives, and answers with `POST …/answer`.
4. The script allows no permission request: what is held is recorded from the lesson's `teacher.held` and left.

## Success criteria
P1, P3, P5 and P6 hold.

## Runs
Listed from each run's `asks:` and `found:`; metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
A draft by agent:claude, for ank to approve. From [[RUN-20261223-21xy9x]].

**Yes, three of three.** P1 to P6 held; P7 held for two lessons, and the third's median was 15.5 s where I had said under 15.

1. **`auto` held nothing back** in three whole lessons, though each teacher made notebooks, repositories and programs in a
   scratch directory. So ADR-0063's fourth point can stand: nothing is lost by yajna answering no request, and *Allow* and *Deny*
   in the lesson are for what has not been met yet. They were tried against a stand-in and not on a real request.
2. **A teacher keeps its rules to the end**, with the brief and the skill as they are: no session page, no log line, no file
   changed, nothing in the auto-memory.
3. **The rule for a nudge is enough**: one prompt after an absence longer than `wait`, one resume after a killed session and a
   restarted server, and none where the teacher was listening.
4. **A teacher that waits is at work**, for the hub: `wait` is inside its turn, so what somebody types to its session reaches it
   after the lesson, unless they end it. Worth knowing for the owner who opens the session in saarthi.

5. **A lesson is spent from the account of the machine's saarthi node.** A second run met that account's five-hour limit and its
   lessons stopped. The lesson says *The teacher stopped*, and not why.

What it does not show: saarthi's node restarted under a lesson, which is ank's check in the phase; a learner who is a person;
a weaker model; a request that is held.
