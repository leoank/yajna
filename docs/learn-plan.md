# Learn plan: lessons on a codebase, taught by an agent session, in the app

Status: proposal
As of: 0.70.0

Written 2026-12-22 and 23 by agent:claude in answer to ank's brief, `docs/learn-harness.md` · sessions
`AGS-20261222-pxjbfy`, `AGS-20261222-r8r7ez` and `AGS-20261223-00vmmw`, review `REV-20261222-q5w87f` · measured
parts `EXP-20261222-q5wbnn` (a lesson taught), `EXP-20261222-r9v5yp` (yajna as an app of saarthi's hub, on a node
it embeds) and `EXP-20261223-01h8ry` (the same app on the machine's own node, and what keeps a teacher to a
lesson's rules) · **phases 0 to 3 are built**,
in yajna 0.71.0 to 0.74.0 (`PHS-20261223-10qawk`, `-10qsd1`, `-10r81m`, `-10rpek`, whose notes say where they depart from this
document), and phases 4 to 7 are not. After ank's first lesson `PHS-20261225-rn5am7`
(0.75.0) laid the lesson screen out anew and added **tangents** (ADR-0065): where 4.5 speaks of a dock, of a side question alone and of a
box for what was thought while reading, `docs/files-viewer.md` 6.5 has what there is now. An agent with a fresh context read its first version
against the code, and what it found is corrected here. The teacher's driver was written three times: with
`saarthi ctl`; then, when ank asked that yajna use saarthi's API as an app, on a saarthi node inside yajna; then,
when ank dropped that node, with saarthi's client alone on the machine's own node. This document describes the
last.

For the agent that implements it: this document says what to build, in what order, and how to know each step is
done. Section 3 has the decisions, those ank made and those proposed here; section 4 is the design; section 5 is
what was measured and what it changed; read section 6 before you touch anything; section 7 is the phases.

Contents: [1](#1-what-is-asked-and-the-answer) what is asked, and the answer ·
[2](#2-what-is-taken-from-learnharness) what is taken from learnharness · [3](#3-decisions) decisions ·
[4](#4-the-design) the design · [5](#5-what-was-measured) what was measured ·
[6](#6-rules-for-the-implementing-agent) rules for the implementing agent · [7](#7-the-phases) the phases ·
[8](#8-what-is-left-out-and-why) what is left out · [9](#9-open-questions) open questions.

---

## 1. What is asked, and the answer

Agents write this codebase faster than its owner can read it. Reviews, phases and approvals let the owner stay in
charge of what is *done*; nothing yet helps them *understand* it, and an approval given without understanding is
the bandwidth problem the project exists for. ank learns with learnharness and wants its way of teaching here: an
agent that first finds out what you know, plans from there to what you asked for, and teaches one checked step at
a time; in the app, on a phone as well; able to grow.

The answer in one paragraph: **a lesson is a page of the notebook and, beside it, an appended file of blocks. An
agent session writes the blocks with `yajna learn`; the app shows them and writes the learner's answers; yajna
starts the session and wakes it through saarthi's hub, as an app with a token of its own. What was established is lines of the page, anchored to the code, so the notebook
knows what its owner has been taught and when the code under it changed.**

```mermaid
flowchart LR
  LEARNER[The learner, in the app] -- "answers, questions" --> SERVE[yajna serve]
  SERVE -- "blocks, live" --> LEARNER
  SERVE --> FILES[("LSN page: goal, plan, claims<br/>blocks.jsonl: what was said")]
  CLI["yajna learn: brief, post, wait"] --> FILES
  TEACHER[A teacher: an agent session] --> CLI
  TEACHER -- reads --> REPO[(code, decisions, experiments, git)]
  SERVE -- "spawn, prompt, resume, watch" --> HUB["saarthi's hub"]
  HUB --> NODE["the machine's saarthi node"] --> TEACHER
  FILES --> INDEX[(index: claims, anchors)] --> MAP[The map: taught, stale, not yet]
```

What each part knows:

| Part | Knows | Does not know |
|---|---|---|
| The lesson's files | Everything said and answered, the plan, what was established | Who is running |
| `yajna learn` | A lesson's stages, what may be posted when, the method for each stage | Models; how a session is started or woken, which is the driver's |
| The teacher session | The codebase, by reading it; the method, by `yajna learn brief` | The app; it never talks to the learner but through the CLI |
| The app | How to show a block and take an answer | The method |
| The teacher driver | saarthi's hub: how to start a session on this machine's node, prompt or resume it, and hear whether it works | Lessons' content |

yajna still runs no agent. It asks saarthi's hub for a session, as it asks `git` for a diff; saarthi's node on
the machine runs it, where its owner watches it like any other.

## 2. What is taken from learnharness

learnharness (github.com/amosblomqvist/learnharness, AGPL-3.0) is a desktop app whose own server runs the model
loop. Its teaching is what ank values, and it is a method more than a program:

- **Two states.** What the learner holds (takes as plainly true) and the goal. A lesson moves one to the other,
  and is over when the goal *follows* for the learner, not when material was covered.
- **Measure, then plan, then teach.** A probe brackets the learner's edge by something like binary search, reading
  their reasoning more than their ticks. The plan is the smallest dependency tree from the edge to the goal, shown
  as a map that moves when teaching shows it wrong.
- **One reasoning step at a time**, each a predict (before), the step, and a check (after), so a step that did not
  land is found at once and repaired before anything rests on it.
- **Two ways to place a fact**: a foundation the learner can take at face value, with no caveat; or a step they
  could have discovered, because the problem it answers was put first.
- **Thinking out loud.** Every answer carries the learner's reasoning and confidence, and that is the teacher's
  main evidence.
- **Questions that are instruments**: the answer committed before it is asked, wrong options that are each a real
  wrong model, checks that apply an idea and do not read it back.
- **The system carries the logistics**: what to learn, order, sources, whether it is true.
- **Practice is another thing**: making held knowledge come to mind when it is not named, with a hint ladder that
  gives away the least that unblocks.
- **A map that carries over**: propositions and the chains that connect them, with where they came from; a record
  of what was covered, never a rating of the person.
- **A dry voice**: no praise, wrong is called wrong.

What a codebase with a notebook adds, which learnharness cannot have:

- **Ground truth on disk.** The teacher reads the code and the decision before it says anything, and the lesson
  shows the real lines, not a description of them.
- **The route is already written.** A decision record's context is the problem, its alternatives are what one
  would try first, the experiment it rests on is the evidence: "how could I have discovered this" has an answer in
  the repository.
- **What was taught can go stale**, and yajna can tell: a claim is anchored to lines at a commit, as a review
  thread is.
- **Learning has an occasion**: a review that waits for approval, a phase that closed, a range since the owner
  last looked.

What is left behind: its server, its model providers, its plugin host, its graph canvas, PDF and image tools, and
its text. **None of learnharness's prompts or code is copied**: it is AGPL-3.0 and this repository states no
licence. The method is written anew in our own words (section 4.4), and the guide credits learnharness for the
ideas.

## 3. Decisions

### Made by ank, 2026-12-22 and 23

| | Decision |
|---|---|
| Who teaches | An agent session that follows a skill and reaches the learner through `yajna learn` |
| Who starts it | yajna, through saarthi's API, as an app with a token of its own (`yajna-rogue` on this machine); sessions are kept and resumed there |
| Where it runs | On the machine's own saarthi node. ank first chose a node embedded in yajna, which `EXP-20261222-r9v5yp` showed to work, and dropped it the next day for saarthi's client crate alone: less to build, and yajna goes on running no agent |
| What a teacher is told | The repository's `AGENTS.md`, the global one, the skill and the plugin are changed where a teaching session's rules need it (4.4) |
| Naming saarthi | The published text may name saarthi (phase 3) |
| Where lessons live | In the notebook being learned, as pages |
| What carries over | Both: the teacher records what it established as it teaches, and a second agent extracts afterwards |
| The first build | The core loop with code walks; lessons from a change; practice; the map. Dictation later |

### Proposed here, each to be a decision record in phase 0

They are `Status: proposed` until ank accepts them; the plan builds on them.

| | Decision | Not chosen, and why |
|---|---|---|
| D1 | **A lesson is an `LSN` page and a file of blocks beside it**, `blocks.jsonl`, appended and never rewritten. The page holds what is true now (goal, assessment, plan, claims); the file what was said | Blocks as markdown sections of the page: a block's text is itself markdown with headings and fences, so its edges need escaping, and every new kind of block needs a new way to write it down. All of it outside git: breaks the rule that the record is in the repo |
| D2 | **The method is text the CLI prints**, `yajna learn brief`, composed from fragments for the lesson's present stage; a notebook overrides a fragment by a file of the same name | The method inside the skill: one text for every stage, read once and lost at the first compaction, and no place for a notebook's own |
| D3 | **The CLI refuses what breaks a lesson's order** (a check with no teaching before it, a second open question, a walk over lines that are not there) | Order by instruction alone. It held in the lesson that was measured (section 5), with the strongest model and a short lesson; a refusal costs a line of code and is what a test can hold |
| D4 | **A teacher is started, nudged and resumed by a driver**, a small interface with two implementations: `none` (the app says what to type in a session) and `saarthi` (yajna as an app of the hub, through `saarthi-client`, on the machine's own node) | A saarthi node inside `yajna serve`: measured to work, and it keeps the owner's `~/.claude` out of a teacher's context, but `yajna serve` would host what runs an agent, a teacher would end with the server, and a machine would need the rule for which server hosts the node. `saarthi ctl`: yajna would act as its owner's client and read a command's last line for a session's ID. saarthi listening to yajna's events: a lesson started in a plain browser would wait for nobody |
| D9 | **A teacher runs in `auto` mode, and yajna answers no permission request by itself.** What the mode holds back is shown in the lesson, and *Allow* and *Deny* there are the owner's click | `manual`, with yajna allowing by rule what a teacher is meant to run: it would also hold every scratch command a teacher tries a claim with (section 5), a rule over shell text is easy to get wrong in both directions, and a program that approves an agent's requests on its owner's machine is what permission is there to prevent |
| D10 | **A teaching session's rules are said where a teacher reads, and held where the CLI can hold them** (4.4): the brief says them all; the skill, `AGENTS.md` and the owner's global file stop saying the opposite; `yajna new agent` and `yajna log` refuse a session that is only a lesson's teacher | The brief alone: it was enough in the one session that tried it (section 5), but a skill that says "every task has a session page" beside it is two instructions that disagree, and a teacher started by hand may read the skill first |
| D5 | **A claim is a line of the lesson's page** with what it rests on and where the repository says it, each anchor quoting what it points at, as a review's thread does. The index makes the map from the lines; a person may correct one in an editor | A graph file of its own: a second record. Claims only in the blocks: nothing a person can read or fix |
| D6 | **A teaching session opens no session page.** The lesson is its record, with the session's ID on it | An `AGS` page for each lesson: the same facts twice |
| D7 | **An agent never writes the learner's side**, as it never approves | — |
| D8 | **Learning gates nothing.** A lesson on a review does not stand between the owner and *Approve* | A required lesson: one more queue that outruns its owner |

## 4. The design

### 4.1 A lesson's files

```text
notes/lessons/
  LSN-20261222-q9x2ab-why-a-phase-is-its-commits.md     the page
  LSN-20261222-q9x2ab/
    blocks.jsonl                                        what was said, one block a line
```

In a lab a lesson with a project lives under the project, where its reviews do. `lesson` is a row of `ENTITIES`
(`LSN`, date IDs, any home).

**The page** is written by the CLI and readable with nothing installed:

```markdown
---
id: LSN-20261222-q9x2ab
type: lesson
schema_version: 1
title: Why a phase is its commits
asks: Why is a phase's work a set of commits and not a range?
found: null               # what is held now, in one line; written when it is done
kind: teach               # teach | practice
status: waiting           # waiting | open | done | abandoned
project: PRJ-0001
about: [EXP-20261214-cqe8pw]   # the pages it is about
sources: [docs/decisions/ADR-0047-a-phase-is-its-commits.md, tools/yajna/src/phase.rs]
claims: []                # the claims it is about, when it was started from the map
range: null               # for a lesson on a change: {base: <sha>, head: <sha>}
learner: ank
teacher: null             # agent:claude, once a session has attached
harness: null
session_id: null          # the harness's session, so the lesson can be sent back to it
host: null
started: null
finished: null
created: 2026-12-22
author: ank
---

## Goal
## Assessment
## Plan
## Claims
## Open
```

*Goal* is the learner's words, then the teacher's concrete form of it. *Assessment* is the probe's result. *Plan*
is the approach and the map, a mermaid `graph TD`, replaced when the plan is. *Claims* is section 4.7. *Open* is
what the teacher flagged as uncertain or left unchecked.

**Who writes what.** The page is written by `start` and by the teacher's commands, as text, under the lesson's
lock. **The learner's side only appends blocks**: the server never rewrites a lesson's page, which keeps
ADR-0036's rule, but for *Abandon*, which sets `status` as an approval sets a page's, with the `version` it was
read at. So `status` is coarse: `waiting` until a session attaches, `open`, then `done` or `abandoned`. The
**stage** (probing, planning, teaching, practising) is not on the page: it is read from the blocks, by one
function everything uses, and so is when the lesson was last active.

A decision record and a design document are files, not pages (`[[ADR-0047]]` is not a link, and `validate` does
not know it), so a lesson names them under `sources`, by path.

**A block** is one JSON object on a line:

```json
{"n": 14, "at": "2026-12-22T21:20:05Z", "by": "agent:claude", "kind": "quiz", "v": 1,
 "role": "check", "node": "claims", "question": "…markdown…", "options": ["…", "…", "…"],
 "answer": 2, "explanation": "…"}
```

`n` counts from 1 and is given under a lock on the file, which the CLI and the server both take; `by` is an
author's handle as everywhere, the owner's on the learner's blocks and an agent's on the teacher's; `kind` names
the block's schema and `v` its version. A reader that does not know a kind, or meets a `v` above its own, keeps
the line and shows its `text` if it has one; `validate` notes it and fails nothing. A `quiz`'s `answer` is the
number of the right option, from 1.

In the table, *By* is the side that may post the kind.

| Kind | By | Holds | Waits for an answer |
|---|---|---|---|
| `say` | teacher | `text`, `node` | |
| `walk` | teacher | `path`, `lines`, `text`, `node`, and, written by the command, `commit` and `quote`: lines of a real file, beside the words | |
| `diffwalk` | teacher | `path`, `lines`, `commit?`, `text`, `node`, and its `quote`: lines of the lesson's change (4.8) | |
| `ask` | teacher | `question`, `options?`: no right answer | yes |
| `quiz` | teacher | `question`, `options`, `answer`, `explanation`, `role`, `node` | yes |
| `recall` | teacher | `question`, `answer`, `role`, `node`: answered in the learner's words | yes |
| `assess` | teacher | `goal`, `text`: the probe's result | |
| `plan` | teacher | `approach`, `map` | until the learner has agreed to one: whether it fits |
| `claim` | teacher, extractor | `id`, and what the page's line holds, with each anchor's `quote` (4.7) | |
| `reply` | teacher | `to`, `text`: the answer to a side question | |
| `problem`, `hint`, `verdict`, `conclude` | teacher | practice (4.9) | `problem`: attempts |
| `done` | teacher | `summary`, `open` | |
| `answer` | learner | `to`, `pick?`, `text?`, `confidence?`, `thinking?`, `reading?`, `dont_know?`, `agree?`, `correct?` | |
| `side` | learner | `on` (a block), `quote?`, `text`: a question about something shown | |
| `note` | learner | `text`: anything else the learner says | |
| `attempt`, `next`, `dismiss` | learner | practice | |
| `abandon` | learner | `text?`: the lesson is given up | |

`role` is `probe`, `predict` or `check`. `reading` is what the learner was thinking while they read the teaching,
apart from their thinking about the question. A `quiz` answer is marked `correct` by the command that takes it;
a `recall` is judged by the teacher against what it committed. The registry of kinds is one table in the CLI: who
may post it, in which stages, whether it waits, its schema in `schema/learn/<kind>.json`.

**A walk quotes what it shows**, as a review's thread does. `post` reads the lines from the working tree, which is
what the teacher read, and writes them into the block as `quote`, with `commit`: `HEAD` when the file is as
committed, `work` when it is not. The app shows the quote, so a lesson reads the same next year, and says when
the file no longer reads so. Nothing depends on a commit still being in the repository.

`yajna validate` checks a lesson as it checks a review: the page against its schema; the blocks numbered 1 to n
and each against its kind; every answer to a block that asked; a graded question with its committed answer; a
learner's block never by an agent, and a teacher's never by the owner; a `done` lesson with `found`; the claims
(4.7).

**Who is who.** The teacher's commands (`teach`, `brief`, `post`, `wait`) sign as `--author`, `$YAJNA_AUTHOR` or
`.yajna/author` when one names an agent, and otherwise as the agent of the harness whose environment they run
in. `agent_harness()` in `new.rs` gives the harness, `claude-code` under Claude Code; the handle is new code,
`agent:claude` for that harness as the notebooks already write it, and `agent:<harness>` for another. A spawned session has no
`YAJNA_AUTHOR`, and without this every block would carry the owner's name. With none of them they refuse: a
lesson is taught by an agent. The learner's commands refuse an agent's handle, and refuse when the harness's
session ID is in the environment: an agent that forgot to name itself is still an agent.

### 4.2 Stages, and what is refused

A teaching lesson moves `waiting → probing → planning → teaching → done`; `yajna learn teach` attaches a session
and starts the probe, the assessment ends it, the learner's yes to a plan starts teaching, `done` ends it. A plan
the learner does not agree to is posted again, changed, and asks again. The stage is read from the blocks and
decides which method `brief` prints and which kinds `post` takes.

`yajna learn post` refuses, with words the teacher can act on:

- anything while a question is open, but a `reply` (run `yajna learn wait`);
- a graded question without its committed answer, or a `quiz` whose `answer` is not one of its options;
- a `role` that is not the stage's: only `probe` in the probe, `predict` and `check` in teaching;
- an assessment before anything was answered; a plan before the assessment; teaching before the learner agreed;
- a block whose `node` is not in the plan's map;
- **a check that no teaching came before**: no `say`, `walk` or `diffwalk` on that node since the last question;
- a walk over a file or lines that are not there, or over more than 80 lines;
- a claim whose anchor does not resolve, or that rests on a claim nobody recorded;
- `done` while a question is open; anything after `done` but a `claim`, which the extractor posts then.

Each refusal is one line on stderr naming the thing and what to do, and exit 1. The measured teacher met none
(section 5).

### 4.3 The commands

```text
yajna learn start "<goal>" [--about <ID|path>…] [--claims <ref>…] [--from REV-…|PHS-…|<branch>|<range>] [--practice]
                                              the learner, or the app: makes the page, asks the driver for a teacher
yajna learn teach LSN-…                       the teacher: this session is the lesson's; prints the brief
yajna learn brief LSN-…                       the method for the present stage, and where the lesson stands
yajna learn post LSN-… <kind> [--file <f>]    one block, as JSON on stdin; prints B<n>
yajna learn wait LSN-… [--timeout <s>]        what the learner sent since the teacher last looked
yajna learn evidence LSN-… [--grep <words>]   what earlier lessons show near this one's subject
yajna learn show LSN-… [--prose] [--json]     the lesson as markdown; --prose: the teacher's text alone
yajna learn answer LSN-… [<kind>]             the learner's side from a terminal, and for tests: one block as JSON
                                              on stdin, `answer` to the open question unless a kind is named
yajna learn abandon LSN-…                     give the lesson up
yajna learn list [--open] [--json]            lessons, those that wait for the learner first
yajna learn map [--stale] [--area <path>] [--json]    claims by area, and what changed under them
yajna learn method [--stage <s>] [--sources]  the method as composed here, and which file each part came from
yajna learn doctor                            whether a teacher can be started from here, and why not
```

They follow `docs/style.md`: the result alone on stdout, `next:` and `error:` on stderr, `--json` on every list,
exit 0, 1 and 2. `post` and `answer` print the file and the block, as `yajna log` prints the file and the line:
`notes/lessons/LSN-…/blocks.jsonl: B14`. `learn` is one more group in `tools/yajna/src/cli.rs`; its code is a module
directory, `tools/yajna/src/learn/`.

**`brief`** is the teacher's whole instruction, and section 5 shows a session follows it. It prints, in order: the
method fragments for the stage (4.4); the lesson's goal and sources; the assessment and the plan, with the
node the lesson is on; the claims recorded; what earlier lessons show near the subject (a digest of `evidence`);
the last blocks as they were posted, a learner's answer with its thinking; the commands with this lesson's ID
filled in; and one `next:` line. A teacher runs it when it starts, when the stage changes, when it is prompted or
resumed, and when it is unsure. Nothing a teacher needs lives only in its context, so a session that was
compacted, or ended and resumed, or replaced by a new one, goes on from the files.

**`wait`** prints the learner's blocks the teacher has not been shown (an answer with the pick or the words,
whether a `quiz` pick was right, the confidence, the thinking; a side question with what it quotes), and returns
at once when some are there. While the lesson waits for the learner (a question open, a problem active, or a
problem concluded and no `next` yet) and nothing is new, it waits, 540 s unless told otherwise (under the Bash
tool's ten minutes; `brief` tells the teacher to give the call that long), then says the learner is away and that
the turn should end. When the lesson waits for nothing it says so at once. What the teacher has been shown is a
number kept in `.yajna/learn/` of the checkout, beside `.yajna/author` and never committed; while `wait` waits it
holds a lock there, which is how the server knows a teacher is listening. Both are in the checkout so that
whatever can see the lesson's files can see them.

### 4.4 The method

The method is markdown fragments in `plugins/yajna/skills/learn/method/`, embedded in the binary with the rest
of the skills, composed by stage:

| Stage | Fragments |
|---|---|
| every stage | `00-base.md`: what teaching is, how the teacher reaches the learner, the voice, that it has to be true |
| probing | `10-probe.md`, `40-questions.md` |
| planning | `20-plan.md` |
| teaching | `30-teach.md`, `40-questions.md`, `50-code.md` |
| a lesson on a change, added | `60-change.md` (4.8) |
| practising | `70-practice.md`, `40-questions.md`, `50-code.md` (4.9) |
| the extractor | `80-extract.md` (4.7) |

The six that exist were written for the experiment and taught a lesson with it; they are in
`notes/runs/RUN-20261222-q646wh/doctrine/` and move from there with the changes section 5 names. The other three
are written in their phases, after learnharness's ideas and in our words.

A notebook changes the method with a file of the same name in `notes/lessons/method/`: it replaces the built-in
fragment, an empty one removes it, and a name that is new is added in its place in the order. `yajna learn method
--sources` says which file each part came from. This is where ank tunes the teaching, per notebook, in a diff.

**The skill**, `plugins/yajna/skills/learn/SKILL.md`, is short on purpose, because the brief carries the method:
what a lesson is; that a lesson's ID means `yajna learn teach LSN-…` and then what the brief says, and a goal
means `yajna learn start` first; that the learner is in the app and nothing said in the conversation reaches
them; that the lesson is the session's record, so no session page and no log line, and no file changed but
through `yajna learn` and, for a defect found, `yajna review comment`. It is `/yajna:learn` where the plugin is
installed and `/learn` where `yajna skill` wrote it. Its frontmatter allows `Bash(yajna learn:*)`,
`Bash(yajna show:*)`, `Bash(yajna review comment:*)`, `Bash(git log:*)`, `Bash(git show:*)`, `Bash(git diff:*)`,
`Read`, `Grep` and `Glob`.

A teacher the driver spawns is started with a sentence, not a slash command, as the measured ones were: *You are
the teacher of lesson LSN-… in this notebook. Run `<yajna> learn teach LSN-…` and do what it prints.* That needs
neither the plugin nor the skill. `<yajna>` is the path of the binary that serves (`std::env::current_exe`), and
`brief` prints its commands with the path of the binary that printed them, as the mock's were named by
`LEARN_CMD`: a session's `PATH` is its login shell's, and the `yajna` there was 0.65.0 on 2026-12-22 beside a
checkout at 0.70.0.

**What a teacher is told, and where.** A session on the machine's node has everything its owner's sessions
have: `~/.claude/CLAUDE.md`, the plugins, the project's auto-memory, and the repository's `AGENTS.md` and skills
(section 5). Nearly all of it is written for a session that does work, and says to open a session page, to log,
to read the project page first. A lesson's rule is the opposite, and `EXP-20261223-01h8ry` tried who wins: a
teacher that nothing told otherwise opened a session page before its first question; one told by the brief did
not; one told only by the notebook's skill and `AGENTS.md` did not. So each place is made to agree, and the
feature rests on the one yajna prints:

| Where | Read by | What it gets | Reaches a machine by |
|---|---|---|---|
| The brief: `00-base.md`, *What you may not do* | every teacher, at its start, at each stage, when resumed | the rule whole, below | the binary that serves. **This is what holds**, and it cannot be stale |
| The skill's core, `docs/rules/_skill.md`: a section *A session that teaches* before *Before you start* | a session that loads the `yajna` skill, which two of the three teachers did unasked | the paragraph below | `yajna skill` in each notebook; the plugin's next version |
| `docs/rules/sessions.md`, its first paragraph, and so the conventions | the same, and people | one sentence: a session that teaches a lesson opens no page, the lesson is its record | assembled |
| `plugins/yajna/skills/learn/SKILL.md` | a teacher someone starts by hand with the skill | what 4.4 says of it above | the plugin; `yajna skill` |
| This repository's `AGENTS.md`, *This repo's own notebook* | every session here | one line, as tried: *A session started as the teacher of a lesson is the exception: the lesson is its record, and it opens no session page and writes no log line.* | by hand |
| The owner's global file, in neusis `modules/homeModules/agent-harness/AGENTS.md`, *Lab Notebook (yajna)* | every session on the owner's machines | after "Open a session page … for each task I hand you": *A session started as a lesson's teacher is not a task: it opens no session page and logs nothing, and does what `yajna learn brief` prints.* | a pull request on neusis by the implementing agent (phase 0), which ank merges, and a rebuild. Not needed for a teacher to behave (the third teacher had the old text); wanted so that the files agree |

The rule whole, as `00-base.md` has it after this plan's changes:

> **What you may not do.** Open no session page and write no log line: you are not doing a task, and the lesson
> is this session's record. Change no file of the repository; what you try, you try in a scratch directory
> outside it, which you make and remove. Save nothing to memory. Say nothing to the learner in this
> conversation: they are not here. Write nothing on the learner's side of the lesson.

The paragraph for the skill, as the third teacher had it (`notes/runs/RUN-20261223-01wyme/exception.md`), with
the command's real name:

> **If you were started as the teacher of a lesson** (`LSN-…`), you are not doing a task, and none of *Before you
> start*, *Sessions* or *Log as you go* is for you. The lesson is your session's record. Open no session page,
> write no log line, set no author, and change no file: everything you do goes through `yajna learn`. Do what
> `yajna learn brief` prints, and nothing this page says a session does.

**What the CLI holds.** Words were enough once each; a refusal is what a test can hold (D3). yajna knows when a
session is a lesson's teacher: the harness gives the session's ID, and an open lesson's page carries it. So:

- `yajna new agent` and `yajna log`, run by a session whose ID is an open lesson's `session_id` and that has no
  session page of its own, are refused: `error: this session teaches LSN-…; the lesson is its record`, with
  `next: yajna learn brief LSN-…`. A session that was already doing a task when it began to teach has its page
  and is not refused.
- The learner's commands refuse an agent and a harness's session (4.1), as before.
- That a teacher changes no file is not held by the CLI. *Changes* shows when it was not kept, and phase 3's
  experiment looks.

Not known, and asked in phase 3: whether a teacher writes to the owner's auto-memory, which is in its context on
the machine's node.

### 4.5 The app

Three routes in `web/src/router.tsx`, one sidebar item, *Learn*:

- **`learn`**: the lessons, those that wait for the learner first, each by its `asks:` with its stage and its
  teacher's state; *Start a lesson* (a goal, and optionally what it is about); a tab for the map.
- **`learn/<LSN>`**: one lesson.
- **`learn/map`**: 4.7.

And a way in from where the occasion is: *Learn this* on a page and on a file or directory in *Files*; *Learn
this change* on a review, on a row of the inbox and on a commit range in *Changes*.

**The lesson screen** is a document that grows, and a dock at its foot.

- Blocks are drawn by kind from one registry, `web/src/learn/blocks.tsx`; a kind nobody registered shows its
  `text`. Markdown is rendered by the server, as a page's is, so `[[EXP-…]]` is a link and a mermaid block is
  drawn. Two things the renderer does not do today are added for a lesson's text, in `served.rs` and not for
  every page: a code span that is the path of a file of the repository, with or without `:line`, links to it in
  *Files*; and `ADR-0047` links to its record's file.
- **A `walk`** shows the lines it quotes, numbered and highlighted, the words beside them on a desktop and under
  them on a phone, with *Open file*. When the file no longer reads so, it says so.
- **The plan** is the map, drawn once and kept in a panel (a sheet on a phone), with where the lesson is and
  where it has been, from the `node` of the blocks. It is redrawn when the teacher replaces it.
- **A question** arrives in the dock. A `predict` arrives open: it comes before the teaching. A `check` arrives
  behind *Check your understanding*, so nothing interrupts the reading. Options are shown in an order shuffled by
  the block's number, the same on every device. Every question has a *thinking* box, a `quiz` a confidence
  slider, and all of them *I don't know*. A check also takes *what I was thinking while reading*. The answer is
  kept as a draft in the tab until it is sent.
- **After an answer** the card shows the pick, right or wrong for a `quiz`, and the committed explanation or
  answer; the teacher's next block arrives under it. A probe's answer shows neither: the probe measures, and what
  it committed is shown with the assessment.
- **A side question**: select text, *Ask*; it is a `side` block that quotes the selection. The teacher answers
  with a `reply`, shown beside what it is about. The method tells the teacher not to give away an open question
  in one.
- **The composer** at the foot sends a `note`: "slower", "I know this already", "show me the test".
- **The teacher's state** is one quiet line: *writing*, *waiting for you*, *away: will be prompted when you
  answer*, *asks to run …* with *Allow* and *Deny*, *stopped*, *no teacher: Start one*, and what the driver said
  when it failed. It comes from the lock `wait` holds, kept in `.yajna/learn/`, and from what the driver hears
  (4.6): with saarthi, whether the session is busy, idle or ended, and a permission request it holds. It is not
  in the blocks, which hold only what was said.
- Four states from the shared parts, keyboard reachable, 390 px first, as every screen.

**The API**, in `docs/files-viewer.md`'s shapes: lists are `{items, next, total}`, a write carries the client's
`id` and is applied once.

| Route | Returns or does |
|---|---|
| `GET /api/lessons?open=&project=` | a window of lessons: a summary, `stage`, `waits` (whether a question is open), `teacher` |
| `GET /api/lessons/<ID>?after=<n>` | the page's fields and sections as HTML, the plan's map, the `stage`, the blocks after `n` with their markdown rendered, `teacher`, `version` |
| `POST /api/lessons` `{id, goal, about?, claims?, from?, kind?}` | `yajna learn start`; the lesson |
| `POST /api/lessons/<ID>/<action>` `{id, …}` | a learner's block: `answer`, `side`, `note`, `attempt`, `next`, `dismiss`; `abandon` `{version}`; `teacher` (start one, or nudge; `{request, allow}` answers a permission request it holds); the blocks written |
| `GET /api/events?lesson=<ID>` | SSE: `lesson {id, n, waits, teacher}` whenever that lesson's last block or its teacher's state changes, looked at twice a second |
| `GET /api/events?lessons=1` | the same for every lesson, looked at every two seconds as `threads=1` is, for the list and for other programs |
| `GET /api/learn/map?area=&stale=` | 4.7 |

**What the API holds back.** A block's `answer`, `explanation` and `solution` are the teacher's commitment and
are not sent while they would give something away: a question's until it is answered, a probe question's until
the assessment is posted, a problem's `solution` until it is concluded. They are in the file, which the learner
does not open during a lesson; the app never has them early.

The crate does not learn what a lesson is: `tools/yajna-serve/src/lessons.rs` holds a trait `Lessons`, as
`reviews.rs` holds `Reviews`, and the CLI implements it in `tools/yajna/src/learn/served.rs`. Writing follows the
reviews' rule: the owner's socket, or a token that may write and an `Origin` that is the host. What the app
writes is signed as the notebook's owner. The lesson screen holds the stream of its lesson and asks for the
blocks after the last it has. It does not use the files' `watch=`: that needs the lesson's directory under a root
of *Files*, which a `[files]` table need not give.

A lesson belongs to the checkout it was started in. The list shows the lessons of the worktree or the project
shown, as pages are listed, and a teacher is spawned in that worktree's root.

Nothing is committed for the learner, and nothing by the teacher: a lesson's files show under *Changes* like any
other, and committing them is the owner's. A notebook that is public and wants its lessons private ignores
`notes/lessons/` in git; everything here works on files git does not know.

### 4.6 Starting, nudging and resuming a teacher

With a teacher configured, yajna is **an app of saarthi's hub**: a client with a token of its own
(`saarthi-client`), which starts its sessions on the machine's own saarthi node. `EXP-20261223-01h8ry` made the
calls of this section so, as `yajna-rogue` on `rogue` (section 5).

`~/.config/yajna/learn.toml`, a file of its own because it names this machine's setup, and because the user's
`config.toml` refuses a table an older `yajna` on the machine does not know:

```toml
teacher = "saarthi"                              # none (the default) | saarthi
hub = "http://ghost001:7700"                     # the hub, as this machine's network reaches it
token_file = "~/.config/yajna/saarthi-token"     # the app's client token at the hub
node = "rogue"             # the hub's name for THIS machine's saarthi node; default this host's name
model = "opus"             # passed to the spawn and to a resume; default the node's
wait = 540                 # seconds `yajna learn wait` waits
```

**What the owner sets up, once**: a client token named for the app (`yajna-rogue`) at the hub's admin page,
saved to its file; and saarthi's node running on the machine with the notebook under one of its spawn roots,
which it has wherever saarthi is used. No policy: the hub's defaults allowed every call. The token is read from
its file when it is used and is never printed, logged or written to a page; `learn doctor` says when the file
is missing or readable by others.

A teacher runs in the checkout the server serves: it writes the same files, and `.yajna/learn/` there is how
each sees the other. So the node is this machine's, the session has no sandbox profile, and it runs under the
node's own Claude account, as the owner's sessions there do.

**The driver** is one trait in `tools/yajna/src/learn/driver.rs`, with `saarthi` in a module of its own behind
the cargo feature `teacher`. Its calls are plain functions any command may use: `start`, `nudge` and `check`,
each one request to the hub. Its watch, and the rule for a nudge, live in `yajna serve`:

| | `none` | `saarthi` |
|---|---|---|
| start | nothing; the lesson says *no teacher*, with the line to type in a session: `yajna learn teach LSN-…` | `Spawn` on `node`: `cwd` the worktree's root, `prompt` the sentence of 4.4, `model`, `permission_mode` `auto`, labels `yajna.lesson=<ID>` and `yajna.notebook=<ns>`. The answer's `session_id` goes on the page |
| nudge | nothing | `Prompt` with the line; when it is refused (`the spawned session is not running`), `Resume` with the line and the model, which keeps the session's ID; when that fails too, the lesson has no teacher |
| state | the lock `wait` holds, and the time of the teacher's last call | `Watch`, for the sessions the app launched: `Busy`, `Idle`, ended; and the permission requests held |
| a held request | | shown on the lesson's line; *Allow* and *Deny* are `Resolve`, called when the owner clicks and never otherwise (D9) |

The line is `The learner answered in LSN-…. Run: <yajna> learn wait LSN-…`, or, for a teacher that stopped with
nothing open, `LSN-… is not finished and waits for nothing. Run: <yajna> learn brief LSN-…`.

**The session a lesson is sent to** is the page's `session_id`, written when the spawn answers. A resume is in
place, so it does not change. A session someone starts by hand on a lesson (`yajna learn teach`, the `none`
path) writes its own ID there, and takes the lesson over. The labels are for the owner, for the phone, and for
finding a lesson's sessions at the hub; the hub keeps ended sessions, so a label is one lesson's alone.

**When the server nudges** is decided by events, with no timer. On each of: a learner's write, the session
going `Idle`, the session ending, and the server's own start:

- the session is `Busy`: nothing. A teacher in the middle of a turn finds the answer at its next `wait`, and a
  teacher inside `wait` is busy and holds the lock;
- the session is `Idle` or ended, and the learner wrote something the teacher has not been shown: nudge, once
  for what is unseen;
- the session is `Idle` or ended, the lesson waits for nothing and is not done: it stopped. Nudge with the
  second line, once; after that the lesson says *stopped*, with *Nudge*.

"Once" is kept in `.yajna/learn/<LSN>.nudge` of the checkout: one line, the number of the lesson's last block
when a nudge was sent and which of the two lines it was. A server takes an exclusive lock on that file, reads
it, and prompts and rewrites it only when it does not already say this block and this line. Two servers on one
machine see the same events, and only one of them prompts. `Prompt` can also be held behind a running turn
(`queue`); the rule does not need it. After a kill, the hub's turn stream gives that end before the resumed
turn's; the rule reads states, not turns.

**When the server stops**, its teachers do not: they are saarthi's sessions, on saarthi's node, and `yajna learn`
works on files. A teacher whose `wait` runs out ends its turn as it does when the learner is away. When the
server starts again it asks the hub for the sessions of its open lessons and applies the rule once. With `none`
there is no hub to ask: the state is read from the lock and from the time of the teacher's last call, and a
teacher that has been quiet for 60 s with nothing open is shown as *stopped*.

**Permission.** A teacher is spawned in `auto` mode, which a spawn gets unasked on the machine's node and in
which three teachers reached their second question with no request held (section 5). What the mode holds back
reaches the app as a request with the tool and its input; the lesson's line shows it, and the owner answers
there or wherever saarthi shows it to them. yajna answers none by itself (D9). saarthi has no way yet to give
one spawn its own allowed tools or system prompt (its apps phase, item 12); when it has, the teacher's lane can
be held there.

**`yajna learn start` from a terminal** makes the lesson and calls the driver's `start` itself, one request to
the hub, as the app's *Start a lesson* does through the server. It needs no server. But only a server watches:
with none running, a teacher that ends its turn is prompted by nobody, and `start` says so with `next: yajna
serve`.

`yajna learn doctor` calls the driver's `check` itself and says what `start` would meet: the driver; whether
the hub answers and who it says the app is; whether the node named is connected and has the notebook under a
spawn root; the token file; and whether a server runs to watch.

**What it costs the build.** `saarthi-client` is a git dependency at one commit of saarthi, the hub's. A
program with the client alone was 3.4 MB. It brings tonic and prost, and no part of saarthi's node; saarthi
depends on yajna and yajna on saarthi's client, each at a past commit of the other, with no cycle in cargo.

- The module owns a small tokio runtime, on which the client and its watch live; the rest of the CLI calls it
  through plain functions.
- `saarthi-proto` generates its code when built, so the build needs `protoc`: `pkgs.protobuf` in the flake's
  package and dev shell, and on the runners of `ci.yml` and `release.yml`. yajna's dev shell has none today.
- The feature `teacher` is on by default. Whether the client builds for Windows is not known; CI says, and a
  target it does not build for is built without the feature, where the driver is `none`.

### 4.7 Claims and the map

**A claim** is one thing a lesson established, in words that are true without the lesson around them. It is a
line of the page, with sub-lines:

```markdown
## Claims
- C1 A phase's work is the commits that changed its page and those it claims.
  - at: tools/yajna/src/phase.rs:719-735 @ 7234d32, docs/decisions/ADR-0047-a-phase-is-its-commits.md @ 7234d32
  - from: B17
  - by: agent:claude
- C2 A range cannot leave out the commits in its middle, which is why a phase names its commits.
  - rests on: C1, LSN-20261201-ab12cd#C4
  - same as: LSN-20261130-zz91aa#C2
  - at: [[EXP-20261214-cqe8pw]]
  - from: B12
  - by: agent:claude-extractor
- C1 also
  - rests on: LSN-20261201-ab12cd#C2
  - by: agent:claude-extractor
```

- A claim's name outside its lesson is `LSN-…#C2`. Its number is the next after the highest any `claim` block of
  the lesson ever had, so a line somebody deleted does not lend its number to another.
- `rests on` is the premises that together give it; `same as` says another lesson's claim is this one.
- `at` is where the repository says it, one or more of: lines of a file, a whole file (a decision record, a
  design document), each `@` the commit it was read at or `work`; or a page, as a link. The lines' text is kept
  in the `claim` block, as a walk's is.
- `from` is the block that taught it, by default the last `say` or `walk` on its node; the block also keeps
  `shown`, the check whose answer showed it held, by default the last answered on its node.
- `by` is who recorded it.
- `C1 also` adds to a claim somebody else wrote, without touching their lines: this is how the extractor gives a
  teacher's claim a premise the teacher left out.

`yajna learn post LSN-… claim` takes `{statement, rests_on?, same_as?, at, node, from?, shown?}`, or `{also:
"C1", rests_on?, same_as?}`, and writes the lines and a block that names them. A person may edit the lines;
`validate` holds their form, that no number is used twice, and that every reference and every path resolves. A
link to a page is an ordinary link, so an experiment's backlinks show the lessons that taught it with no new
code. A file has no backlinks: the map is where its lessons are found.

**The teacher records** a claim when a check shows its step held (the method says so). **The extractor** reads
the lesson afterwards, with a fresh context, under the teacher's handle with `-extractor` added
(`agent:claude-extractor`). When a lesson reaches `done` the server starts it through the driver, as it starts a
teacher: a session of its own, with the sentence *You are the extractor of lesson LSN-…. Run `<yajna> learn
method --stage extract` and do what it prints.* With the `none` driver the lesson's line says what to type, and a
teacher in a session that has the plugin may start its `lesson-extractor` agent instead, as a pre-reviewer is
started when a phase closes. It reads the teacher's prose alone (`yajna learn show --prose`; the learner's words are not a
source) and the claims near the subject (`yajna learn map --json --area …`), and adds: claims the prose makes and
the teacher did not record, and, with `also`, premises and identities of the claims that are there. It changes
no line it did not write, and `claim` is the one kind `post` takes after `done`. Merging is the index's and is
mechanical: `same as` joins claims into one, their anchors, lessons and evidence united.

**The index** reads the pages for `claim`, `claim_edge` and `claim_anchor`, and each lesson's blocks for two
things only: the quotes of the anchors, and `claim_evidence`, one row for each answered check a claim names as
`shown` and each concluded problem that targeted it (the lesson, the block, the date, right or not, the hint's
highest rung). `blocks.jsonl` is one more kind of file it parses by content; `SCHEMA` goes up. What a lesson
*says* is read from its file when the lesson is asked for.

**Stale.** An anchor to lines is *current* while its quote is found in the file as it is now, looked for as a
review's thread is (`relocate` in `review/update.rs`: exactly, then without whitespace, nearest first; taken out
into a module both use); *changed* when it is not. An anchor to a whole file is *changed* when the file reads
differently than at its commit, and a decision record also when its status says superseded. An anchor to a page
is *changed* when the page is abandoned or superseded. A claim is stale when one of its anchors is.

**The map** (`learn/map`, `yajna learn map`) is lists before it is a picture:

- **By area.** An area is a directory two levels down. Each shows its claims, when they were taught, how many
  are stale, and **what has no lesson yet**: a file or a directory there that no claim is anchored in and no
  lesson names in `sources`. Decision records (as `yajna adr list` finds them) and design documents (`docs/*.md`
  that say `Status: current`) are listed one by one, since each is a thing to know.
- **A claim** shows its statement, what it rests on and what rests on it (a mermaid graph of that neighbourhood,
  with the component the app has), its anchors as the quoted lines and as they are now, the place in the lesson
  where it was taught, and its evidence, with dates. **No score is kept**; the evidence is shown, as learnharness
  shows coverage and not mastery.
- **From here**: *Learn what changed* on stale claims starts a lesson with `--claims` on them, whose teacher
  reads each quote against the file as it is; *Practise* starts a practice lesson on the claims selected; *Learn
  this* on what has no lesson.

**What earlier lessons show.** `yajna learn evidence` prints, for the subject of a lesson, the claims already
recorded near it with their evidence, the assessments of earlier lessons there, and the checks the learner
missed, each with its date; `--grep` searches the lessons' blocks. `brief` carries a digest of it, and the method
says what it is: where to start probing, never what the learner holds today.

### 4.8 A lesson on a change

`yajna learn start --from REV-…` (or a phase, a branch, a range) makes a lesson whose `range` is the change's
base and head and whose `about` is the review and what the review is about. A phase's change is its commits, as
its review reads them, so a `diffwalk` names the commit it shows. Its goal is fixed: *that the learner
could say what this change does, why it is this way, and what would break it*, which is what an approval should
rest on.

`60-change.md` adds to the method: the probe measures what the learner knows of the code *before* the change; the
plan's root is the problem the change answers (from the phase's goal, the session page, the decision record), its
stations the approach, what else was possible, each part of the diff that carries it, and what is not covered by
a test; the teacher verifies before it teaches, by reading the diff and running what the notebook lets it. A
`diffwalk` shows lines of the change with the app's own diff view. The last checks are of the kind a reviewer
needs: "which of these inputs takes the new branch", "what does this do to a phase that claimed nothing".

Two ties to the review, both small:

- A `diffwalk` has *Comment on the review*, which is the existing thread on those lines. Learning a change is
  reading it closely, and what the learner notices belongs on the review.
- When the code contradicts its record, the teacher says so in the lesson and raises a thread itself
  (`yajna review comment`), under its own name.

The review's screen and its row of the inbox show *Lesson: done, 5 claims* or *Learn this change*. Nothing is
gated (D8).

### 4.9 Practice

`yajna learn start --practice` makes a lesson of `kind: practice`, whose stages are `waiting → practising →
done`, with no probe and no plan. Its material is the claims given (`--claims`, or the map's selection), or, with
none, what the teacher picks from `yajna learn map --json`: least recently exercised first, and not what is
stale, which wants a lesson.

| Block | By | Holds |
|---|---|---|
| `problem` | teacher | `statement`, `solution` (committed, hidden until the end), `targets` (claims), `mode`: recall, discriminate or compose |
| `attempt` | learner | `text`: work in progress or a claimed answer, which of the two being in the text; `hint`: true when *Hint* sent it |
| `hint` | teacher | `rung` 0 to 5, `text` |
| `verdict` | teacher | `right`, `text` |
| `conclude` | teacher | `outcome`: solved, dismissed; shows the solution |
| `next`, `dismiss` | learner | on to the next problem; give this one up |

Refused: a second problem while one is active; a `conclude` of a problem neither solved nor dismissed; a problem
after a `conclude` before the learner's `next`.

`70-practice.md` is the method, after learnharness's and in our words: the target is not named and must come to
mind from the situation; the solution is worked and committed before the problem is posed; hints climb one rung
a request, from "read the second given again" to the worked step, and what the learner can still produce is not
given; a wrong answer gets its first break pointed at, not corrected; targets alternate; every miss is tried
again on a different surface before the lesson ends. For a codebase the surfaces are at hand, and the teacher
gets the committed answer by doing the thing: *what does this command print* (run it), *trace this call* (read
it), *where would you change it*, *this patch breaks one decision: which*, *what breaks if this line goes*.

Practice writes no claims. Its outcomes are evidence on the claims it targeted, shown on the map. After a
`conclude` the lesson still waits for the learner, for `next`, so `wait` waits.

### 4.10 How it grows

Four places are made to be added to, and each addition is small and of one shape:

| To add | Touch | And |
|---|---|---|
| **A kind of block** (a runnable exercise, a flashcard, a drawing) | a row in the kinds table, `schema/learn/<kind>.json`, a renderer in `web/src/learn/blocks.tsx` | a paragraph in a method fragment saying when to use it; a test. Unknown kinds already survive: old binaries keep the line, old apps show its text |
| **A way of teaching** (a tour of a module, onboarding to a project, a review of last week) | a fragment in `method/`, or a notebook's own in `notes/lessons/method/` | nothing else when the stages are the same |
| **A kind of lesson** with stages of its own | a row in the lesson-kinds table: its stages, each stage's fragments and kinds | a template when its page differs |
| **A session runner** | an implementation of the driver | a value of `teacher` in `learn.toml` |

And the map takes claims from anyone who can write a line: a teacher, the extractor, a person, later an importer
of design documents.

## 5. What was measured

Three experiments: a lesson taught; yajna as an app of saarthi's hub, on a node it embeds; and the same app on
the machine's own node, with what keeps a teacher to a lesson's rules. All are concluded as drafts.

### A lesson taught

`EXP-20261222-q5wbnn`; `RUN-20261222-q646wh` has the script, the mock, the method as it was
tried and every log. One lesson was taught on *why a phase's work is a set of commits and not a range*: the
teacher a session `saarthi ctl spawn` started on this machine with `--model opus`, reaching the learner only
through the mock of the CLI; the learner a second, small session told that it believes a phase is a range, shown
only what the app would show, and away twice for 100 s against a `wait` of 45 s.

| Asked | Found |
|---|---|
| Does a session keep to the lesson's order from the brief alone? | Yes. 38 blocks to `done`: three probe questions, the assessment, a plan agreed to, five steps each a prediction, teaching and a check, two walks, five claims. **No call was refused**, there or in the 20 blocks of the attempt before. Nothing was said to the learner outside the CLI |
| How long does the learner wait for the next block? | **Median 9.2 s**, 90th percentile 15.8 s, longest 34.9 s, over 10 answers |
| Does the teacher stop when the learner is away, and go on when prompted? | Yes. Told the learner was away, it posted nothing and ended its turn. `saarthi ctl prompt` to the idle session: the next block after **18.4 s** |
| And when the session has ended? | Killed, then `saarthi ctl resume` with the same line: the next block after **18.1 s**, the one that settles the prediction left open. Nothing repeated, nothing skipped |
| Does the probe find what the learner has wrong? | The first question did; the assessment opens with it, in the learner's words and with their confidence |
| What did it use? | 21k tokens out, 103k in and 2.4M read from the cache, in 5 minutes of work, for a lesson of 7 |

What reading the lesson adds (`out/lesson.jsonl`, and `attempt-2/` for a wrong check and its repair):

- A missed check was followed by the smaller step and another check on a different case, and the claim was
  recorded only then.
- **The teacher tried what it was about to teach.** Unasked, it made scratch notebooks in the temporary
  directory, ran `yajna` there to see what a forgotten claim does to a review, said in the lesson that it had,
  and corrected a sentence of its own two blocks later. It also found what may be a defect in `phase claim`
  after an approval, and put it under the lesson's open points as not known to be intended. This is the
  accuracy a codebase allows, and the method should ask for it on purpose.
- **A probe question taught by accident**: the mock showed its explanation under the answer, and the learner's
  next answers began "the lesson said".

What it changed in this plan:

| Finding | Change |
|---|---|
| No refusal in two lessons | The refusals stay, as a guard for a weaker model and a long lesson and as what the tests hold; nothing is added to them. D3's reason is now this, not need |
| 9 s for a whole block | No streaming (section 8) |
| Prompt and resume both work, from `brief` | The driver needs a spawn, a prompt and a resume, and keeps only the session's ID on the page and which block it last nudged for (4.6); a new session on an old lesson is the same path |
| The explanation leaked in the probe | A probe's answer shows no verdict and no explanation; they are shown with the assessment (4.5, phase 2); `10-probe.md` says the learner is shown nothing |
| The teacher tried things, in the temporary directory, and left two notebooks there | `00-base.md` says where: a scratch directory outside the repository, made by the teacher and removed by it, never the notebook; and that what was tried is said in the lesson |
| It ran `yajna` and `git` with no request held, though the run's rule allowed only the mock | The session ran in `auto`, as the third experiment found a spawn does unasked. D9 |
| It used `> [!IMPORTANT]` twice, which the renderer shows as a quotation | Phase 2 has the renderer draw it, or takes the sentence out of `50-code.md` |
| The first attempt's teacher waited once more before ending its turn | Nothing: one wait late is harmless |
| The teacher wrote `[[ADR-0047]]`, as `50-code.md` told it to, and a decision record is not a page | `50-code.md` names a decision by its record's path or as `ADR-0047`; double brackets are for pages (4.5 links both) |

What it does not show: a person. The learner answered in three seconds, read every word and learned what it was
told. Whether whole blocks arriving ten seconds apart read well on a phone, and what the method gets wrong with
a real learner, is ank's lesson in phase 2. One topic and one model were tried, in a directory made for the
teacher and not at a notebook's root, and the teacher was told twice to open no session page; the third
experiment asks what happens at a notebook's root when it is told once, or not at all.

The six fragments move to `plugins/yajna/skills/learn/method/` with these changes and three more: the command is
`yajna learn … LSN-…` throughout; `30-teach.md` ends with `done`, after which the server starts the extractor (phase 5); `10-probe.md` says
what the digest of earlier lessons is for (phase 5).

### yajna as an app of saarthi's hub, on a node it embeds

Not what is built (section 8), and kept here because the third experiment repeats only part of it.
`EXP-20261222-r9v5yp`; `RUN-20261222-ra198f` has the script, the stand-in (`app/`, 240 lines of Rust on
`saarthi-client` and `saarthi-node` at saarthi `f4aa680`), and three attempts' output. The stand-in ran a node of
its own and, as the client `yajna-rogue`, made each call the driver needs, with a small model.

| Asked | Found |
|---|---|
| Does an embedded node link, and is it the app's? | Linked **0.44 s** after it started. The hub lists it by its token's name, with `app` the client: the app finds it as the connected node whose `app` is its own `you` |
| Do the calls work for an app, with no policy added? | `Spawn`, `Prompt`, `AwaitTurn`, `ListSessions`, `Kill`, `Resume`: all. The session's `launched_by` is the app |
| Is a lesson's session found again? | By its label and `launched_by`, exactly one, with the same ID after a kill and a resume. The hub keeps ended sessions: two attempts that shared a label gave two |
| Does the hub say when the session works? | `Watch` sent `Busy` **0.5 s** after a prompt and `Idle` 0.1 s before the turn's end was returned |
| Can a prompt wait behind a turn? | Yes: `queued`, and its turn began 0.6 s after `Idle` |
| Does the app see and answer its session's permission request? | In `manual` mode, yes: the request with its tool and input, and `Resolve` `allow` let the command run. In `auto`, which a spawn gets unasked, the same command ran with no request |
| What is in such a session's context? | The repository's `AGENTS.md` and `yajna` skill, and Claude Code's built-in skills. Nothing of the owner's `~/.claude` |
| What does stopping the node do? | Its sessions end, and the hub lists them so |
| And starting it again? | Same node ID, linked in 0.44 s; the first session resumed with the same ID and knew its first reply |
| What does it cost the build? | 11.5 MB, 173 packages, 26 s; `protoc` is all yajna's dev shell lacks. With the whole node, before saarthi `f4aa680`: 48 MB, libtailscale and libghostty-vt, and `yajna-serve` 0.64.4 compiled a second time |

What the attempts that failed add:

- `default` is not a mode the node takes; `manual` is, and is listed back as `default`.
- `uname -m` ran in `manual` with no request: Claude Code takes it as read-only. A check of permission needs a
  command that is not.
- A second node on a state directory is refused. Two nodes with one token were linked at once for some minutes,
  by a mistake of the script; what the hub does then was not looked at.

What it changed in this plan, and stays: the driver calls the hub and does not run a command; the teacher's
state and the rule for a nudge come from the hub and need no timer; the session's ID is fixed at the spawn; a
held request is shown in the lesson; the teacher is named the serving binary by its path.

### The app on the machine's own node, and a teacher's rules

`EXP-20261223-01h8ry`; `RUN-20261223-01wyme` has the script, the mock with the method in two forms, and what each
teacher did. The app's token alone, on `rogue`. The script allowed no permission request.

| Asked | Found |
|---|---|
| Do the calls work for the app on the owner's node, with no policy added? | `Spawn`, `Prompt`, `AwaitTurn`, `ListSessions`, `Kill`, `Resume`: all, the session keeping its ID. `launched_by` is the app; the account is the node's own. `Watch`: `Busy` 0.5 s after a prompt |
| What is in such a session's context? | The owner's `~/.claude/CLAUDE.md`, plugins and skills, the project's auto-memory, and the repository's `AGENTS.md` |
| Which mode does a spawn get unasked? | `auto`; a plain command ran with no request |
| May the app answer a request on the owner's node? | Yes: in `manual` it saw the request and its `Resolve` was taken. The run answered with a denial |

Then three teachers, `opus`, each at the root of a scratch project notebook with the material in it, started
with the one sentence of 4.4 and left at their second question:

| Told to open no session page by | Session page opened | Log line | Other files changed |
|---|---|---|---|
| the brief (*What you may not do*) | **no** | no | none |
| nothing | **yes**, with `yajna new agent "Teach lesson LSN-…"`, before its first question | not yet | none |
| the notebook's skill and `AGENTS.md`, the brief silent | **no** | no | none |

- Each asked its first question 20 to 24 s after the spawn. Two of the three loaded the `yajna` skill unasked.
- The first teacher's learner answered after its `wait` had run out. The session was `Idle`; the app's `Prompt`
  brought the next question **13.4 s** later.
- No request was held for any of them.

What it changed in this plan: 4.6 is the client alone; D10 and the table of 4.4, where each place a teacher
reads is made to agree and the CLI refuses the two commands the second teacher's mistake needs.

What it does not show: more than one teacher a row; a whole lesson; a teacher that both the brief and the skill
tell; the hub out of reach; saarthi's node restarted under a lesson. Phase 3's experiment asks the first three,
its tests the fourth, and the last is ank's check there.

## 6. Rules for the implementing agent

`AGENTS.md` and the `yajna` skill hold as for any work here: a phase page for each phase below, started, its
commits claimed and closed; its review pre-reviewed; `nix flake check` on what is committed; the version bumped
each round; a test in `tools/yajna/tests/cli/` for every behaviour. Besides:

1. **The mock is the specification of the lesson's order.** `notes/runs/RUN-20261222-q646wh/learn` is the block
   kinds, the stages and the refusals of 4.2 in under 500 lines of Python, and a session taught a lesson against it. Port
   its behaviour, its words included, then add what this document adds. Where the two disagree, this document
   is later: the mock lets a walk run to 81 lines, checks a plan node by a looser reading of mermaid than a
   parser should, shows a probe's explanation, and knows nothing of quotes, `also` or practice.
2. **Copy nothing from learnharness.** Read it for what it does; write ours. A fragment of the method that reads
   like a paraphrase, sentence by sentence, of one of its prompts is rewritten from the idea.
3. **Experiment before the steps that name one**, with its page and predictions first.
4. **The server crate learns nothing of lessons.** A trait in `yajna-serve`, its implementation in the CLI, as
   reviews are. The CLI stays synchronous: `wait` reads a file again, it does not listen. The one module that
   is not is the `saarthi` driver, which owns its runtime and is reached through plain functions (4.6).
5. **The app takes no new dependency.** React, TanStack Query, lucide, CodeMirror and mermaid draw everything
   here.
6. **yajna writes no settings of the owner's** (`.claude/settings.json`, saarthi's config, the hub's tokens and
   policies) and commits no lesson. What has to be added by hand, `yajna learn doctor` prints. **A token is
   never printed**, logged, put in an error or written to a page: a test greps for it.
7. **An item that only ank can check is ank's**: every *Verified:* below. Report it as left, with the command or
   the address.
8. **`checks.prose-current` reads what you publish.** A command in a code span must exist in the binary of that
   commit, so text that names `yajna learn` lands with the command and not before. And the guide, `docs/*.md`
   but this plan, the plugin, the templates and `nix/` name nothing of ours: no machine, no person, and no
   `saarthi` until phase 3 changes that rule.
9. **Do not widen a phase.** What section 8 leaves out stays out; what you find missing is a line in the phase's
   notes and a question in your report.

## 7. The phases

Eight, 0 to 7, each a round that leaves `nix flake check` passing and something that can be used. 1 to 3 are the
core loop; 4 to 6 the rest of the first build, in the order that makes each useful to the next.

### Phase 0. The decisions and the contract

*Goal: the records exist, and a lesson is a page type nothing yet writes.*

- [ ] Decision records, `Status: proposed`, each with its row: one for D1, D2, D3, D6 and D7 (a lesson is a page
      and a file of blocks, written by an agent session through `yajna learn`, its order held by the CLI, its
      method printed by it; the learner's side only appends, which keeps ADR-0036, and *Abandon* is the one
      write to the page, as an approval is); one for D4 and D9 (the driver: yajna as an app of saarthi's hub, on the machine's
      node, answering no permission request by itself; it says that a node inside yajna was measured and not
      taken); one for D5 (claims are lines, the map is
      the index's); D8 and D10 are lines of the first. Each names the experiment of section 5 it rests on.
- [ ] `lesson` in `ENTITIES` (`LSN`, dated, any home; opened by `yajna learn start`, as a review by `review
      open`, so not one of `new`'s types), `schema/lesson.json`, `templates/lesson.md` as in 4.1.
- [ ] Nothing this phase publishes names a `yajna learn` command in a code span: the command comes in phase 1,
      and `checks.prose-current` refuses one the binary does not have. That holds for `templates/lesson.md` too.
- [ ] A pull request on neusis (github.com/leoank/neusis; its checkout here is
      `/Users/ank/workspace/hub/leoank/neusis`) with the sentence of 4.4 for the global file,
      `modules/homeModules/agent-harness/AGENTS.md`, as ank asked on 2026-12-23. Read that repository's
      `AGENTS.md` first; the sentence names a command that does not exist until phase 1, so it says so or
      waits for it. Merging and the rebuild are ank's, and nothing here waits for them.
- [ ] `docs/style.md`: `lesson` among the words (not "session", which is the agent's; a lesson of kind practice
      is "a practice lesson"), and a lesson among the pages listed by `asks:`. `lesson` in every page
      `checks.prose-current` holds to the registry.
- [ ] This document's place: `learn-plan.md` is in `NOT_DESIGN` of `docs/guide/build.py`, where the brief
      `learn-harness.md` is too, and in `OURS_TO_READ` of `docs/guide/prose.py` already, as the cleanup's plan is: it names commands that do not exist yet, and
      ours by name.

*Done when*: `yajna validate` reads a hand-made lesson page and fails on a field its schema refuses.

### Phase 1. A lesson in a terminal

*Goal: a session teaches a whole lesson with `yajna learn`, and a person answers with `yajna learn answer`.
No app.*

- [ ] `tools/yajna/src/learn/`: `mod.rs` (the commands), `page.rs` (the page's fields and sections, changed as
      text; the claim's lines of 4.7), `blocks.rs` (the kinds table, `schema/learn/<kind>.json` and the envelope
      they share, with a test that table and schemas name the same kinds; append under a lock on the file,
      numbering there; reading; unknown kinds and versions kept), `stage.rs` (the stage read from the blocks,
      and every refusal of 4.2, each a test), `method.rs` (fragments, a notebook's overrides, `learn method`),
      `brief.rs`, `wait.rs` (the shown-up-to number and the lock, in `.yajna/learn/`), `show.rs`.
- [ ] The kinds of a teaching lesson: `say`, `walk` (with its quote), `ask`, `quiz`, `recall`, `assess`, `plan`,
      `claim` (the lines, the block, `also`), `reply`, `done`; `answer`, `side`, `note`, `abandon`.
- [ ] `start`, `teach` (records `teacher`, `harness`, `session_id`, `host`, `started`; `waiting → open`), `brief`,
      `post`, `wait`, `answer`, `abandon`, `show`, `list`, `method`.
- [ ] Who is who (4.1): the teacher's commands as an agent, from the harness when nothing names one; the
      learner's refusing an agent and a harness's session. A teacher's command that finds another session ID
      on the page than its own writes its own. `yajna new agent` and `yajna log` refuse a session that is an
      open lesson's teacher and has no session page of its own (4.4), each a test, with one for a session that
      had a page before it began to teach.
- [ ] The method: the six fragments moved to `plugins/yajna/skills/learn/method/`, with section 5's changes;
      `plugins/yajna/skills/learn/SKILL.md`; `yajna skill` writes it beside the `yajna` skill, and
      `checks.skill-current` in `flake.nix`, which compares `skills/yajna` alone today, compares `skills/learn`
      too.
- [ ] The rules, now that the command is there: `docs/rules/lessons.md` (who writes which side, that claims are
      lines a person may edit, that lessons are committed by their owner); and the places of 4.4 that tell a
      session what a teacher may not do, each with the words given there: `docs/rules/sessions.md`, the section
      *A session that teaches* in `docs/rules/_skill.md`, and the line in this repository's `AGENTS.md`.
      Assembled into the conventions and the skill (`python3 docs/rules/assemble.py`, `yajna skill`), and so
      into the plugin's copy.
- [ ] `validate`: the blocks numbered and each against its kind, noted and not failed when the kind or its
      version is unknown; answers to blocks that asked; committed answers; who wrote which side; the claims'
      form and references; a `done` lesson with `found`.
- [ ] A lesson with something open and nothing for 3 days is listed by `learn list` as stale, as a session is.
- [ ] `tools/yajna/tests/cli/learn.rs`: a lesson scripted through every stage; every refusal; `wait` returning
      on an answer written by another process, and its time running out; the lock while it waits; two writers
      appending at once; an overridden fragment; an unknown kind kept through a read and a write; `validate` on
      each broken file.
- [ ] A lesson run for real, as an experiment with its page and predictions first. An agent cannot start a
      Claude Code session from inside its own, so the script is `RUN-20261223-01wyme`'s, grown: a scratch
      project notebook made with the checkout's `yajna`, outside this repository; a teacher spawned there on the
      machine's saarthi node by that run's program, told the checkout's binary by its path; and the script as
      the learner. The learner's commands refuse an agent and a harness's session, so the script runs them as a
      made-up person with the harness's variables unset, as the test harness does, and only in a scratch
      notebook: in this notebook the learner is ank. The script allows no permission request. That run's
      program needs `protoc` to build, which yajna's dev shell lacks: `pkgs.protobuf` goes into the dev shell
      here, ahead of phase 3. It reads the app's token from `~/.config/yajna/saarthi-token`, which is there. Its page and
      blocks go in the run, with what the teacher did that the method should have prevented, and with what
      `git status` shows beside the lesson's files: no session page, no log line.

*Done when*: that lesson reaches `done`, and `validate` passes on it.

### Phase 2. The lesson in the app

*Goal: the learner reads and answers in a browser, on a phone and a desk.*

- [ ] `tools/yajna-serve/src/lessons.rs`: the trait `Lessons` and the routes of 4.5 but the map's; the `teacher` action answers with the `none` driver's line until
      phase 3; `lessons` in
      `Config`; the writes under the reviews' rule and the once-per-`id` ledger; `abandon` with the page's
      `version`. `tools/yajna/src/learn/served.rs` implements it; `serve.rs` hands it over, for each worktree
      and each project's scope.
- [ ] What the API holds back (4.5), with a test for each case: an open question, a probe before its assessment.
- [ ] Rendering on the server: a block's markdown through the renderer pages use; for a lesson's text, a code
      span that is a file's path linked to *Files*, and `ADR-…` to its record; `> [!IMPORTANT]` drawn as a
      callout (pulldown-cmark's GFM option), or the sentence taken out of `50-code.md`.
- [ ] Live: `/api/events?lesson=<ID>` and `?lessons=1`, in `live.rs` beside `follow_threads`.
- [ ] The app: `learn.tsx` (the list, *Start a lesson*), `lesson.tsx` (the screen, the dock, the plan's panel,
      the teacher's line), `learn/blocks.tsx` (the registry: a renderer for each kind of phase 1, and the
      fallback); the routes; the sidebar item; the shapes in `api.ts`; words in `words.ts`; colours from
      `tokens.css`.
- [ ] What 4.5 asks of a question: a predict open, a check behind its button, options in the block's shuffled
      order, thinking, confidence, *I don't know*, what was thought while reading; a probe's answer showing
      nothing.
- [ ] Side questions and notes; `reply` allowed while a question is open. *Abandon*.
- [ ] *Learn this* on a page and on a file or directory in *Files*: *Start a lesson* with `about` or `sources`
      filled.
- [ ] `tools/yajna-serve/web/check/`: a lesson with every kind of block in the notebook the screens are checked
      on; the list, the lesson at each stage, a question answered. `nix run .#web`, the bundle committed.
- [ ] `tools/yajna/tests/cli/serve.rs`: the routes; a write applied once per `id`; refused without the token;
      refused as an agent.
- [ ] *Verified: ank takes one lesson through, on a phone and on a desktop, with a teacher started by hand.*

*Done when*: `checks.screens` passes with the lesson's screens in it.

### Phase 3. A teacher from the app

*Goal: Start in the app is enough, and a lesson left for a day goes on when it is answered.*

- [ ] The build first, by itself: `saarthi-client` at the hub's commit, the feature `teacher`, `pkgs.protobuf`
      in the flake's package and dev shell and `protoc` on the runners of `ci.yml` and `release.yml`. CI then
      says whether it builds for Windows; where it does not, that target is built without the feature. *Done
      when* `nix flake check` and `ci` pass with a `yajna` that links the client and calls nothing.
- [ ] `saarthi` is a name the published text may use: it is taken out of `OURS_ALONE` in `docs/guide/prose.py`,
      which refuses it today in the guide, `docs/*.md`, the plugin, the templates and `nix/`. The machines'
      names stay refused, so the guide's hub is `http://hub.example:7700` and its node `bench1`. ank agreed
      to it on 2026-12-23.
- [ ] `learn/driver.rs`: the trait and `none`; `learn/driver/saarthi.rs` as 4.6 has it, with its runtime;
      `~/.config/yajna/learn.toml`; `learn doctor`.
- [ ] `start` and the app's *Start a lesson* ask the driver; the session's ID goes on the page at once.
- [ ] The rule of 4.6 for a nudge, on the driver's events. Tests with a driver that is a script of events: the
      nudge for an unseen answer, none while the session is busy, the one for a teacher that stopped, one nudge
      from two servers, the rule applied once when a server starts, the fall from a prompt to a resume and to
      *no teacher* with what the hub said; and with a hub's address nobody answers at, a server that serves
      and a lesson that says *no teacher* with why.
- [ ] *Start one*, *Nudge*, and a held request with *Allow* and *Deny*, on the lesson's line. `Resolve` is
      called from that click and from nowhere else: a test reads the module for it.
- [ ] Experiment, with all of the above built and phase 1's script grown again: three whole lessons, each in a
      scratch notebook, started by `yajna learn start` on the machine's node, in `auto`, with the model of
      `learn.toml`, the script as the learner as in phase 1. Predictions to write down first: no request is
      held for `yajna learn`, `git log|show|diff` or reading, and a teacher's scratch commands run or are held,
      and which; from start to `done` each notebook gains the lesson's files and nothing else, no session page,
      no log line, and the owner's memory directory is as it was; `yajna new agent` by a teacher is refused,
      tried by prompting one to; the learner waits no longer for a block than section 5's lesson; a lesson goes
      on after `yajna serve` is stopped and started. The script allows no permission request. D9 is settled by
      what is held.
- [ ] No hub runs in `nix flake check`, so the `saarthi` driver's own check is that experiment's script against a
      real hub. It is run again at every change of the saarthi commit: a line of `AGENTS.md`, **by hand**.
- [ ] `nix/node.nix`: options for the hub's address, the token's file and the node's name, which write
      `learn.toml`; the guide says the token is a secret of the machine, as the yajna hub's are.
- [ ] `docs/reports/<date>-saarthi-handoff.md` for the agent that keeps saarthi. What yajna now depends on: the
      calls of 4.6 and the fields it reads, and the labels `yajna.lesson` and `yajna.notebook`. What it asks
      for: the generated code of `saarthi-proto` committed, so that an app builds without `protoc`; a spawn's
      own allowed tools and system prompt (its apps phase, item 12), which would hold a teacher's lane and keep
      the owner's instructions for working sessions out of it; and whether the phone should show a lesson's
      question, from yajna's routes and event streams.
- [ ] *Verified: ank starts a lesson from the phone, leaves it at a question for an hour, answers, and it goes
      on; then ends the session in saarthi, answers the next question, and it goes on again; then restarts
      saarthi's node on the machine, and it goes on once more.*

### Phase 4. A lesson on a change

*Goal: a review can be learned before it is approved.*

- [ ] `start --from` a review, a phase, a branch or a range; `range` on the page; `diffwalk`, refused outside
      the change; `60-change.md`, tried on a real review and changed by what the lesson shows.
- [ ] The app: `diffwalk` drawn by `diff.tsx`, with *Comment on the review* through the reviews' own route;
      *Learn this change* on a review, on an inbox row and on a range in *Changes*; the lesson's state on the
      review.
- [ ] The teacher raises a thread when the code contradicts its record.
- [ ] *Verified: ank learns one waiting review of this repository and then decides it.*

### Phase 5. The map

*Goal: the notebook knows what was taught, where the code says it, and what changed under it.*

- [ ] The index: `claim`, `claim_edge`, `claim_anchor` from the pages, `claim_evidence` and the quotes from the
      blocks; `SCHEMA` up; `same as` joined when read.
- [ ] Stale: `relocate` taken out of `review/update.rs` into a module both use; current and changed, for lines,
      whole files and pages (4.7).
- [ ] Experiment: the claims of the lessons taken so far, and anchors made at 20 past commits of this
      repository, read at `HEAD`: how many are called changed when the lines only moved or were re-indented.
      Prediction: under one in twenty. More, and the rule is loosened before the screen ships.
- [ ] `learn map`, `learn evidence`; the digest in `brief`; `10-probe.md` says what earlier evidence is for.
- [ ] `/api/learn/map`; the screen of 4.7: areas with what is stale and what has no lesson, a claim with its
      neighbourhood, anchors, place in its lesson and evidence; *Learn what changed* and *Learn this*, which are
      `start --claims` and `start --about`.
- [ ] The extractor: `80-extract.md`, `learn show --prose`, `plugins/yajna/agents/lesson-extractor.md`; the
      server starts it through the driver when a lesson reaches `done` (4.7). Experiment: on the lessons taken so far, what it adds and what it
      wrongly calls the same. Prediction: it finds one to three claims a lesson the teacher did not record and
      joins none that differ.
- [ ] *Verified: ank reads the map after five lessons and says what on it is wrong or useless.*

### Phase 6. Practice

*Goal: what was taught comes to mind when it is not named.*

- [ ] `kind: practice`: its stages, its blocks and refusals (4.9); `start --practice [--claims]`;
      `70-practice.md`, tried and changed as phase 4's fragment is.
- [ ] The app: a problem in the dock with a box for work, *Hint*, *Next problem*, *Give up*; the solution shown
      at the end, and held back by the API until then; *Practise* on the map's selection.
- [ ] Outcomes as evidence on the claims they targeted, on the map and in `learn evidence`.
- [ ] *Verified: ank practises on the claims of three lessons a week after taking them.*

### Phase 7. The prose and the release

- [ ] `docs/guide/src/guides/learn.md` and its line in `SUMMARY.md`, with a real lesson's commands and what they
      printed; *Learn* in `web-app.md`; the skill in `claude-code.md`; `learn.toml` in `reference/config.md`.
      learnharness is credited there for the method's ideas.
- [ ] `docs/learn.md`, the design as built (`Status: current`); this plan marked historical; the parts table and
      section 6 of `docs/architecture.md`; `AGENTS.md`'s tooling list, with `protoc` and the saarthi commit; the
      "it does not run agents" of `docs/guide/src/introduction.md` kept, with the sentence that it asks saarthi
      for a teacher's session.
- [ ] The release, as `AGENTS.md` says. A teacher is given the serving binary by its path, so a machine needs
      this version where it serves, and nowhere else.

### Order, size and risk

| Phase | Size | Rests on | The risk, and what takes it out |
|---|---|---|---|
| 0 | small | | none |
| 1 | large | 0 | the method read by a real session at a notebook's root, not in the mock's directory: its own real lesson |
| 2 | large | 1 | the rhythm of whole blocks on a phone: ank's lesson |
| 3 | medium | 2 | what `auto` holds back in a whole lesson, and whether a teacher keeps its rules to the end: its experiment. saarthi's calls changing under a pinned commit: the handoff, and the script run again at each bump. The build on Windows: CI, before anything rests on it |
| 4 | medium | 2 | a teacher that explains a diff it has not verified: the method, and ank's lesson |
| 5 | large | 2, better after 4 | false alarms of *stale*; an extractor that joins what differs: an experiment each |
| 6 | medium | 5 | problems that can be solved without their target: the method's rule to solve each and try to break it first |
| 7 | small | all | |

## 8. What is left out, and why

- **Text arriving as it is written.** A block arrives whole, some ten seconds after an answer (section 5). A
  lesson's unit is a step that is read, not a chat, so this is spent on nothing until use says otherwise.
- **A saarthi node inside yajna.** Measured to work (section 5): 11.5 MB, no native library, and a teacher
  there has none of the owner's `~/.claude`. ank dropped it for the client alone. It would be one more driver
  with the same calls and another node, with the questions section 5 left: one node a machine, teachers that end
  with the server.
- **A model loop of yajna's own.** yajna has no provider, no tool host and no prompt but the starting sentence.
- **Teachers on another machine.** A teacher writes the files the server serves, so it runs where they are.
- **yajna answering a teacher's permission requests.** D9; the owner answers what `auto` holds.
- **Dictation.** Later, by ank's order; a phone's keyboard dictates into the thinking box today.
- **Interactive demonstrations and drawn figures.** The app shows a file's HTML as text on purpose; running a
  teacher's HTML needs a frame of its own and a decision. Mermaid and real code carry a codebase far.
- **Exercises that are run**: a scratch worktree, a change by the learner, a check that passes. The first new
  kind of block worth adding after the first build, and 4.10 is its shape.
- **Scheduled repetition.** Practice picks by what is stale and least recently exercised; a schedule can come
  when there is evidence to schedule from.
- **A drawn graph of everything.** The map is lists and a claim's neighbourhood. A canvas is worth its cost when
  there are hundreds of claims.
- **Design documents read into the map without a lesson.** The extractor's method would serve; where such claims
  live has no answer yet.
- **Other harnesses.** The skill and the driver name nothing of Claude Code but the session's ID; only it is
  tried.
- **Formulas.** The renderer draws none, and a codebase rarely needs one.

## 9. Open questions

For ank, none of which stops phase 0:

1. **The licence.** This repository states none. The plan copies nothing from learnharness for that reason; if
   yajna is to be AGPL-compatible, say so and the method may quote it.
2. **Are this repository's lessons committed?** It is public, and a lesson holds what its owner got wrong. The
   plan leaves it to a line in `.gitignore`.
3. **Which model teaches.** The measured lessons used `opus`; section 5 has what the first took. `model` in
   `learn.toml` is the setting. A lesson is charged to the account of the machine's saarthi node.
4. **Does a lesson's open question belong in *waiting for you*** on the node's home, beside reviews? The plan
   says no: a lesson waits for nobody but its learner.
5. **saarthi's side**: a notification when the teacher posts while the app is closed, and a native lesson
   screen, are saarthi's to decide; phase 3's handoff gives it what it needs. A teacher is listed on the phone
   among the machine's own sessions, marked by its labels and by who launched it, where it can be watched, and
   typed to, which a lesson does not expect.
6. **`auto` for a teacher, and yajna answering nothing** (D9).
7. **The global file.** Settled: the implementing agent opens the pull request on neusis (phase 0), ank merges.
8. **Should `yajna new agent` and `yajna log` refuse a teacher** (D10), or is saying it enough? The plan
   refuses.
9. **The token.** `~/.config/yajna/saarthi-token` is a plain file, readable by others on the machine; the yajna
   hub's tokens beside it are agenix secrets. The node token made for the embedded node,
   `~/.config/yajna/saarthi-node-token`, has no use now and can be revoked at the hub.
10. **May the published text name saarthi?** Settled: yes (ank, 2026-12-23). Phase 3 takes the name out of the
    rule in `docs/guide/prose.py` and keeps the machines' names in it.
11. **Is the feature on in the released binaries?** The plan says yes where the client builds. It adds `protoc`
    to every build and about 3 MB to every binary, for those who never start a teacher too.

---

## Appendix. Drafts of the three fragments nothing has tried yet

The six fragments a lesson was taught with are in `notes/runs/RUN-20261222-q646wh/doctrine/`. These three are
drafts to start their phases from. They were written after learnharness's ideas and none of its text, and no
session has followed them: each phase tries its own on a real lesson and changes it by what the lesson shows.

### `60-change.md`

```markdown
# This lesson is on a change

The learner is about to decide on a change somebody else made: a review to approve, a phase that closed, the
commits since they last looked. The goal is fixed, and it is not that they know what the diff says. It is that
they could say **what the change does, why it is this way and not another, and what would break it**. An
approval should rest on that.

- **The probe measures the code as it was.** What do they know of the part that changed, before it changed: what
  it did, and why? Their edge there is where the lesson starts. Ask nothing about the change itself yet.
- **Verify before you plan.** Read the whole diff, the phase's page and its goal, the session page of the agent
  that made the change (it says what was decided without asking), the decision record if there is one, and the
  tests. Where the change does something its record does not say, or the record claims what the diff does not
  do, that is a finding: say it in the lesson, in those words, and raise it on the review, under your own name
  (`yajna review comment REV-… --at <path>:<lines> "…"`). You are not the change's advocate.
- **The plan's root is the problem.** What was wrong or missing before? Then the approach taken; what else could
  have been done and why it was not (from the record; where the record does not say, say that it does not);
  each part of the diff that carries the approach; what the tests cover and what nothing covers. Leave the
  mechanical parts out of the map, a rename, a reformatting, and say that they are there.
- **Show the change.** A `diffwalk` for each part that matters: the lines, and what to see in them. A part of a
  diff is understood when they can say what it replaced and why the old would not do.
- **The checks are a reviewer's.** Which of these inputs takes the new branch? What does this do to a page made
  before it? Which test fails if this line goes? What did this cost?
- **End with what is theirs to decide**: what the change rests on that neither you nor a test verified, and the
  threads you raised. Do not tell them to approve, or not to.
```

### `70-practice.md`

```markdown
# Practice

This is not a lesson. The learner was taught these things; you add nothing to them. What you change is whether
they come to mind when nobody names them. After a lesson a thing comes to mind in one situation, the lesson's.
Practice puts it in others.

**What makes it practice.** The thing you are exercising is not in front of the learner when the problem
arrives, and only the situation can bring it back. A check in a lesson asks about what was said a minute ago;
your problems ask for what was said a week ago, unprompted. So:

- **Never name the target.** The statement is a situation. If it says which idea applies, the work is done for
  them.
- **Change the surface every time.** A thing asked again in the same dress is remembered, not retrieved. After a
  miss, the retry comes later and looks different.
- **Alternate.** Never two problems in a row on one claim: switching is what clears the mind, and that is the
  point.

**Three demands, in this order for any one claim.** *Recall*: one decision, a new situation, short. *Tell
apart*: two situations that look alike and are not, where one feature decides. *Compose*: a chain of claims run
whole. What cannot be recalled cannot be told apart; when a later one fails, go back one.

**Posing.** Pick the weakest claim not yet shown, by the evidence `yajna learn brief` gives you; old outcomes say
where to look, not what is so today. Then:

1. Write the problem. In a codebase the situations are at hand: what does this command print; which function
   answers this request, and what does it call; where would this change go; this patch breaks one decision,
   which; what stops working if this line goes; here is the behaviour, which decision made it so.
2. **Solve it yourself first, by doing it**: run the command, read the call, apply the patch in your head against
   the tests. The `solution` you commit is what you found, not what you expect.
3. Try to break it. A problem that can be solved without its target teaches the way around. Fix it or drop it.
4. Post it, and wait. They work in a box; each `attempt` comes back to you. Whether one claims an answer is in
   its words.

**Help is metered.** What you reveal cannot be taken back, and they can always think longer. From their work,
find the first thing they could not do, or did wrongly, and answer only that, one rung a request:

| Rung | You give |
|---|---|
| 0 | where to look again: "read the second given" |
| 1 | what kind of situation this is, no claim named |
| 2 | the neighbourhood: "something about how the index is keyed" |
| 3 | the claim, named; the doing is still theirs |
| 4 | the move, outlined |
| 5 | the step, worked |

Being stuck on *what is asked* is not a rung: repair the statement at once, in full. And the stall is often
earlier than where they are grinding: a right execution of the wrong idea needs "check what you assumed", not a
correction.

**A claimed answer.** Wrong: say so, point at the first place it breaks, give the smallest nudge, and wait
again. A failed attempt never ends a problem and never earns the solution. Right: say so, and name in a line what
carried it. End a problem (`conclude`) when it is solved, or when they give it up. Then stop: the next problem
comes when they ask for it, and until then they may ask about the one just done; answer that briefly, and do not
teach beyond it.

**The session.** Open with one to three easy recalls on the weakest claims nearby, to wake the area and to find
their level. Run the body alternating, harder on a clean success, the same on one that needed hints, easier on a
miss. Before you post `done`, retry every miss and every problem that took rung 3 or more, on a new surface.
```

### `80-extract.md`

```markdown
# Reading a lesson for what it established

You did not teach this lesson. You read it afterwards, so that what it established is on the map whether or not
its teacher wrote it down.

- **Your source is the teacher's prose** (`yajna learn show LSN-… --prose`) and nothing else. What the learner
  said is not a source, and neither is what you know.
- **A claim is one statement the prose asserts**, in words that are true with the lesson taken away: no "as we
  saw", no "this", a subject that is named. One claim, one statement; a sentence with "and" in it is usually
  two.
- **`rests on` is what the prose derived it from**: the claims that together give this one, as the teacher put
  it. Not what you could derive it from.
- **`at` is where the prose pointed**: a walk's lines, a page it linked. Add no anchor the lesson did not show.
- **Add, never change.** The teacher's own claims stay as they are. Add the claims the prose makes that are not
  among them, and the `rests on` between claims that the teacher left out.
- **`same as` joins this lesson's claim to an earlier lesson's** (`yajna learn map --json --area …`) only when
  the two say one thing: each true exactly when the other is. Near is not the same; when in doubt, leave them
  two. A wrong join hides a difference from everyone after you; a missed one costs a duplicate.
- Say at the end, in one line, how many claims you added and how many you joined.
```
