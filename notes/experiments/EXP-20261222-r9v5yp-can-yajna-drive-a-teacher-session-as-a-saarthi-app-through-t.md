---
id: EXP-20261222-r9v5yp
type: experiment
schema_version: 1
title: Can yajna drive a teacher session as a saarthi app, through the hub with a token of its own?
asks: Can yajna drive a teacher session as a saarthi app, through the hub with a token of its own?                # what it asks; with found:, its line in lists
found: "Yes: with a client token and a node token of the app, a program embedding saarthi's node did every call the driver needs, answered its own session's permission request, and resumed a session after the node restarted; 11 MB, protoc the only build input yajna lacks"               # what came of it, written when it is concluded
project: PRJ-0001
status: concluded            # planned | active | paused | concluded | abandoned
outcome: positive             # null | positive | negative | inconclusive | infra
influenced_by: [EXP-20261222-q5wbnn]
created: 2026-12-22
author: agent:claude
protocols: []
materials: []
tags: [learn]
review: approved
approval: {by: ank, on: 2026-12-23}
---

## Question
[[EXP-20261222-q5wbnn]] drove its teacher with `saarthi ctl`, as the owner's own client. ank then asked that yajna
use saarthi's API directly and launch its sessions as an app, with a token of its own, `yajna-rogue`
([[AGS-20261222-r8r7ez]]). saarthi's guide for apps, its client crate and its phase on apps
(`saarthi/PHS-20261126-f3e51h`) say what an app may do; nobody has done it from yajna. What the driver of
`docs/learn-plan.md` would rest on:

Asked where its sessions should run, ank chose **a saarthi node that yajna embeds** (`saarthi-node` as a library, a
node token whose app is the client), not the machine's own node.

1. Can a Rust program with `saarthi-node`, `saarthi-client` and those two tokens run a node of its own and do every
   call the driver needs on it: find the node, spawn a labelled session there, prompt it, wait for a turn's end, list
   its own sessions, resume one that ended?
2. What does the hub say of such a session that yajna does not know today: who launched it, whether it is busy, and
   which session a resume gave?
3. When such a session asks permission for a tool, does the app see the request, and may it answer?
4. What does a session on such a node have in its context: the owner's instructions and plugins, the project's?
5. What does depending on `saarthi-node` cost yajna's build?

## Hypothesis and predictions
Written before the first call with the new token.

- **P0, the node.** An embedded node on a state directory of its own links to the hub within 5 s and is listed as the
  app's (`Node.app` is the client's `you`).
- **P1, the calls.** Each of `ListNodes`, `Spawn`, `Prompt`, `AwaitTurn`, `ListSessions`, `Kill` and `Resume` answers
  `ok` for the client `yajna-rogue` on that node, with the default policies, the spawn naming one of the hub's Claude
  accounts. `ListNodes` says `you` is
  `client:yajna-rogue`, and the session's `launched_by` is the same. If a call is refused, the plan names the policy
  the owner has to add.
- **P2, a session is found by what the app said of it.** `ListSessions` with `launched_by` the app's and the label
  `yajna.lesson=<id>` returns exactly the session spawned, and after a kill and a resume still exactly one, with the
  same ID (a resume is in place, saarthi's `EXP-20261106-62st4b`). If a resume gives a second session, the driver has to
  choose by `parent_id`.
- **P3, the state.** `Watch` filtered to the app's sessions sends the session as `BUSY` within 2 s of a prompt and as
  `IDLE` within 2 s of its turn's end. If so the app's line for the teacher (*writing*, *idle*) and the rule for when
  to nudge can come from the hub instead of from how long the teacher has been quiet.
- **P4, a prompt to a busy session can be held.** `Prompt` with `queue` set, sent while the session works, answers
  `queued`, and the text arrives as the next turn. If not, the driver must wait for `IDLE` before it prompts.
- **P5, permission.** The node's sessions run in a Claude directory of their own, with none of the owner's allow
  rules. Spawned with `permission_mode` `default` and asked to run a shell command, the session's request is in
  `ListPending` as the app sees it, and `Resolve` with `allow` from the app lets the turn go on. This is how a
  teacher would be allowed `yajna learn`.
- **P7, the context.** Such a session has the project's `AGENTS.md` and the skills under the project's `.claude/`,
  and neither the owner's `~/.claude/CLAUDE.md` nor their plugins. If the owner's are there, the node's directory
  is not as apart as its guide says.
- **P8, stopping.** When the node stops, its sessions end, and the hub lists them as ended.
- **P9, the mode a spawn gets unasked.** Added after the first attempt, before the second. The first attempt's
  session, spawned with no mode named, was listed with `permission_mode` `auto`, and `default` was refused as a
  mode (the node takes `acceptEdits`, `auto`, `bypassPermissions`, `manual`, `dontAsk`, `plan`), so P5 is asked with
  `manual`. In `auto`, the same shell command runs with no request held: a teacher's `yajna learn` calls would then
  need no answer from the app, and the app's `Resolve` is for what the mode's own judgement holds back.
- **P10, the node started again.** Added with P9. A node started again on the same state directory has the same ID
  at the hub, and `Resume` of the first session there answers with the same session ID and what it said before
  (asked for the first word it replied, it says `ready`). yajna's server restarts, so its teachers must come back so.
- **The second attempt changed two things, before the third.** In `manual` mode `uname -m` ran with no request: it
  is one of the commands Claude Code takes as read-only, so it was the wrong probe, and P5 and P9 are asked with
  `python3 -c "print(6*7)"`. And the script's signal went to a shell around the node, not the node, which ran on:
  P8 and P10 had no answer yet. The predictions stand as written.
- **P6, the build.** Written again before the run, when saarthi changed under it. The first wording predicted that a
  crate with `saarthi-node` builds only in saarthi's dev shell (`protoc`, libtailscale, libghostty-vt) and compiles
  `yajna-serve` a second time. A build made before that wording was fixed had shown as much: 48 MB, 39 s, saarthi's
  pin of `yajna-serve` 0.64.4 inside. ank then made the node's heavy parts cargo features (saarthi `f4aa680`, its
  ADR-0094). So now: with `default-features = false` at that commit the program builds with neither
  `LIBTAILSCALE_LIB_DIR` nor `LIBGHOSTTY_VT` set, compiles no `yajna-serve`, and is about 10 MB; in yajna's dev shell
  it fails for `protoc` alone, and builds there once `PROTOC` names one.

## Plan
1. A small program, `app/` beside the run's script: one subcommand a call, the hub's address and the token's file
   from the environment, the token never printed.
2. Build it at saarthi `f4aa680` without the node's default features, in saarthi's dev shell with the two libraries'
   variables unset, and in yajna's, for P6.
3. With the tokens ank mints, the node started in the background on a short state directory: `whoami`; a session
   of a small model in a directory of the run's own, labelled; then
   prompt, await, watch, a queued prompt, list, kill, resume, list again; then a second session in `default` mode
   asked to run a command, and its request resolved by the app.
4. The node is stopped at the end, which ends both sessions.

## Success criteria
Each prediction answered from the program's output, kept in the run's directory. A refused call is an answer.

## Runs
Listed from each run's `asks:` and `found:`; metric runs also land in
results.tsv. Notes on the runs as a whole go here.

## Conclusion
A draft by agent:claude, for ank to approve. From [[RUN-20261222-ra198f]], its third attempt.

**Yes.** Every prediction held, P5 once its probe was a command that needs permission, P6 as written again for
saarthi `f4aa680`.

What the plan's driver can rest on:

1. **yajna as an app with a node of its own works with the hub's default policies.** A client token and a node token
   whose app is that client are all the owner sets up. The node links in under half a second and is the app's by the
   hub's word, so the app finds it as the connected node whose `app` is its own `you`.
2. **A lesson's session is found by a label and `launched_by`, and keeps its ID** through a kill, a resume, and a
   restart of the node on the same state directory. The label must be the lesson's alone: the hub keeps ended sessions.
3. **The hub says when the teacher works.** `Watch` gives `Busy` and `Idle` within about half a second, and a
   prompt can be queued behind a turn. The app's line for the teacher and the rule for a nudge need no timer.
4. **Permission is the app's to give.** In `manual` mode the app sees its session's request, with the tool and its
   input, and answers it. In `auto`, what a spawn gets unasked, a plain command ran unasked.
5. **The teacher's context is the project's.** The repo's `AGENTS.md` and skill, none of the owner's instructions or
   plugins: what the teacher is told comes from the repo and from yajna.
6. **Stopping the node ends its teachers, and starting it again brings them back** with what they knew.
7. **The cost to the build is `protoc`.** 11.5 MB and 26 s for the stand-in, no native library.

What it did not measure:

- A real lesson on such a node: whether `auto` holds back any of `yajna learn`'s calls, and what a teacher of the
  plan's model costs there. [[EXP-20261222-q5wbnn]]'s numbers are from the machine's own node, with the owner's settings.
- The hub out of reach, at start or mid-lesson.
- Two nodes with one token, which the second attempt had by accident.
- The hub by its tailnet name, which takes the node's `tailnet` feature and libtailscale.
