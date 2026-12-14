# Decision records

Short, dated records of choices that are implemented. Each has a status (`accepted`,
`deferred`, `superseded`) and points at the design document section it came from. New
records take the next number; a changed decision gets a new record that supersedes the old
one rather than an edit.

| ADR | Decision | Status |
|-----|----------|--------|
| [0001](ADR-0001-markdown-is-the-write-model.md) | Markdown is the write model; everything else is derived | accepted |
| [0002](ADR-0002-journal-plus-curated-pages.md) | Daily journal plus curated entity pages | accepted |
| [0003](ADR-0003-frontmatter-with-json-schema.md) | YAML frontmatter validated by versioned JSON Schema | accepted |
| [0004](ADR-0004-entities-and-id-scheme.md) | Entity set; counter IDs for curated, date plus suffix for volume entities | accepted |
| [0005](ADR-0005-repository-layout.md) | Repository layout, `lab/` as the vault | accepted |
| [0006](ADR-0006-tasks-as-checkboxes.md) | Tasks are markdown checkboxes | accepted |
| [0007](ADR-0007-search-qmd-first.md) | `qmd` for search; SQLite indexer only when a query needs it | accepted, indexer built under 0019 |
| [0008](ADR-0008-single-author.md) | One human author plus agents | accepted |
| [0009](ADR-0009-dry-lab-code-starts-here.md) | Dry-lab code starts in `projects/`, graduates to its own repo | accepted |
| [0010](ADR-0010-eln-exporter.md) | A plain one-way exporter satisfies the ELN requirement | accepted |
| [0011](ADR-0011-google-docs-ownership.md) | Personal Google account owns synced docs | accepted |
| [0012](ADR-0012-voice-and-photo-capture.md) | Server-side transcription; photos are log attachments or artifacts | accepted |
| [0013](ADR-0013-large-data-storage.md) | Large data storage, leaning git-annex | superseded by 0035 |
| [0014](ADR-0014-two-stage-protocols.md) | Protocols jotted as text first, codified later | accepted |
| [0015](ADR-0015-python-for-cli-and-indexer.md) | Python for the CLI and indexer | superseded by 0017 |
| [0016](ADR-0016-references.md) | References: Zotero for capture, citation keys as identity, notes in the vault | accepted |
| [0017](ADR-0017-rust-single-binary-cli.md) | The CLI becomes a single Rust binary with embedded schemas and templates | accepted |
| [0018](ADR-0018-repo-shapes-and-namespaces.md) | Two repo shapes (`lab`, `project`), namespaced cross-repo links, graduation procedure | accepted |
| [0019](ADR-0019-index-and-site-as-caches.md) | The SQLite index and the static site are caches outside the repo, rebuilt when stale | accepted, amended by 0027 |
| [0020](ADR-0020-directory-names.md) | `notes/`, `code/` and `assets/` as the top-level directories; two project page templates | accepted |
| [0021](ADR-0021-parallel-worktrees.md) | Several agents in parallel worktrees: one project per branch, IDs allocated on main, `validate --against`, `renumber`, `worktree` | accepted |
| [0022](ADR-0022-date-ids-for-experiments.md) | Experiments and analyses take date IDs with a time-sortable suffix; `migrate-ids` | accepted |
| [0023](ADR-0023-docs.md) | Docs: meeting notes, proposals and admin pages, synced, created where asked | accepted |
| [0024](ADR-0024-sync-folders-and-citations.md) | Synced docs mirror the notebook's folders in Drive; citations render through pandoc, with a page's own bibliography | accepted |
| [0025](ADR-0025-adopt.md) | `yajna adopt` makes an existing markdown file a page of any type, its body kept | accepted |
| [0026](ADR-0026-mirror-sync.md) | `mirror` sync: edits made in the doc come back through `yajna sync pull` as an uncommitted three-way merge to resolve by hand | accepted |
| [0027](ADR-0027-yajna-serve.md) | `yajna serve`: the static site plus a live files section on one port; axum in a `yajna-serve` workspace crate; loopback only; JavaScript in `files/` only | accepted, amended by 0036 |
| [0028](ADR-0028-files-roots-and-live-updates.md) | The files viewer shows named roots on disk (in or out of the repo), everything but `.git` and excludes, symlinks followed, listed lazily, kept live by watching or polling | accepted |
| [0029](ADR-0029-files-viewer-frontend.md) | The files viewer's frontend: dockview-core, read-only CodeMirror 6, server-rendered markdown, panzoom images; a Nix-built bundle committed and embedded | superseded by 0041 |
| [0030](ADR-0030-code-review-in-the-notebook.md) | Code review in the notebook: `REV` pages over branches, ranges, pages, runs, experiments and phases; agents address, a human resolves; `review merge`; `serve --review` writes behind a token | accepted, amended by 0036 |
| [0031](ADR-0031-reproducing-runs.md) | Reproducing runs: `yajna run shell`, `reproduce`, `diff` and `--on`; `host`, `env` and `outputs` on runs; resolvable commits; graduation remaps them | accepted |
| [0032](ADR-0032-todos-and-logs-from-anywhere.md) | Todos and log lines from anywhere: a per-user registry (config plus state), `--in <repo>[/<project>]`, `yajna todo` with todo.txt tokens, `-e`, one-file commits into other repos | accepted |
| [0033](ADR-0033-remote-runs-from-the-laptop.md) | `--on <host>` is driven from the laptop over ssh: the worktree is made there with git, the run's directory streamed over, the new run written here; the other machine needs git and Nix, not yajna (amends 0031) | accepted |
| [0034](ADR-0034-phases-as-pages.md) | A project's phases are `PHS` pages (status, `since`, `until`, goal, own checklist, notes); the project's *Progress* lists them one line each; `phase start`/`done`/`migrate`, and `review open PHS-…` (amends 0030) | accepted |
| [0035](ADR-0035-xet-data-store.md) | Large data lives in Xet-format stores (content-defined chunks, keyed BLAKE3, xorbs and shards) through our own crate; the `ART` page is the pointer, stores are directories local or over ssh, shared per machine, append-only with `copies` before a drop (supersedes 0013) | proposed |
| [0036](ADR-0036-a-per-user-service-on-a-unix-socket.md) | A per-user `yajna serve` on a unix socket for every registered notebook, optional, started on demand and always on from phase 2b, appends and new pages only, a lock on counter IDs; reached from the phone through saarthi (amends 0027, 0030) | accepted |
| [0037](ADR-0037-protocols-as-python-with-a-json-ir.md) | Protocols are Python programs; the JSON command stream (IR, our own schema, `ir_version`) is the artifact every backend reads; a standard-library package `tools/yajna-protocol/` with a small internal unit type; `xg` is g-force, `g` grams | accepted |
| [0038](ADR-0038-git-changes-in-yajna-serve.md) | `yajna serve` gains a read-only git API (status, log, a file's diff between HEAD, index, worktree or commits) and a phone-first changes view; it knows git, not the notebook, so saarthi's node embeds the crate for a session's directory (amends 0027) | accepted |
| [0039](ADR-0039-yajna-serve-serves-every-worktree.md) | `yajna serve` serves every worktree of a notebook by default, each by its branch under `/w/<branch>/` (`/n/<ns>/w/<branch>/` on the socket), opened on first request; `/api/worktrees` lists them with their uncommitted counts; `[serve] worktrees = "this"` turns it off (amends 0027, 0036) | accepted |
| [0040](ADR-0040-actions-in-the-changes-view.md) | The changes view stages, unstages (a file or a hunk) and commits, only what it showed, on the socket and with `--review`; no discard; a comment on a diff is a thread on the worktree's review, announced in an event saarthi turns into a prompt (amends 0030, 0036, 0038) | accepted |
| [0041](ADR-0041-one-web-app-for-the-notebook.md) | One web app for the notebook: React bundled by esbuild, served at `/` under any prefix, over a JSON API of pages the CLI implements; cached reads, skeletons and retries for slow networks; one design for pages, files and changes; `yajna site` stays for publishing, the old viewer at `/classic/` until reviews move (supersedes 0029; amends 0027, 0038) | accepted |
| [0042](ADR-0042-agents-draft-conclusions.md) | Agents may write an experiment's conclusion, status and outcome under `review: pending`; it is a draft until a human approves it with `yajna approve`, and the tree, `yajna tree` and the status chips mark it as one (amends the agent write rules in the architecture) | accepted |
| [0043](ADR-0043-project-scope-in-yajna-serve.md) | In a lab the app is scoped by project, served from the project's own worktree at `/project/<slug>/`; the server filters pages, log (conservatively: a line naming no project's page stays under *All projects*), tasks, search, changes and reviews; *All projects* reads each project's worktree so it is current (amends 0039, 0041) | accepted |
| [0044](ADR-0044-counter-ids-under-a-lock-on-counters-yaml.md) | Counter IDs are allocated under an exclusive lock on `counters.yaml` itself, held from read to write; the file is written over in place, never seen short (amends 0036) | accepted |
| [0045](ADR-0045-writes-over-http-once-per-client-id.md) | Log lines, todos and new pages over HTTP (`POST /api/log`, `/api/tasks`, `/api/pages`), the owner's, never committed, each applied once per client `id` kept in a ledger in yajna's state directory; `yajna log` appends, todos under a lock | accepted |
| [0046](ADR-0046-reviews-that-do-not-wait-on-the-human.md) | Reviews do not block an agent's next piece of work; work in a phase goes under the phase's review, which `phase start`/`done` open and move; `[review] sign` (default conclusion, protocol, material) says what waits for a human, and approving a phase's or branch's review signs the pending pages its diff changed; an agent pre-reviews under its own handle and settles only its own threads (`review pre-review`); `review inbox` orders what waits by what it unblocks, `review approve` takes several (amends 0030, 0042) | accepted |
| [0047](ADR-0047-a-phase-is-its-commits.md) | A phase's work is the commits that change its page and those it claims (`phase claim`, `commits:`), not `since..until`; its review reads exactly those, each file as one diff where no other work changed it in between and per commit otherwise, and approving it signs only what they changed; pages without `commits:` keep their range (amends 0034, 0046; rests on EXP-20261214-cqe8pw) | accepted |
| [0048](ADR-0048-decisions-and-pages-signed-in-the-app.md) | An agent's decision record is `Status: proposed` until a human accepts it (`yajna adr list`, `adr accept`, the inbox); the app signs pages (`POST /api/approve`), accepts decisions (`POST /api/decisions/accept`) and opens reviews of any target (`POST /api/reviews {target}`) as the person at the viewer (amends 0046) | accepted |
| [0049](ADR-0049-a-yajna-node-on-every-machine-and-a-hub-later.md) | `yajna node run`: every registered notebook, always on, on the owner's unix socket and a loopback port (every request with the token `node url` prints, kept in a cookie), with a home page across them (`/api/home`, `/api/home/waiting`); `homeManagerModules.node` runs it under launchd or systemd; a yajna hub talking to every machine's node comes later, after an experiment on how it reaches them (amends 0036) | accepted |
| [0050](ADR-0050-the-hub-relays-nodes-over-sandhi.md) | The hub on ghost001 relays each node's HTTP over the HTTP/2 link the node holds through sandhi (`--hub-proxy-command 'sandhi connect %h %p'` where sandhi has no TUN), one round trip per request; tokens per node and per client stored as SHA-256; client grants per notebook checked at the hub; a window on large answers and no hairpin (builds on 0049; rests on EXP-20261214-g3c206) | proposed |
