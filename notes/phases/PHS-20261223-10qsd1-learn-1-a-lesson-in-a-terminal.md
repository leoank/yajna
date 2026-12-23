---
id: PHS-20261223-10qsd1
type: phase
schema_version: 1
title: "Learn 1: a lesson in a terminal"
project: PRJ-0001
status: done
since: 60733c075a1c641eeee76f134cdda30b709ea4a1
until: 02fc83ef9723c03ad6fdb1b32343ad0e194fb2f8
commits: [02fc83ef9723c03ad6fdb1b32343ad0e194fb2f8, a407c16cb35745993cbdc67ce98d3021ef79be06, be9a985e2e15d2161b11231259f8d0aaabbc0140]
created: 2026-12-23
author: agent:claude
tags: []
---

## Goal
A session teaches a whole lesson with `yajna learn`, and a person answers with `yajna learn answer`.
No app. *Done when*: that lesson reaches `done`, and `validate` passes on it.

Phase 1 of `docs/learn-plan.md`, whose section 7 the items are from; the design is its section 4.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.

- [x] `tools/yajna/src/learn/`: `mod.rs` (the commands), `page.rs` (the page's fields and sections, changed as
      text; the claim's lines of 4.7), `blocks.rs` (the kinds table, `schema/learn/<kind>.json` and the envelope
      they share, with a test that table and schemas name the same kinds; append under a lock on the file,
      numbering there; reading; unknown kinds and versions kept), `stage.rs` (the stage read from the blocks,
      and every refusal of 4.2, each a test), `method.rs` (fragments, a notebook's overrides, `learn method`),
      `brief.rs`, `wait.rs` (the shown-up-to number and the lock, in `.yajna/learn/`), `show.rs`.
- [x] The kinds of a teaching lesson: `say`, `walk` (with its quote), `ask`, `quiz`, `recall`, `assess`, `plan`,
      `claim` (the lines, the block, `also`), `reply`, `done`; `answer`, `side`, `note`, `abandon`.
- [x] `start`, `teach` (records `teacher`, `harness`, `session_id`, `host`, `started`; `waiting → open`), `brief`,
      `post`, `wait`, `answer`, `abandon`, `show`, `list`, `method`.
- [x] Who is who (4.1): the teacher's commands as an agent, from the harness when nothing names one; the
      learner's refusing an agent and a harness's session. A teacher's command that finds another session ID
      on the page than its own writes its own. `yajna new agent` and `yajna log` refuse a session that is an
      open lesson's teacher and has no session page of its own (4.4), each a test, with one for a session that
      had a page before it began to teach.
- [x] The method: the six fragments moved to `plugins/yajna/skills/learn/method/`, with section 5's changes;
      `plugins/yajna/skills/learn/SKILL.md`; `yajna skill` writes it beside the `yajna` skill, and
      `checks.skill-current` in `flake.nix`, which compares `skills/yajna` alone today, compares `skills/learn`
      too.
- [x] The rules, now that the command is there: `docs/rules/lessons.md` (who writes which side, that claims are
      lines a person may edit, that lessons are committed by their owner); and the places of 4.4 that tell a
      session what a teacher may not do, each with the words given there: `docs/rules/sessions.md`, the section
      *A session that teaches* in `docs/rules/_skill.md`, and the line in this repository's `AGENTS.md`.
      Assembled into the conventions and the skill (`python3 docs/rules/assemble.py`, `yajna skill`), and so
      into the plugin's copy.
- [x] `validate`: the blocks numbered and each against its kind, noted and not failed when the kind or its
      version is unknown; answers to blocks that asked; committed answers; who wrote which side; the claims'
      form and references; a `done` lesson with `found`.
- [x] A lesson with something open and nothing for 3 days is listed by `learn list` as stale, as a session is.
- [x] `tools/yajna/tests/cli/learn.rs`: a lesson scripted through every stage; every refusal; `wait` returning
      on an answer written by another process, and its time running out; the lock while it waits; two writers
      appending at once; an overridden fragment; an unknown kind kept through a read and a write; `validate` on
      each broken file.
- [x] A lesson run for real, as an experiment with its page and predictions first. An agent cannot start a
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

## Notes
- The real lesson is [[EXP-20261223-1g8dz9]], [[RUN-20261223-1g8ebt]]: to `done` in 5.3 minutes, no post refused, nothing
  changed but its own files.
- Settled while building, where the plan was silent or could not be done as written:
  - A claim's places are `anchors` in its block, `at` being every block's time; it is posted with `at`. A whole file is
    anchored with git's name for its content (`blob`), so that phase 5 can say it changed even when the commit is gone.
  - Of the learn skill, `yajna skill` writes `SKILL.md` alone, and `checks.skill-current` leaves `method/` out: the brief prints
    the method from the binary, and a copy in a notebook would be one that somebody edits without effect.
  - Every teacher's command attaches its session, not `teach` alone; so a session prompted with `wait` takes over too.
  - A claim on a file that is gone since validates when the commit it was read at still has it. It is old, not wrong.
  - `yajna learn show` shows the learner's view, with what the teacher committed to held back as the app will.
  - `--practice`, `--claims`, `--from`, `evidence`, `map` and `--prose` are not there: they are phases 4 to 6.
- The pre-review raised fifteen threads on [[REV-20261223-1j3awd]], fourteen of them mended in one commit after phase 2's.
- Two disagreements the teacher found in this repository are not mended here: the comment at the top of
  `tools/yajna/src/phase.rs` still describes a phase as a range, and ADR-0047's first point does not say that commits before
  the start, and merges, are left out.
