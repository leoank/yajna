# ADR-0054: `serve` and the node render a classic page when it is asked for

Status: accepted (ank, 2026-12-22)
Date: 2026-12-17
Amends: ADR-0027 (`yajna serve`), ADR-0039 (every worktree served), ADR-0049 (the node)
Builds on: ADR-0052 (the index by content)
Decided by ank in: `docs/reports/2026-12-16-scaling-handoff.md`, D7

## Context
`yajna serve` rendered the whole classic site (one HTML file per page) before it listened,
and re-rendered all of it on the first request after any edit; the node rendered each
notebook's site on its first page request and warmed every site in the background at
start. At 100 k pages `serve` had not started listening after 12 minutes (EXP-20261216-c00qxp
extrapolated hours at 1 M pages).

## Decision
1. **`serve` and the node listen at once.** Nothing is rendered beforehand, and the node no
   longer warms every site.
2. **`/{name}` is rendered when it is asked for**: `index.html`, `log.html`, `tasks.html` and
   one page per entity, by the same functions `yajna site` uses, from the index brought up
   to date by that request.
3. **A rendered page is kept until the worktree changes.** Each worktree's row in the index
   carries a generation, raised in every transaction that changes its manifest; a page is
   kept under the generation it was rendered at, and the whole set is dropped when it moves.
   A page shows other pages (backlinks, log lines that name it, the index's lists), so a key
   by its own content would miss changes elsewhere; the generation is coarse and always
   right. Kept in memory, per served notebook.
4. **`yajna site` still renders every page**, for publishing. Making it incremental is not
   part of this work.

## Consequences
- At 100 k pages `serve` listens after 1.6 s; a page is answered in about the time of one
  `stat` walk (0.6 s), until stage 5's watcher removes the walk from requests.
- The index, log and tasks pages of the classic site are still whole-notebook pages, rendered
  once per generation; the app's lists (ADR-0053) are the paged view of the same things.
- The server writes no site directory any more; `--out` only names a directory of other files
  served beside the pages.

## Alternatives considered
- **A key per page from the blobs it shows.** Exact, but every page would need to know the
  set of pages it reads (backlinks, mentions, lists); the generation costs nothing to keep.
- **Render in the background after start.** Listens at once, but still spends the full
  render on every edit.
