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
yajna is a notebook for work done with coding agents. Agents write at a speed no one can
read, so yajna gives the person in charge the places to stay in charge: every task is a
session with a record, every piece of work goes under a review that does not stop the
next one, a plan is a phase made of its commits, a decision or a conclusion is a draft
until a human approves it, and all of it is there on a phone. Underneath is a lab
notebook in plain markdown and git (projects, experiments, runs that can be re-created,
a daily log), because what an agent did has to be recorded somewhere a human can read,
diff and query. It began as a notebook for bench and dry-lab work, and still is one.

This repo is the tooling: the CLI, the app, the schemas and templates, the plugins and the
documents. It started from the brief in `docs/history/context.md` (2026-10-14), for PhD work that
mixes wet-lab, dry-lab and hardware experiments, and since 2026-10-19 its own work is recorded
here. The lab it was first made for is a repo of its own (`leoank/manthan`).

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
- [ ] [[PHS-20261106-2m7r6j]] Phase 3: the server and agents over HTTP
- [ ] [[PHS-20261117-fysmxe]] Protocol framework: protocols as code (Phase 0, core and render)
- [x] [[PHS-20261118-evfb8n]] Git changes and every worktree in yajna serve
- [x] [[PHS-20261118-j1skx5]] Actions in the changes view: stage, commit, and comments that reach the session
- [x] [[PHS-20261118-k4kfg6]] One web app for the notebook: pages, files and changes in one design (ADR-0041)
- [x] [[PHS-20261124-gpczmk]] Project scope in yajna serve: pick a project, not a worktree (ADR-0043)
- [x] [[PHS-20261216-dh6v39]] Fix architectural issues: cost follows the change, not the notebook
- [x] [[PHS-20261222-hnkpg8]] Cleanup 0: the record says what is true
- [x] [[PHS-20261222-hnkq83]] Cleanup 1: checks where there was prose
- [x] [[PHS-20261222-hnkqrr]] Cleanup 2: one voice on the command line
- [x] [[PHS-20261222-hnkq8v]] Cleanup 3: the CLI crate along its seams
- [x] [[PHS-20261222-hnkqpc]] Cleanup 4: one app
- [x] [[PHS-20261222-hnkrj6]] Cleanup 5: the prose says what is
- [x] [[PHS-20261222-hnkrhf]] Cleanup 6: the edges
- [ ] [[PHS-20261222-hppv8z]] Scaling: what the acceptance left open
- [x] [[PHS-20261223-10qawk]] Learn 0: the decisions and the contract
- [x] [[PHS-20261223-10qsd1]] Learn 1: a lesson in a terminal
- [ ] [[PHS-20261223-10r81m]] Learn 2: the lesson in the app
- [ ] [[PHS-20261223-10rpek]] Learn 3: a teacher from the app
- [ ] [[PHS-20261225-rn5am7]] Learn 3b: what ank found in their first lesson: tangents, the graph, the layout, peeking
- [ ] [[PHS-20261225-rn6dvd]] 0.75: a damaged index, several checkouts, IDs made at once, and what agents leave unsaid
- [ ] [[PHS-20261225-rpecqm]] Learn: the teacher's driver on saarthi 0.30

## Open questions
- The experiment tree takes its theme from an experiment's first tag. Is that enough, or
  does the theme need a field of its own?
- `yajna init project` writes the skill into `.claude/skills/` even where the plugin is
  installed, so two copies load. Should it skip the copy when the plugin is present?

- Does Docs keep yajna's upload as a revision of its own when the owner edits right after
  a publish, or merge them? A merged revision makes `yajna sync pull` refuse
  ([[EXP-20261023-ftnatx]]).
- `mirror` publishes only committed pages, so the published version is in git for the
  merge. Is committing before every sync of a mirror page a burden in practice?
- Does Drive's Markdown export include suggestions made in suggesting mode? If so, a pull
  would bring unaccepted suggestions in as edits.

- Which shared storage do runs on the cluster write to, and does it deliver filesystem
  events at all ([[EXP-20261023-kjtrwp]])?
- `yajna serve` on loopback answers reads without a token; only its writes need one
  (`--review`, ADR-0030). The node's port needs its token for reads too (ADR-0049). Is
  there a shared login node where plain `serve` is used, so that its reads need one as well?
- Which files should the app show next, after text, markdown and images (ADR-0041): CSV and
  TSV tables, PDF, notebooks, TIFF stacks?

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
- `yajna serve` shows the notebook as one web app (React, over a JSON API of pages, files,
  changes and reviews; ADR-0041). `yajna-serve` is its own crate (axum), which knows HTTP and
  files but not the notebook, linked into the one binary (ADR-0027, `docs/files-viewer.md`).
  `yajna site` writes the static pages.
- Every list the API gives is `{items, next, total}`, a window and a cursor (ADR-0053).
- The index is kept by content: a parsed page is keyed by its bytes, each worktree has a
  manifest, and only what changed is read again (ADR-0052, `docs/index-by-content.md`). A
  served notebook's index is kept current by a file watcher (ADR-0055).
- A phase is a set of commits, those that change its page and those it claims, not a range
  (ADR-0047). Code review is designed in `docs/review.md` (ADR-0030) and does not hold up an
  agent's next piece of work (ADR-0046); reproducing runs is in `docs/reproduce.md`
  (ADR-0031).
- Adding todos and log lines to any notebook from any shell is designed in
  `docs/from-anywhere.md` (ADR-0032).
- `yajna node` serves every registered notebook on a machine, on a unix socket and a loopback
  port (ADR-0049); `yajna hub` relays the nodes, so a phone reaches all machines at one
  address (ADR-0050).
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
- React sets `dangerouslySetInnerHTML` again whenever it is given another object, though the HTML is the same: whatever was drawn in it
  (a mermaid diagram) is undone at the next render. Give it one object for as long as the HTML is ([[PHS-20261225-rn5am7]]).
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
- A check that compares every page with every other is quadratic and nobody notices on a
  small notebook: `validate` took 213 s at 100 k pages, 3.5 s once its problems were kept
  with each page and joined as queries ([[EXP-20261216-c00qxp]], ADR-0052).
- Two `yajna new` at once gave out the same counter ID and lost updates to `counters.yaml`,
  until the file was locked from the read to the write ([[EXP-20261128-qdp45p]], ADR-0044).
- Tests that open notebooks in temporary directories filled the user's registry with them; a
  notebook under a temporary directory is no longer registered.
- A check can pass because it ran nothing: with crane, the tests only ran in
  `checks.yajna` once `doCheck` was set there. Look at the count, not only at the exit code.
- A rule that gives no failures may be a rule that cannot fail: `format: date` in a JSON Schema
  is ignored unless the validator is told to check formats. See a check fail once before
  counting what it finds ([[RUN-20261222-k4v4d9]]).

## Experiments
Listed from each experiment's `asks:` and `found:` (ADR-0056).
