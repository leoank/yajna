---
id: AGS-20261222-pxjbfy
type: agent_session
schema_version: 1
title: "Design a learn feature for yajna: learnharness-style teaching of a yajna codebase in the web app, as an implementation doc"
model: claude-fable-5-2
harness: claude-code
session_id: f9d94a1f-3c20-479c-b664-7349059593fa
host: rogue
started: 2026-12-22T20:51+00:00
active: 2026-12-22T21:35+00:00
finished: 2026-12-22T21:43+00:00
created_entities: [EXP-20261222-q5wbnn, RUN-20261222-q646wh, REV-20261222-q5w87f]
edited_entities: []
outcome: done
created: 2026-12-22
author: agent:claude
---

## Task
ank's brief, `docs/learn-harness.md`: add a feature for learning a codebase that has a yajna notebook, taught the way
learnharness (github.com/amosblomqvist/learnharness) teaches, in the web app; richer tools than learnharness's are
welcome; it has to be able to grow with what learning needs. Experiment where needed, implement nothing, and end with
an implementation document for a capable agent. Ask where a decision is ank's.

## What happened
- Read the guide, `docs/architecture.md`, `docs/files-viewer.md`, the decision index and the server and app sources;
  learnharness's method (`docs/teaching-methodology.md`), its prompts, architecture, data format and its Claude Code
  bridge; and saarthi's guide for apps and `saarthi ctl`.
- **Asked ank four things** (2026-12-22), since each changes the design:
  1. Who runs the teacher: *a session, by a skill*, started through saarthi's API for apps, where sessions are kept
     and resumed. yajna still runs no agent.
  2. Where lessons live: in the notebook being learned.
  3. What carries over between lessons: both, the teacher records claims as it teaches *and* a second agent extracts
     afterwards.
  4. The first build, beyond the core loop and code walks: lessons from a change (a review, a phase, a range),
     practice sessions and the map of what was taught. Dictation later.
- Ran [[EXP-20261222-q5wbnn]] before designing on it: a teacher session spawned through saarthi, a mock of the lesson
  CLI and a simulated learner ([[RUN-20261222-q646wh]]). The lesson was taught to its end with no refusal, the next
  block 9 s after an answer, and it went on after a prompt and after a kill and resume. Concluded as a draft.
- The experiment's teacher, checking what it was about to teach, found what may be a defect: `yajna phase claim` of
  an older commit after the phase's review was approved opened an empty review and showed the commit in the
  approved one (it names `resolve_phase_page` in `tools/yajna/src/review/resolve.rs`). I have not checked it; it is a
  todo in `notes/tasks.md`.
- Wrote `docs/learn-plan.md`: the design, what was measured, the phases, and drafts of the three fragments of the
  method no lesson has tried. Added it and the brief to `NOT_DESIGN` in `docs/guide/build.py`, as the cleanup's plan
  and brief are.
- Had the plan read against the code by an agent with a fresh context, and corrected what it found.

Decided without asking, each said again in the document:
- learnharness's prompts are AGPL-3.0 and this repo states no licence, so the method is written anew in our own
  words after its ideas, and credited; nothing of its text is copied.
- yajna reaches saarthi by running `saarthi ctl`, as it runs `git`, not by linking saarthi's client: saarthi's flake
  already depends on yajna's.
- A lesson is a page and, beside it, an appended file of blocks; what carries forward (the claims) is lines of the
  page.
- A teaching session opens no session page: the lesson is its record.
- The experiment's sessions ran under saarthi on `rogue`, labelled `experiment=EXP-20261222-q5wbnn`, and were
  killed when each run ended. They may have shown on the phone.
