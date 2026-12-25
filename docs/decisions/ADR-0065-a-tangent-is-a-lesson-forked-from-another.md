# ADR-0065: A tangent is a lesson forked from another

Status: proposed
Date: 2026-12-25
Source: ank, after their first lesson
Rests on: EXP-20261225-rnewsb (what a fork of a teacher knows and may do)
Builds on: ADR-0062 (a lesson is a page and a file of blocks), ADR-0063 (who starts a teacher)

## Context
In a lesson something makes the learner wonder about a thing beside its way. ADR-0062 has the *side question*: the lesson's own teacher
answers it under the block it is about, once. That interrupts the lesson for both: the answer stands in the middle of what is taught, a
second question is another side question, and the teacher's next step has the detour in it. ank asked for tangents that leave the main
thread alone, that work like the fork of a session, so that their teacher has all of the context, and that join the lesson's graph
when they grew into something, of which the lesson's teacher may be told.

A session forked while it is inside a command knows all that was said before, keeps its permission mode, and the first one does not
notice (EXP-20261225-rnewsb).

## Decision
1. **A tangent is an `LSN` page of its own**, `kind: tangent`, with `parent:` the lesson and `from:` the block it went off from. Its first
   block is the learner's question, a `note` that quotes what it is about. All that serves a lesson serves it: its blocks, its stream,
   the nudge, the resuming.
2. **Its teacher is a fork of the lesson's**, a new call of the driver, `fork`. Where there is nothing to fork (a teacher started by hand,
   a conversation the hub does not hold) it is a new session, and `yajna learn brief` tells it the lesson's goal, plan, claims and what
   it was asked about.
3. **It is a conversation and not a lesson**: the stage `tangent`, a method of its own, and of the teacher's blocks only `say`, `walk`, `ask`,
   `claim` and `done`. Whoever spoke last waits for the other. A tangent has no tangents.
4. **One that grew is put on the plan** with `yajna learn link`, by its teacher, or by the learner in the app: a `tangent` block in the lesson,
   with what the map calls it and what came of it, and a line of the page's *Plan*. The map draws it as a branch of the station it
   went off from.
5. **The lesson's teacher is told with the learner's next answer**, and is not woken for it.
6. **A session teaches a lesson or a tangent of it, never both.** A fork that goes on with the lesson, which its transcript suggests, would
   take the lesson from its teacher: `post` and `wait` are refused to a session that is not the one on the page, and `teach` and `brief` to one that
   teaches the other of the two.
7. **Nobody has to end a tangent.** Its teacher posts `done` when the learner says that they have what they wanted; else it rests where it is, asks for
   nothing in any list, and can be gone on with.
8. **The side question stays**, for a word that needs a sentence. The app asks which of the two is meant.

## Alternatives considered
- **The lesson's teacher answers tangents too, as threads.** One session and no fork; but it answers when it has finished its step, and
  every tangent is in the context the lesson is taught from.
- **A new session for each, told by the brief.** It knows what was posted, and not what the teacher read and tried on the way.
- **Threads inside the lesson's `blocks.jsonl`.** Two sessions would append to one file whose order the CLI holds, and every rule of a
  lesson (one open question, a check after teaching) would need to know of threads.
- **Every tangent on the map.** Most end with their answer; a map of all of them hides the way to the goal.
- **Waking the lesson's teacher at once.** It costs a turn to say something it needs only when it plans the next step.

## Consequences
- A tangent costs a session of its own, on the same account as the lesson's.
- The learner's note that opens a tangent is on a page of its own: a notebook that ignores its lessons in git ignores these too.
- saarthi 0.30 forks at the end of the last finished turn unless it is told a point. A teacher waits inside a long turn, so the driver
  for it names the last thing the teacher did (RUN-20261225-rphfcf), and the fork has the command that ran there as interrupted.
