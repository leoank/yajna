# ADR-0063: A teacher is started, nudged and resumed by a driver: yajna as an app of saarthi's hub

Status: proposed
Date: 2026-12-23
Source: `docs/learn-plan.md`, its decisions D4 and D9
Rests on: EXP-20261222-q5wbnn (prompt and resume continue a lesson), EXP-20261222-r9v5yp (yajna as an app, on a node it
embeds), EXP-20261223-01h8ry (the same app on the machine's own node)
Builds on: ADR-0062 (a lesson)

## Context
A lesson started in the app needs a session to teach it, and one left at a question for a day needs that session woken when
the question is answered. yajna runs no agent. ank decided that yajna starts teachers through saarthi's API, as an app with
a token of its own, on the machine's own saarthi node.

## Decision
1. **One small interface, two implementations.** `none`, the default: the app says what to type in a session. `saarthi`: yajna
   is a client of saarthi's hub, through the `saarthi-client` crate, and starts, prompts, resumes and watches sessions on this
   machine's node.
2. **`~/.config/yajna/learn.toml` names it**: the hub, the file that holds the app's token, the node, the model. It is a file of
   its own because it names a machine's setup and because an older yajna refuses a table of `config.toml` it does not know.
   The token is read when it is used and never printed, logged or written to a page.
3. **The server nudges, on events and once.** A learner's write, the session going idle or ending, and the server's start each
   ask the same question: is the session idle or gone, and has the learner written what the teacher has not been shown? What
   was nudged for is kept in the checkout under a lock, so two servers nudge once. A teacher that stops again is said to have
   stopped, with the error its turn ended on when its harness marks one, and never with its own last words, which may be what
   the learner is not to see yet (EXP-20261223-e8g2m9).
4. **A teacher runs in `auto` mode, and yajna answers no permission request by itself.** What the mode holds back is shown in the
   lesson; *Allow* and *Deny* there are the owner's click.
5. **The driver is behind the cargo feature `teacher`, on by default** (ank, 2026-12-23). A target the client does not build for
   is built without it, where the driver is `none`.

## Alternatives considered
- **A saarthi node inside `yajna serve`.** Measured to work, and a teacher there has none of its owner's `~/.claude` in context.
  Not taken: `yajna serve` would host what runs an agent, a teacher would end with the server, and a machine would need a rule
  for which server hosts the node. ank dropped it for the client alone.
- **`saarthi ctl`.** yajna would act as its owner's client and read a command's last line for a session's ID.
- **saarthi listening to yajna's events.** A lesson started in a plain browser would wait for nobody.
- **`manual` mode, with yajna allowing by rule what a teacher is meant to run.** It would hold every scratch command a teacher
  tries a claim with, a rule over shell text is easy to get wrong in both directions, and a program that approves an agent's
  requests on its owner's machine is what permission is there to prevent.
- **Off by default in the released binaries.** Smaller; but a teacher could then be started only
  where yajna came from Nix.

## What is not held
*Allow* is the owner's click as far as yajna can tell. A server that an agent started, by its harness's session or its name,
refuses the learner's side and an answer to a request. A server its owner runs takes them from whoever brings its token or
reaches the owner's socket, and an agent that runs as its owner on their machine could do either. That is what ADR-0036 accepts
for reviews. For a permission request it means that `auto` and saarthi's own rules are the guard, and yajna's line in the lesson
is a convenience and not one more.

## Consequences
- The binary grows by some 3 MB. The build needed `protoc` until saarthi 0.30, whose client comes with its generated code.
- yajna and saarthi depend on each other's crates, each at a past commit of the other, with no cycle in cargo.
- From saarthi 0.30 a session has an ID of the hub's beside its harness's. A lesson has the harness's, which is all a teacher
  knows of itself, and the driver alone knows both. One rule outside it knows the form of the hub's, `s_…`: a page that has it, for want of the
  harness's, refuses `wait` and `post` to no session until the teacher's first command puts its own there.
- No hub runs in the checks. The `saarthi` driver is checked by an experiment's script against a real one, run again whenever
  the pinned commit changes.
- A teacher has its owner's instructions in context, which are written for sessions that do work. ADR-0062 says what keeps it
  to a lesson's rules.
