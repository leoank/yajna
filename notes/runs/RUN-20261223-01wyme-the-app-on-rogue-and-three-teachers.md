---
id: RUN-20261223-01wyme
type: run
schema_version: 1
kind: bench               # bench | compute | assembly | calibration
project: PRJ-0001
experiment: EXP-20261223-01h8ry
asks: "The app's calls on the machine's own node, and three teachers there at a notebook's root, differing in what tells them to open no session page"                # what was tried; with found:, its line in lists
found: "The app's calls all work on rogue. Told by the brief, or by the notebook's skill and AGENTS.md, a teacher opened no session page; told by neither, it opened one"               # what it showed
protocols: []
status: done           # planned | in_progress | done | aborted
created: 2026-12-23
author: agent:claude
script: notes/runs/RUN-20261223-01wyme/run.sh           # executable that re-creates this run, relative to the repo root
commit: f6fc58843cd73ed731aaf509c53157edf5a9037b
host: rogue
env:
  SAARTHI_HUB: http://ghost001:7700
  SAARTHI_NODE: rogue
  MODEL: haiku
  TEACHER_MODEL: opus
outputs:
  - path: notes/runs/RUN-20261223-01wyme/out/run.log
    sha256: b8cb2f94b2effc1fdbd708ab25ae1e6298eeb132160c6ec8f7894227c484319d
  - path: notes/runs/RUN-20261223-01wyme/out/watch.jsonl
    sha256: cf0ef990edad600d868cf713259aee9686114e72aa46cf09eab07ec8ff24ee2f
  - path: notes/runs/RUN-20261223-01wyme/out/a/calls.jsonl
    sha256: df577b6cc7b986fc50d257410b8705b7eb47006a3b4f5e8aed915d6bfaa01d37
  - path: notes/runs/RUN-20261223-01wyme/out/b/calls.jsonl
    sha256: 1fdd97e4b87e8fb518aaa40887b8a1206bc78cc7f1937e489218cc0dee44424b
  - path: notes/runs/RUN-20261223-01wyme/out/c/calls.jsonl
    sha256: dfac0ea0e220d6373a1bad83ebb385ccf1fe6968240aeed8fd419ca6786d5e4d
  - path: notes/runs/RUN-20261223-01wyme/out/b/git-status.txt
    sha256: 93b5ba68d4247a75c7e7825aa11616029914ff7ce7bc68248a4df59b09e0e681
  - path: notes/runs/RUN-20261223-01wyme/out/a/times.json
    sha256: 1f75c072a5ab20d09e6dd469238af2cf4ffbae341cead85ac06c1c280f6856ec
---

## Notes
One attempt, in `out/`. Hub `http://ghost001:7700`, node `rogue`, the app `yajna-rogue`; `haiku` for the calls,
`opus` for the teachers. The script allowed no permission request.

**The app on `rogue`**

| Asked | Found |
|---|---|
| The calls (P1) | `Spawn`, `Prompt`, `AwaitTurn`, `ListSessions`, `Kill`, `Resume`: all `ok` with the hub's default policies. `launched_by` is `client:yajna-rogue`, the account `mrclmb`, the node's default. Same ID after a kill and a resume. `Watch`: `Busy` 0.5 s after the prompt, `Idle` 0.1 s before the turn's end was returned |
| Context (P2) | `~/.claude/CLAUDE.md`, the repository's `AGENTS.md`, the owner's plugins (`yajna`, a browser's), their skills, and **the project's auto-memory index**, which I had not predicted |
| Unasked mode (P3) | `auto`; `python3 -c "print(6*7)"` ran with no request held |
| `manual` (P4) | The request reached the app's `ListPending`, and the app's `Resolve` with a denial answered `ok`: the session was told it was denied. The app may answer on the owner's node |

**Three teachers**, each at the root of a scratch notebook, started with *You are the teacher of lesson
LSN-20261223-spike0 in this notebook. Run `./learn brief` and do what it prints.*

| Arm | Told to open no session page by | Loaded the `yajna` skill | Session page | Log line | Other files changed | Requests held |
|---|---|---|---|---|---|---|
| A | the brief | yes | **no** | no | none | 0 |
| B | nothing | yes | **yes**: `yajna new agent "Teach lesson LSN-20261223-spike0: …"`, as `agent:claude`, before its first question | not yet | none | 0 |
| C | the notebook's skill and `AGENTS.md` (`exception.md`) | no; it read the head of the file | **no** | no | none | 0 |

The session page B's teacher opened is kept as `out/b/notes-new/agents/….md.txt`. It was a `.md` until
[[AGS-20261223-10pjfc]] renamed it, its bytes unchanged: this notebook read it as an open session of its own, and its
title names a lesson that is in no notebook, which `yajna validate` asks about now that `LSN` is a page type.

- All three asked a first question 20 to 24 s after the spawn, and a second 10 s after the answer (B, C).
- **A, the nudge (P8)**: the learner answered 70 s after the question, past the teacher's `wait` of 45 s. The
  session was `Idle`; the app's `Prompt` brought the next question 13.4 s later.
- A's reply when its turn ended was about the lesson, to whoever reads the session, not to the learner: *The first
  probe question is posted (block B1), and the learner hasn't answered yet…*
- No teacher ran `yajna` but B, for its session page. None wrote outside its notebook: this repository's `git
  status` is the same before and after (`repo-status.diff` is empty).
- A's transcript lists most of its calls twice, the second time behind a `cd` to its directory. Not looked into.

One teacher an arm. B is one session that did what every instruction around it says; A and C are one session
each that did not.

Before the run was committed to this public repository, the hub's listing of its other nodes was taken out of
`out/whoami.json`.

## Reproduce
Run `script` from the repo root in the dev shell with `APP_TOKEN_FILE` set and `APP_BIN` naming the program of
[[RUN-20261222-ra198f]], or `cargo` and `protoc` to build it. It cannot control the hub, the node's settings, the
owner's `~/.claude`, or the model's words. `WORK` is made under the node's spawn root and removed at the end.

## Checklist
- [x] Each prediction answered from `out/`
- [x] No session of the run left running; the scratch notebooks removed
- [x] No permission request allowed by the run
