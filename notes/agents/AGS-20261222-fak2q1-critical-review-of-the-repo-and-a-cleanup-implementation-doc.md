---
id: AGS-20261222-fak2q1
type: agent_session
schema_version: 1
title: "Critical review of the repo and a cleanup implementation doc: what still makes sense, what to lean out, and what to unify across the CLI, TUI, web app, docs and guides"
model: "claude-fable-5-2"
harness: claude-code
session_id: cf8de8a0-9b6d-4ab8-9127-4a6955d76b7d
host: rogue
started: 2026-12-22T13:57+00:00
active: 2026-12-22T14:23+00:00
finished: 2026-12-22T14:38+00:00
created_entities: [EXP-20261222-fdfkad, RUN-20261222-fdqk04, RUN-20261222-ffcmc8, REV-20261222-fdcsgm]
edited_entities: []
outcome: done
created: 2026-12-22
author: agent:claude
---

## Task
ank asked for a critical review of this repo's current state: what still makes sense, what
is no longer useful, how the code can be leaner and better designed without losing
functionality, and what to unify across the user-facing surfaces (CLI, TUI, web app, docs,
guides). Nothing is to be implemented here; the deliverable is an implementation document
for a capable agent, refined by experiments where a claim needs measuring. The brief is
`docs/cleanup.md` (ank's, untracked).

## What happened
- Opened [[REV-20261222-fdcsgm]] for this work (outside any phase; nothing is committed, so
  its range is empty until ank commits).
- Read the README, AGENTS.md, the architecture outline, the ADR index, the project page and
  the command tree myself, then started six read-only audits with fresh contexts, one per
  slice: the CLI crate's internals; the server and web app; every piece of prose; the CLI
  and menu used as a new user would, in a scratch notebook with its own XDG directories; the
  schemas, templates, Neovim plugin, protocol package, flake and CI; and this notebook's own
  phases, experiments and open questions. Their findings were spot-checked before use.
- [[EXP-20261222-fdfkad]]: before recommending a check of the prose against the binary,
  measured whether one can be precise. Two runs; concluded as a draft, positive.
- Walked the web app in a browser (Playwright) at 1280 and 390 px against `yajna serve` on
  this notebook, port 8799, started and stopped by me. A hand session, not a run: the
  screenshots stayed in the session's scratch directory.

- Wrote the evidence as `docs/reports/2026-12-22-cleanup-audit.md` (eight sections, each
  finding with its file and line, the ones I checked again marked) and the plan as
  `docs/cleanup-plan.md`: the verdict, four moves, fourteen decisions that are ank's each
  with a recommendation, rules for the implementing agent, seven phases with what "done"
  means, a standard for words, the command line, the app and the prose, and what not to do.
- Found on the way and put first in the plan: commenting on a line in the Changes view
  very likely crashes the app (`changes.tsx:435` reads a list the server now pages); the
  public guide prints a tailnet host name; the installable binary is v0.19.0.
- Had the plan read by an agent with a fresh context against the code before reporting. It
  found seventeen problems, all of which held when I checked them, and the plan was
  revised for each. The ones that mattered most: a cargo test cannot read `docs/` under
  Nix (the crane source is `tools`, `schema`, `templates`, `plugins`), so two of my checks
  were in the wrong place; grouping the top-level help would have emptied the generated
  reference and my own drift script, which parse `--help`; phases 2, 3 and 4 are not
  independent as I had written; three Xet experiments I told an agent to conclude are
  approved pages whose conclusion is ank's; and my audit repeated the tailnet host name
  that it reports the public guide for printing (removed). It sampled 45 of the audit's
  file-and-line claims: 43 held, two were corrected.

Decided without asking:
- The document goes in `docs/cleanup-plan.md`, beside ank's brief `docs/cleanup.md`.
- No phase pages were created for the plan; the document names the phases and leaves
  creating them to ank's go-ahead, since which parts to take up is his decision.
- The evidence went into a second file under `docs/reports/`, so the plan stays readable
  and the implementing agent still has every file and line.
- The review has no pre-review recorded: nothing is committed, so `REV-20261222-fdcsgm`
  has no diff for a pre-reviewer to read. The fresh-context read of the plan stands in.
- Nothing was committed.
