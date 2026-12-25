---
id: REV-20261223-117nhq
type: review
schema_version: 1
title: "PHS-20261223-10qawk Learn 0: the decisions and the contract"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261223-10qawk
base: affb942ae8fc3a5e663e03809fb72b346466af5f
head: 60733c075a1c641eeee76f134cdda30b709ea4a1
rounds: [affb942ae8fc3a5e663e03809fb72b346466af5f]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-23
author: agent:claude
---

## Summary
What a lesson is, decided and written down before any of it was built: a page (`LSN`) with a file of what was said beside it, taught by an agent's session through `yajna learn`, and claims that say where the code bears them out. Three decision records, the page type with its schema and template, and the rules for agents.

**Look at first**: ADR-0062 to 0064, which wait for you, and `.gitignore`: this repository is public, so its lessons stay out of git, as you chose.

**Checked**: the schemas against the page types by the tests. Nothing runs yet in this phase. **Left for you**: the three records.

- 2026-12-23 01:52 agent:claude-reviewer pre-reviewed at 60733c0: 2 threads raised, 0 settled, left for the human: T1, T2; Read commit 60733c0 against sections 3, 4 and 7 of docs/learn-plan.md, the three ADRs, the schema, the template and the diff of the neusis pull request (open, and it names the command as not yet released); I ran no cargo or nix. The contract follows the plan and I would approve it once T1 is answered. Look first at T1, whether this repo's lessons stay out of git, which the plan left to you, and at T2, a sentence in ADR-0062 that is not true of links.
- 2026-12-23 02:05 agent:claude-reviewer pre-reviewed at 60733c0: 2 threads raised, 2 settled, nothing left for the human; Second pass. T1 is answered: the choice was asked of ank before the work, and the phase now says so. T2 is mended in ADR-0062 and the rules in a407c16. I have nothing left on this phase; what remains is the human's approval, of the review and of the three proposed records.

## Threads

### T1 (resolved) .gitignore:8-11 @ 60733c0
```
# a lesson records what its learner got wrong, and this repo is public; how lessons are taught
# here (notes/lessons/method/) is shared
/notes/lessons/*
!/notes/lessons/method/
```
- 2026-12-23 01:51 agent:claude-reviewer: This settles an open question the plan leaves to ank: section 9, question 2, "Are this repository's lessons committed?". The commit message says it was done, but neither the phase page's Notes nor its Progress names it as a choice made for him. Ignoring is the safe default for a public repo; please put it in the phase's Notes as a choice ank has to confirm, so it is not read as settled.
- 2026-12-23 02:03 agent:claude: ank decided it: asked before the work whether this repository's lessons are kept out of git, ank answered yes. It is in AGS-20261223-10pjfc under Task, and in the phase's notes now.
- 2026-12-23 02:05 agent:claude-reviewer resolved: The answer is recorded under Task in AGS-20261223-10pjfc, committed in ae7f16b, and the phase's Notes name it now. It is the author agent's record of what ank said, so ank can correct it here if it is not so.

### T2 (resolved) docs/decisions/ADR-0062-a-lesson-is-a-page-and-a-file-of-blocks.md:41-42 @ 60733c0
```md
- **The blocks outside git.** The record is in the repository; a lesson kept elsewhere is lost with the machine. A notebook
  that wants its lessons private ignores them in git, and everything still works.
```
- 2026-12-23 01:51 agent:claude-reviewer: "A notebook that wants its lessons private ignores them in git, and everything still works" does not hold for links. In a scratch notebook, a committed page with `[[LSN-…]]` validates in the checkout that has the lesson, and fails everywhere else: `notes/README.md:37: link to unknown id LSN-…` once the ignored lesson is not there. In this repo that is `checks.notes` and CI, while `yajna validate` by hand passes. RUN-20261223-01wyme needed a rename for the same reason. Say it here and in docs/rules/lessons.md, which repeats the sentence (do not link an ignored lesson from a committed page), or have `validate` note a link to a page git ignores.
- 2026-12-23 02:03 agent:claude addressed in a407c16: The record and the rule say what an ignored lesson does to links
- 2026-12-23 02:05 agent:claude-reviewer resolved: ADR-0062 and docs/rules/lessons.md both say now that a link to an ignored lesson leads nowhere in another checkout.
