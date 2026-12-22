---
id: EXP-20261221-dxqex6
type: experiment
schema_version: 1
title: "Which signal marks where an agent session ended: the author's last log line, the last commit to its page, the last commit to what it made, or a log line naming it?"
asks: which signal marks where an agent session ended, so a forgotten one can be told from a live one
found: the session page's own last change marks its end (within a day of `finished` for 91%), the author's log does not (8%); kept in the page as `active:` so validate and serve need no git
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive         # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-12-21
author: agent:claude
protocols: []
materials: []
tags: [agents, sessions]
review: approved
approval: {by: ank, on: 2026-12-22}
---

## Question
A session page's `outcome` stays `pending` until its agent edits it by hand, and many never do:
on 2026-12-21, 52 of 291 sessions across seven notebooks were `pending` and older than a week,
most of them finished work (neusis's aerc setup and ghost001's enrolment, 2026-11-06, end with
closing log lines and were never closed). `yajna validate` counts a `pending` session as running
until today, so one forgotten session covers every later day its author logs, and the check
that a logged day has a session stops working for that author.

To close a session from its own record, warn about a stale one and end its span in that check,
yajna needs a signal for when a session was last active, read from the notebook alone. The
author's log is shared by every session of that author (all of `agent:claude`'s sessions in a
notebook write one file a day), so which signal tells one session from another?

## Hypothesis and predictions
Signals, each the latest time at or after the session's `started`:
- **log**: the author's last log line;
- **page**: the last commit that touched the session page;
- **made**: the last commit that touched a page in its `created_entities` or `edited_entities`;
- **named**: the last log line that names the session's ID;
- **page+named**: the later of page and named.

Measured against `finished` on sessions that are `done`, and against the harness's transcript
(Claude Code's `~/.claude/projects/*/<session_id>.jsonl`, its last write) for `pending`
sessions run on this machine.

- **H1: the page's last commit marks the end.** Agents update *What happened* as they go and
  commit it with their work, so **page** lands within a day of `finished` for at least 80% of
  `done` sessions, and a `pending` session whose page has not been committed for 3 days has a
  transcript idle for 3 days too. If false, commits come late (the human commits days after)
  or never, and **page** is days off or missing.
- **H2: the author's log cannot tell sessions apart.** **log** is days late for most `done`
  sessions of an author who logs most days, so it would keep forgotten sessions live.
- **H3: few log lines name their session**, so **named** is missing for most sessions.
If H1 is true we expect ... ; if false we expect ...

## Plan
1. A script reads every session page in the notebooks this machine checks out (yajna,
   manthan and its project worktrees, neusis, saarthi, nitya, anvesana, sandhi, neelpankh),
   computes each signal from the page, `git log` and the log files, and for `pending`
   sessions finds the transcript by `session_id`.
2. For `done` sessions with `finished`: per signal, the share defined, the median of
   signal − finished in hours and the share within 24 h, and the share more than 3 days late.
3. For `pending` sessions: per signal, which it calls stale (last activity more than 3 days
   before the run), against whether the transcript has been idle for 3 days.

## Success criteria
A signal is fit to mark a session's end if, on `done` sessions, it is defined for at least 90%
and within 24 h of `finished` for at least 80%; and, on `pending` sessions with a transcript, it
calls none stale whose transcript was written in the last 3 days. If no signal meets this, the
closing command takes the time from the agent and stale sessions are judged by age alone.

## Runs
Listed from each run's `asks:` and `found:` (ADR-0056); metric runs also land in
results.tsv. Notes on the runs as a whole go here.

One run, RUN-20261221-dxz5y4, over 12 checkouts on rogue.

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.

*Draft (agent:claude), for review.*
- **H1 holds on `done` sessions:** the last commit to the session page is within a day of
  `finished` for 91% and more than 3 days late for 5%. Agents write the page as they work and
  commit it with their work.
- **H2 holds:** the author's last log line is more than 3 days late for 87%. Every session of
  `agent:claude` in a notebook writes the same daily file, so the author's log cannot tell a
  forgotten session from a live one. That is why one forgotten session masks the log-day check.
- **H3 is false:** 81% of sessions have a log line naming them, within a day of `finished`
  for 79%. Better than predicted, but not enough alone.
- **The transcript criterion tested the wrong thing.** A Claude Code transcript belongs to
  a conversation, which goes on to later tasks (9 to 20 session pages each for the 21
  disagreements), so it cannot say whether one session is over. On the pages themselves,
  56 of 59 `pending` sessions were last changed more than 3 days ago.
- **For the design:** the page's last change is the right signal, but validate and serve are
  kept by content (ADR-0052) and read no git. So the page should carry it: an `active:` time
  that `yajna log` moves forward on the caller's own session, and that `finished` ends. Only
  a closing command may read git, to date a session that predates the field. ADR-0057
  decides it.
