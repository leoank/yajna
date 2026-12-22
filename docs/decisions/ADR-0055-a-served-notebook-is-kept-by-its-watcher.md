# ADR-0055: A served notebook's index is kept by its watcher; the node's home is read from memory

Status: accepted (ank, 2026-12-22)
Date: 2026-12-17
Builds on: ADR-0052 (the index by content), ADR-0049 (the node)
Rests on: EXP-20261216-g2cy0z (RUN-20261216-g2cy6d, RUN-20261216-hf3jzc)
Decided by ank in: `docs/reports/2026-12-16-scaling-handoff.md`, D3 (step 1) and D9 (design)

## Context
After stage 4 every request of `yajna serve` and the node still walked the vault with
`stat` before answering: about 0.4 s at 100 k pages, the floor of every screen. The node's
home page read every page of every notebook and ran `git status` in every worktree on each
load. EXP-20261216-g2cy0z found FSEvents and inotify report every save and a 6 686-file
checkout at 100 k files, with one gap: FSEvents holds back writes through a handle kept
open until it is closed.

## Decision
1. **A notebook `serve` or the node serves is kept by a file watcher** (`notify`, the crate
   the files view already uses) on its vault and its docs directories. An event names a
   path; the next `Index::open` in that process updates those paths alone, with the same
   arbiter as a walk (`stat`, then the bytes, the racy rule). An event it cannot place (a
   directory made, moved or removed, a rescan flag, an error) makes the next update walk.
2. **A walk reconciles** at the start, in the background, and every 5 minutes
   (`YAJNA_RECONCILE_SECS`), for what the watcher missed (a write through an open handle on
   macOS). A request that comes while a walk is under way waits for it.
3. **A request sees every change made before it**: it drops a cookie, a file in a directory
   of yajna's cache that the same watcher watches, and waits for the cookie's event; events
   come in order, so every earlier change has been noted by then (watchman's sync cookie).
   Nothing is written into the notebook. No cookie within 500 ms: the request walks.
4. **The node's home is read from memory** (D9): each notebook's part from its index (its
   projects and active phases, its agents' open sessions, its newest log lines) is kept
   under the worktree's generation and recomputed when it moves; what git says (recent
   commits, worktrees with changes, the inbox's counts) is recomputed for all notebooks at
   once every 30 s in the background, and when the generation moves. Requests read the
   last of each, each notebook on its own thread.
5. **The CLI keeps nothing** and walks, as before (the accepted floor). It does not ask a
   running node to settle (D3 step 2): the walk costs about the same as that call would
   save, and the CLI stays independent of the node.

## Consequences
- At 100 k pages, with `serve` running: the overview 0.02 s, a page 0.03 s, tasks 0.04 s, a
  list of 80 k runs 0.13 s, search 0.19 s (newest first) and 0.24 s (ranked); a page after an
  edit 0.045 s. Before: each 0.4 to 0.9 s.
- A process that serves a notebook holds a watcher per notebook (inotify watches count
  against the user's limit on Linux; one per directory).
- The node's home lists log lines of pages with frontmatter (from the index), where it read
  the log files directly before.

## Alternatives considered
- **Wait a fixed time for events before each request.** Either too short to be sure or a
  cost on every request; the cookie waits exactly as long as the events take.
- **Write the cookie into the notebook.** One watcher would need nothing more, but every
  request would touch the user's repository.
- **The CLI asks the node to settle (D3 step 2).** Saves the CLI its walk when a node runs;
  left for when a measurement says the walk hurts.
