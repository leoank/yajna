# ADR-0057: A session says when it was last active, is closed by a command, and is stale after three quiet days

Status: accepted (ank, 2026-12-22)
Date: 2026-12-21
Amends: the session page (`schema/agent_session.json`, `templates/agent_session.md`), the
log-day check of `conventions.rs` (every day an agent logged has a session running)
Builds on: ADR-0052 (the index by content)
Rests on: EXP-20261221-dxqex6
Decided by ank on 2026-12-21: a closing command, stale sessions made visible, the log-day
check no longer masked, and agents told to close stale sessions

## Context
A session page's `outcome` is `pending` until its agent edits it by hand, and nothing reminds
it to. On 2026-12-21, 89 of 291 sessions in seven notebooks were `pending`, most of them
finished work. The app shows the field as it is, so "pending" mostly means "never closed".

`validate` counts a `pending` session as running until today, so that every day its author logs
has a session. Every session of `agent:claude` in a notebook writes the same daily log file, so
one forgotten session covers every later day that author logs, and the check stops catching
anything for that author.

EXP-20261221-dxqex6 measured what marks a session's end on 290 closed sessions:
- the last commit to the session page is within a day of `finished` for 91%;
- the author's last log line is for 8%, and is more than 3 days late for 87%.

`validate` and `serve` are kept by content (ADR-0052) and read no git, so the signal has to be
in the page.

## Decision
1. **`active:` on the session page**: the time the session last did something, an optional
   date-time in the schema.
   - `yajna log` sets it on the caller's own session: the newest `pending` session of the
     same author whose `session_id` is the harness's (`$YAJNA_SESSION_ID`, else
     `$CLAUDE_CODE_SESSION_ID`). Without a session ID it touches nothing.
   - A session's **last activity** is the latest of `started`, `active` and `finished`.
2. **A session is stale** when it is `pending` and its last activity is more than 3 days old.
   - The site and the app show `stale` where they showed `pending`.
   - `yajna agent stale` lists the stale sessions.
   - `yajna new agent` names them after it creates the page.
   - It is not a `validate` problem: validate would then fail by the calendar, and every
     notebook would fail at once.
3. **`yajna agent finish [--session AGS-…] [--outcome done|failed|aborted] [--at TIME] [TEXT]`**
   closes a session.
   - It sets `outcome` (default `done`) and `finished`.
   - Without `--session` it closes the caller's own session (as in 1). The ID is an option,
     not an argument, so the closing line needs no quotes.
   - `finished` is `--at` when given. For a stale session it is its last activity, or the
     last commit to its page when that is later. Only this command reads git, to date
     sessions older than `active:`. Otherwise it is now.
   - With TEXT it writes the closing log line, naming the session.
   - Editing the fields by hand stays valid.
4. **The log-day check**: a `pending` session runs from `started` until its last activity
   plus the 3 stale days (no later than today), not until today. The check covers days from
   2026-12-21 on. Closing forgotten sessions uncovered 17 earlier days in five notebooks (9 in
   yajna, 3 in neusis, 2 each in sandhi and anvesana, 1 in saarthi) that only an open session
   had covered. A session page written for them now would be invented, so ank chose to check
   from this decision on.
5. **The skill** tells an agent:
   - to close its session with `yajna agent finish`;
   - to log at least once a day while a session runs;
   - at the start of a task, to look at `yajna agent stale` and close each stale session from
     its page and log: `done` when they show the work finished, `aborted` when they show it
     was left. It asks the author when it cannot tell, and never closes a session it has
     reason to think is still running elsewhere.

## Consequences
- Each `yajna log` by an agent with a known session writes two files: the log and its own
  session page.
- Tests and examples may set `$YAJNA_NOW` to stand on a later day; it replaces the clock
  wherever the notebook's time is read.
- Sessions older than this change have no `active:`. They are stale 3 days after `started`
  until someone closes them, and `finish` dates them from git.
- A session idle for more than 3 days that then logs again is live again. The log-day check
  then covers its quiet days only if `active:` moved within 3 days of them.
- A harness that gives no session ID keeps working as before. Its sessions turn stale 3 days
  after their start unless closed.

## Alternatives
- **Read git in validate and serve** for the page's last commit. It is the best signal
  measured, but it breaks the content-keyed index, misses uncommitted work, and needs a
  repository.
- **The author's last log line.** It is free, but it is 3 days late for 87%: it is the cause of
  the masking, not a cure.
- **Stale as a validate problem.** It forces cleanup, but makes a passing commit fail days later,
  and fails every notebook the day it ships.
