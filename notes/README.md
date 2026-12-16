---
id: PRJ-0001
type: project
schema_version: 1
title: yajna
status: active            # active | paused | concluded | moved | archived
code: .               # code/<name> here, or a repository URL once it moves out
created: 2026-10-14
author: ank
tags: []
---

## Introduction
yajna is a markdown-first lab notebook and the tooling that keeps it honest: plain pages
with typed frontmatter for projects, experiments, runs, protocols, materials and a daily
log, a CLI that creates and checks them, an index and static site built from them, a
Neovim plugin that follows their links, and a Claude Code plugin that teaches agents the
conventions. It exists because PhD work at the MRC LMB mixes wet-lab, dry-lab and
hardware experiments that no off-the-shelf notebook records together in a form both a
human and an agent can read, diff and query. The original brief is `docs/context.md`.
The notebook itself lives in a separate lab repo (`leoank/manthan`); this repo is the
tooling and, from 2026-10-19, its own project notebook under `notes/`.

## Progress
The project's phases, one line each, ticked when the phase is done; each phase's page holds
its goal and its own checklist. `yajna new phase` adds one; `yajna tasks` lists the open
items with the rest.
- [x] [[PHS-20261106-2m7gv6]] Phase 0: conventions, schemas, templates and the CLI
- [x] [[PHS-20261106-2m7hcr]] Phase 0b: the Rust CLI, releases and graduation
- [x] [[PHS-20261106-2m7hvb]] Phase 0c: the Neovim plugin
- [ ] [[PHS-20261106-2m7hc6]] Phase 1: queries, the site, and the ELN in and out
- [x] [[PHS-20261106-2m7jd5]] Agent tooling: the Claude Code plugin, agents as authors, reproducible runs
- [x] [[PHS-20261106-2m7je7]] Parallel work: worktrees, validate --against, renumber
- [ ] [[PHS-20261106-2m7kb7]] Phase 1b: Google Docs sync
- [x] [[PHS-20261106-2m7kgv]] yajna adopt: existing markdown files become pages
- [x] [[PHS-20261106-2m7ka9]] The user guide on GitHub Pages
- [x] [[PHS-20261106-2m7mkz]] Phase 1c: yajna serve and the live files viewer
- [x] [[PHS-20261106-2m7m9t]] Phase 1d: code review in the notebook
- [ ] [[PHS-20261106-2m7nh7]] Phase 1e: reproducing runs
- [x] [[PHS-20261106-2m7nrk]] Shell completion of subcommands, flags and IDs
- [x] [[PHS-20261106-2m7prv]] Phases as pages
- [x] [[PHS-20261106-2m7qbd]] From anywhere: todos and log lines into any notebook
- [ ] [[PHS-20261106-2m7qaq]] Phase 2: data and runs (Xet-format stores, ART pages, experiment and autoresearch commands)
- [ ] [[PHS-20261106-2m7q13]] Phase 2b: bench planning (run sheets, inventory, schedules)
- [ ] [[PHS-20261106-2m7r6j]] Phase 3: the server and agents over HTTP and MCP
- [ ] [[PHS-20261117-fysmxe]] Protocol framework: protocols as code (Phase 0, core and render)
- [x] [[PHS-20261118-evfb8n]] Git changes and every worktree in yajna serve
- [x] [[PHS-20261118-j1skx5]] Actions in the changes view: stage, commit, and comments that reach the session
- [x] [[PHS-20261118-k4kfg6]] One web app for the notebook: pages, files and changes in one design (ADR-0041)
- [x] [[PHS-20261124-gpczmk]] Project scope in yajna serve: pick a project, not a worktree (ADR-0043)
- [ ] [[PHS-20261216-dh6v39]] Fix architectural issues: cost follows the change, not the notebook

## Open questions
- The experiment tree takes its theme from an experiment's first tag. Is that enough, or
  does the theme need a field of its own?
- `yajna init project` writes the skill into `.claude/skills/` even where the plugin is
  installed, so two copies load. Should it skip the copy when the plugin is present?
- Experiments keep counter IDs (ADR-0021). Do branch collisions stay rare enough that they
  never need volume IDs?

- Does Docs keep yajna's upload as a revision of its own when the owner edits right after
  a publish, or merge them? A merged revision makes `yajna sync pull` refuse
  ([[EXP-20261023-ftnatx]]).
- `mirror` publishes only committed pages, so the published version is in git for the
  merge. Is committing before every sync of a mirror page a burden in practice?
- Does Drive's Markdown export include suggestions made in suggesting mode? If so, a pull
  would bring unaccepted suggestions in as edits.

- Which shared storage do runs on the cluster write to, and does it deliver filesystem
  events at all ([[EXP-20261023-kjtrwp]])?
- `yajna serve` has no authentication and relies on binding to loopback. Is there a
  machine where that is not private enough (a shared login node), so the token has to
  come before the verification run?
- The files viewer was checked by hand in a browser (Playwright); a browser test in
  `nix flake check` needs browsers that nixpkgs ships for Linux only. Worth it, or is the
  Rust test of the routes and the bundle check enough?
- Which viewers come after text, markdown and images: CSV/TSV tables, PDF, notebooks,
  TIFF stacks? The verification run's notes decide the order.

- Which ELN does the lab use, and does it take an upload through an API, an import
  format, or only files? That decides the last renderer of `yajna export`.

## Design
The architecture is `docs/architecture.md` and its decision records are
`docs/decisions/`; here, only the few choices a reader must know before touching the
code.

- Markdown under `notes/` (or `lab/` in older repos) is the write model; everything else
  is derived and rebuildable (ADR-0001, ADR-0019).
- `schema/` and `templates/` are the contract for every page; the CLI embeds both
  (ADR-0003, ADR-0017).
- `docs/conventions.md` is the writer's cheat sheet and the skill restates it for agents;
  they change together.
- `yajna serve` and the files viewer are designed in `docs/files-viewer.md`: a
  `yajna-serve` crate (axum) in a `tools/` workspace, linked into the one binary; the
  rendered pages stay JavaScript-free, `files/` is the one application (ADR-0027).
- Code review is designed in `docs/review.md` (ADR-0030) and reproducing runs in
  `docs/reproduce.md` (ADR-0031); both resolve runs, experiments and phases to commit
  ranges the same way.
- Adding todos and log lines to any notebook from any shell is designed in
  `docs/from-anywhere.md` (ADR-0032).
- One per-user `yajna serve` on a unix socket serves every registered notebook; the
  phone reaches it through saarthi's hub, not a server of yajna's own (ADR-0036).
- Future work is designed in `docs/protocol-framework.md`, `docs/protocol-corpus.md` and
  `docs/microfluidic-compiler.md`.

## Lessons
What was tried and dropped, and why, so nobody tries it again.
- A CLI that runs in other repos and on machines without Nix has to be one static
  binary: the Python CLI was replaced by Rust once that need appeared (ADR-0017).
- Parity between two implementations is judged by a scripted session and a byte diff of
  the vaults, not by reading code; it took reimplementing PyYAML's quoting rules.
- A private repository cannot be another flake's input for anyone else, so the lab moved
  out to its own private repo and the tooling became public.
- One directory name meaning two things (`projects/` for code and for pages) confuses
  people and agents alike (ADR-0020).
- A shared counter does not survive parallel branches without a check before merging
  (ADR-0021).
- Links quoted inside code spans are text; validation that ignored code spans failed on
  documentation that only described the syntax.
- Google Docs' Markdown export cannot give a page's source back (code, list and heading
  markup are lost), so `mirror` was redesigned around comparing two exports, published
  and current, which are deterministic; check what an external format really returns
  before designing a round trip on it ([[RUN-20261023-ftnr64]], ADR-0026).
- A mark that an action happened (`yajna_pulled` holding the revision a pull reached) is
  not proof its result is still there: ank threw a pull's changes away, the next pull
  found nothing and the next publish would have overwritten the doc. Safety checks look
  at content (ADR-0026).
- A listing that stats every entry is four times slower than one that takes the type
  `readdir` already returns, and a sort comparator that allocates is slower still; a
  million-entry directory took 15 s before both were fixed ([[RUN-20261023-pjazct]]).
- A watcher that waits for filesystem events misses a log a process keeps open: macOS's
  FSEvents reported 2 000 lines written through one handle only when the file was opened
  and closed. Open files are looked at every second as well ([[RUN-20261024-p44p6z]]).

## Experiments
One line per experiment after its link, what it asks and what came of it; `yajna validate`
rejects a bare link here. Newest last.
- [[EXP-20261019-j4xp01]] does `import benchling` read real Benchling exports; planned, deferred until exports from the lab's tenant are at hand
- [[EXP-20261021-as4202]] does `yajna sync` work against the real Google Docs API; positive: publish, updates in place and the comment round trip hold, after a checkbox fix
- [[EXP-20261023-cy5j5f]] do folder mirroring and pandoc citations work against the real Drive; every check passed in one run, conclusion pending
- [[EXP-20261023-ftnatx]] does `mirror` sync bring a person's edits in a real doc back into the page; the scripted cycle passed, the hand edit is ank's to do
- [[EXP-20261023-kjtach]] can `yajna serve` list a million-entry directory and read ranges of a 10 GB file fast enough; on the laptop, after a fix it found, 0.3 s at 100 000 entries and 4 s at a million (the disk's own floor), ranges 0.2 ms; rogue and the cluster to run
- [[EXP-20261023-kjtrwp]] does filesystem watching see what runs write, per filesystem and host; on the laptop events take 0.27 s and polling 0.5 s once open files are looked at every second, since macOS holds back writes to an open file; the cluster's storage still to run
- [[EXP-20261023-kjv5wy]] how large a file the CodeMirror viewer handles, the bundle size and the binary growth; planned; first numbers from step 3: 230 KB gzipped on first load, the binary 11.5 to 13.6 MB, large files still to test
- [[EXP-20261023-kjvkas]] can ank follow an agent's run on a remote machine from the laptop without a shell; planned, the Phase 1c verification
- [[EXP-20261106-3t3nn2]] does our own Xet crate match xet-core byte for byte; yes on all 11 cases tried, and on Hugging Face's reference files; conclusion for ank to write
- [[EXP-20261106-3t40bg]] how much chunk-level dedup saves; on public stand-ins: much where versions share bytes, nothing for full-training checkpoints or a second sample, and LZ4 far behind zstd on sparse images; lab data still to try
- [[EXP-20261106-3t4cyw]] is a store on another machine over plain ssh fast enough; yes once batched: push 2.4 times faster than scp to oppy on a slow link, 16k existence checks in 1.9 s; conclusion for ank to write
- [[EXP-20261124-gq45yv]] Is opening every project worktree's index on each request fast enough for a merged overview and log in yajna serve?
- [[EXP-20261128-qdp45p]] do concurrent `yajna new` share counter IDs or lose counters.yaml; yes, 20 of 20 trials unlocked, none with a lock on counters.yaml (ADR-0044); draft conclusion for ank
- [[EXP-20261214-cqe8pw]] does a phase's set of commits capture its work better than since..until when work switches between phases; yes: ranges were 0.11 to 0.37 precise on yajna's own history, the page rule always right but 0.45 of the work, so commits are claimed (ADR-0047); draft conclusion for ank
- [[EXP-20261214-g3c206]] can a hub on ghost001 relay a node over sandhi, saarthi-style; yes: one hub-node round trip per request, SSE unbuffered, the network's rate, back within 2 s of a restart; large answers hold small ones up on a hairpin (ADR-0050 proposed); draft conclusion for ank
- [[EXP-20261216-c00qxp]] how does each operation's time grow with a notebook's pages and commits; at least linearly in pages per request (16 s after one edit at 100 k pages, validate quadratic to 213 s) and 472 git processes per phase review at any history size; draft conclusion for ank
- [[EXP-20261216-fbm01a]] does a content-keyed page store joined with seven worktree manifests answer the heavy readers within 50 ms at 100 k pages; yes for every reader that reaches few rows, and with counts kept per worktree, the project inside FTS5 and membership per row for the aggregates (D2 holds); draft conclusion for ank
- [[EXP-20261216-fjqymm]] can the node's updater and CLI commands update and read one SQLite index in WAL at once with no lost update, no reader error and bounded waits; yes with stat, read, stat and a racy mark for entries written within 1 s of their mtime: 0 lost in 3 trials against 1 to 3 for the control, no reader error, reads p99 0.02 ms; draft conclusion for ank
- [[EXP-20261216-fmvhvw]] can one batched git module answer a phase review at 1 M commits in under ten processes, and under 300 ms from a cache keyed by object ID; yes: 5 processes and 83 ms cold, 1 and 6 ms cached, 3 and 33 ms after a commit, against 0.54.1's 47 and 1.45 s; built in 0.55.0, the inbox at 1 M commits in 26.5 ms; draft conclusion for ank
- [[EXP-20261216-g2cy0z]] does a recursive notify watcher on a 100 k-file vault see every change, and how late, for editor saves, a git checkout of thousands of files and appends to an open file; yes on FSEvents and inotify, nothing missed and no overflow, a checkout reported before it returned; FSEvents reports writes through an open handle only at the close; draft conclusion for ank
