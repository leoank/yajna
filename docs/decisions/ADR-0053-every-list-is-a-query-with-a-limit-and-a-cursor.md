# ADR-0053: Every list is a query with a limit and a cursor, answered as `{items, next}`

Status: accepted (ank, 2026-12-22)
Date: 2026-12-16
Amends: ADR-0041 (the pages API), ADR-0043 (a project's scope)
Builds on: ADR-0052 (the index by content)
Rests on: EXP-20261216-fbm01a (RUN-20261216-fbt1h7, RUN-20261216-ffbyrd), EXP-20261216-c00qxp
Decided by ank in: `docs/reports/2026-12-16-scaling-handoff.md`, D6; and on 2026-12-16:
search lists newest first with ranking on request, and API answers may break (saarthi
changes with them) rather than only grow

## Context
Every list the app reads is built whole and then cut, or not cut at all. `/api/pages`
returns every page of a type (80 k runs at 100 k pages), `/api/tasks` every open
checkbox (80 k), `/api/notebook` loads every entity to count them, search scores every
page before taking the best fifty, and a project's scope computes the membership of
every page per request (EXP-20261216-c00qxp; 200 ms at 100 k in EXP-20261216-fbm01a). The
handoff's rule is that no answer grows with the notebook. Its first proposal was to keep
the shapes and add parameters, for saarthi's sake; ank lifted that constraint.

## Decision
1. **One shape for every list:** `{"items": [...], "next": <cursor or null>, "total": n}`.
   `next` is an opaque string: pass it back as `?cursor=` for the following page; `null`
   on the last page. `total` is given where it is cheap (section 3), else left out.
2. **Every list has a limit**: `?limit=`, 100 by default, at most 500. Nothing answers a
   whole collection.
3. **Cursors are keys, not offsets**: the sort key of the last item (newest first is
   `(created, id)` descending; the log `(date, time, path, line)` descending; tasks
   `(path, line)`), so a page costs the same however deep, and pages added meanwhile do
   not shift what follows.
4. **Counts are kept, not counted.** Per worktree, in the transaction that changes its
   manifest: pages by type, project and status, and open tasks per page. The overview,
   a project's card and `total` read them (0.02 ms in RUN-20261216-ffbyrd).
5. **Search is FTS5 over the parsed pages**, keyed by content like every other parsed
   row and filtered by the worktree's manifest; **newest first by default, by rank with
   `?order=rank`** (ank). Rank costs time linear in the matches in scope (19 ms at 13 k);
   newest first does not (0.4 ms). Its `total` is counted up to 1 000, with `exact: false`
   when the count stopped there. Words match as the starts of words (`escr` finds
   ESCRT); a page whose ID is the whole query comes first. Log lines are searched with
   `?in=log`, in the same shape, newest first.
6. **A project's scope is decided per row shown**, not for the whole notebook: a page with
   `project:` belongs to it; one without is asked of its links when it is about to be
   shown (0.2 ms a row in RUN-20261216-ffbyrd).
7. **Lists inside a page are capped too**: a project's experiments and phases, an
   experiment's runs, a page's backlinks and log mentions come with their first 50 and a
   count; the rest through the list endpoints.

## What changes for clients (saarthi)

| Endpoint | Before | After |
|---|---|---|
| `GET /api/pages?type&project` | array of summaries, all | `{items, next, total}`; adds `experiment`, `limit`, `cursor` |
| `GET /api/tasks?done` | array of tasks, all | `{items, next, total}`; adds `limit`, `cursor` |
| `GET /api/log?skip&limit` | `{total, entries}` | `{items, next, total}`; `skip` removed, `cursor` added |
| `GET /api/search?q&limit` | `{pages, pages_total, log, log_total, outside}` | `{items, next, total, exact, outside}` of pages, `outside` a number and only in a project's scope; `?in=log` for log lines in the same shape; adds `order=rank`, `cursor` |
| `GET /api/reviews` | array, all | `{items, next, total}`; adds `limit`, `cursor` |
| `GET /api/pages/{id}` | `experiments`, `phases`, `runs.rows`, `backlinks`, `log` whole | each capped at 50, with `experiments_total`, `runs_total`, `backlinks_total`, `log_total` |
| `GET /api/notebook` | same shape | same shape; counts from the kept table |
| `GET /api/inbox` | same shape | same shape: what waits for a human, bounded by attention, not by the notebook |

The web app in this repository changes in the same commits.

## Consequences
- The app pages through long lists ("more" at the end) instead of receiving them whole.
- Search no longer finds a word inside an ID or a tag by substring scoring; FTS5 matches
  tokens (and prefixes, `escr*`), with an ID typed whole still put first.
- saarthi's app reads the new shapes when it next updates its yajna.

## Alternatives considered
- **Keep arrays, add `limit` and `cursor` without a default.** No break, but an unbounded
  request is still one parameter away. Rejected once breaking was allowed.
- **Keep arrays, default limit, cursor in a header.** Bounded, but a client that does not
  read the header gets a silently cut list.
- **Offsets.** Simple, but a deep page costs its offset and moves when pages are added.
