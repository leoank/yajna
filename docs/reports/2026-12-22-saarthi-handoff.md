# Handoff: what the cleanup changes for saarthi

Status: historical
As of: 0.70.0

Date: 2026-12-22 · for the agent that updates saarthi · written by agent:claude from yajna's cleanup, phases
PHS-20261222-hnkpg8 to PHS-20261222-hnkrhf (yajna 0.64.4, which saarthi pins, to 0.70.0)

saarthi uses yajna as in the [handoff of 2026-12-17](2026-12-17-saarthi-handoff.md): the crate's
`dir_router` in `crates/node`, the binary's `yajna serve --socket` relayed to the app's web view, and the
flake input. This note lists only what a client of the HTTP API, or a program that mounts `dir_router`, now
gets that it did not get before. The web app that ships with the binary uses the new shapes, so the web view
needs nothing.

**The crate's surface is unchanged**: `dir_router(roots, render, version)`, `Rendered`, `files::{Root,
Watch}`. `changes.rs` should need no edit.

## 0. What to do

1. **Bump the flake input** to the release: `nix flake update yajna` once `v0.70.0` is on yajna's `main`. The node's
   machines get the new binary from it. yajna's flake no longer has outputs for `x86_64-darwin`, which nixpkgs dropped; saarthi
   asks for none.
2. **Bump `yajna-serve`** in `crates/node/Cargo.toml` from `260f1da` to the commit of `v0.70.0` (`24052752363992512d045dfb7811dc4c20fc7f78`),
   then `cargo update -p yajna-serve`. It needs `getrandom` 0.3, which saarthi's lock has already. crane fetches the dependency by the
   revision in `Cargo.lock`, so there is no `outputHashes` key to change any more.
3. **Refresh the skill**: `.claude/skills/yajna/` is a directory now, a short `SKILL.md` and `references/`. Run `yajna skill` with the
   new binary and commit all of it; the old single file is rewritten, nothing has to be deleted by hand.
4. **Validate**: saarthi's notebook passes `yajna validate` of 0.70.0 as it is (321 pages, tried on 2026-12-22), and has no
   lines left for `migrate-lines`.
5. **Open the app's web view** on a notebook: a page, a file from *Files*, a review, and an old address (`/<ID>.html`). `Relay.kt`
   was read against the changes below: it already turns a redirect of the page into one the web view follows, drops
   `If-*` headers so that no 304 reaches it, and compares no error text. It was not run.

Search saarthi for what sections 1 to 5 name before editing: only code that reads those answers itself is affected, and on
2026-12-22 the native screens read `/api/notebooks` alone.

## 1. Errors

| | Before | Now |
|---|---|---|
| Any failure under `/api/` | `{"error": …}` from most routes, a line of plain text from about twenty (a worktree or notebook that is not there, a bad query, an unknown route, `/api/events` refusing) | always `{"error": "<what>"}`, `application/json` |
| A review that could not be read | 404, the same as one that does not exist | 500; 404 only when no review has the ID. `/file?path=` of a file the review does not change answers 200 as before, with what the two commits have of it, `null` for nothing; 404 there is a `from` or `to` the review does not name |
| A write that is refused | "this server is read-only; start it with yajna serve --review to comment", for any write | "this server is read-only"; "this page may only read: open the address yajna serve --review printed"; "a write must come from the app this server serves" |
| An address nobody knows, not under `/api/` or `/assets/` | 404, `no such page: /x` as text | 404 with the app's page, which shows its own not-found |

A program that matched the old words of an error has to match the status instead: 403 a write refused, 404
nothing there (but 422 for a write to a review that does not exist), 409 changed meanwhile, 422 the write itself is wrong, 500 the notebook could not be read.

The `Origin` rule is one for every server now: a write's `Origin` is the host it was sent to, over http or
https. A node's port took http only.

## 2. Shapes

| Route | Before | Now |
|---|---|---|
| `GET /api/files/list` | `{path, mtime?, total, entries, next?: <offset>}` | `{path, mtime?, items, next, total}`; `next` is a string or null, given back as `cursor=`; also `limit=` (500 at most, and by default) |
| `GET /api/git/log` | `{worktree, commits, next?}`, `before=<sha>` | `{worktree, items, next}`, `cursor=<next>` |
| `GET /api/reviews` | | also `?project=PRJ-…`: the reviews on its pages and of its branches |
| `GET /api/info` | `{notebook, version, review, local, write}`, or a node's `{node: true, notebooks, …}`, or a hub's `{hub: true, client, notebook: "hub", …}` | one shape: `{serves: "notebook", "node" or "hub", namespace, version, local, review, write, client}`, `namespace` and `client` null where there is none |
| `GET /api/home`, `/api/home/waiting` | each project, session, line, commit and count with `notebook` | with `namespace`, as everywhere else |
| A commit, wherever one is told of | `{sha, short, time}`, `{commit, date}` or `{commit, subject}` | `{sha, short, time, subject}` and what the place adds; `time` in seconds since the epoch |
| `GET /api/reviews/{id}` | `commits: [{commit, subject}]`, a file's `commit` and `subject`, `fixes: [{commit, parent, subject, …}]` | `commits: [commit]`, a file's `commit` a commit or null, `fixes: [commit + {parent, threads, files}]` |

A hub of this version relays an older node's home too: it keeps what a client may see by either name.

## 3. Files of the web app

Every file under `/assets/` now has a hash of what it holds in its name and is sent `immutable`;
`index.html` names the two the app starts with, is `no-cache` and has an `ETag`. A relay must pass
`ETag`, `If-None-Match` and a 304 through, as sandhi's and yajna's hub do. Nothing may ask for
`/assets/app.js` by that name.

## 4. Links and the classic pages (ADR-0059)

- `html` in `/api/pages/{id}`, `/api/log`, `/api/tasks`, `/api/search` and `/api/files/render` links pages as
  `p/<ID>` and files as `files/<root>/<path>`, relative to the notebook's address, where it had `<ID>.html`
  and `files/#<root>/<path>`.
- `/<ID>.html`, `/index.html`, `/log.html` and `/tasks.html` answer 308 to the app's routes, relative.
- `Config` in the crate lost `site` and `site_page`. saarthi builds no `Config`.
- A summary has `asks` and `found` besides `note`.
- A link an author wrote to a file beside the page that reads as one of the app's routes (`files/data.csv`,
  `reviews/x.md`) comes as `./files/data.csv`: relative to the page's own directory, not to the notebook's address.

## 5. Since 0.68.0

- **An address that names nothing** answers 404 with the app's page, its `<html>` carrying `data-missing`, at a node's or a hub's own
  root too: `/log` on a node's port is no notebook's log. `GET /` answers 304 to its own `ETag`.
- **`backlinks`** of a project leave out its experiments, its phases and the runs of its experiments, and an experiment's leave out its
  runs: they are in the answer's own lists. `backlinks_total` counts what is left.
- **File names** with `%`, `#` or `?` are encoded part by part in the app's addresses, `files/code/50%25%20done.md`.
- **A todo is overdue** by the notebook's time zone, not the server's.
- New in the crate, for whoever wants them: `random_hex(n)`, and `worktrees::{listed, Listed}`, which read `git worktree list
  --porcelain`.

## 6. If a program runs the `yajna` command

saarthi starts `yajna serve --socket` and nothing else, which is as it was. A script that runs other commands meets, since
0.67: only the result on stdout, with notes on stderr; exit 2 for a wrong command line, 1 for a failure or problems found;
lists aligned to their widest cell. `yajna review merge` refuses a branch that changed after it was approved.
