---
id: PHS-20261223-10rpek
type: phase
schema_version: 1
title: "Learn 3: a teacher from the app"
project: PRJ-0001
status: active
since: acc40637f06fc1001bdc07f0244d1c5ce337beee
until: null               # the commit it finished at: yajna phase done
commits: [9aff3823388fbb966d5e08a0775f56d336009e34, 0ebd3ad3cc2d88e4329566e07f2ce6c9b944fbf2, 1fed17635b87f1537fc42b3244f8d688a0e0e147, e82c8aefc4aa95423358bb72c1de3bd281fb33fb, 4279ab74f97836642078fd70f3dcc250c42290b2]
created: 2026-12-23
author: agent:claude
tags: []
---

## Goal
Start in the app is enough, and a lesson left for a day goes on when it is answered.

Phase 3 of `docs/learn-plan.md`, whose section 7 the items are from; the design is its section 4.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.

- [ ] The build first, by itself: `saarthi-client` at the hub's commit, the feature `teacher`, `pkgs.protobuf`
      in the flake's package and dev shell and `protoc` on the runners of `ci.yml` and `release.yml`. CI then
      says whether it builds for Windows; where it does not, that target is built without the feature. *Done
      when* `nix flake check` and `ci` pass with a `yajna` that links the client and calls nothing.
- [x] `saarthi` is a name the published text may use: it is taken out of `OURS_ALONE` in `docs/guide/prose.py`,
      which refuses it today in the guide, `docs/*.md`, the plugin, the templates and `nix/`. The machines'
      names stay refused, so the guide's hub is `http://hub.example:7700` and its node `bench1`. ank agreed
      to it on 2026-12-23.
- [x] `learn/driver.rs`: the trait and `none`; `learn/driver/saarthi.rs` as 4.6 has it, with its runtime;
      `~/.config/yajna/learn.toml`; `learn doctor`.
- [x] `start` and the app's *Start a lesson* ask the driver; the session's ID goes on the page at once.
- [x] The rule of 4.6 for a nudge, on the driver's events. Tests with a driver that is a script of events: the
      nudge for an unseen answer, none while the session is busy, the one for a teacher that stopped, one nudge
      from two servers, the rule applied once when a server starts, the fall from a prompt to a resume and to
      *no teacher* with what the hub said; and with a hub's address nobody answers at, a server that serves
      and a lesson that says *no teacher* with why.
- [x] *Start one*, *Nudge*, and a held request with *Allow* and *Deny*, on the lesson's line. `Resolve` is
      called from that click and from nowhere else: a test reads the module for it.
- [x] Experiment, with all of the above built and phase 1's script grown again: three whole lessons, each in a
      scratch notebook, started by `yajna learn start` on the machine's node, in `auto`, with the model of
      `learn.toml`, the script as the learner as in phase 1. Predictions to write down first: no request is
      held for `yajna learn`, `git log|show|diff` or reading, and a teacher's scratch commands run or are held,
      and which; from start to `done` each notebook gains the lesson's files and nothing else, no session page,
      no log line, and the owner's memory directory is as it was; `yajna new agent` by a teacher is refused,
      tried by prompting one to; the learner waits no longer for a block than section 5's lesson; a lesson goes
      on after `yajna serve` is stopped and started. The script allows no permission request. D9 is settled by
      what is held.
- [x] No hub runs in `nix flake check`, so the `saarthi` driver's own check is that experiment's script against a
      real hub. It is run again at every change of the saarthi commit: a line of `AGENTS.md`, **by hand**.
- [x] `nix/node.nix`: options for the hub's address, the token's file and the node's name, which write
      `learn.toml`; the guide says the token is a secret of the machine, as the yajna hub's are.
- [x] `docs/reports/<date>-saarthi-handoff.md` for the agent that keeps saarthi. What yajna now depends on: the
      calls of 4.6 and the fields it reads, and the labels `yajna.lesson` and `yajna.notebook`. What it asks
      for: the generated code of `saarthi-proto` committed, so that an app builds without `protoc`; a spawn's
      own allowed tools and system prompt (its apps phase, item 12), which would hold a teacher's lane and keep
      the owner's instructions for working sessions out of it; and whether the phone should show a lesson's
      question, from yajna's routes and event streams.
- [x] A lesson says why its teacher stopped, when an error stopped it (ank, 2026-12-23): [[EXP-20261223-e8g2m9]].
- [ ] *Verified: ank starts a lesson from the phone, leaves it at a question for an hour, answers, and it goes
      on; then ends the session in saarthi, answers the next question, and it goes on again; then restarts
      saarthi's node on the machine, and it goes on once more.*

## Notes
- The first item waits for `ci`: `nix flake check` passes, and nothing is pushed, so nobody knows yet whether the client builds
  for Windows. The driver was built with it and not after. If it does not build there, that job and that release target get
  `--no-default-features`, which builds and passes clippy here.
- The experiment is [[EXP-20261223-21xxc2]], [[RUN-20261223-21xy9x]]: three lessons to `done`, nothing held, one nudge for an
  absence and one for a killed session.
- Settled while building:
  - Without a runner there is no driver object: `none` is its absence, and the lesson's line is made from the checkout alone.
  - A server that watches a checkout's lessons holds a shared lock in `.yajna/learn/`, by which `learn start` and `learn doctor` know
    that one does.
  - A hub that could not be reached leaves no mark that the teacher was woken, so it is tried again when the hub is back; a
    refusal does, and the lesson says *No teacher*, why, and *Start one*.
  - `yajna new agent` refuses a teacher before it asks who is calling.
  - `wait` is in `learn.toml` for the machine, and is read by the teacher's own `yajna`.
- Not tried on a real one: *Allow* and *Deny*, since nothing was held in five lessons. The hub's `Resolve` was tried by
  [[EXP-20261223-01h8ry]], and the line and its buttons against a stand-in.
- The driver changed after the experiment, by the two passes of its pre-review (twelve threads on [[REV-20261223-2fcgc3]], all answered, the last five not read again). Its script was run again and met
  the account's five-hour limit: a start and a nudge were seen with the driver of the first pass, a killed session and an absence were not.
  Run a third time with 0.74.1: a killed session, a restarted server, an absence and a refused session page went as they should. One
  lesson reached `done`; two were cut short by their simulated learners ([[RUN-20261223-21xy9x]]). The change after it (4279ab7) is in how
  a stopped teacher's error is read, and that was run against the real hub by `lesson.sh` of [[RUN-20261223-e8g4f4]].
- Why a teacher stopped is read from its transcript's last lines, once for each stop, a second after it. The hub's `last_reply` was
  the shorter way and is not used: at the moment a session is said to be idle it was the reply before, seven times of seven, and
  it does not tell an error from the teacher's own words, which may give an answer away. A teacher started by hand is not
  known to yajna, and its lesson says no reason.
