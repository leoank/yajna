# ADR-0061: `yajna review merge` refuses what the branch changed after its approval

Status: accepted (ank, 2026-12-22)
Date: 2026-12-22
Decided by ank on 2026-12-22 (REV-20261222-ke81x6, T1)
Builds on: ADR-0030 (reviews in the notebook)

## Context
An approved review stays `approved` when commits land on its branch, and `review merge` looked at the status alone, so what
nobody had approved was merged with the rest. `review update` warned, to whoever ran it. Since 0.67 an approval
names its commit: `ada approved at 1a2b3c4`.

## Decision
1. `review merge` refuses when a file changed on the branch after that commit, names the first one, and says to `yajna review
   update` and approve what came since. `--force` merges, and the page says why it had to.
2. Three things are not a change: the review's own page, a page the approval signed and nothing else touched, and what came
   from the branch it goes into.
3. An approval from before 0.67 names no commit. The merge goes on, with a note that what came after is not known.

## Alternatives considered
- **Warn only.** A warning at the last step is read after the merge.
- **Set the review back to `open` when a commit lands.** Nothing runs when a commit lands, and the approval of what was read
  is still true.

## Consequences
A log line committed on the branch after the approval asks for another approval, which is one command. An agent
commits its notes before it asks for the review.
