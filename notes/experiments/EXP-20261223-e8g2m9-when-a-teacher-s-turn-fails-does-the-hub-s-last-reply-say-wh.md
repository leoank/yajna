---
id: EXP-20261223-e8g2m9
type: experiment
schema_version: 1
title: When a teacher's turn fails, does the hub's last_reply say why, and is it there when the session is said to be idle?
asks: When a teacher's turn fails, does the hub's last_reply say why, and is it there when the session is said to be idle?                # what it asks; with found:, its line in lists
found: "The error is there within 250 ms, but never in the update that says idle; the transcript marks it as an error, so yajna reads that"               # what came of it, written when it is concluded
project: PRJ-0001
status: concluded           # planned | active | paused | concluded | abandoned
outcome: positive             # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261223-21xxc2]
created: 2026-12-23
author: agent:claude
protocols: []
materials: []
tags: [learn]
review: pending
---

## Question
When a teacher's account met its limit, the lesson said *The teacher stopped* and not why ([[EXP-20261223-21xxc2]]). ank wants it to
say why. saarthi's hub sends `last_reply`, the opening of Claude's latest reply, with every session it lists or reports, and
Claude Code writes a failed turn's error as a reply. So yajna could show that, with no more asked of the hub. Two things
nobody has seen: whether the error is what `last_reply` holds, and whether it is there in the update that says *idle*. The node
says *idle* from the session's stream and reads the reply from its transcript file, and the hub sends nothing again when a
transcript line comes later, by its source.

## Hypothesis and predictions
Written before the first run.

- **P1.** The two sessions that met the limit on 2026-12-23 at 02:31 have `You've hit your 5-hour limit · resets 5am` as `last_reply`.
- **P2.** A turn on a model that does not exist fails, and its error is the `last_reply` within 2 s of *idle*.
- **P3, the race.** In the update that says *idle*, `last_reply` is still the reply before it, or empty, at least once in the runs; asked
  again 2 s later it never is.
- **P4.** The transcript's line of a failed turn carries `isApiErrorMessage`, and one of a turn that ended well does not: so a
  teacher's own last words can be told from an error, by reading the stream of one session.

P3 decides how it is read: with the watch alone, or by asking once more after *idle*. P4 decides what the line may say.

## Plan
1. As yajna's own client, watch its sessions; start two on a small model with a word to repeat, and three on a model that does not
   exist. Then set the model of the first two to the one that does not exist and prompt them again, so that a stale reply shows.
2. For each turn: every update with its time, status and `last_reply`, and what `ListSessions` says 0, 0.25, 0.5, 1, 2 and 5 s after *idle*.
3. The last assistant line of each transcript, and of the two sessions that met the limit: its flags, not its contents.
4. End the sessions the run started.

## Success criteria
P1 and P2 hold, and P3 and P4 are answered either way.

## Runs
Listed from each run's `asks:` and `found:`; metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
A draft by agent:claude, for ank to approve. From [[RUN-20261223-e8g4f4]].

**The hub has the error, and not yet when it says *idle*.**

1. P1 and P2 held. Both sessions that met the limit have `You've hit your 5-hour limit · resets 5am (Europe/London)`, and three on a
   model that does not exist have that error, 250 ms after *idle* in all three.
2. **P3 held, and more often than I had thought: in seven turns of seven the update that says *idle* had the reply before it, or
   none**, and no update came after. So the watch alone would show the wrong words every time.
3. **P4 held**: the five lines of failed turns carry `isApiErrorMessage`, and the four of turns that ended well do not.

So yajna reads the transcript's last lines once, a second after a teacher stops, and shows what the harness marks as an error. It
does not show a teacher's own last words: they may be the answer the learner is not to see.

What it does not show: a session whose model was switched to one that does not exist answered all the same, so no turn failed after
one that ended well. That a stale reply is shown there rests on the turns that ended well. A limit met again after this change has
not been seen; the error of the missing model has, in a lesson.
