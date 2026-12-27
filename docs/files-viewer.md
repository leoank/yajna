# The web app and `yajna serve`

Status: current
As of: 0.76.2

Decisions: ADR-0027 (`yajna serve`), ADR-0028 (files, live), ADR-0036 and ADR-0045 (writes), ADR-0038 to
ADR-0041 (git, worktrees, the app), ADR-0043 (projects), ADR-0049 and ADR-0050 (the node and the hub),
ADR-0053 (lists), ADR-0054 and ADR-0055 (pages when asked for, the watcher), ADR-0059 (one address), ADR-0062 (lessons).

## 1. What it is for

Runs execute on a server (a GPU node, a cluster login node, a lab workstation) and write what they produce
beside the code or to scratch storage: logs that grow for hours, metric files, checkpoints, images. Agents work
there too, and what they write has to be read and answered by someone who may only have a phone. Without this, that
is an SSH session with `tail`, `ls` and `git diff`.

`yajna serve` answers all of it from the machine the work is on: the notebook's pages, its log and tasks; the files on
the disk, live, so a log follows as it grows; what git has changed; and the reviews, with what waits for the owner
first. One React app shows it, the same on a phone and a desktop. A node serves every notebook of a machine and a hub
every machine, with the same app and the same routes under a prefix.

It began as a viewer of files beside a static site, which is why this document has its name.

## 2. Decisions at a glance

| Question | Decision | Record |
|---|---|---|
| Static or live | `yajna serve` is the app and reads the disk on each request; `yajna site` writes the same pages as static HTML, for publishing | 0027, 0041, 0059 |
| An address | A page has one address on a server, the app's; the addresses of the pages before it redirect | 0059 |
| Server stack | axum on tokio, in the library crate `tools/yajna-serve`, which knows HTTP and files and nothing of notebooks; the CLI links it, one binary | 0027 |
| Reaching it | Binds `127.0.0.1`; reached through `ssh -L` or `tailscale serve` (`--host <name>` accepts the tunnel's name), or through a node and a hub, which no port has to be opened for | 0027, 0049, 0050 |
| Who may write | The owner, by the Unix socket only they can open; or a browser with the token of `--review`, a node or a hub, from the app the server served | 0030, 0036, 0045, 0049 |
| What it shows of the disk | Named roots from `yajna.toml`, inside or outside the repo; by default the vault and `code/` | 0028 |
| Filtering | Everything on disk except `.git` and the configured `exclude` patterns; no `.gitignore` | 0028 |
| Symlinks | Followed, including out of a root; loops detected | 0028 |
| Lists | A window and a cursor, the same shape for pages, files, commits and the log | 0028, 0053 |
| Live | Filesystem watch (notify) on open directories and files, pushed over SSE; polling where watching does not work | 0028 |
| A page made when it is asked for | No page is rendered before a request for it; the index is kept current by a watcher | 0054, 0055 |
| Layout | One web app: a sidebar with the notebook, its worktrees and sections; a page per directory, file, diff or review; a drawer on a phone | 0041 |
| Text and code | CodeMirror 6, read-only, loaded when a file opens; above 4 MB the last 1 MB; growing files followed by appending `Range` reads | 0029, 0041 |
| Markdown | Rendered by yajna's own renderer with links and citations resolved | 0029 |
| Images | `<img>` fitted to the width, drawn again when rewritten | 0041 |
| Video | `<video>` with controls from `raw`, which answers byte ranges for seeking; a video in markdown's image syntax is a player too | 0041 |
| Mermaid | ` ```mermaid ` blocks in rendered markdown drawn by mermaid (`securityLevel: strict`), split into chunks loaded only when a page has one | 0041 |
| Frontend build | React in TypeScript, bundled by esbuild through Nix (`nix run .#web`); the bundle is committed and embedded with rust-embed; a flake check fails when it is stale | 0041 |

## 3. Shape

```mermaid
flowchart LR
  APP[The app, in a browser] -- "/api/…, /assets/…" --> HUB[a hub, for many machines]
  APP --> SERVE
  HUB -- "a link the node opened" --> SERVE
  subgraph host [The machine the work is on]
    SERVE[yajna serve, or a node: axum]
    CLI[the CLI's traits: pages, reviews, markdown]
    INDEX[(index)]
    ROOTS[(roots: notes/, code/, /scratch/...)]
    GIT[(git)]
    WATCH[watcher: notify, or polling]
  end
  SERVE -- files --> ROOTS
  SERVE -- changes --> GIT
  SERVE -- pages, reviews --> CLI --> INDEX
  WATCH --> SERVE
  ROOTS --> WATCH
```

One process answers. What the server says of files and git it reads itself; what it says of pages, projects and
reviews comes from the CLI through traits, so the crate can serve a directory that is no notebook.

## 4. Configuration

```toml
[files]
exclude = ["node_modules", "*.tmp"]     # names or globs, in every root, on top of .git

[[files.roots]]
name = "notes"
path = "notes"

[[files.roots]]
name = "code"
path = "code"

[[files.roots]]
name = "scratch"
path = "/scratch/$USER/runs"            # absolute, ~ and $VARS expanded
exclude = ["*.ckpt"]                    # per root, added to the global list
watch = "poll"                          # auto (default) | poll | off
```

- Without a `[files]` table the roots are the vault, named `notes`, and `code/` when it
  exists, named `code`. In a `project` repo, where the code is the repository itself, the
  second default root is the repository root, named after the namespace, with the vault
  excluded so it is not listed twice.
- Root names are the first segment of every path the viewer uses (`scratch/run-17/log.txt`),
  so a URL or a saved layout survives the root moving on disk.
- `exclude` matches a path's file name or, with a `/`, its path below the root (globset
  syntax; a leading `/` anchors it at the root, as `/notes` does for the default
  repository root). `.git` is always excluded. Nothing reads `.gitignore`: the viewer shows what is
  on disk, which is the point of looking at a run's output.
- A root that does not exist is shown greyed with the reason (scratch not mounted), not an
  error that stops the server.
- `yajna validate` checks the table's shape; whether paths exist is the server's business,
  because they differ per machine.

## 5. The server: `tools/yajna-serve`

### 5.1 The crate

`tools/yajna-serve` is a library: the router, the file and git routes, the watcher, the node and the hub, and the
embedded app. It does not depend on `yajna`; the CLI passes what the server needs from the notebook in a
`Config`:

- the roots and excludes, already parsed from `yajna.toml`;
- `Pages` (the notebook's pages, projects, log, tasks and search), `Reviews` (reading and writing them) and
  `Writes` (log lines, todos and new pages), each a trait the CLI implements;
- how to open the notebook at another worktree, for `/w/<branch>/` and `/project/<slug>/`;
- a `render_markdown` callback, so a file's markdown has the same `[[link]]` resolution and citations as a page.

The dependency stays one way: the CLI knows the notebook, the server knows HTTP and files. tokio runs only inside
`yajna serve`, `node` and `hub`; every other command is synchronous.

### 5.2 Routes

| Route | Returns |
|---|---|
| `GET /api/files/roots` | `[{name, path, exists, watch}]` |
| `GET /api/files/list?path=<root>/<dir>&limit=&cursor=` | a window (500 at most) of a directory: `{path, mtime?, items: [{name, kind, size?, mtime?, link?}], next, total}`, directories first, then by name; `mtime` in milliseconds |
| `GET /api/files/stat?path=` | `{path, kind, size?, mtime?, mime, text: bool, link?}` |
| `GET /api/files/raw?path=` | the bytes, with `Range`, `ETag` (size and mtime) and `If-None-Match` |
| `GET /api/files/render?path=` | rendered HTML for a markdown file |
| `GET /api/events?watch=<path>&watch=…` | SSE: one event, `change {path, kind, exists, size?, mtime?}`, for each path as it is and then whenever it changes (5.5) |
| `GET /api/events?threads=1` | SSE, alone or with `watch`: first `threads {threads: [{review, n, state, replies}]}`, every thread of every review as it is; then a `thread` event for each new thread, new reply or new state, wherever it was written: `{review, title, n, state, replies, path, last: {when, author, action, text}, change}`, `change` one of `new`, `reply`, `state`, `replies` counting the opening comment. The reviews are read every two seconds (`docs/review.md` 7.5) |
| `GET /api/reviews`, `GET /api/reviews/<ID>`, `GET /api/reviews/<ID>/file?path=&old=` | reviews, one review with its threads, changed files, `sessions` (the agent sessions whose `AGS` pages its changes touch: `{id, title, author, harness, session_id, host, path}`, to which a program can send the review back) and `version`, a changed file at base and head (`docs/review.md` 7.2). One review has an `ETag`, and `If-None-Match` with it answers 304 while nothing changed |
| `POST /api/reviews/<ID>/<action>` | a comment, reply, address, resolve, reopen, approve or request-changes, with the page's `version`; the review as it is after |
| `GET /api/inbox` | what waits for the owner (ADR-0046), as `yajna review inbox --json`: `{reviews, pages, decisions}`, each review with its `version`, each decision with its `file`, where the files view has it |
| `POST /api/reviews` `{branch}` or `{target, title?}`; `POST /api/approve` `{ids}`; `POST /api/decisions/accept` `{paths}` | open a review, approve pages, accept decision records (ADR-0048), as the commands do |
| `GET /`, `/p/<ID>`, `/c/<type>`, `/log`, `/tasks`, `/search?q=`, `/reviews`, `/changes`, `/files/…`; `/assets/*` | the web app (ADR-0041) and its files; the server tells the page which address below the notebook it answers, and its base is what comes before that. Without notebook pages (`dir_router`) `/` is not served. `/<ID>.html`, `/index.html`, `/log.html` and `/tasks.html`, the pages this server rendered before the app, redirect to it (ADR-0059) |
| `GET /api/notebook` | the overview: `{namespace, shape, projects: [summary + experiments, runs, phases: {done, total, active}, needs, worktree?], collections: [{type, label, count}], recent, tasks_open}`; a project worked on in a worktree of its own is counted there (`worktree`), and its lines are merged into `recent` (ADR-0043) |
| `GET /api/pages?type=&project=&experiment=`, `GET /api/pages/<ID>` | a window of pages newest first, each a summary (`id, type, title, status, outcome, kind, project, experiment, created, author, tags`, its own line `asks` and `found` (ADR-0056), and `draft`, whether its conclusion waits for approval); one page with `path`, `html` (yajna's renderer, raw HTML as text), `fields` (`{key, value, ids, file}`), a project's `phases`, `experiments` and `tree`, an experiment's `runs: {columns, rows}`, `backlinks` and `log` |
| `GET /api/lessons?open=&project=` | a window of lessons (ADR-0062), those that wait for the learner first: `{id, title, asks, found, kind, status, stage, waits, stale, n, active, project, parent, on, created, path, teacher}`, a tangent (ADR-0065) only in its lesson, `waits` whether the next word is the learner's, `n` the number of the last block, `teacher` `{state, by, line, starts, why, held}`: `state` `none`, `starting`, `writing`, `waiting` (for the learner), `asks` (for one of `held` to be allowed), `away` or `stopped`; `line` what to type in a session when nothing here wakes it; `starts` whether this server starts teachers (ADR-0063); `why` what went wrong, for one that `stopped` the error its turn ended on; `held` `[{id, tool, input}]`. Null for a lesson that is over |
| `GET /api/lessons/<ID>?after=<n>` | one lesson: that, with `learner`, `goal` (HTML), `about`, `sources` (`{path, file}`), `open` (the block that waits), `plan` (`{n, approach, map, nodes, on, been}`), `tangents` (each as in the list, with `label`, what the plan calls it, null when it is not on it), `version`, and `blocks`: those after `n`, and those before it that show more than they did. A block is its line in `blocks.jsonl` with `html`, its markdown rendered; a `walk` has `file` and `changed`. A question's `answer` and `explanation` are left out until it is answered, a probe's until the assessment, as is a probe's `correct` |
| `POST /api/lessons` `{id, goal, about?, files?}` | start one, `about` page IDs and paths from the notebook's root, `files` paths in the files view; the lesson |
| `POST /api/lessons/<ID>/<action>` `{id, …}` | what the learner does: `answer` (`to?, pick?, text?, confidence?, thinking?, reading?, dont_know?, agree?`), `side` (`on, quote?, text`), `note` (`text`), `tangent` (`on, quote?, text`: go off on one, whose ID is `made` in the answer), `link` (`label?, text?`, of a tangent: put it on its lesson's plan), `abandon` (`version, text?`); the lesson with its new blocks. `teacher` starts one or wakes the one there is, and with `{request, allow}` answers what it asks to be allowed; it is not in the ledger, and nothing waits for the hub behind it. A server that an agent started, by its session or its name, refuses all of these but `teacher` without a `request` (422): they are a person's. The log's rules: the client's `id`, applied once, the author the notebook's human |
| `GET /api/events?lesson=<ID>`, `GET /api/events?lessons=1` | SSE: a `lesson` event `{id, title, project, parent, n, beside, stage, waits, teacher}` at first and whenever a lesson's last block or its teacher's state changes, for one lesson looked at twice a second, for all every two seconds; following one brings its tangents, each as an event of its own, and `beside` changes when something is said in one. A browser holds six connections to a server, so a screen opens as few streams as it can |
| `GET /api/log`, `GET /api/tasks?done=` | windows; the log newest first, with each project's lines from its own worktree merged in, those marked `scope` and `worktree` (ADR-0043); the checkboxes with their page |
| `POST /api/log` `{id, text, project?, author?}`, `POST /api/tasks` `{id, text, project?, due?, priority?}`, `POST /api/pages` `{id, type, title, project?, experiment?, kind?, author?}` | ADR-0045: a log line (each line of `text` one entry, tagged `[[project]]`), todos into `notes/tasks.md` (under the project's section in a lab; `due` as `yajna todo --due` takes it, `priority` 1 to 3), a new page as `yajna new` makes it: `{path, date, time, author, lines}`, `{path, items, project}`, `{id, type, title, path}`. The review writes' check; never committed; the author is the notebook's human unless `author` names one. `id` is the client's: a write whose `id` was applied before gets its first answer again with `X-Yajna-Replayed: true` and is not applied again (409 when the same `id` comes with a different write); refused writes (422) are not remembered. Under `/project/<slug>/` the project is the scope's unless the write names one. `GET /api/info` says `write` |
| `GET /api/search?q=&in=&order=` | the pages with every word of `q` in their ID, title, tags or body, ignoring case, newest first (`order=rank`: the best first), as summaries with `snippet`, the passage with the first word as plain text; with `in=log` the log lines with every word. A window with `exact` (false when the count stopped at a cap) and, in a project's scope, `outside`, how many more there are |
| `GET /api/worktrees` | every worktree of the notebook (ADR-0039): `{worktrees: [{name, branch, path, head, current, url, changed, staged, untracked, conflicted}]}`, `name` the branch or `@<short sha>`, `url` relative to the notebook's address |
| `/w/<branch>/…` | everything above, for that worktree, the branch percent-encoded (`/w/lab%2Ftopic/files/`); opened on its first request, dropped when the worktree goes; `/w/<branch>` redirects to the slash form |
| `GET /api/projects` | a lab's projects as scopes (ADR-0043): `{projects: [{id, slug, title, status, folders: [{label, path}], url, home, worktrees: [worktree + home, ahead]}], others: [worktrees of no project]}`; a project's worktrees are those on `<slug>/…`, its `home` the one on `<slug>/main`, else the one committed to last; `ahead` counts commits not in the served checkout. 404 in a `project` notebook or with `[serve] worktrees = "this"` |
| `/project/<slug>/…`, `/project/<slug>/w/<branch>/…` | everything above, for one project, from its home worktree (or the named one of its own, or the served checkout); the pages API answers for the project: lists, log, tasks and search filtered (a page belongs by its `project`, or by its links when it has none; a log line by the pages it names, a line naming none only under *All projects*; protocols, materials and equipment listed as lab-wide), `/api/notebook` the project's home with `scope`, `needs` (drafts and `review: pending` pages) and its folders, `/api/search` with `outside` |
| `GET /api/git/status?path=<root>/<dir>` | the worktree the path is in (ADR-0038): `{worktree, branch, head, upstream, ahead, behind, unstaged, staged, untracked, conflicted}`, each change `{rel, path, status, old?}`, `rel` below the worktree's top and `path` where a root shows it (`null` when none does) |
| `GET /api/git/log?path=&limit=&cursor=` | commits newest first, 30 at a time: `{worktree, items: [{sha, short, author, time, parents, subject, files}], next}`; a directory's log has the commits that touched it |
| `GET /api/git/diff?path=<file>&from=&to=&old=` | `{diff, binary, truncated}`, a unified diff of one file from `from` (default `HEAD`) to `to` (default `WORK`), each `HEAD`, `INDEX`, `WORK` or a commit with an optional `^`; an untracked file shows as added, `old` gives a rename's other side |
| `GET /api/git/file?path=&at=` | the file as it was at `at` (default `HEAD`) |
| `POST /api/git/stage`, `POST /api/git/unstage` `{path, old?, hunk?}` | ADR-0040: stage or unstage a file, or one hunk by the `id` the diff's `hunks` gave it (409 when that hunk changed or went); an untracked file is staged whole; the worktree's status after |
| `POST /api/git/commit` `{path, message, tree}` | commit what is staged when its tree is still the `tree` the status gave (409 otherwise), as git is configured on the machine, hooks run (422 with their words when one refuses); `{commit, status}` |

What goes wrong under `/api/` is `{"error": "<what>"}` with its status: 400 a bad request, 403 a
write refused, 404 nothing there, 409 changed meanwhile, 422 the write itself is wrong (a review
that does not exist included), 500 the
notebook could not be read. Any other address that names nothing answers 404 with the web app,
which shows its not-found.

A **list** is one shape everywhere, here and in the CLI's `--json`: `{items, next, total?}`, asked with
`limit=` (100 by default, 500 at most) and `cursor=`, the `next` of the window before; `next` is null on
the last (ADR-0053). A **commit** is `{sha, short, time, subject}` and what its place adds.
`GET /api/info` is one shape too: `{serves, namespace, version, local, review, write, client}`, `serves`
one of `notebook`, `node` and `hub`.

Everything is `GET` except the writes to reviews, approvals and decisions, the three git writes and the three
notebook writes. A write needs the owner's socket, or the token of `--review`, of a node or of a hub's client that
may write, and an `Origin` that is the host it was sent to. The git routes run the `git` CLI with optional locks off; the three git writes pass the review
writes' check (the owner's socket, or `--review`'s token and `Origin`) and are refused
everywhere else, `dir_router` and `git::router` included. The read routes take paths by the rules of 5.3 (a deleted
file's path is resolved through its directory, never past an exclusion), and need only the
roots: `yajna_serve::git::router(roots)` serves them alone, and
`yajna_serve::dir_router(roots, render, version)` serves them with the viewer and its changes
view over a directory of its own, without a site, reviews or worktree list, as another
program may for a directory that is no notebook. The client opens a new event stream
when the set of open files and expanded directories changes, which is rare and cheap, so
there is no subscription protocol.

### 5.3 Paths and safety

- A request path is `<root>/<rest>`. `<rest>` is split on `/`; empty, `.` and `..`
  segments are rejected before anything touches the disk, and each segment is joined
  onto the root's path. Symlinks met on the way are followed (ADR-0028), so a symlink
  inside a root can lead anywhere, but a URL can only name what is reachable by walking
  down from a root.
- Symlink loops are caught by tracking the (device, inode) pairs of the directories on
  the way down; a link back into its own ancestry is listed with `kind: loop` and not
  entered.
- The server rejects requests whose `Host` header is not `localhost`, `127.0.0.1`, `[::1]`
  or the `--host` names configured for a tunnel, which stops a web page in the same
  browser reaching the server through DNS rebinding. No CORS headers are sent.
- `raw` sends `Content-Type` from the extension, `X-Content-Type-Options: nosniff`, and
  `Content-Security-Policy: sandbox` on anything that is not an image, so an HTML or SVG
  file from a run can be looked at without running as part of the viewer.

### 5.4 Listing

A directory is read whole (`readdir` plus `stat` per entry), sorted, and its names and
kinds cached by (path, mtime); sizes and times are read again for the 500 entries of each
page, because a file being written changes them without touching its directory. Windows of
500 follow a name, not a number, so a file that comes or goes moves nothing, so a directory of 100 000 checkpoints opens with
its first page and the tree loads more on scroll. Entry kinds: `dir`, `file`, `broken`
(a symlink to nothing), `loop` (a symlink to a directory above it), `other` (sockets,
fifos, devices); a symlink has the kind of what it points to and its target as `link`. Whether a
file is text is decided on `stat` and `raw`, not in listings: the first 8 KB are read,
and it is text when they hold no NUL byte and decode as UTF-8 (a cut multi-byte sequence
at the end allowed). Experiment `EXP-20261023-kjtach` measures where this stops being
fast.

### 5.5 Live updates

- **One stream per page.** `GET /api/events?watch=<path>&watch=…` names the open files and
  expanded directories; the page opens a new stream, 300 ms after the set last changed,
  whenever a tab opens or closes or a directory is expanded or collapsed. On connecting,
  the server sends every path's current state, so nothing that changed between the page
  loading and subscribing is missed, and EventSource's own reconnection is safe.
- **One `change` event shape**: `{path, kind: file|dir, exists, size?, mtime?}`.
- **Change is decided by comparison.** A file has changed when its existence, size or
  mtime differs from what was last sent, a directory when its existence or mtime does.
  Filesystem events only say when to look, so a missed or spurious event costs latency,
  never a wrong update.
- **When to look.** The watcher (`notify`: inotify on Linux, FSEvents on macOS) watches
  only each open file's directory and each expanded directory, non-recursively, far below
  inotify's per-user limit however big the roots are; its events are debounced 250 ms.
  Open files are also looked at every second, because macOS reports writes to a file a
  process keeps open (a run's log) only when it is closed (`RUN-20261024-p44p6z`).
  Directories in poll mode are looked at every 2 s, and everything every 30 s in case an
  event was lost. A path the watcher cannot take (out of watches) falls back to polling.
- **`watch = "auto"`** uses notify unless the path sits on a filesystem where events from
  other machines do not arrive: by `statfs` type on Linux (NFS, SMB/CIFS, Lustre, GPFS,
  BeeGFS, Ceph, AFS, 9p, FUSE), by the absence of `MNT_LOCAL` on macOS. Then, and with
  `watch = "poll"`, it polls. `watch = "off"` sends a path's state once and nothing after.
  `/api/files/roots` reports what each root gets as `live`.
- **Measured on the laptop** (APFS): an append reaches the page in 266 ms through events
  and 0.5 s polled; a log written through one open handle updates about once a second.
  The cluster's shared storage is still to measure (`EXP-20261023-kjtrwp`).
- SSE carries a heartbeat every 15 s so that tunnels and proxies keep the connection.

## 6. The app: `tools/yajna-serve/web`

One React app for the whole notebook (ADR-0041). Every request it makes is in `web/src/api.ts`, its colours and sizes in
`web/src/tokens.css`, which the static site and the guide use too, and its words in `web/src/words.ts`.

### 6.1 Layout and state

- **Sidebar**: the notebook, the scope switcher in a lab (ADR-0043: *All projects*, or a
  project shown from its own worktree, its other worktrees under it and the worktrees of
  no project after them) or the worktree picker elsewhere (ADR-0039), the sections
  (overview, log, tasks, changes, files, reviews), the projects (each opening as its scope)
  and the page types, lab-wide ones apart in a scope; on a phone it is a drawer behind the
  top bar's menu button, and the top bar names the scope.
- **A project's home**: in a scope the overview is the project's: its counts, its phases,
  *Waiting for you* (draft conclusions and pages under `review: pending`), its folders and its
  latest lines. Under *All projects* each card says where its project is worked on, how far
  ahead and how much is uncommitted; a page or a file of a project whose worktree is ahead
  of the served checkout says so and links to the current one.
- **Files**: in a scope its project's folders first, under *All projects* each project's
  folders (opening in its scope), then the roots; then a directory a page of 500 at a time, then a file; a
  breadcrumb goes back up. The address names the file (`files/<root>/<path>`), so links
  can be pasted; `files/#<root>/<path>`, an older form, is turned into it.
- **Loading**: every read goes through a cache that shows what it last had while it reads
  again; skeletons stand where nothing is known yet; a thin bar shows only after 300 ms; a
  server that cannot be reached is asked again with backoff and one *Reconnecting…* line.

### 6.2 Viewers

| Files | Shown as |
|---|---|
| Markdown | Rendered through `/api/files/render`, so `[[ID]]` links and citations work and open in the app |
| Images | `<img>` from `raw`, fitted to the width, drawn again when the file is rewritten |
| Video (`.mp4`, `.m4v`, `.webm`, `.mov`, `.ogv`) | `<video>` with controls from `raw`, seeking by byte ranges |
| Text up to 4 MB | CodeMirror 6, read-only, line numbers, highlighting by extension (the language packages are chunks loaded when needed); logs (`.log`, `.out`, `.err`, `.jsonl`) open at their end |
| Text over 4 MB | Its last 1 MB from the first whole line, without line numbers (they would count from the tail), followed as it grows |
| Anything else | Size, type and a download link |

Live (5.5): the open file and directory are named in one `/api/events` stream. A file that
grew is appended with a `Range` read from the old size, and kept at the end when it was
there before the new lines came; a file that shrank or was rewritten in place is read
again. Not there: splits and tabs, a hex view, image zoom, markdown's source, search within a file.

### 6.3 The changes view

What is uncommitted, staged and recently committed (ADR-0038), in `web/src/changes.tsx`,
over `/api/worktrees` and `/api/git/`. It opens on the notebook's worktrees with how much is
uncommitted in each (straight to the one when there is only one), then a worktree's
conflicted, staged, changed and untracked files and its commits, 20 a page, a commit
opening its files; a file opens its unified diff in one column (staged: `HEAD` to
`INDEX`, changed: `INDEX` to `WORK`, untracked: added, a commit's: its parent to it), with
the old and new line numbers, long lines wrapped, and *Open file*. A file no root shows is
listed but not opened. It reads again every 4 s while it is shown. Where the viewer writes
(ADR-0040) it stages, unstages and commits, and a tapped range of lines takes a comment
that becomes a review thread.

### 6.4 Reviews

`web/src/reviews.tsx` is the queue and one review; `diff.tsx` draws every diff of the app. A review's file is read
as it is at two commits rather than as a diff, and compared here (`linediff.ts`, Myers' algorithm, three lines of
context; a pair of files over 25 million line pairs is shown as all removed and all added). Threads are drawn under the
line their anchor ends at, at the commit shown (the head, a fix, or `work`). Writes are the routes behind the CLI's own
functions, each with the page's `version`. [Reviews in the notebook](review.md) 7.2 has what the screens do.

### 6.5 Lessons

`lesson.tsx` is a document that grows, a part for each station of the plan, with the question that is open at its end;
`learn.tsx` is the list and the box that starts one. `learn/blocks.tsx` draws a block by its kind, from one table: a kind
without a renderer shows its text, so a newer notebook is still read. The screen holds the lesson's event stream and
asks for the blocks after the last it has.

- **It opens where the reader left off**: at the first thing said since they last spoke, the parts before it folded under
  headings that say how their questions went.
- **The probe is told when it is over**: the assessment opens with each question, what was picked, what was right and what the
  teacher had committed to. Until then an answer says that this will come.
- **The line at the foot** says what the teacher is doing, takes a word to them, and leads to the open question when it is out of
  sight. It stands over nothing else. What is being written is kept in the tab until it is sent.
- **The plan** (`learn/plan.tsx`) is drawn by `diagram.tsx`, which keeps the last drawing until the next is there. A station leads to
  its part, a tangent on the plan to its talk.
- **A tangent** (`learn/tangent.tsx`) is talked through beside the lesson, which stays where it is.

### 6.6 What is beside a screen

`panel.tsx` holds one thing beside whatever screen is open: a column of its own from 1100 px, a sheet from the foot below
that. A link looked at there is `peek.tsx`'s, which shows a page or a file, at the lines its address names (`#L12-20`). A card
with the same shows over a link in text while the pointer rests on it, and is kept open from there. In a lesson a click on
a link opens it beside the lesson, since leaving would lose the place; elsewhere a click goes where the link does. What
is a lesson's own, its plan, a question about it, a tangent, closes when the lesson is left.

HTML that the server rendered is given to React as one object for as long as it is the same (`Html` in `ui.tsx`): React sets
the inner HTML again for another object, and the diagrams drawn in it would be their sources again.

### 6.7 Building it

- Source is TypeScript and React under `tools/yajna-serve/web/src`, with `package.json`
  and `package-lock.json` pinning React, TanStack Query, lucide icons and CodeMirror:
  libraries only, no build tools, installed with `--ignore-scripts`.
- `build.sh` type-checks with `tsc` and bundles with `esbuild`, both from nixpkgs, so no
  native npm binaries enter the lock file. `nix run .#web` runs it in the sandbox over the
  locked dependencies (`importNpmLock`) and copies the result into
  `tools/yajna-serve/web/dist/` (`index.html` and `assets/`). `dist/` is committed, so
  `cargo build` needs no Node and the release workflow does not change.
- `rust-embed` includes `dist/` in the binary. The flake check `web-bundle` rebuilds the
  bundle and fails if it differs from what is committed.
- The server tells the page the address it answered below the notebook, and the app's base is what comes
  before it, so the same files serve `/`, `/w/<branch>/`, `/n/<namespace>/` and a hub's `/m/<node>/`. The bundle's names
  carry their hash and are kept by the browser for good; `index.html` is asked for each time. The code view and each
  language are chunks loaded when first needed.
- `nix run .#screens` opens every screen in a browser, on a phone and a desktop, light and dark, and fails on an error, a
  sideways scroll or a comment that cannot be made (`checks.screens`).

## 7. What it does not do

- **Edit, delete, upload or run anything.** What it writes is what the notebook has commands for: a log line, a todo, a
  new page, a review and its threads, an approval, and, in the changes view, staging and a commit.
- **Search inside files or across the roots.** Search is over the notebook's pages and log, from the index.
- **Accounts.** A notebook has one owner; a token is the owner's, and says nothing about who holds it.

## 8. Risks

- **Watching across machines.** A run on a cluster node writing to shared storage that the server watches from the login
  node produces no file system events there. Polling covers it, and the file system's type decides when to poll
  (EXP-20261023-kjtrwp, at scale EXP-20261216-g2cy0z).
- **Huge directories.** Reading and sorting a million entries before the first page costs seconds and memory
  (EXP-20261023-kjtach, at scale EXP-20261216-c00qxp).
- **Bundle drift.** A committed bundle can disagree with its source; the flake check is the guard.
