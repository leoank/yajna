---
id: AGS-20261222-r8r7ez
type: agent_session
schema_version: 1
title: "Learn plan: yajna as a saarthi app, launching teacher sessions through the hub's API instead of saarthi ctl"
model: claude-fable-5-2
harness: claude-code
session_id: f9d94a1f-3c20-479c-b664-7349059593fa
host: rogue
started: 2026-12-22T22:05+00:00
active: 2026-12-22T23:43+00:00
finished: 2026-12-22T23:49+00:00
created_entities: [EXP-20261222-r9v5yp, RUN-20261222-ra198f]
edited_entities: []
outcome: done
created: 2026-12-22
author: agent:claude
---

## Task
ank, on the plan of [[AGS-20261222-pxjbfy]] (`docs/learn-plan.md`): read saarthi's documents and experiments, and
use saarthi's API directly to launch the teacher's session as an "app", not `saarthi ctl`; ank mints a token for
`yajna-rogue`.

## What happened
- Read saarthi's guide for apps and for an embedded node, its client crate, the control service's protos, its phase
  on apps (`PHS-20261126-f3e51h` there) and the decisions and experiments it rests on.
- **Asked ank two things** (2026-12-22): the client token will be at `~/.config/yajna/saarthi-token`; and the
  teacher's sessions run **on a saarthi node that yajna embeds**, not on the machine's own node. I had recommended
  the machine's node, and said that embedding is yajna running agents.
- [[EXP-20261222-r9v5yp]], its predictions written before any call with the new tokens: a small Rust program
  (`notes/runs/RUN-20261222-ra198f/app/`) that embeds a node with `saarthi-node` and makes each call the plan's
  driver needs with `saarthi-client`.
- Found before the tokens came, from building it: it builds in saarthi's dev shell in 39 s and not in yajna's
  (no `protoc`, no libtailscale, no libghostty-vt); it compiles `yajna-serve` 0.64.4 a second time, the commit
  saarthi pins; the binary is 48 MB against 3.4 MB with the client alone. The build ran before the prediction
  about it was rewritten for the embedded node, so that one is a finding, not a prediction met.
- ank added both tokens and made saarthi's node embeddable without its heavy parts (saarthi 0.28.10, `f4aa680`,
  its ADR-0094). The program moved to that commit with `default-features = false`, and P6 was written again
  before the build: 11.5 MB, 26 s, `protoc` all that yajna's dev shell lacks.
- [[RUN-20261222-ra198f]], three attempts. The first met a mode name the node does not take (`default`). The
  second showed that `uname -m` needs no permission, and that my script's signal went to a shell around the
  node, so two test nodes of mine ran on with the one token until I stopped them. P9 (the unasked mode) and P10
  (the node started again) were added between attempts, each before the attempt that asked it. The third
  answered every prediction. [[EXP-20261222-r9v5yp]] is concluded as a draft, positive.
- `docs/learn-plan.md` written again where it concerns the teacher's driver: section 1, the decisions (ank's
  three on who starts a teacher and where; D4; a new D9), 4.4 to 4.6, section 5, phases 0, 3 and 7, what is left
  out, and the open questions.

## Decided without asking
Each is a proposal in the plan, and ank's to change:

- **A teacher runs in `auto`, and yajna answers no permission request by itself** (D9): the owner answers what
  the mode holds, in the lesson. `manual` with yajna allowing by rule would also hold the scratch commands a
  teacher tries a claim with.
- **One node a machine**: whichever `yajna serve` gets the state directory's lock hosts it, and another is a
  client of the hub only.
- **A teacher is told the serving binary by its path**, not `yajna` on its `PATH`.
- **The feature `teacher` is on by default**, off only where the node does not build; the plan asks ank whether
  released binaries should carry it.
- **The nudge is decided by the hub's `Busy` and `Idle`**, with no timer, and the session's ID is fixed at the
  spawn.
- The variable naming the hub's Claude account in the run's script is `CLAUDE_ACCOUNT`: `yajna run record`
  refuses one that looks like a credential.

## Left for ank
- Approve or change the conclusions of [[EXP-20261222-q5wbnn]] and [[EXP-20261222-r9v5yp]], and D1 to D9.
- The two token files are plain and readable by others on the machine (mode 644).
- The hub still lists the test sessions of this run as ended ones, labelled `experiment=EXP-20261222-r9v5yp`.
- Nothing is committed.
