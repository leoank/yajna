# The state of yajna at 0.65.0: the audit behind the cleanup plan

Status: historical
As of: 0.65.0

Date: 2026-12-22 · yajna 0.65.0 (commit `3325464`) · read and run on rogue · session
`AGS-20261222-fak2q1`, review `REV-20261222-fdcsgm`, experiment `EXP-20261222-fdfkad` (runs
`RUN-20261222-fdqk04`, `RUN-20261222-ffcmc8`) · written by agent:claude for ank and for the
agent that implements `docs/cleanup-plan.md`.

This is the evidence. The plan says what to do about it and in what order; read the plan
first and come here for the file and line.

**How it was gathered.** Six read-only audits, each by an agent with a fresh context and one
slice of the repo, plus one measured experiment and a walk through the web app in a browser
at 1280 and 390 px. Nothing in the repo was changed by the audits.

**How far to trust it.** Findings marked ✓ were checked again by the author of this report
(by reading the lines, or by running the command). The rest were read by one auditor and are
stated as that auditor found them; "suspected" marks what nobody confirmed. A seventh
agent, with a fresh context, then sampled 45 file-and-line claims from sections B to F: 43
held within a few lines, and the two that did not are corrected here. Line numbers are
those of `3325464` and will move: find a place again by its symbol, not its number.

Sections: [A](#a-identity-and-roadmap) identity and roadmap ·
[B](#b-the-command-line) the command line · [C](#c-the-cli-crate) the CLI crate ·
[D](#d-the-server-and-the-web-app) server and web app · [E](#e-the-prose) prose ·
[F](#f-schemas-templates-and-the-periphery) schemas, templates, periphery ·
[G](#g-rules-kept-by-hand) rules kept by hand · [H](#h-compatibility-paths-carried) compatibility paths.

---

## A. Identity and roadmap

### A1. What yajna says it is, and what it has become

| Where | What it says |
|---|---|
| `README.md:3-6` | "Tooling for a markdown-first lab notebook": typed pages, schemas, a CLI, a Neovim plugin. No server, app, reviews, node or data stores. *Status* (`:136-142`) ends at Phase 1. ✓ |
| `docs/architecture.md:1-10` | "a system for capturing day-to-day lab work", "Status: draft v0.5, 2026-10-15 … a design discussion, not a spec". Agents are goal G4 of several. ✓ |
| `docs/guide/src/introduction.md` | "built for a researcher who works at the bench and at the keyboard on the same day". Agents are one bullet of seven. "What it is not: a database with a web front end." ✓ |
| `notes/README.md` *Introduction* | A lab notebook for PhD work mixing wet-lab, dry-lab and hardware. ✓ |
| `notes/scratch.md` (ank, untracked, this week) | "A research project in human interaction with AI agents … how to stay in control … gates, ways to review … better handoff … fundamentally a communication bandwidth problem." ✓ |

ADR-0046 to ADR-0057 and December's 82 commits are about reviews that do not block agents, a
phase as its commits, signing agents' decisions and conclusions in the app, the node and hub,
scaling the index and git, and session liveness. None is about the bench, protocols,
materials, the ELN or Google Docs. The centre of gravity is the human–agent control loop;
the statement of it is in one untracked file.

The tool's own gates have outrun their owner, which is the bandwidth problem measured on its
author: 13 experiments concluded as drafts wait for approval (the oldest, `EXP-20261128-qdp45p`,
for 24 days; 8 of them covered by no review), 9 decision records are `proposed` (ADR-0035
since 2026-11-06, with eight built steps resting on it; ADR-0050 to 0057), 3 reviews are
open, and no log line in this notebook was written by a human (all 40 log files are agents').

### A2. Phases that are open, and what is really left

| Phase | Status, ticks | What is left |
|---|---|---|
| Phase 1 `PHS-20261106-2m7hc6` | active, 2/4, untouched since 2026-11-06 | ELN upload (no ELN named) and Benchling against real exports (`EXP-20261019-j4xp01`, no runs): both blocked outside the repo |
| Phase 1b `2m7kb7` Google Docs | active, 5/8 | "folders and citations against the real Drive": done, not ticked (log 2026-10-23, `RUN-20261023-d7vw53`). A human round trip of `mirror`: never done. `import` mode: silent |
| Phase 1e `2m7nh7` reproduce | active, 8/9 | A human verification from a fresh clone; two ticked items still say "not yet against oppy" |
| Phase 2 `2m7qaq` data | active, 9/11 | `experiment` and `autoresearch` commands: not built, silent since 2026-11-06. A human verification of the stores |
| Phase 2b `2m7q13` bench planning | planned, 0/1 | A placeholder. No ADR, code or log line. Phase 3 and ADR-0036 still name it as a dependency |
| Phase 3 `2m7r6j` server, HTTP and MCP | active, 7/12 | MCP: no code, no ADR. Event streams: planned. The hub (line 33): built (ADR-0050, `049bea7`), not ticked |
| Phase 4 `2m7rq5` | **planned** ✓ | Its page says "Dropped by ank on 2026-12-14"; the schema has `abandoned` |
| Protocol framework `PHS-20261117-fysmxe` | active, 13/20 | One day of work (2026-11-17), nothing since; seven items open |
| Fix architectural issues `PHS-20261216-dh6v39` | **active**, 14/14 ✓ | Every item ticked, never closed; its leftovers ("a review's 0.5 s, `yajna tasks`, the newest-first sort at 1 M pages, D3 step 2") are in *Notes* only |

Done phases with items "left open when ank closed the phase (2026-12-07)": Phase 1c line 26
(paged viewer for files above the cap); the web app phase `k4kfg6` lines 35-36 (in-file
search, zoom, splits; a Vite dev server). `REV-20261118-gdmj5b` is open 34 days over a phase
closed on 2026-12-07. Phases `j1skx5`, `k4kfg6` and `gpczmk` were closed with no review.

### A3. Experiments that are not concluded

| Experiment | State |
|---|---|
| `EXP-20261106-3t3nn2`, `-3t40bg`, `-3t4cyw` (Xet) | active and `review: approved`; answered, "conclusion for ank to write" |
| `EXP-20261023-cy5j5f` (Drive folders, citations) | active; every check passed in one run; lacks only a conclusion |
| `EXP-20261023-ftnatx` (mirror round trip) | active; scripted half passed, human half never done |
| `EXP-20261023-kjtach`, `-kjtrwp` (serve on big trees, file watching) | active; laptop halves answered; later covered at scale by `EXP-20261216-c00qxp` and `-g2cy0z` (suspected superseded) |
| `EXP-20261023-kjv5wy` (CodeMirror file size) | planned, no runs; asks about the workbench ADR-0041 removed |
| `EXP-20261023-kjvkas` (follow a remote run) | planned, no runs, yet Phase 1c's item citing it is ticked |
| `EXP-20261019-j4xp01` (Benchling) | planned, blocked on real exports |

`EXP-20261124-gq45yv` is approved in the working tree only (uncommitted for a week). Seven
planned or active experiments carry a `review: pending` that `[review] sign` no longer asks for.

### A4. `notes/README.md` beyond *Progress*

Nothing in *Open questions*, *Design* or *Lessons* was written after 2026-11-14.

- *Open questions*: "Experiments keep counter IDs (ADR-0021)" is dead (ADR-0022). "`yajna
  serve` has no authentication" is mostly answered (the `--review` token; the node's port
  needs its token for reads too, ADR-0049 as amended). The files-viewer questions refer to
  a viewer ADR-0041 replaced. The theme-from-first-tag, plugin-and-skill-copy, Docs and ELN
  questions are live or blocked.
- *Design*: "the rendered pages stay JavaScript-free, `files/` is the one application" is
  contradicted by ADR-0041; "the phone reaches it through saarthi's hub, not a server of
  yajna's own" by ADR-0049 and 0050; nothing on the index by content, the watcher, phases as
  commits or reviews that do not block.
- *Lessons*: nothing since 2026-10-24: not the quadratic validator, the counter lock, or
  the tests that polluted the registry.

### A5. The roadmap in `docs/architecture.md`

| Named there | Today |
|---|---|
| `qmd` search (17 mentions; ADR-0007 `accepted`) | Dropped silently; search is FTS5 in the index (ADR-0053). Not in the flake or any source ✓ |
| Central server, git remote, NixOS module | Built differently: socket (0036), writes (0045), node (0049), hub (0050) |
| MCP server | Silent: no code, no ADR |
| Agent tools `related`, `inventory`, `protocol(ID, version)` | Silent |
| `experiment` / `autoresearch` | Not built |
| Wet-lab planning agents, run sheets, inventory, schedules (§7.1) | Zero work (Phase 2b) |
| Live bench monitoring (§7.2), roadmap row 4 | Dropped with Phase 4; the section stands in full |
| Voice and photo capture (ADR-0012 `accepted`) | Moved to saarthi |
| git-annex | Superseded by ADR-0035, itself still `proposed`; the diagram at `:566`, §7.2 and §8 still say annex |
| ELN exporter's last renderer; Benchling import | Blocked; built but never run on real data |
| §8 "a yajna hub … comes later" | Built 2026-12-14 |
| §9 dev shell "git-annex, sqlite, `qmd`, pandoc, typst"; `checks.validate`; `nixosModules.yajna-server` | Only pandoc is there; the check is `checks.notes`; the modules are `homeManagerModules.node` and `hub` |
| §10 `tools/migrations/`, `yajna migrate` | No such directory; `migrate-ids` and `migrate-lines` are in the binary ✓ |
| §12 "Nothing remains open at the architecture level" | 9 proposed ADRs, 11 open questions |

Section by section: historical are the header, 5.3, 5.6, 7.1, 7.2, 11 and 13; current are
1.1, 5.1, 5.5, 5.7 and 7.3; the other thirteen are partly stale. Absent altogether: the web
app, `review` and pre-review, `phase` and `commits:`, `asks:`/`found:`, sessions and
`agent finish`, `data`, `adr`, `run record|shell|diff|reproduce`, `--in`, docs and `checkrefs`.

### A6. What the notebook shows of real use

Evidence of use is an agent reporting it, since ank writes no log lines here.

| Feature | Evidence |
|---|---|
| Web app, changes view, reviews from the phone | Strongest: "ank verified … from the phone" three times on 2026-12-07; fixes from his recordings and reports |
| Reviews, phases, inbox | Used throughout; ank approved 4 reviews |
| `graduate`, `renumber` | Used for real (rc2s2; g2a and vesicle) |
| `sync` publish | Real Drive 2026-10-22; a GitHub issue fixed 2026-11-23; nothing since |
| Node and hub | rogue linked 2026-12-15 |
| Neovim plugin | Requests for dated IDs and citation floats (late November) imply daily use; its review UI has no later mention |
| `data` stores | Agent-checked on oppy 2026-11-06; `data.rs` idle since 2026-11-17 |
| `sync` mirror | Scripted only; `mirror.rs` has two commits, both 2026-10-23 |
| `run --on`, reproduce | Tested against a fake ssh; "not yet against oppy" |
| `checkrefs`, `adopt`, `export`, `import benchling`, the menu, protocols as code | Built once, not mentioned again (the menu since 2026-10-17) |

### A7. Hygiene

`yajna validate`: "ok: 199 page(s) valid" ✓, and blind to everything in A2 and A3.
`notes/tasks.md` holds a header only. `notes/references/library.bib` is 0 bytes.
`notes/runs` is 2.5 MB in 173 files; seven cargo `timings-*.html` in `RUN-20261218-0jrq08`
are 1.5 MB of it. At the root: `scratch.md` is tracked and empty ✓, `result` points at
`yajna-0.32.0` (ignored), `.gitignore:4` ignores `tools/yajna/target/`, which no longer exists.
The last release tag is `v0.19.0` (2026-10-31) ✓.

---

## B. The command line

### B1. The surface, measured (`EXP-20261222-fdfkad`)

88 commands and subcommands, 36 at the top level in one ungrouped list, 74 leaves, 84
distinct long flags ✓.

- **One-line descriptions**: 41 of 88 are longer than 100 characters, 6 longer than 200,
  the longest (`data add`) 313. The same text feeds the top-level list, the guide's
  reference and zsh's completion descriptions ✓.
- **Citations**: 18 commands cite an ADR or a `docs/` path that a user of the installed
  binary cannot open (`run` → `docs/reproduce.md`, `data` → ADR-0035, `review`, `agent`,
  `node`, `hub`, `serve`, `export`, `sync`, `graduate`, `migrate-*`, `phase claim`, …) ✓.
- **No help text**: 43 arguments and options: `review` 31, `hub token` 4, `approve` 2,
  `adr` 2, `data add` 2, `repos forget` 1, `run clean` 1. `--author` is declared separately
  on 20 commands and has help on 9 ✓.
- **No examples**: no `after_help` anywhere.
- **`yajna help`** is "unrecognized subcommand" (`disable_help_subcommand`, `cli.rs:13`) ✓.
- **`yajna new --help`** leaves `phase` out of its types; eight places in the prose tell the
  reader to run `yajna new phase`, which works ✓. The error for an unknown type lists a
  different set, including `review`, which `new` then refuses.

| Shared flag | Where it is | Where it is missing |
|---|---|---|
| `--json` | `checkrefs`, `review inbox`, `adr list` (`review show --files` is TSV) ✓ | `tasks`, `repos`, `show`, `timeline`, `tree`, `runs`, `validate`, `review list/show/todo`, `agent stale`, `phase log`, `data status/check`, `hub token list` |
| `--dry-run` | `adopt`, `export`, `import benchling`, `sync`, `migrate-lines`, `migrate-ids`, `phase migrate` ✓ | `renumber` (renames at once), `graduate`, `data drop`, `data free`, `run clean`, `review merge` |
| `--author` | per command, on 20 ✓; `yajna --author ank log x` is a clap error ✓ | `todo`, `phase *`, `run record`, `review about/update` |
| the project | `--project PRJ-…` (5 commands), positional (`tree`, `graduate`, `worktree`, `phase migrate`), `--in <ns[/PRJ] \| slug>` (4) | one way |

One name, several meanings: `--at` (a file anchor, a timestamp, a commit), `--to` (a commit,
a store, a repo URL), `--from` (a lab path, a branch, a store), `--since` (a date, a git
revision), `--open` (a filter, open the browser), `--note` (text, a boolean), `--host` (a
recorded machine, an HTTP Host). `--kind`, `--type`, `--outcome` and `new <TYPE>` are free
strings checked by hand: no clap validation, no completion, no "possible values".

### B2. Exit codes ✓ (spot-checked)

| Failure | Exit |
|---|---|
| Validation found problems | 1 |
| Usage error caught by clap | 2 |
| Usage error caught by hand (`todo x --due nextyear`, `new run --kind bogus`) | 1 |
| Not in a notebook; unknown ID; refused (a human-only action) | 1 |
| Missing argument without a terminal | 1 with a hint (`show`), 2 from clap (`runs`, `ref`, `result`), 1 with inquire's raw "The input device is not a TTY" (`new`) |
| `tree EXP-…` (wrong type of ID) | 0, "no experiments" |
| Any error inside the menu | 0, printed on stdout |

In source: `Ok(1)` means "ran, found problems" at `commands.rs:955`, `checkrefs.rs:374`,
`data.rs:1466,1527,1628,1903,1976`, `rerun.rs:1480`; every `Err` is also 1 (`main.rs:119-122`).

### B3. What a command prints

238 `println!` and 58 `eprintln!`, no shared helper. Shapes seen: a bare path (`new`),
`created <path>` (`init`), `<file>: HH:MM text` (`log`), `ID: key value, key value`
(`run record`, `approve`), `ID verb at sha` (`phase done`), sentences with `next: …` hints on
stdout (`export`, `renumber`, `init`).

- "The last line is the path" (the skill's `tail -1` idiom) holds for `new`, `adopt` and
  `data add` only. `review open` ends with the range summary, `result` with `results.tsv`,
  an agent's `phase start` has the review path in the middle.
- Streams: `data free` and `data get` report success on stderr only; `phase done` puts
  `note:` on stdout (elsewhere it is stderr); `validate` puts the problems on stdout and the
  count on stderr, so either redirection loses half.
- Empty results: `no open tasks`, `no stale sessions`, `no open reviews`, `no reviews`,
  `no proposed decisions`; but `data status`, `data check`, `run clean` and
  `migrate-lines --dry-run` print nothing.
- `log --in` and `todo --in` from outside a notebook commit the change; inside one the same
  command never commits. `log --help` does not say so.

### B4. Errors

- Three messages for an unknown ID: `EXP-nope: not in the index (not a page, or not valid)`
  ✓ (show, tree, runs, timeline); `PRJ-9999: not found in <absolute path>/notes` (new, phase,
  data, approve); `REV-nope: no such review here or in another worktree`. Wrong-type
  messages vary from good (`PRJ-0001 is a project, not an experiment`) to misleading (`no
  project directory under …/notes/projects`). IDs are case-sensitive with no prefix match.
- `not inside a yajna repo` and `not inside a yajna notebook` ✓. "vault" in `tasks` help,
  "entity" in `show` help and in `unknown entity type`, `unknown page type` in `adopt`.
- 109 single-line and 5 multi-line `fs` calls map an io error to a bare `e.to_string()`, so
  the user sees "No such file or directory" with no path (review 17, commands 13, init 12,
  rerun 10, phase 10, sync 9; e.g. `phase.rs:67,73`, `review.rs:2191-2194`,
  `anywhere.rs:199-205`, `commands.rs:472`).
- `validate`: no grouping by file and no line numbers; `4 problem(s) in 17 page(s)` reads as
  17 bad pages (17 is the number checked); `status: "bogus" is not one of "active", "paused"
  or 3 other candidates` hides the values; `[[EXP-nope]]` is ignored (only well-formed
  unknown IDs are reported); a markdown file without frontmatter under `notes/docs/` is not
  mentioned.
- Grammar: `a experiment needs --project` (also printed for a phase, where `--experiment`
  makes no sense); `reviews a experiment`; `(s)` plurals; `1 log entries`.

### B5. Behaviour that is wrong or surprising (each reproduced in a scratch notebook)

1. **The quickstart cannot reach its own `ok`.** Step 5 records a compute run before the
   first commit; `validate` then fails on "a done compute run records the commit it ran at"
   until `yajna run record`, which the quickstart never mentions.
2. **`log` accepts impossible input** ✓: `--date 2026-13-45`, `--time 25:99`, `--author
   "Agent Smith"` (file `2026-12-22.Agent Smith.md`), `--author ""` (`2026-12-22..md`);
   `validate` passes them. `validate --since 2026-13-99` is accepted.
3. **`review resolve REV T2 T3`** resolves T2 and records "T3" as its comment.
4. **`phase done`** closes a phase with open items (exit 0, a note); its help says "once
   every item is ticked".
5. **Review state**: `review approve` twice appends two approvals; `review update` moves an
   approved review; `review comment` opens a thread on an approved review without a word.
6. **Pages nobody meant**: `new project ""` makes `PRJ-0004-/README.md` and validates; a
   duplicate title is silent; `new agent` as a human succeeds and then fails validation; an
   agent's `review open EXP-…` succeeds and validation then demands `review about` for the
   same experiment; `data add` twice makes two ART pages; `init lab sub/x` inside a notebook
   nests a lab.
7. **`result`** accepts two `===RESULT===` lines and keeps the last; its RUN pages differ
   from `new run` pages (`created: '2026-12-22'` quoted, no `asks:`, no *Notes* or
   *Reproduce*), because `commands.rs:688-759` builds them from a field list through
   `Vault::write_page` and never reads `templates/run.md` or a `.yajna/templates/` override.
8. **A notebook under a temp directory is not registered**, silently: `repos` says "no
   notebooks known yet" after thirty runs in one, and `tasks --all` says "no open tasks".
9. **Silent side effects**: `data add` writes `.gitignore`; `new project --code` scaffolds
   four files and prints one path; every new doc carries `sync: {provider: gdoc, mode:
   publish}`.
10. **`tasks`**: `--done` shows ticked items unmarked; the 56-column path overflows on phase
    pages; no `--json`. `runs` mixes padded and tab-separated columns and adds a `status`
    column only when planned runs exist. `index` says "3 entities" where `validate` says "4
    pages".

### B6. The menu (`tui.rs`)

It offers nine commands of 36 (`new, log, ref, tasks, validate, show, timeline, tree, runs`)
✓ and rejects any other first word, though the line is parsed by the full clap tree. Of the
nine, `runs` and `ref` print a raw clap usage error and `tree` "a project is required"; only
`new`, `log`, `show` and `timeline` ask. Errors go to stdout and the menu exits 0; with
`YAJNA_ANSWERS` an invalid choice ends it silently with 0. Its `new` makes a run with no
experiment, which the CLI refuses. Prompts append `:` to every label (`… with a flake?
(y/N):`, `open in vim? [y/N]:`). `README.md:79`, `conventions.md:66` and
`concepts/notebook.md:111` give three different lists of what the menu offers; none is right.

### B7. Completion

`result --experiment <Tab>` completes files (`new run --experiment` completes experiments);
`phase log`, `approve`, `export` and `renumber` offer every page; nothing is offered for
`new <TYPE>`, `--kind`, `--type`, `--outcome`, `--in`, `--session`, `repos forget`,
`todo done`, `ref` or thread IDs; matching is case-sensitive.

---

## C. The CLI crate

`tools/yajna/src`: 35 modules, about 28,000 lines; `type Res<T> = Result<T, String>`
(`vault.rs:21`) ✓ in 317 places. Clippy: two warnings (`session.rs:221`, `site.rs:518`). No
TODO or FIXME, no commented-out code, no unused dependency. There is no `rustfmt.toml` and
no format check; `data.rs` has 55 lines over 120 columns.

### C1. One job, several implementations

| Job | Implementations |
|---|---|
| Run git | `parallel::git` (`parallel.rs:24`, used by 9 modules) and `export::git` (`export.rs:22`) are identical ✓; `init::git` (`init.rs:732`) does not trim; `parallel::git_with_input` (`:43`). Eleven raw `Command::new("git")`: `rerun.rs:792,1007`, `init.rs:556`, `data.rs:1912,1939`, `sync.rs:1513`, `review.rs:1749,1851,2040,3645`, `session.rs:146`. `is_ancestor` at `review.rs:1387`, `phase.rs:529` and inline at `review.rs:2043,2385`; `rev-parse HEAD` at 5 sites, `--show-prefix` at 6. `review::rev` and `short` (`review.rs:605,626`) are used by phase, rerun, reproduce and conventions |
| Parse `git worktree list --porcelain` | Five: `yajna-serve/src/worktrees.rs:101`, `node.rs:320`, `anywhere.rs:285`, `review.rs:523,633` |
| Edit frontmatter as text | One core in the wrong module: `split_raw`, `edit_frontmatter`, `set_field`, `insert_after` (`init.rs:410-444` ✓, 21 call sites in 12 modules). Three identical "read, set N fields, write" wrappers: `phase::write_fields` (`phase.rs:66`), `session::set_fields` (`session.rs:119`), `import::rewrite` (`import.rs:524`). Block editors: `reproduce::put_block` (`reproduce.rs:190`), `sync::set_doc_id` (`sync.rs:1038`), `adopt::blocks`/`scalar` (`adopt.rs:28,44`). About 15 inline `position/retain(starts_with("key:"))` edits (`review.rs:1690,2470-2485,3023`, `phase.rs:196-199,477`, `reproduce.rs:441`, `migrate.rs:122`). `review::update` edits by line offset through its own `rewrite` (`review.rs:2116-2140,2190`). The `"\n---\n"` fence is searched at `vault.rs:283`, `init.rs:412`, `sync.rs:1063`, `import.rs:538`, `rerun.rs:1460` |
| Quote a YAML scalar | `yamlfmt::dump_scalar`, `title_scalar`, `vault::dump_value` (`vault.rs:904`), `commands::yaml_str` (`commands.rs:975`) |
| Find a markdown section | Nine: `review::section_end` (`review.rs:442`, fence-aware), `anywhere::section_end` (`anywhere.rs:961`, not), `commands::list_on` (`commands.rs:442`), `conventions::section` (`:169`), `review::section_lines` (`:2742`), `sync::find_section` (`sync.rs:654`), inline at `migrate.rs:55`, `validate.rs:108`, `phase.rs:351`, `review.rs:965` |
| Checkbox, link line | Checkbox regex at `anywhere.rs:23`, `index.rs:45`, `review.rs:31`, `sync.rs:51`; "strip to link text" at `site.rs:1020`, `phase.rs:286`; "`- [[ID]] line`" at `validate.rs:26`, `index.rs:41`, `complete.rs:22`, `conventions.rs:202` |
| ID to page | `Vault::find`/`canonical_id` (`vault.rs:631,654`), `Index::path_of`/`canonical_id` (`index.rs:1152-1175`), `query::find` (`query.rs:24`), `review::find` (`review.rs:540`); two page models, `vault::Page` and `index::Entity`, bridged by `review::page_of` (`review.rs:2783`) |
| Walk for files | Eight: `vault.rs:914`, `index.rs:252`, `init.rs:718`, `parallel.rs:504`, `export.rs:396` and `rerun.rs:831` (identical), `import.rs:38`, `data.rs:390,850`. `vault.pages()` (parses every page) has 26 call sites beside 25 `Index::open` |
| Now, today | `vault::clock` (`vault.rs:893`, `YAJNA_NOW`); bypassed at `vault.rs:796` (IDs, `YAJNA_FIXED_TIME`), `anywhere.rs:1234` (overdue uses the system zone, `parse_due` at `:785` the vault's), `anywhere.rs:269`, `node.rs:371`, `parallel.rs:423` |
| XDG directories | `anywhere::xdg`/`home` (`anywhere.rs:150-180`); `index::cache_dir` (`index.rs:132`), `sync::credentials_path` (`sync.rs:413`), `serve::expand` (`serve.rs:15`) roll their own |
| Random token | the `getrandom` crate (`serve.rs:113`); `/dev/urandom` by hand (`node.rs:49` ✓, `yajna-serve/src/hub.rs:145`; no Windows path); `fastrand` for the OAuth PKCE verifier and state (`sync.rs:519-521` ✓), which is not a secure source |
| Smaller | SHA-256 of a file ×4 (`data.rs:1411`, `rerun.rs:1023`, `reproduce.rs:174`, `export.rs:133`); percent-coding ×5; `$EDITOR` ×2; sh quoting ×2 (one errors, one falls back to unquoted); `AUTHOR_RE` ×2 (`writes.rs:19`, `review.rs:46`); JSON string escaping ×2; two `ureq` agents; ad hoc padded tables ×15 |

Atomic writes exist only in the data store (`data.rs:564,572`); every page, `tasks.md`,
`repos.toml` and the node token is a plain `fs::write` (about 80 sites).
`DefaultHasher` names persisted files (`writes.rs:86`, `rerun.rs:264,720`, `keeper.rs:91`,
`index.rs:155,169`, `history.rs:70`); the standard library does not promise its output
across releases (suspected consequence: a toolchain change orphans them).

### C2. Modules against their contents

- **`review.rs`, 3,892 lines.** Its own `// ---` markers: page model and parser 199-515;
  finding 516-586; open and resolve 587-1347; phase commits 1385-1656; list and show
  1657-1899; update and re-anchor 1900-2163; comment and act 2164-2446; verdict, sign,
  inbox, merge, todo 2447-3245; `impl yajna_serve::reviews::Reviews for Served` 3246-3806.
  Misplaced: the *Progress* checklist and phase logic (`Item`, `progress`, `find_item`,
  `phase_name`, `tick_commit`, `start_item`, `follow_phase`, `phase_commits`; `:956-1030`,
  `:1183`, `:1324`, `:1396`), which `phase.rs:15` imports back; the git utilities. Review
  kinds are strings compared at about 25 sites; `target_of` returns `(String, String)`.
- **`site.rs`, 1,630.** Two modules: the classic HTML 1-882, the web app's JSON API 883-1630 ✓.
- **`data.rs`, 1,992.** Stores 53-522; locks and atomic writes 523-713; progress bar
  714-821; add and pack 822-1201; page model 1202-1417; push, pull, get, status 1418-1697;
  drop and free 1698-1905; the large-files-in-git check 1906-1992 (belongs with validate).
- **`sync.rs`, 1,834.** Drive API, folders, OAuth, pandoc and render, commands (`cmd_sync`
  is 278 lines). `mirror.rs` is a clean diff3 unit.
- **`index.rs`, 1,708.** Cache paths, inputs, update, parsers, about 550 lines of queries.
- **`anywhere.rs`, 1,508.** Four things: the user config, XDG and registry (85-450, imported
  by data, writes, sync, index); `--in` targets; log and todo writing; the tasks listing.
- **`rerun.rs` and `reproduce.rs`** have inverted names: `reproduce.rs` holds the `run`
  dispatcher, `run record` and the graduation commit mapper (`:317-500`); `rerun.rs` holds
  `reproduce` (one 399-line function at `:1083`), `shell`, `diff` and the ssh remote.
- **`parallel.rs`** holds the shared git helper, `renumber`, `migrate-ids`, `worktree`.
  **`init.rs`** holds init, graduate and the frontmatter editor.
- **`commands.rs`** is history, not a rule (header: "new, result, ref, validate"): the
  219-line dispatch, `create` (191 lines, 10 positional arguments, also called by
  `writes.rs` and `data.rs`), `list_on`, skill writing, docs-directory registration,
  `scaffold_code`, `cmd_result` with TSV and Python-style JSON (`:649-898`), `cmd_ref`,
  `cmd_validate`, `agent_harness`.
- **Dispatch.** `main.rs` has five branches before a vault is opened and repeats
  `Vault::open(..).ok()` then `anywhere::remember` five times ✓. `commands::run` repeats
  arms `main` already took: `Node` and `Hub` (`commands.rs:121-122` ✓), `Serve{socket}`
  (`:207-210` ✓), `Init` as `unreachable!` (`:239`).

### C3. Leftovers

- Python parity (ADR-0015): `yamlfmt.rs` exists so pages are "byte-identical with the Python
  one"; `py_json` and `tsv_cell` write `True`/`False` (`commands.rs:845-898`);
  `tests/cli.rs:1` "mirror the Python CLI's test suite". The formats are on disk now, so
  this is names and comments, not code to remove.
- `vault.rs:1` "the notebook under `lab/`" ✓; `parallel.rs:604` tells a worktree user to
  create "curated pages (experiments, protocols, materials)" on main, while the skill lets
  experiments be made on a branch; `conventions.rs:611` omits `phase` from the placement
  check though `vault.rs:72` lists it as project-scoped; `vault.rs:96-108` has no
  `phs`/`doc`/`rev` aliases and a no-op `("run","run")`.
- `#[allow(dead_code)]` on `validate::Step` (`validate.rs:95`) and `vault::Repo`
  (`vault.rs:465`); `too_many_arguments` seven times.
- Panics reachable from input: `adopt.rs:146` (`strip_prefix(&root).unwrap()` for a doc
  outside the repo); suspected at `data.rs:1053`, `import.rs:538`, `sync.rs:1258,1357,1669`.

### C4. Tests

`tools/yajna/tests/cli.rs`: 98 tests and 28 helpers in 9,657 lines; 97 spawn the binary (672
runs). The harness (`:9-142`) isolates the environment; 22 hand-built
`Command::new(env!("CARGO_BIN_EXE_yajna"))` sites redo or skip that isolation (`:1349`,
`:3675`, `:4243`, `:9456`). Three HTTP clients (`:3706`, `:3767`, `:5639`), its own
`set_field` (`:6731`). 42 unit tests in 15 modules of `src/`.

| Natural group | Lines | Tests |
|---|---|---|
| serve, http, node, hub | 1,670 | 16 |
| review, phase, approve | 1,650 | 15 |
| init, graduate, worktree, migrate-ids | 1,150 | 12 |
| sync, mirror, docs, adopt | 1,145 | 6 |
| new, validate, conventions | 1,000 | 20 |
| run record, shell, reproduce, ssh | 950 | 7 |
| data stores | 600 | 7 |
| index, query, site, completion | 600 | 6 |
| import, export, refs | 430 | 5 |
| log, todo, sessions | 400 | 4 |
| the harness | about 300 | |

---

## D. The server and the web app

Prefixes: `S/` = `tools/yajna-serve/src/`, `W/` = `tools/yajna-serve/web/src/`, `C/` =
`tools/yajna/src/`.

### D1. Bugs

1. **Commenting on a line in the Changes view very likely crashes the app** ✓ (by reading
   both sides; not reproduced). `W/changes.tsx:435` reads `/api/reviews` as `ReviewRef[]`
   and calls `.filter` at `:437`; since `949ecd9` (ADR-0053) the server answers `{items,
   next, total}` (`C/review.rs:3473`). `W/api.ts:282` was updated, this private copy was
   not. There is no error boundary in `W/`, so the throw unmounts everything.
2. **`serve --review` loses its token on reload**: kept in JS memory only
   (`W/api.ts:373-382`) while `/api/info` keeps saying `review: true` (`S/lib.rs:605`); the
   write controls stay and every write is a 403. The node's cookie has no such problem.
3. **A phone cannot read the signing rows** ✓ (seen at 390 px). On *Reviews*, under "To sign
   on their own", and in the banner on a drafted experiment, the text sits in a 78 px column
   beside an unbreakable `yajna approve EXP-…` and wraps one word a line.
4. **The Log screen scrolls sideways at 390 px** ✓.
5. `NodeHome` never reads `.error` and shows skeletons forever (`W/home.tsx:42-63`);
   `HubHome` says "needs a client token" for any error (`:190`); the home route renders
   `null` when `/api/info` fails (`W/main.tsx:20`).
6. `postJson` does not catch a network failure (`W/api.ts:384`): the browser's raw "Failed
   to fetch" is shown and "Reconnecting…" never appears.
7. Suspected: `S/lib.rs:690-693` falls back to files on disk in the site directory, so a
   stale `.html` from an old `yajna site` may be served for a page that is gone.

### D2. Two interfaces for one page

`yajna serve` answers the web app at `/` and the classic server-rendered site at
`/<ID>.html`, `/index.html`, `/log.html`, `/tasks.html` ✓. They have different navigation,
different chips (the classic page shows "concluded / positive" in green; the app shows two
grey chips) and separate stylesheets. The renderer emits hrefs in the classic form
(`EXP-….html`, `files/#root/path`; `C/site.rs:91,377-393`), strips `files/#` in four places
(`:254,1145,1447,1471`), and the app translates them back (`W/router.tsx:94-100`,
`W/ui.tsx:203`, `W/files.tsx:73`). So a cmd-click or middle-click on a link inside a page's
prose opens the classic page, not the app.

Not found has three faces ✓: an unknown path gets a plain-text `no such page: /x` from the
server with no shell (so does `/EXP-…` without `/p/`); an unknown ID under `/p/` gets "There
is nothing here." with no way back; an unknown client route gets "Nothing at x. Back to the
overview".

### D3. What the walk through the app showed ✓

- Overview: "1 projects"; *Reviews* twice in the sidebar (the inbox, and the page type).
  The sidebar jumps when the branch switch and the lists arrive after first paint.
- A project page is 9,100 px tall and says things twice: the app's *Phases 25* list and the
  page's own *Progress*; *Experiments* (the body's heading, holding one instruction line)
  and *Experiments 26* (the app's list). Its tab title is "yajna · yajna". The app lists
  phases by ID, the page in the author's order.
- An experiment's title is its question in full: a six-line heading on a phone. `asks:`,
  the short line, is shown below in *Details*; backticks in `found:` are not rendered.
- Review rows are titled by ID (`PHS-20261106-2m7r6j …`, truncated) with the same ID on the
  next line; the phase's name is not shown.
- Search lists a run as "RUN-… RUN-…": a run has no title and its `asks:` is not used.
- The Files roots show `…/main/.` and `…/main/../scratch`, not normalised; *Files* appears
  twice as a heading.
- A read-only server shows a command to copy where a signing server shows a button, which
  is right, but it is the row that breaks at 390 px (D1.3).

### D4. The API

Routes (per notebook, `S/lib.rs:555-599`; also under `/n/<ns>/`, `/w/<branch>/`,
`/project/<slug>/` and the hub's `/m/<node>/`):

| Group | Routes |
|---|---|
| App shell | GET `/`, `/p/*`, `/c/*`, `/log`, `/tasks`, `/search`, `/reviews[/*]`, `/changes`, `/files[/*]`, `/assets/*` |
| Classic | GET `/{name}` |
| Pages | GET `/api/notebook`, `/api/pages[/{id}]`, `/api/log`, `/api/tasks`, `/api/search`; POST `/api/log`, `/api/tasks`, `/api/pages` |
| Files | GET `/api/files/roots`, `list`, `stat`, `render`, `raw` |
| Git | GET `/api/git/status`, `log`, `diff`, `file`; POST `stage`, `unstage`, `commit` |
| Reviews | GET+POST `/api/reviews`; GET `/api/inbox`, `/api/reviews/{id}[/file]`; POST `/api/approve`, `/api/decisions/accept`, `/api/reviews/{id}/{action}` |
| Scope, live | GET `/api/worktrees`, `/api/projects`, `/api/events`, `/api/info` |
| Node root | GET `/api/notebooks`, `/api/home[/waiting]`, `/api/hub/tick`, `/api/hub/bytes` |
| Hub | GET `/`, `/api/hub/nodes`, `/node/link`; POST `/node/answer/{id}`; ANY `/m/{node}/…` |

Not called by the app but documented for saarthi (keep): `/api/git/file`, `/api/notebooks`,
`events?threads=1`, `POST /api/pages`, `?order=rank`, `?experiment=`. Undocumented and used
only by tests: `/api/hub/tick` and `/api/hub/bytes`, the instruments of `EXP-20261214-g3c206`,
mounted on every node (`S/lib.rs:426-429`).

- **Lists.** ADR-0053's `{items, next, total}` with a key cursor: pages, log, tasks, search,
  reviews. `/api/files/list` is `{path, mtime, total, entries, next: <offset>}`
  (`S/files.rs:266-274`); `/api/git/log` is `{worktree, commits, next}` with `before=`
  (`S/git.rs:336-362`). Unwindowed lists come as a bare array, `{worktrees}`, `{projects,
  others}`, `{notebooks}`, `{nodes, client, grants}`. The window is built by hand at
  `C/site.rs:935,1235` and `C/review.rs:3473`.
- **Errors.** `{"error": msg}` from six mechanisms (`files::ApiError` at `S/files.rs:137`;
  three identical `fn error` at `S/pages.rs:78`, `writes.rs:108`, `reviews.rs:118`;
  `hub::json_error`; 12 inline `json!`), plus about 21 plain-text bodies. The app parses
  every error as JSON and falls back to `statusText` (`W/api.ts:24`), which is empty under
  HTTP/2. `reviews::blocking` turns every read error into 404 (`S/reviews.rs:127-133`), which
  the app shows as "There is nothing here." with no retry. `may_write`'s refusal says "start
  it with yajna serve --review to comment" for a refused stage, commit or log write too.
- **Auth, pasted.** Constant-time compare ×3 (`S/lib.rs:302`, `hub.rs:226`,
  `reviews.rs:101`); cookie parsing ×2; `token=` parsing ×3; the origin check ×3, and they
  disagree (the node accepts `http://` only, `S/lib.rs:343`; `reviews.rs:115` and
  `hub.rs:543` accept https); the owner-or-token guard in five handlers.
- **Names.** A commit is `{sha, short, time}` (`S/git.rs:344`), `{commit, date}`
  (`C/node.rs:149`) or `{commit, subject}`. A notebook is `notebook` in `/api/info` and
  `namespace` in `/api/notebook`. `/api/info` has three shapes. `/api/approve` signs pages;
  `/api/reviews/{id}/approve` approves a review.
- **Prefixes** are handled in eight places, and the app's route list is written three times
  (`S/lib.rs:558-569`, `W/router.tsx:25-45`, `W/index.html:14`, the last without `search`).
  Suspected: a namespace, branch or slug named `files`, `log`, `tasks`, `changes`,
  `reviews`, `p` or `c` computes the wrong base (`W/base.ts:11-12`).
- **The seam** between the crates is three traits returning `serde_json::Value` (`Pages` 7
  methods, `Reviews` 10, `Writes` 2) and four closures. It leaks: the server decides which
  worktree is a project's by branch prefix (`S/projects.rs:53`), deserialises the CLI's JSON
  and re-serialises it (`:28`), and names `yajna.toml` keys in its errors.
- **`S/lib.rs`** (723 lines plus tests) holds config, the node, auth, embedded assets and
  the classic page; four identical tokio runtime builders; two MIME tables.
- **Caching.** Every embedded file, content-hashed chunks included, is sent `Cache-Control:
  no-cache` with no ETag and no compression (`S/lib.rs:631-637` ✓). First load is about
  362 KB raw (`app.js` 326 KB), re-sent on each full load, at the roughly 1 MB/s the hub
  measured.

### D5. The web app's code

Good: strict TypeScript, no `any`, one fetch library, no unused dependency, colours as
tokens, mermaid and the code view loaded on demand, one breakpoint. Checks: `tsc` only; no
tests, no linter, `noUnusedLocals` off.

- **Fetching.** `W/api.ts` holds 11 queries; 14 more `useQuery` calls with ad hoc keys are
  in the screens. Paging is done three ways (`W/screens.tsx:515`, `W/files.tsx:211`, and git
  log's loop, which re-fetches every loaded page in series on each 15 s poll,
  `W/changes.tsx:183-199`). Nine hand-picked poll intervals; the server's event stream is
  used only by Files. The Reviews project filter runs over the loaded windows only.
- **Components that exist twice.** Dropdowns (`ScopeSwitch`, `WorktreeSwitch`,
  `W/Shell.tsx:75,160`); segmented controls (`.segs`/`on` without `aria-pressed`,
  `W/screens.tsx:606`; `.seg` with it, `W/Shell.tsx:354`); diff views (a unified diff parsed
  in `W/changes.tsx:372-427`; a client-side Myers in `W/linediff.ts` rendered at
  `W/review.tsx:426-447`), with the line-pick logic and its hint text in both; the skeleton
  stack ×3; "the worktree shown" computed ×3.
- **Tables kept on both sides.** Page-type labels (`W/screens.tsx:481`, `C/site.rs:1346`);
  status to colour (`W/ui.tsx:12` ✓, `C/site.rs:321`), which have drifted: the app's lacks
  `positive` and `negative`.
- **Write errors** are shown five ways: a toast (`W/changes.tsx:78`), an `.error` block
  (`W/review.tsx:103`, `W/screens.tsx:754`), `.error-text` (`:568`), two inline styles.
- **Keyboard and labels.** Rows that open things are `<div onClick>` (`W/changes.tsx:156,
  244,343,491`, `W/review.tsx:338,432`); menus have `role="menu"` and no arrow keys; the
  phone drawer has no Escape; only the search inputs are labelled; `.btn.small` is 26 px
  and `.btn` 32 px on a phone (`W/styles.css:324,329`).
- **Copy.** "N for you", "Waiting for you", "Needs you", "Nothing waiting", "Nothing waits
  for you" for one idea; "No open tasks." under the *All* tab; "Reconnecting…" and
  "reconnecting…"; short SHAs made four ways; commit dates relative in Changes and absolute
  on the node home; titles ending "· <notebook>" or "· yajna".
- **Inline styles**: about 170 (`fontSize: 12.5` 21 times).

### D6. Three stylesheets

| | App `W/styles.css` | Classic `C/site.rs:20-70` | Guide `docs/guide/theme/yajna.css` |
|---|---|---|---|
| Background | #f7f7f8 / #111114 | the same, copied by hand ✓ | #ffffff / #0f1117 |
| Text | #1d1d22 / #e8e8ec | the same | #1f2328 / #d4d7dd |
| Accent | #5b5bd6 / #8b8cf6 | the same | #4f46e5 / #8b93ff |
| Border | #e4e4e8 / #2a2a31 | the same | #e5e7eb / #23262f |
| Radius | 10 / 6 px | 10 / 6 px | 8 px |
| Sans | Inter (never loaded) | the same | Inter from Google Fonts |
| Dark | `data-theme` | `prefers-color-scheme` only | mdBook's `.navy` |

The classic sheet is a minified hand copy and already differs (no `--select`, `--accent-2`,
`--accent-tint`; `h2` 12px/600 against 13px/620). The guide's is a third palette, copied from
the neusis docs on purpose. In the app, colours are tokens; type sizes (16 distinct values,
with 10.5, 11.5, 12.5, 13.5, 15.5), weights (8: 500 to 700), radii (8 raw values beside 2
tokens) and spacing are not.

### D7. Stale text in this slice

`S/lib.rs:1-4,13-15` and `C/serve.rs:1-2,201` describe re-rendering the site (against
ADR-0054), as do `yajna serve --help` and `index --help` (`C/cli.rs:427,437,445`) and
`tools/yajna-serve/Cargo.toml:5`; `S/lib.rs:76` "the viewer's saved layout";
`S/reviews.rs:1-9` "the rest of the server stays read-only"; `W/files.tsx:3` "the classic
viewer's"; `W/api.ts:17` and `C/node.rs:25` say reads need no token; `nix/node.nix:39` uses a
real tailnet host name as its example, and the help of `node` and `hub` names sandhi
(`C/cli.rs:716-717,732`).

---

## E. The prose

### E1. Names against the binary (`EXP-20261222-fdfkad`) ✓

A script that takes the command tree from `--help` and reads every tracked prose file found,
outside the ADRs and reports, 15 mentions of a command or flag the binary does not have; 13
are real, from five causes:

| Cause | Where |
|---|---|
| `yajna new --help` omits `phase` | named in `docs/conventions.md:337`, `guides/projects.md:43`, `plugins/yajna/commands/project.md:55`, `code-project.md:47`, `SKILL.md:110,304`, `templates/project.md:19`, `project-code.md:19` |
| `data status --verify` does not exist | `docs/data.md:145` |
| `yajna protocol render` was built as `yajna-protocol render` | `docs/protocol-framework.md:262,464` |
| `yajna use MAT-0210 50uL` was never built | `docs/architecture.md:317` |
| `yajna migrate` is `migrate-ids` and `migrate-lines` | `docs/architecture.md:906` |

Also: install snippets pin `v0.19.0` (`README.md:28,37`, `docs/guide/src/install.md:60,74`);
`ADR-0067`, `ADR-0081` and `ADR-0082` are saarthi's, written as if this repo's
(`docs/review.md:392`, `ADR-0050:41,56`, `tools/yajna-serve/src/hub.rs:129`), and
`architecture.md:857` cites saarthi's 0052 and 0053, which collide with yajna's own. 16 of
88 commands are named by no hand-written guide page: every `data` subcommand, `agent`,
`adr`, `hub run`, `run clean`, `migrate-lines`. With three rules the script is 87% precise
in 2 s; it cannot see E2.

### E2. Rules that changed while the prose stayed

| Rule today | Still taught |
|---|---|
| An experiment's and a run's line is its own `asks:` and `found:`; nothing is listed by hand (ADR-0056; `templates/project.md:31-33`, `conventions.md:97-105`, `SKILL.md:121-127`) | "The line is required" ✓ `quickstart.md:61-67,101`; `concepts/ids-and-links.md:59-72`; `concepts/notebook.md:126`; `guides/projects.md:22`; `guides/experiments.md:32-33,53-55`; `guides/site.md:62-63`; `conventions.md:21,27-28` ✓; `SKILL.md:306-307`; `plugins/yajna/commands/project.md:61-62`; `templates/project-code.md:33-35`. `asks:` appears once in the whole guide |
| An agent drafts a conclusion (ADR-0042) | "once, by you" `guides/experiments.md:43-44`; "leave the *Conclusion* to you" `guides/claude-code.md:45-46`; the templates' "Written once, by a human" |
| Signing is `yajna approve`, which writes the approval record | "approve by setting `review: approved`" `guides/claude-code.md:83-84` |
| `[review] sign` defaults to conclusion, protocol, material | "experiments, protocols, materials … creates or edits one" `concepts/authors.md:43-44`, `guides/claude-code.md:45` |
| A phase is its commits (ADR-0047) | "from its since to its until" `guides/review.md:13` |
| Eight prefixes take date IDs (AGS, ANA, ART, DOC, EXP, PHS, REV, RUN; `vault.rs:73,76` ✓) | five in `conventions.md:81` and `SKILL.md:99`, six in `concepts/ids-and-links.md:10`, three in `guides/parallel.md:38` |
| Search is in the index and the app | "yajna does not search text; qmd does" ✓ `guides/queries.md:89`, `install.md:143`, `conventions.md:564-571` |
| An invalid notebook is indexed (ADR-0052) | "an invalid vault has no index" `conventions.md:576-577`, `guides/queries.md:25-28`, `concepts/notebook.md:139-140` |
| `/` is the web app | `yajna serve --open` as the static site: `guides/site.md:1-12`, `quickstart.md:135-139`, `conventions.md:586-592` |
| An agent resolves a thread it started | "only a human marks it `resolved`" `docs/review.md:30,104` |

More contradictions between documents: `SKILL.md:102` "Never reuse, renumber or hand-edit"
against `SKILL.md:285` and `conventions.md:95` (renumber is the sanctioned change); merging
`main` "at least daily" (`conventions.md:756`, `guides/parallel.md:45`) against "before
allocating anything" (`SKILL.md:286`).

`docs/conventions.md` and the skill are meant to change together. Only in the skill:
stale-session triage, "Designing and planning", the phase procedure, `git add -N` and
`commit --only`, `checkrefs`. Only in conventions: `validate --since`, task tokens,
`todo done`, protocol step attributes, `.yajna/hosts.toml`, export, import, graduation. In
neither: `node`, `hub`.

### E3. One document at a time

- **`README.md`**: `:28,37` the tag; `:129` "ADRs 0001–0021" ✓ (57); `:136-142` *Status*;
  `:56-68` the layout table lacks `tools/yajna-serve/`, `yajna-xet/`, `yajna-protocol/`,
  `nix/`, `.claude-plugin/`, `docs/reports/`; `:79` the menu.
- **`AGENTS.md`**: `:52` names `tools/yajna/Cargo.toml` for the version (it is
  `tools/Cargo.toml:11`; `release.yml:2` has the same slip); *Tooling* does not mention the
  web app's bundle (`nix run .#web`, `checks.web-bundle`), `yajna-protocol` or `nix/`.
- **`docs/conventions.md`**: `:3` "The cheat sheet for Phase 0" ✓; `:40` `vault = "lab"`;
  `:125-130` no DOC, PHS or REV row; `:373-382` the graduation example treats this repo as
  the lab; `:623` cites "architecture 5.8". Walls: `:9-28` (one sentence listing about
  twenty checks), `:253-273`, `:318-346` (phases, under "Software projects"), `:492-551`.
- **The guide**: `reference/config.md` has no `[data]`, `[review]`, `[stores]`,
  `.yajna/hosts.toml` or node and hub state, yet says "`yajna init` writes every key"
  (`:35`); `reference/environment.md` omits `YAJNA_NOW`, `YAJNA_LOCK_WAIT`,
  `YAJNA_REMEMBER_TEMP`, `YAJNA_TRACE_INDEX`, `YAJNA_RECONCILE_SECS`, `XDG_DATA_HOME`;
  `concepts/notebook.md:76-90` has no phase or review; `guides/files.md` covers the app,
  git changes, worktrees, project scope, the write API and the socket under the title
  "Files"; `guides/site.md` ("The static site") opens with `yajna serve`.
- **`docs/guide/build.py`** recurses two levels (so `hub token new|list|revoke` never reach
  the reference), ignores anchors in its link check, and publishes eight design documents
  to the public site as they are (`build.py:107`: `architecture.md`, `files-viewer.md`,
  `review.md`, `reproduce.md`, `from-anywhere.md`, `data.md`, `protocol-framework.md`,
  `conventions.md`), with every ADR as a sidebar entry of the user guide.
- **Design documents**: `docs/files-viewer.md:328-332` "staging, committing and blame are
  not built", token "not built" (both are); `:150` a `/classic/` route; `:153-155` old API
  shapes; `:342` "`nix run .#ui`". `docs/review.md:317-329` the dockview-era diff; `:340`
  `…/files/?token=`; `:351` "every two seconds" (4000 ms). `docs/protocol-framework.md:210`
  `from yajna.protocol import`; `:315,396,471` `lab/protocols/`. `docs/data.md:41` "no
  annex" while `schema/artifact.json` and `templates/artifact.md:8` allow `annex`.
  `docs/reproduce.md:204` "git-annex in Phase 2". `docs/from-anywhere.md:171` remote writes
  over ssh (the node and hub take them now). `docs/microfluidic-compiler.md` never says it
  is unbuilt. `docs/context.md` has no title, date or status.
- **Small READMEs**: `schema/README.md:8-9` promises `tools/migrations/`, `:12` "one Python
  source"; `templates/init/README.md:7-10` (copied into users' labs) omits `phases/`,
  `reviews/`, `docs/`; `tools/yajna.nvim/README.md:12` `[[EXP-0007]]`, `:32` a path on the
  author's machine.

### E4. Private names in public text

The guide is published, and this repo is public. `guides/node.md:63,88-89` prints the full
name of a host on ank's tailnet (under `.ts.net`, with its port) ✓, not repeated here;
`ghost001`, `rogue`, `lgspark1` and sandhi run
through `:60-91`; `oppy` and `/data/ank/vpi` in `guides/runs.md:56,62,175,181`; saarthi in
`guides/files.md:120,199` and `guides/node.md:22`; `author = "ank"`, `manthan` and
`~/workspace/chaos/manthan/main` in `reference/config.md:122-128`; `ank` in
`guides/review.md:70,109`; an experiment of this repo's notebook cited at
`guides/node.md:100`. In `conventions.md` and the skill, which are written into users'
repos: `conventions.md:38-39,146,171,231,270,524`; `SKILL.md:58`. `nix/node.nix:41`.

The guide also speaks in the repo's history: 24 ADR citations (seven in `guides/files.md`),
"Phases are pages since ADR-0034" (`guides/review.md:47`), "A page from before 0.51"
(`guides/projects.md:55`), "The Windows build is new" (`install.md:84`). The templates write
"(ADR-0056)" into the body of pages in users' notebooks.

### E5. Words

| | notebook / repo / repository / vault | page / entity / entry | site / app / viewer |
|---|---|---|---|
| README | 7 / 15 / 0 / 1 | 12 / 1 / 2 | 2 / 0 / 0 |
| conventions.md | 23 / 27 / 4 / 6 | 120 / 6 / 12 | 7 / 5 / 0 |
| SKILL.md | 12 / 16 / 0 / 2 | 73 / 1 / 1 | 1 / 2 / 0 |
| The guide | 129 / 12 / 62 / 11 | 309 / 2 / 24 | 36 / 10 / 9 |
| `--help` | 18 / 116 / 0 / 2 | 93 / 2 / 12 | 8 / 0 / 2 |

"page" has won; "entity" survives in `show` and `timeline` help and in the architecture.
"entry" means a page in one place and a log line in another. The guide says "notebook", the
help says "repo". The app has no name of its own in the guide. "approve" names the command,
"sign" and "sign off" the effect, all three in twelve lines of `guides/review.md:101-113`.
"session page", "AGS page" and "agent session" alternate. "todo" and "to-do".

### E6. The skill

`plugins/yajna/skills/yajna/SKILL.md`: 387 lines, 4,571 words ✓, roughly 7,000 tokens, in
the context of every agent that touches a notebook. Phases are explained in six places
(`:66-69`, `:107-113`, `:157-159`, `:193-245`, `:304-307`, `:380-382`), reviews in four,
closing a session in three, reproducible runs in three. Stale-session triage (`:36-49`)
comes before the commands; "validate before reporting" is the last of thirty commands; the
`[review] sign` rule is inside a twenty-item list.

### E7. Decision records

57 files, 57 rows. Four rows disagree with their file's `Status:` (0019, 0027, 0030, 0031).
About thirty amendments are recorded on the later record only (0027 is amended by 0038,
0039, 0041, 0054; 0036 by 0039, 0040, 0044, 0049; and so on); rows 0005 ("`lab/` as the
vault") and 0009 ("code starts in `projects/`") read `accepted` though ADR-0020 renamed
both. The index's introduction (`docs/decisions/README.md:3-4`) says "choices that are
implemented … `accepted`, `deferred`, `superseded`": no record is `deferred`, nine are
`proposed`, and it does not say `proposed` means "waiting for a human".

---

## F. Schemas, templates and the periphery

### F1. A page type is stated in up to twelve places

| Fact | Stated in |
|---|---|
| type → prefix, template, directory | `vault.rs:55-71` `ENTITIES` (the registry); the `id` pattern in 13 schemas; `conventions.md:127-129`; `concepts/notebook.md:76-90`; `templates/init/README.md:7-10`; `W/screens.tsx:482-484` |
| counter or date ID | `vault.rs:73,76,176` (both lists typed again in `ID_PATTERN`); the schemas; `init.rs:88`; `parallel.rs:17,19,22`; three prose lists |
| lab-only types | `commands.rs:287`, `conventions.rs:605`, `parallel.rs:22`, `init.rs:16-25` |
| project-scoped types | `vault.rs:72`, `conventions.rs:611`, `init.rs:26-33`, `conventions.md:128` |
| status and kind values | the schemas (Rust reads them, `vault.rs:126`); `# a \| b` comments in 17 templates; four prose places |
| what needs a signature | `vault.rs:368,385`, `conventions.rs:187-197` |
| section names and template sentences | the templates; `conventions.rs:27-32,452-457`; `review.lua:122-134`; `page.py:72` |
| frontmatter parsing | Rust `vault.rs`; Lua `init.lua:47-74,428`, `review.lua:85-180`; Python `notebook.py:19-33`, `page.py:26-36` |

Already single-sourced: the validators iterate the embedded schemas (`validate.rs:42-55`);
the guide's page-types reference is generated; the Lua ID matcher has no prefix list.

The 16 schemas have no `$ref` (by choice, `schema/README.md:11-12`) and their copies have
not drifted, except `reference.json`'s `created`, which lacks `format: date`.
`schema_version` is `const: 1` everywhere and no code branches on it. Template enum comments
equal the schema enums today; nothing tests that. Cosmetic: `log.md:5` puts `schema_version`
last; `tags: []` is absent from `agent_session`, `artifact`, `run`, `review`; comment
columns are off at `doc-meeting.md:8`, `review.md:8`, `experiment.md:6`; half the headings
carry a one-line instruction and half do not.

### F2. The Neovim plugin

`init.lua` (links, citations, find, backlinks) is pure Lua; `review.lua` reads with git and
writes through `yajna review …`. It re-implements the REV page parser (`review.lua:44-180`;
`review show` has no `--json`), a `yajna.toml` reader, a BibTeX parser, and backlinks by
`vimgrep`. Bugs: `init.lua:489` matches a namespace with `\w\+`, so one containing `-` gets
no backlinks; `:YajnaFind` reads only `title:`, so runs list as bare IDs. `nvim` is not in
the dev shell, so the test command in `AGENTS.md:45-46` depends on the host's.

### F3. `tools/yajna-protocol`, `tools/zotero`, `tools/corpus`

The protocol package has one day of commits (2026-11-17); `yajna validate` only checks that
a codified protocol's `source` exists; a stale `## Steps` is caught only by `yajna-protocol
page --check`. `render.py:19-20` lists attributes `schema/step.json` does not define.
`notebook.py:37,41` and `tools/corpus/corpus.py:19` say `lab/`. `tools/zotero` and
`tools/corpus` are named only in prose, are in no package, app or check, have no tests, and
were last touched 2026-10-17; the guide points users at `tools/zotero/export.sh`, which a
lab that takes `packages.yajna` does not have.

### F4. The flake, CI and releases

Checks: `yajna` (the workspace's tests), `notes`, `skill-current`, `web-bundle`, `docs`,
`yajna-protocol`, `node-module`, `yajna-nvim`. CI runs `nix flake check` on x86_64-linux,
then builds `.#yajna` again; `pages.yml` builds `.#docs` again; no darwin job, though it is
the development platform and two release targets.

Not checked anywhere: clippy ("must pass", `AGENTS.md:21-22`; in the dev shell only ✓);
`cargo fmt` (nowhere); `claude plugin validate` (`AGENTS.md:37-38`; `claude` is not in the
dev shell). Suspected dead: `flake.nix:35-37` adds `sqlite` and `zstd` "through pkg-config"
while `rusqlite` is `bundled`.

Releases: tags are `v0.2.0`, `v0.18.1`, `v0.19.0` ✓; the workspace is 0.65.0. Nothing
updates the pinned tag in the docs and nothing checks a tag against the version. The guide's
command reference is generated from the current binary, so a user without Nix installs a
binary 46 versions older than the reference they read. Suspected: `release.yml:41` runs
`cargo test --workspace` outside Nix, without the git, pandoc and netcat the flake supplies,
and has not run since 0.19.

---

## G. Rules kept by hand

| Rule | Kept by |
|---|---|
| One version in `tools/Cargo.toml`, `plugin.json`, `pyproject.toml` | a test (`tests/cli.rs:7551`) |
| The repo's skill copy equals the plugin's | `checks.skill-current` |
| `web/dist` matches `web/src` | `checks.web-bundle` |
| The guide builds, its links resolve; the command reference and page types | `checks.docs`, generated |
| Own notes and the example lab validate | `checks.notes` |
| Clippy passes | prose |
| Formatting | nothing |
| `claude plugin validate`, two forms | prose |
| A schema change updates the template, `conventions.md` and a test | prose |
| Template enum comments equal schema enums | nothing |
| The skill restates `conventions.md` | prose; both lag the code (E2) |
| A new index table or column bumps `SCHEMA` | prose (softened: the cache file's name carries the version) |
| Pages are written through templates | prose; `yajna result` is the exception (B5.7) |
| An integration test for every behaviour change | prose |
| An ADR has a row in the index, with the same status | prose (E7) |
| A release tag equals the version; the install tag in README and guide | prose; stale |
| README layout, ADR count, status | prose; stale |
| The help text | nothing; it feeds the reference, the completions and the first impression (B1) |
| A new page type | no rule written; up to twelve edits (F1) |

---

## H. Compatibility paths carried

An inventory, not a list of things to remove: every one keeps an older notebook working.

| Path | Where | Size | Tested |
|---|---|---|---|
| `vault = "<dir>"` (how `lab/` survives) | `vault.rs:346,499`, `review.rs:815`, `serve.rs:51` | 4 lines | no test uses another directory |
| Counter-ID experiments, 4-character date suffixes | `vault.rs:173-176` | 2 lines | yes |
| `previous_id` aliases | `vault.rs:87,630-667`, `index.rs:1152-1175`, `validate.rs:321`, `review.rs:2809`, `commands.rs:311`, `parallel.rs:279` | about 60 | yes |
| `migrate-ids` | `parallel.rs:352-500` | about 150 | yes |
| `migrate-lines` | `migrate.rs` | 135 | yes |
| Reading a line from the parent's "`- [[ID]] line`" | `index.rs:41,1560-1573`, `conventions.rs:200-212,467-480`, `complete.rs:22` | about 50 | yes |
| `phase migrate` | `phase.rs:240-527` | about 290 | yes |
| Flat *Progress* checklists as phases | `review.rs:956-1086,1183-1211`, `phase.rs:30-36`, `complete.rs:199` | about 190 | yes |
| Phase pages without `commits:` | `review.rs:1140-1152,1396-1400`, `phase.rs:214-222,474-477` | about 30 | 2 assertions |
| `projects/<slug>` as the code directory | `rerun.rs:377-380`, `reproduce.rs:348,402-405`, `init.rs:451` | about 10 | none found |
| The conclusion hint from before ADR-0042 | `conventions.rs:28-32` | 1 string | none found |
| `data add --art` on a `store: path` page | `data.rs:1082-1136` | about 55 | yes |
| `site --serve` | `cli.rs:423-436`, `commands.rs:203-205` | about 15 | yes |
| The classic `files/#root/path` link form | `site.rs:391-393`, stripped at `:254,1145,1447,1471` | | |
| CRLF pages | `vault.rs:262-280` | | yes |

There is no migration code for old index schemas (the file's name carries the version and
`SCHEMA`; stale files are deleted, `index.rs:176-198`), no old review format, and no legacy
config key (`UserConfig` is `deny_unknown_fields`).
