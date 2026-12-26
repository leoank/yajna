---
id: EXP-20261225-rpfj9c
type: experiment
schema_version: 1
title: Does a teacher stay a lesson's teacher on a hub of saarthi 0.30?
asks: Does yajna's driver, moved to the client of saarthi 0.30, keep a lesson's teacher, also over the evening of the switch?                # what it asks; with found:, its line in lists
found: "Yes: by either ID, over a kill and a hub that was away, and over the switch from 0.29 in the same session; yajna 0.74.1 on 0.30 starts a teacher and never wakes it"               # what came of it, written when it is concluded
project: PRJ-0001
status: concluded           # planned | active | paused | concluded | abandoned
outcome: positive             # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-12-25
author: agent:claude-saarthi-030
protocols: []
materials: []
review: pending
tags: []
---

## Question
In saarthi 0.30 a session has an ID of the hub's beside the harness's own, and a lesson names its teacher by the harness's.
Does the driver on the new client start, wake, resume and hear its teacher whichever of the two the page has? Does a lesson
that was open on a hub of 0.29 go on when the hub and the node are changed to 0.30 under it? And what does the driver of
yajna 0.74 do there, which the handoff says connects and then loses its teachers?

## Hypothesis and predictions
1. **A new lesson**: the page has the harness's ID right after the start, before the teacher attached. It is nudged after an
   answer, allowed a tool, resumed after a kill, and says the API's words when a turn fails on them.
2. **A page with the hub's ID** (a start whose harness was not heard of in time) goes on, and gets the harness's at the
   teacher's next command.
3. **The switch**: the lesson begun with yajna 0.74.1 on 0.29.4 is nudged by the new yajna on 0.30, in the same session. The
   handoff says so and that nobody tried it. If it fails, open lessons need a new teacher that evening, *Start one*.
4. **yajna 0.74.1 on 0.30** starts a teacher and does not wake it after the first answer.
5. **The new yajna on a hub of 0.29.4** says that the two are too far apart in age.

## Plan
One script, `RUN-20261225-rphfcf/run.sh`: real hubs and nodes of both versions on loopback, with a state directory, a Claude
directory, sockets, a hook port and a home of their own, and a stand-in for claude that teaches by the real `yajna learn`
without a model. What it cannot say anything about is the real claude, which is the script of RUN-20261223-21xy9x after the
switch.

## Success criteria
Predictions 1, 2, 3 and 5 hold: then the port is ready for the evening. 4 only confirms why it is needed.

## Runs
Listed from each run's `asks:` and `found:`; metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
All five predictions held ([[RUN-20261225-rphfcf]]), and again on the tag v0.30.0 ([[RUN-20261226-5ker7s]]).

- **A new lesson** had the harness's ID on its page before the teacher attached. It was nudged, allowed a tool by a click,
  resumed after a kill, said the API's words when a turn failed on them, and heard its hub again after a restart, all in
  one session.
- **A page with the hub's ID** has its teacher too, and had the harness's again after the teacher's next command.
- **The switch**: the lesson begun with yajna 0.74.1 on 0.29.4 went on in the same session, resumed by the new yajna on 0.30. It rests
  on the hub's record being moved (`saarthi-hub migrate-v1`); a hub begun empty does not know the teacher.
- **yajna 0.74.1 on 0.30** started a teacher, showed it as *writing* after its turn was over, and left an answer unread. The new
  yajna then woke that same teacher.
- **The new yajna on 0.29.4** says that the two are too far apart in age, in the lesson and in `learn doctor`. Its watch gave up then,
  so a `yajna serve` that ran before its hub was changed had to be started again; since the pre-review it begins anew by itself.

**Added afterwards, without a prediction: a tangent.** When the driver got `fork`, a scene was added to the script and changed until it
ran. A tangent asked while its teacher waited inside a turn was taught by a fork that had the word said in that turn, and the
command it waits in as ended; the teacher went on waiting, took its answer and went on in the same turn. With the point taken out
of the driver, tried once, the fork knew nothing of that turn. What was said less than about a second before the fork may
be missing: the first try, 0.4 s after, lacked it.

**Added after the pre-review, without a prediction** ([[RUN-20261226-5rvbqf]]): a teacher that saarthi could resume only as another session was refused its
lesson, and a `yajna serve` that ran while its hub was upgraded never heard the new one. Both are mended and are scenes of the script.

**Not shown**: the real claude on 0.30, a teacher over a whole lesson, and Windows.
