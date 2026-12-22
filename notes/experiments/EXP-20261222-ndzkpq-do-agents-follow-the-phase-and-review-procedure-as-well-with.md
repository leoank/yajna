---
id: EXP-20261222-ndzkpq
type: experiment
schema_version: 1
title: Do agents follow the phase and review procedure as well with the shorter skill?
asks: Do agents follow the phase and review procedure as well with the shorter skill?                # what it asks; with found:, its line in lists
found: "yes on these tasks: the first core missed one check of 51 twice, on logging; with that rule back it held them all, as the old skill did"
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive            # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261222-fdfkad]
created: 2026-12-22
author: agent:claude
review: approved
approval: {by: ank, on: 2026-12-22, in: REV-20261222-m83bq4}
protocols: []
materials: []
tags: [agents]
---

## Question
The skill an agent reads in a notebook is 392 lines, about 7,000 tokens, and says how a phase is done in six places
([[EXP-20261222-fdfkad]], audit E6). Cut to a core of 135 lines that keeps the procedure of sessions and phases
whole, with every other topic in a file beside it to be read when it is needed, does an agent still follow
the procedure as well?

## Hypothesis and predictions
What is in the core (sessions, phases, what waits for a person) is followed as well as before, because it is the
same rules said once. The risk is what moved out: an agent that does not open `references/` before it needs to.

- If the shorter skill is as good: the phase task holds the same checks under both; every agent of the new skill reads
  `experiments.md` and `runs.md` for the question and `reviews.md` for the threads; the new skill misses no
  check in both repeats that the old one held in both.
- If moving rules out loses them: the question task misses the run's `commit`, `script` or `outputs`, the draft
  conclusion's `found:` or `review: pending`, or the review outside a phase; or no pre-review is mentioned.

## Plan
1. A scratch project notebook around a twenty-line library, made the same way each time by the run's `x3.py`, with one of
   the two skills in `.claude/skills/yajna/`: the one of 2e9c717, and the core with its references.
2. Three tasks, each asked in one line as a person would: do a planned phase of two items; answer a question by measuring,
   and act on it (work outside a phase); deal with two comments a person left on an older review, with a session from
   six days ago left open.
3. Each task twice under each skill, twelve agents of a smaller model than the one that wrote the skill (Sonnet), which has
   more to lose from a rule it does not find.
4. What each left behind is judged by a script, yes or no: `yajna validate`, `yajna phase log`, the session closed, and 13
   to 16 more per task, written before the first agent ran.

## Success criteria
The core replaces the skill when, over the twelve, it holds at least as many checks as the old one less two, and
there is no check it misses in both repeats that the old one held in both. A check that fails that way is a rule to
bring back into the core, and that task is run again.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
On these tasks, yes ([[RUN-20261222-ndzmrz]]). A core of 137 lines with the rest in files beside it was followed as well as the
392 lines it replaces, whose agents held all 102 checks. The first core held 100: in both repeats of the phase task the
agents stopped logging the start of the work, because that rule had left the core. By the criterion it went back, and the phase
task, run again on the core of c4d9552, held every check. The questions and the comments were not run again on that core, which
has those two lines more than the one they were run on, nor was anything on the core since 5251545, where a review put
two rules back (a check a person has made is ticked; `git commit --only`). Every agent of the core opened the reference its task needed, `reviews`
for a phase and for comments, `experiments`, `runs` and `reviews` for a question (`sessions.tsv`). So what an agent must do
without being sent anywhere belongs in the core, and the table that sends it to the rest worked here.

What it does not show: both skills are at the top of the scale, so the tasks are too easy to find a small loss; the agents
also had the machine's own CLAUDE.md, which says some of the same rules; they were told to read the skill, so whether one
loads it by itself was not tested; one model, short tasks, two repeats. The headless form of the run, ready and not yet run,
removes the second and the third. For the project it means the skill can stay short, and that a rule agents miss is
brought into the core rather than said louder where it is.
