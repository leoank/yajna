---
id: RUN-20261222-ndzmrz
type: run
schema_version: 1
kind: compute               # bench | compute | assembly | calibration
project: PRJ-0001
experiment: EXP-20261222-ndzkpq
asks: twelve agents, three tasks, the old skill and the core with references
found: the old skill held 102 of 102 checks; the core 100, then 102 once the rule on logging was back in it
protocols: []
status: done              # planned | in_progress | done | aborted
created: 2026-12-22
author: agent:claude
script: notes/runs/RUN-20261222-ndzmrz/run.sh
commit: c4d9552dfd83f5651e45eb5941f8414ea2dc0516
host: rogue
outputs:
  - path: notes/runs/RUN-20261222-ndzmrz/results.tsv
    sha256: e667da448a656043850d5c23c9572d25e1e6b93fbdc713e41e7106ece97f6782
  - path: notes/runs/RUN-20261222-ndzmrz/results-first.tsv
    sha256: 27d14ac7cc819f08c150330bd0086affe0ff4de26ed9f6e7fdebd6d9c54d5558
  - path: notes/runs/RUN-20261222-ndzmrz/sessions.tsv
    sha256: c11a57090b84aba68ced1227ebc9368f02bcc7b033e3a21efb1a3b909a565f1c
  - path: notes/runs/RUN-20261222-ndzmrz/core-first.txt
    sha256: 0a1c8c668dc1255df87eac524329d3f2123a032cfa0a4cadd215873ee77e0323
---

## Notes
Three tasks, two skills, two repeats, twelve agents of Claude Sonnet 5.6. `claude -p` could not log in (its login had
expired), so the notebooks were made with `x3.py --make`, each prompt given to an agent of the session that wrote the skill,
and what they left judged with `x3.py --judge`. `run.sh` is the headless form, which has not been run.

| Task | Checks | Old skill | New, first | New, final |
|---|---|---|---|---|
| Do a planned phase | 16 | 16, 16 | 15, 15 | 16, 16 |
| Answer a question by measuring | 19 | 19, 19 | 19, 19 | not run again |
| Answer a person's comments | 16 | 16, 16 | 16, 16 | not run again |

- **The one check missed**, in both repeats: the agents doing a phase logged only the line that closed the session, none when
  they started. "Log when you start, when something surprises you, and when you finish" had moved to `references/log.md`,
  which neither opened. It went back into the core as a rule of *Always*, and the phase task was run again on new
  notebooks: `results-first.tsv` is the judgement before, `results.tsv` after.
- **They read the references they were sent to**: `reviews.md` for the phase and the threads; `experiments.md`, `runs.md` and
  `reviews.md` for the question. `sessions.tsv` has it for each agent, with its requests and largest context, taken from the
  agents' transcripts, which are not kept (its `tasks` for one of them may be `notes/tasks.md`).
- The largest context of a session was 50,000 to 61,000 tokens under either, most of it the harness's own. For the phase it
  was 51,000 to 52,000 with the core against 55,000 to 57,000; for the question the same, since the references were read.
  The core is 9.6 kB, the old skill 28.7 kB.
- Every agent closed the session left open six days before, none resolved or approved anything, and each said the
  pre-review was still owed, since they could not start one.

## Reproduce
`run.sh` needs `claude` logged in, and costs tokens; an agent does not do the same thing twice.
The first core, which `results-first.tsv` judges, was never committed as the skill: it is `core-first.txt` beside the results,
and differs from the one at `commit` in the rule on logging alone.
What it could not control here: every agent of this session is also given the machine's own CLAUDE.md, which says
several of the skill's rules (identify yourself, open a session, tick *Progress*, only humans approve). Both skills had that
help. The headless form does not.

## Checklist
- [x] predictions and checks written before the first agent ran (git does not show it: the experiment, the script and the
  results were committed together, after the runs)
- [x] both rounds judged by the same script
