---
id: AGS-20261223-10pjfc
type: agent_session
schema_version: 1
title: "Build learn, phases 0 to 3 of docs/learn-plan.md: lessons in the CLI, the app and through saarthi"
model: claude-opus-5-6
harness: claude-code
session_id: 3fb01a58-864f-4468-9fe3-47a43668f48e
host: rogue
started: 2026-12-23T00:55+00:00
active: 2026-12-23T03:08+00:00
finished: null
created_entities: [PHS-20261223-10qawk, PHS-20261223-10qsd1, PHS-20261223-10r81m, PHS-20261223-10rpek, EXP-20261223-1g8dz9, RUN-20261223-1g8ebt, EXP-20261223-21xxc2, RUN-20261223-21xy9x, REV-20261223-117nhq, REV-20261223-1j3awd, REV-20261223-1y99vg, REV-20261223-2fcgc3]
edited_entities: [PRJ-0001, RUN-20261223-01wyme]
outcome: pending          # done | failed | aborted | pending
created: 2026-12-23
author: agent:claude
---

## Task
ank asked to read `docs/learn-plan.md`, the plan written by an earlier session for an implementing agent, and build
it, asking where something is unclear or theirs to decide.

Asked before the work, and answered by ank:

- **How far**: phases 0 to 3, then stop, so that the lessons ank takes shape phases 4 to 6.
- **Git**: commit to `main`, no push. Whether the driver's client builds on Windows waits for ank's push.
- **Lessons in git**: this repository ignores `notes/lessons/`, all but `notes/lessons/method/`.
- **The driver in the released binaries**: on by default.

## What happened
- Phase 0 ([[PHS-20261223-10qawk]], 0.71.0): `LSN` is a page type; ADR-0062, 0063 and 0064, proposed; neusis pull request 101.
- Phase 1 ([[PHS-20261223-10qsd1]], 0.72.0): `yajna learn`, its method and refusals, the teacher's skill, the rules, `validate`. One
  real lesson taught with it, [[EXP-20261223-1g8dz9]].
- Phase 2 ([[PHS-20261223-10r81m]], 0.73.0): lessons in the app.
- Phase 3 ([[PHS-20261223-10rpek]], 0.74.0): the driver, `learn.toml`, `learn doctor`, the home-manager options, the handoff to saarthi.
  Three lessons started and woken by yajna, [[EXP-20261223-21xxc2]].
- Two agents pre-reviewed the four phases: seventeen threads and then sixteen, each answered. The second
  pass on phases 2 and 3 reopened three and found two more; their fixes have not been read by another agent. What they found that mattered: an
  agent could write the learner's side, a last answer could be deleted from a file an editor had saved, a teacher's block
  could go unshown, a token put in the wrong place was printed.
- A second run of phase 3's script met the five-hour limit of the Claude account that rogue's saarthi node uses. My lessons
  spent from it: six whole or partial ones with `opus`.

## Decided without asking
- The version goes up with each phase; nothing is tagged or pushed.
- Work and notes are committed apart, and the fixes from a pre-review in a commit of their own that both its phases claim.
- A server that runs in an agent's session takes no answer and no yes to a permission request. The plan had said so of the
  commands and not of the app.
- Where the plan was silent, what I chose is in each phase's notes.
- `docs/learn-harness.md`, `docs/cleanup.md`, `notes/scratch.md`, the saarthi handoff of 2026-12-17 and one review page had
  changes of ank's or another session's before I began; I left them uncommitted.

## Left for ank
- Phase 3's script against the real hub, whole, with the driver as it is now: `nix develop -c notes/runs/RUN-20261223-21xy9x/run.sh` with
  `APP_TOKEN_FILE` set, once the account's limit is reset. Or ask an agent to.
- `git push`, which lets `ci` say whether the client builds for Windows, and with it the last item of phase 3 that is not ank's.
- The two *Verified* items, of phases 2 and 3.
- The four reviews, the three decisions, two experiments' conclusions, neusis's pull request 101.
- `~/.config/yajna/learn.toml` on rogue, which I did not write, and `chmod 600` on the token beside it.
