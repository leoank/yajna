---
id: AGS-20261223-00vmmw
type: agent_session
schema_version: 1
title: "Learn plan: the teacher's driver client-only, on the machine's own saarthi node; and what a teacher is told so it keeps a lesson's rules"
model: claude-fable-5-2
harness: claude-code
session_id: f9d94a1f-3c20-479c-b664-7349059593fa
host: rogue
started: 2026-12-23T00:01+00:00
active: 2026-12-23T00:10+00:00
finished: 2026-12-23T00:14+00:00
created_entities: [EXP-20261223-01h8ry, RUN-20261223-01wyme]
edited_entities: []
outcome: done
created: 2026-12-23
author: agent:claude
---

## Task
ank asked whether dropping the embedded saarthi node, and keeping only saarthi's client crate, would make the learn
feature easier to build. I said yes and what it gives up, and that nothing had yet used the app's token on the
machine's own node, or run a teacher at a notebook's root with the owner's instructions in context. ank: run it
against `rogue` and rewrite `docs/learn-plan.md` for client-only; and the repository's `AGENTS.md`, the global
one, the skill and the plugin may need editing so that a teaching session's rules are kept.

## What happened
- [[EXP-20261223-01h8ry]], predictions first: the app's calls on `rogue`, and three teachers at the root of scratch
  notebooks, differing in which place tells them to open no session page.
- **The harness refused the script as first written**, as undermining oversight: it had the app allow whatever
  permission request a teacher on the owner's node raised, and allow the one the run provokes. I took every
  approval out before any call was made: the run denies the request it provokes, and records and leaves what a
  teacher asks for. The experiment page says so.
- [[RUN-20261223-01wyme]], one attempt, and every prediction held. The app's calls all work on `rogue` with the
  hub's default policies. Of three teachers at a notebook's root, the one nothing told opened a session page
  before its first question; the one the brief told did not; the one only the notebook's skill and `AGENTS.md`
  told did not. [[EXP-20261223-01h8ry]] is concluded as a draft, positive.
- `docs/learn-plan.md` written again for the client alone: the header, section 1, the decisions (ank's two new
  ones, D4, D9, a new D10), 4.4 with where a teacher is told its rules and the words for each place, 4.6, section
  5, phases 0, 1, 3 and 7, what is left out, the open questions. The embedded node stays in section 5 as
  measured and in section 8 as left out.
- I edited none of `AGENTS.md`, the rules, the skill, the plugin or neusis: the plan has the words and the
  phase for each, as the first brief asked for a plan and not the work.

## Decided without asking
Each is a proposal in the plan:

- **`yajna new agent` and `yajna log` refuse a session that is only a lesson's teacher** (D10). ank asked that
  the files be edited; the refusal is mine to add, because the one teacher that went wrong did it with that
  command.
- **The brief is what the feature rests on**, and the skill, `AGENTS.md` and the global file are made to agree
  with it; the global file is ank's to change, and nothing waits for it.
- **`Resolve` is called only from the owner's click** in the lesson, never by yajna itself, here and in the
  experiment phase 3 asks for.
- **One nudge from two servers** is kept by a file in `.yajna/learn/`.
- The brief's rule gains "save nothing to memory": the owner's auto-memory is in a teacher's context on the
  machine's node. Not measured.

## Left for ank
- Approve or change the three experiments' conclusions, and D1 to D10.
- The sentence for the global file in neusis (`docs/learn-plan.md`, 4.4).
- `~/.config/yajna/saarthi-node-token` and its node token `yajna-node-rogue` at the hub have no use now.
- The hub lists this run's sessions on `rogue` as ended ones, labelled `experiment=EXP-20261223-01h8ry`.
- Nothing is committed.
