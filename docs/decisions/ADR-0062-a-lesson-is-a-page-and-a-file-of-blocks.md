# ADR-0062: A lesson is a page and a file of blocks, taught by an agent session through `yajna learn`

Status: proposed
Date: 2026-12-23
Source: `docs/learn-plan.md`, its decisions D1, D2, D3, D6, D7, D8 and D10
Rests on: EXP-20261222-q5wbnn (a lesson taught through a mock of the commands), EXP-20261223-01h8ry (what keeps a
teacher to a lesson's rules)
Builds on: ADR-0036 (the service appends and never rewrites a page), ADR-0042 (what an agent writes is told from what a
person wrote)

## Context
Agents write a codebase faster than its owner can read it. Reviews, phases and approvals keep the owner in charge of what
is done; nothing helps them understand it. ank learns with learnharness and wants its way of teaching here: an agent that
finds out what the learner holds, plans from there to what they asked, and teaches one checked step at a time, in the app.

ank decided that the teacher is an agent session that follows a skill and reaches the learner through the CLI, and that
lessons are pages of the notebook being learned.

## Decision
1. **A lesson is an `LSN` page and `blocks.jsonl` in a directory of its ID beside it.** The page holds what is true now:
   the goal, the assessment, the plan, the claims. The file holds what was said, one JSON object a line, appended and never
   rewritten. The lesson's stage is read from the blocks; the page's `status` is coarse.
2. **The method is text the CLI prints.** `yajna learn brief` composes it from fragments for the lesson's present stage, with
   where the lesson stands. A notebook overrides a fragment with a file of the same name in `notes/lessons/method/`. Nothing a
   teacher needs lives only in its context, so a session that was compacted, resumed or replaced goes on from the files.
3. **The CLI refuses what breaks a lesson's order**: a check that no teaching came before, a second open question, a walk over
   lines that are not there. Each refusal is one line that says what to do.
4. **An agent never writes the learner's side**, as it never approves. The learner's commands refuse an agent's handle and a
   harness's session; the teacher's commands sign as an agent or refuse.
5. **The learner's side only appends blocks**, which keeps ADR-0036. *Abandon* is the one write of the app's to a lesson's
   page: it sets `status`, with the version the page was read at, as an approval does.
6. **A teaching session opens no session page and writes no log line.** The lesson is its record, with the session's ID on
   it. The brief says so, because yajna prints it and it cannot be stale; the skill and `AGENTS.md` stop saying the opposite;
   and `yajna new agent` and `yajna log` refuse a session that is only an open lesson's teacher. One that was already doing a
   task has its page and is not refused.
7. **Learning gates nothing.** A lesson about a review does not stand between a person and *Approve*.

## Alternatives considered
- **Blocks as markdown sections of the page.** A block's text is itself markdown with headings and fences, so its edges need
  escaping, and each new kind of block needs a new way to write it down.
- **The blocks outside git.** The record is in the repository; a lesson kept elsewhere is lost with the machine. A notebook
  that wants its lessons private ignores them in git; a committed page that links one then validates only where the lesson is.
- **The method inside the skill.** One text for every stage, read once and lost at the first compaction, and no place for a
  notebook's own.
- **Order by instruction alone.** It held in the lesson that was measured, with the strongest model and a short lesson: 38
  blocks, none refused. The refusals are kept as a guard for a weaker model and a long lesson, and as what a test can hold.
- **An `AGS` page for each lesson.** The same facts twice.
- **Saying a teacher's rules in the brief alone.** It was enough in the one session that tried it. A skill that says every
  task has a session page beside a brief that says to open none is two instructions that disagree, and a teacher started by
  hand may read the skill first.

## Consequences
- `lesson` is a page type: a row of the registry, a schema and a template. `blocks.jsonl` has a schema for each kind of block
  and a table that says who may post it.
- A reader that does not know a kind of block, or meets a newer version of one, keeps the line and shows its text. A new
  kind is a row, a schema and a renderer.
- A lesson holds what its learner got wrong. Whether a notebook commits its lessons is its owner's to say; yajna commits none.
