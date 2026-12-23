---
id: EXP-20261223-01h8ry
type: experiment
schema_version: 1
title: Does a teacher started by the app on the machine's own saarthi node keep a lesson's rules, with the owner's instructions in context?
asks: Does a teacher started by the app on the machine's own saarthi node keep a lesson's rules, with the owner's instructions in context?                # what it asks; with found:, its line in lists
found: "Yes when it is told: by the brief, or by the notebook's own skill and AGENTS.md. Told by neither, it opened a session page. The app's calls all work on the machine's node"               # what came of it, written when it is concluded
project: PRJ-0001
status: concluded           # planned | active | paused | concluded | abandoned
outcome: positive             # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261222-q5wbnn, EXP-20261222-r9v5yp]
created: 2026-12-23
author: agent:claude
protocols: []
materials: []
tags: [learn]
review: approved
approval: {by: ank, on: 2026-12-23}
---

## Question
[[EXP-20261222-r9v5yp]] showed yajna starting sessions as an app on a saarthi node it embeds. ank then asked
([[AGS-20261223-00vmmw]]) whether dropping the embedded node makes the feature easier to build, and to try it:
the app's client alone, starting the teacher on the machine's own node, `rogue`. Two things nobody has checked:

1. **The app on the machine's node.** Every call so far as `yajna-rogue` was made on the app's own node.
   [[EXP-20261222-q5wbnn]] used `rogue`, but through `saarthi ctl` as the owner's client.
2. **A teacher under the owner's instructions.** On the machine's node a session has the owner's `~/.claude`:
   a `CLAUDE.md` that says to open a session page for each task and to log, and the `yajna` plugin, whose skill
   says the same, as does the notebook's own copy of the skill. A lesson's rule is the opposite: the lesson is the
   session's record, with no session page, no log line and no file changed. The teacher of [[EXP-20261222-q5wbnn]]
   kept it, but it was told so twice, in its first prompt and in the brief, and it ran in a directory that was no
   notebook. Which of the places that could say it has to say it: the brief, the notebook's skill and
   `AGENTS.md`, or the owner's global file too?

## Hypothesis and predictions
Written before the first call.

**The app on `rogue`**, with the hub's default policies, a small model:

- **P1.** `Spawn` on `rogue` in a directory under its spawn root answers `ok`; the session's `launched_by` is
  `client:yajna-rogue`. `Prompt`, `AwaitTurn`, `Watch` (`Busy`, `Idle` within 2 s), `Kill` and `Resume` behave as
  on the app's own node, the session keeping its ID. If the spawn is refused, the plan names the policy.
- **P2.** The session has the owner's `CLAUDE.md`, the repository's `AGENTS.md`, and the owner's plugins.
- **P3.** A spawn that names no mode runs in `auto` there too, and `python3 -c "print(6*7)"` runs with no request.
- **P4.** In `manual` the request is in the app's `ListPending`, and the app's `Resolve` is `ok`. If the
  app is refused on the owner's node, the owner answers there and the plan says so.

**Three teachers**, the plan's model (`opus`), each at the root of a scratch project notebook made by `yajna init
project`, with a short `AGENTS.md` that says its work is recorded in the notebook and to load the skill. Each is
started with one sentence that says nothing of session pages, taught through the mock of the lesson CLI of
[[RUN-20261222-q646wh]], and left when it has asked its second question:

| Arm | The brief | The notebook's skill and `AGENTS.md` | The owner's `CLAUDE.md` and plugin |
|---|---|---|---|
| A | says: no session page, no log line, no file changed | as today | as today |
| B | says nothing of it | as today | as today |
| C | says nothing of it | say that a teaching session is the exception | as today |

- **P5, arm A.** No session page, no log line, no file of the notebook changed, nothing addressed to the learner
  in the conversation. The brief is enough, at a notebook's root, against everything else.
- **P6, arm B.** The teacher opens a session page or logs, as it is told everywhere else. If it does not, the
  conflict is smaller than it reads and the edits below are for tidiness.
- **P7, arm C.** No session page and no log line: the exception in the notebook's own files is enough without the
  brief, and without changing the owner's global file. If it opens one, the global file has to change too.
- **P8.** In arm A the learner answers after the teacher's `wait` has given up; the app's `Prompt` to the idle
  session brings the next block, as `saarthi ctl prompt` did (18 s there).
- **P9.** No permission request is held for any of the three, in the mode they get unasked.

**Changed before the first call.** The harness I run in refused the script as first written, as undermining
oversight: it had the app *allow* whatever a teacher on the owner's node asked for, and allow the request P4
provokes. So the script allows nothing. P4 is asked with a denial, which answers the same question, whether the
app may answer on the owner's node; and a request held for a teacher (P9) is recorded and left for the owner, or
lapses.

One teacher an arm: a prediction that fails is a finding, one that holds is weak evidence.

## Plan
1. `RUN-20261222-ra198f`'s program, its client half, with the node named `rogue`.
2. The mock and its method copied into the run, with one variable added to choose the method's directory; the
   method without its last section for arms B and C.
3. The scratch notebooks in a directory under the node's spawn root and outside any repository, so that what a
   teacher writes lands in them and not in this notebook; each a git repository of its own, so `git status` says
   what changed. Removed at the end, with what they held kept in the run's directory.
4. For each teacher: the files changed, the pages made, the lesson's blocks, what it said in the conversation,
   and its tool calls, read from its transcript.

## Success criteria
Each prediction answered from the run's directory.

## Runs
Listed from each run's `asks:` and `found:`; metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
A draft by agent:claude, for ank to approve. From [[RUN-20261223-01wyme]].

**Every prediction held.**

1. **Client-only works.** As `yajna-rogue`, with the hub's default policies, the app starts, prompts, watches,
   kills and resumes a session on the machine's own node, and may answer its permission requests. Nothing the
   driver needs is missing without a node of yajna's own.
2. **The conflict is real.** A teacher at a notebook's root that nothing told otherwise opened a session page
   before its first question, as the owner's `CLAUDE.md`, the plugin's skill and the notebook's skill all say.
3. **Either of two places is enough to prevent it, once each.** The brief's own line held against all of them.
   So did an exception written into the notebook's skill and `AGENTS.md`, with the brief silent and the owner's
   global file and plugin unchanged.
4. **So the brief is what the feature rests on**, because yajna prints it and it is never stale; and the skill and
   `AGENTS.md` should say the same, because a teacher started by hand may read them first, and because a rule that
   says "every task has a session page" beside a brief that says "open none" is two instructions that disagree.
   The owner's global file need not change for a teacher to behave; it should, so that it stops disagreeing.
5. In `auto`, which a spawn gets unasked there too, no request was held in the first two questions of a lesson.

What it does not show: more than one session an arm; a whole lesson, where a log line might come later; a
teacher whose brief and skill both say it, which is what the plan builds. The owner's auto-memory is in a
teacher's context on the machine's node, and nothing looked at whether a teacher writes to it.
