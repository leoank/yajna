# ADR-0064: What a lesson established is lines of its page, anchored to the code

Status: proposed
Date: 2026-12-23
Source: `docs/learn-plan.md`, its decision D5
Rests on: EXP-20261222-q5wbnn (a teacher records a claim when a check shows its step held)
Builds on: ADR-0062 (a lesson), ADR-0030 (a thread quotes the lines it is anchored to), ADR-0052 (the index is a cache)

## Context
What a person was taught should outlast the lesson: the next one starts from it, and when the code under it changes they
should hear of it. A lesson's blocks hold everything that was said, which is too much to read back and nothing a person can
correct.

## Decision
1. **A claim is one statement, true without the lesson around it**, a line under *Claims* on the lesson's page: `- C1 <statement>`,
   with lines under it for what it rests on, where the repository says it (`at:`), the block that taught it and who recorded
   it. Its name elsewhere is `LSN-…#C1`.
2. **Each anchor quotes what it points at**, as a review's thread does. The quote is in the `claim` block; the page has the
   path, the lines and the commit they were read at.
3. **A person may edit the lines.** `yajna validate` holds their form, that no number is used twice, and that each reference
   resolves. A number is never used again, even when its line was deleted.
4. **Someone else's claim is added to, not changed**: `- C1 also`, with lines of its own.
5. **The map is the index's**: claims, what joins them and what has gone stale are read from the pages, and rebuilt from them.

## Alternatives considered
- **A graph file of its own.** A second record that can disagree with the lessons.
- **Claims only in the blocks.** Nothing a person can read or correct in an editor.
- **A rating of the learner beside each claim.** What was asked and answered is shown, with dates; no score is kept.

## Consequences
Phase 1 of the plan writes the lines and validates them. The map, staleness and the extractor are phase 5; until then the
claims are on the pages and nowhere else.
