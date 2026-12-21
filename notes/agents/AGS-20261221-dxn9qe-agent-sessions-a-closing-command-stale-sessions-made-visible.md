---
id: AGS-20261221-dxn9qe
type: agent_session
schema_version: 1
title: "Agent sessions: a closing command, stale sessions made visible, the log-day check no longer masked by a forgotten session, and skill guidance to close stale sessions"
model: claude-opus-5-5
harness: claude-code
session_id: 98b826a5-8997-48d7-8bb1-ef05b362666e
host: rogue
started: 2026-12-21T12:40+00:00
finished: null
created_entities: [EXP-20261221-dxqex6, RUN-20261221-dxz5y4]
edited_entities: [AGS-20261106-3rsrt0, AGS-20261118-evfr2m, AGS-20261118-j1t1bw, AGS-20261216-c00qf2, AGS-20261216-dh6tme]
outcome: pending          # done | failed | aborted | pending
created: 2026-12-21
author: agent:claude
active: 2026-12-21T12:57+00:00
---

## Task
ank asked how the web app labels agent sessions pending or done, then: build the fixes
proposed (a closing command, stale sessions made visible, the log-day check no longer masked
by a forgotten session, a one-time cleanup) and skill guidance so agents check for stale
sessions and close them.

## What happened
- The label is the page's own `outcome:`, written `pending` by `yajna new agent` and changed
  only by hand. Across seven notebooks 89 of 291 sessions were pending, most of them finished
  work never closed.
- The author's log cannot tell sessions apart (one file a day for every `agent:claude`
  session), so I ran EXP-20261221-dxqex6 before deciding: RUN-20261221-dxz5y4 found the
  page's own last commit within a day of `finished` for 91%, the author's log for 8%. Its
  transcript criterion was a mistake in my plan: a transcript dates a conversation, not a
  session.
- Decided without asking: validate and serve stay free of git (ADR-0052), so the page carries
  `active:`, moved forward by `yajna log`; stale after 3 days; stale is not a validate
  problem; `--session` is an option, not a positional ID, so the closing line needs no
  quotes. Proposed as ADR-0057.
- Built `yajna agent finish` and `yajna agent stale`, `active:` on `yajna log`, the stale list
  on `yajna new agent`, `stale` in the site and the app, the log-day check ending a pending
  session 3 days after its last activity, and the skill's guidance to close stale sessions
  (0.65.0).
- Closed this notebook's five stale sessions as `done`, each read first. Two were mine from
  2026-12-16. AGS-20261216-dh6tme's page stopped at stage 3, so I added stages 4 to 6 and
  dated it from the acceptance's last log line (2026-12-17 23:56), not from its page.
- Closing them uncovered 17 days in five notebooks that only a forgotten open session had
  covered (9 in yajna). ank chose to check from 2026-12-21 on (`CHECKED_FROM`, in ADR-0057).
  The test needed a day long after another, so `$YAJNA_NOW` now replaces the clock for
  tests. With it, all eight notebooks validate under 0.65.0.
