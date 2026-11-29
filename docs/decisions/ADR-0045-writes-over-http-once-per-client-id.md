# ADR-0045: Log lines, todos and new pages over HTTP, applied once per client id

Status: accepted
Date: 2026-11-28
Phase: 3
Builds on: ADR-0036 (the write API over the socket), ADR-0044 (the counter lock)

## Context
ADR-0036 has the per-user service write to notebooks for the phone: "appends and new pages
only, idempotent by a client's id". saarthi's app shows yajna's own web app in a web view,
so that app is the first client, and a phone on a flaky link retries. The service is
started on demand by saarthi's node and stopped when idle, so a retry can reach a new
process. Before this, `yajna log` rewrote the whole day's file to add a line, which loses a
line when two writers add at once, the same race the counters had (EXP-20261128-qdp45p).

## Decision
- `POST /api/log`, `POST /api/tasks` and `POST /api/pages` write a log line, todos and a new
  page with the code `yajna log`, `yajna todo` and `yajna new` use. Never committed, never a
  rewrite of what is there.
- Who may write follows the reviews: the owner's socket, or `--review`'s token and origin.
- The author is the notebook's human (`author` in yajna.toml, else the user's config), not
  `$YAJNA_AUTHOR` or `.yajna/author`, which name an agent and may be in the service's
  environment; a client may name another author.
- Every write carries an `id` the client chose. The ids applied, with the write and its
  answer, are kept a month in a ledger per notebook checkout in yajna's state directory
  (`$XDG_STATE_HOME/yajna/writes/`), read and appended under an exclusive lock. An id seen
  before gets its first answer again (`X-Yajna-Replayed: true`); the same id with another
  write is refused (409); a refused write is not remembered. The app makes one id per
  submit and retries a lost answer or a server error with it, never a refusal.
- In a project's scope (ADR-0043) the project is the write's unless it names another: a log
  line is tagged `[[PRJ-…]]`, so the scope shows it; a todo goes under the project's section.
- `yajna log` appends its lines in one write to a file opened for appending; todos are
  added under a lock on `notes/tasks.md`, as counters are (ADR-0044).
- The app writes a log line from the Log screen and a todo from Tasks, where
  `/api/info` says `write`.

## Alternatives considered
- **Remember ids in memory.** Lost when saarthi stops the idle service between a write and
  its retry.
- **Remember ids in the notebook** (a hidden marker on each log line, a file in `notes/`).
  The record would carry transport noise, and every notebook would grow a file to ignore.
- **An experiment on how long saarthi keeps the service up.** The ledger survives any
  restart, so the answer would not change the design.
- **Commit each write**, as `yajna log --in` does from outside a checkout. The service
  writes into working trees someone may be using (ADR-0036 says it never commits there).

## Consequences
- A phone can log and add todos through saarthi today, through the web view.
- Run-sheet events, the last of ADR-0036's writes, wait for run sheets (phase 2b).
- A reload of a `--review` page loses its token, as for reviews: the boxes then show the
  refusal. On the socket there is no token to lose.
