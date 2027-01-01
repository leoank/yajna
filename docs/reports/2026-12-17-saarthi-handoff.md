# Handoff: moving saarthi to the new yajna serve

Status: historical
As of: 0.64.4

Date: 2026-12-17 · for the agent that updates saarthi · written by agent:claude from yajna's
work of PHS-20261216-dh6v39 (yajna 0.55.0 to 0.64.4)

saarthi uses yajna in three places. This says what changed in each, what saarthi has to
do, and how to check it. The reasons are in yajna's ADR-0051 to ADR-0056
(`docs/decisions/` in github:leoank/yajna) and its scaling report and handoff
(`docs/reports/2026-12-16-scaling*.md`); you should not need them to do the work.

## 1. What saarthi uses, and what changed

| Where in saarthi | What it uses | Changed? |
|---|---|---|
| `crates/node` (`changes.rs`) | the `yajna-serve` crate at a git rev (48d053c): `dir_router(roots, render, version)`, `Rendered`, `files::{Root, Watch}` | **No change to that surface.** The crate's version is now yajna's (0.1.0 → 0.64.4), which changes the name of its `outputHashes` entry in the flake |
| the node's `yajna` service: `yajna serve --socket`, relayed to the app's web view | the yajna binary, its HTTP API and its web app | **Yes**: every list in the API changed shape (§3); the web app that renders them changed with it, so the web view needs nothing |
| `flake.nix`: `inputs.yajna` | the yajna package for the node's machines and the `notes` check (`yajna validate` on saarthi's own notebook) | **Yes**, all compatible: saarthi's notebook validates with 0.64.3 (305 pages) |

The Android app reads `/api/notebooks` only (unchanged) and shows everything else through
yajna's own web app in a web view (`Relay.kt`). No native screen reads a list endpoint, so
no Kotlin change is needed for §3. If you find one that does, §3 says what it now gets.

## 2. What to do

1. **Bump the `yajna` flake input** to yajna's current main (0.64.4 or later):
   `nix flake update yajna` (75aef40, 0.64.4, or later). The node's machines get the new
   binary from it.
2. **Bump `yajna-serve` in `crates/node/Cargo.toml`** to the same commit (`rev = "<sha>"`),
   then `cargo update -p yajna-serve` in the dev shell so `Cargo.lock` follows.
3. **Rename the flake's `outputHashes` key** `"yajna-serve-0.1.0"` to
   `"yajna-serve-<new version>"` (for example `"yajna-serve-0.64.4"`) and put in the new
   hash: set it to `lib.fakeHash`, build, and copy the hash the error prints. The crate's
   version used to stay at 0.1.0; it now follows yajna's on every release, so this key
   changes with every bump from now on.
4. **Refresh the yajna skill** in saarthi's repo if it carries a copy
   (`.claude/skills/yajna/SKILL.md`): run `yajna skill` with the new binary. The listing
   rule changed (§5).
5. **Optionally**, migrate the notebook's listed lines (§5): `yajna migrate-lines --dry-run`
   lists three experiment pages (jbnhg2, jz81e0, qbhtsh) whose run lines would move. That is
   ank's call; nothing breaks without it.
6. **Check** (§6), commit per saarthi's own rules, and bump saarthi's version.

Nothing in `changes.rs` should need editing. If the build says otherwise, `dir_router`'s
signature is in yajna's `tools/yajna-serve/src/lib.rs` (`pub fn dir_router(roots:
Vec<files::Root>, render: Render, version: &str) -> Router`), unchanged since 48d053c.
`Config` gained no field saarthi sets; its `refresh` was renamed `site_page`, which matters
only to code that builds a `Config` itself (saarthi does not).

## 3. The API's lists (ADR-0053): what a client now gets

Every list is a window: `{"items": [...], "next": "<cursor>" | null, "total": n}`. Pass
`next` back as `?cursor=` for the following window; `null` on the last. `?limit=` is 100 by
default, 500 at most. `total` is left out where counting would cost (a project's scope,
the log merged across worktrees).

| Endpoint | Before | Now |
|---|---|---|
| `GET /api/pages?type&project` | an array, all of them | `{items, next, total}`; also `?experiment=`, `limit`, `cursor`; newest first |
| `GET /api/tasks?done` | an array, all | `{items, next, total}`; `limit`, `cursor` |
| `GET /api/log?skip&limit` | `{total, entries}` | `{items, next, total}`; `skip` is gone, use `cursor` |
| `GET /api/search?q&limit` | `{pages, pages_total, log, log_total, outside}` | pages: `{items, next, total, exact, outside}` (`outside` a number, in a project's scope only; `exact: false` when the count stopped at 1 000); `?in=log` gives log lines in the same shape; `?order=rank` for the best first, newest first otherwise |
| `GET /api/reviews` | an array, all | `{items, next, total}`, unfinished first, then the newest |
| `GET /api/pages/{id}` | `experiments`, `phases`, `runs.rows`, `backlinks`, `log` whole | each the first 50, with `experiments_total`, `phases_total`, `runs_total`, `backlinks_total`, `log_total`; and `problems`, what `yajna validate` says is wrong with the page |
| `GET /api/notebook`, `/api/inbox`, `/api/home`, `/api/home/waiting`, `/api/notebooks`, `/api/events`, `/api/reviews/{id}` and its writes, `/api/git/*`, `/api/files/*` | | unchanged in shape |

A page's line in any list (`note` on a summary) now comes from the experiment's or run's
own `asks:` and `found:` (§5); before a notebook is migrated it is still the parent's
line.

## 4. What the server does differently (for the node's machines)

- **It listens at once.** `yajna serve` and `yajna serve --socket` no longer render the
  classic site before listening, and write no site directory; a classic page
  (`/{ID}.html`) is rendered when asked for and kept until the notebook changes
  (ADR-0054). A first request after an upgrade builds the notebook's index, which takes
  seconds for saarthi's notebook (about 50 s at 100 k pages).
- **It watches each notebook it serves** (ADR-0055): one file watcher per notebook (on
  Linux an inotify watch per directory of its `notes/`), set up in the background after
  start; requests then read only what changed, and each request waits a few milliseconds
  for a cookie file's event in yajna's cache directory, so it sees every change made
  before it. On a Linux node serving many large notebooks, check that
  `fs.inotify.max_user_watches` covers their directories; a watcher that cannot be set up
  is reported on stderr, and then a request walks the notebook, as before: slower, never
  wrong.
- **Caches** (all disposable, outside the repo, in `$YAJNA_CACHE` or `~/.cache/yajna/`):
  one index per notebook per yajna version, `index-<version>-s<schema>-<key>.sqlite`
  (shared by the notebook's worktrees; versions unused for a day are removed), a git cache
  `git-<key>.sqlite`, and `cookies/`. On a node with little disk, budget about as much
  again as the notebook's markdown for its index (3.4 GB for 4.1 GB at 1 M pages).
- **An invalid notebook is served** (ADR-0052): a page with problems shows them in the
  app instead of taking the server down. Only `yajna export` still refuses one.

## 5. saarthi's own notebook (ADR-0056)

An experiment's and a run's one line moved from the parent page into their own
frontmatter: `asks:` (what it asks; for a run, what was tried) and `found:` (what came of
it; for a run, what it showed). `yajna new experiment` writes `asks:` from the question,
`yajna result` writes a run's `found:`, and nothing is appended to the project or
experiment page any more. `yajna validate` asks a concluded experiment for `found:`, unless
its project page still gives it a line (a notebook not yet migrated). Bare `[[EXP-…]]` and
`[[RUN-…]]` in lists are fine now; a phase under *Progress* still needs its line.
`yajna migrate-lines` moves existing lines into the fields (`--dry-run` first).

## 6. How to check

- `nix flake check` in saarthi: the node builds against the new `yajna-serve`, and the
  `notes` check passes with the new yajna (it did with 0.64.3).
- The node's changes view over a session's worktree (`dir_router`) opens files, shows the
  diff and stages, as before.
- Through the hub, in the app: a notebook opens; the Log screen pages with "Older"; a type's
  list pages with "More" and shows its total; search shows pages and log lines; a review
  opens and takes a comment; the home page's waiting counts appear.
- On a node: `yajna serve --socket` answers its first request promptly after start, and a
  page edited on disk shows the edit on the next request.

## 7. Known gaps on yajna's side (not saarthi's to fix)

- Opening one review takes about 0.5 s, whatever the notebook's size; every other screen
  answers in under 0.3 s at 100 k pages and 1 M commits (yajna's EXP-20261217-cj6z69).
- `yajna tasks` (the CLI, across notebooks) still reads every page: seconds on a large
  notebook.
- At 1 M pages, lists sorted newest first and search take 2.5 to 4 s.

## 8. From saarthi agent
- For the yajna repo: the handoff could mention that the changes view is at /changes. yajna's own test still requests /files/changes and passes,
  because any address under /files/ returns the app's page.

