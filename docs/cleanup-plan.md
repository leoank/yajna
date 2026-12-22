# Cleanup plan: one source for each fact, one voice, one design

Status: proposal · 2026-12-22 · written by agent:claude at yajna 0.65.0 (`3325464`) in
answer to ank's brief, `docs/cleanup.md` · session `AGS-20261222-fak2q1`, review
`REV-20261222-fdcsgm` · nothing in this document is implemented. An agent with a fresh
context then read it against the code; the seventeen problems it found are corrected here.

For the agent that implements it: this document says what to change, in what order, and how
to know each step is done. The evidence, with files and lines, is in
`docs/reports/2026-12-22-cleanup-audit.md`; references such as (audit B5) point there. The
measured part is `EXP-20261222-fdfkad`. Read section 4 before you touch anything, and do
not start a phase whose decision in section 3 ank has not made.

Contents: [1](#1-the-verdict) the verdict · [2](#2-four-moves) four moves ·
[3](#3-decisions-that-are-anks) decisions that are ank's ·
[4](#4-rules-for-the-implementing-agent) rules for the implementing agent ·
[5](#5-the-phases) the phases · [6](#6-the-standard) the standard ·
[7](#7-order-size-and-risk) order, size and risk · [8](#8-what-not-to-do) what not to do.

---

## 1. The verdict

### What still makes sense

Keep all of it; none of the cleanup is aimed here.

- **Markdown as the write model, everything else a cache.** Typed pages, schemas and
  templates as the contract, IDs from the CLI, `validate` as the gate. Two months and 65
  versions have not strained it.
- **The control loop.** Sessions, phases as their commits, reviews that do not block the
  agent, drafts a human approves, the inbox, and the app that shows all of it on a phone.
  It is the most developed part, the most used (audit A6), and what ank now says the
  project is for.
- **Experiment before deciding**, with runs that can be re-created.
- **The checks that already replace a rule**: `skill-current`, `web-bundle`, the generated
  command reference and page types, the guide's link check, one version asserted by a test.
  The plan extends this pattern; it does not invent one.
- **The crate boundaries**: `yajna-serve` knows HTTP and files, `yajna-xet` knows bytes.
- The code is in better condition than its size suggests: no dead dependencies, no
  commented-out code, no TODOs, two clippy warnings, strict TypeScript with no `any`.

### What no longer holds

- **The front doors describe another project.** The README, the guide's introduction, the
  architecture document and the project page all present a bench notebook. Everything
  since mid-November is the human–agent control loop, and its only statement is an
  untracked note (audit A1).
- **`docs/architecture.md` is an options paper from 2026-10-15** with patches: of 24
  sections, 6 are history and 13 partly stale; the web app, reviews, phases, sessions and
  data stores are not in it at all (audit A5).
- **Plans that ended without being closed.** Phase 4 is dropped and `planned`; one phase is
  fully ticked and `active`; Phase 2b, MCP, the ELN, Benchling, `mirror` and the protocol
  framework have been silent for five to nine weeks while other records wait on them
  (audit A2, A3).
- **The gates have outrun their owner.** 13 draft conclusions, 9 proposed decisions and 3
  reviews wait on ank; one decision has been `proposed` since 2026-11-06 with eight built
  steps on it. This is the project's own finding about bandwidth, and it is why phase 0
  starts with the owner's queue.
- **Rules the code changed and the prose still teaches.** The guide tells a new user that
  listing each experiment by hand "is required" (ADR-0056 ended that), and that only a
  human writes a conclusion (ADR-0042 ended that) (audit E2).
- **The installable binary is 46 versions behind its own reference** (audit F4).
- **One real crash and several broken surfaces** found on the way (audit D1, B5).

### Why it drifted

Four causes account for nearly every finding, and section 2 answers each.

1. **A fact lives in several hand-kept copies.** A page type is stated in up to twelve
   places (audit F1); a rule in `conventions.md`, the skill and the guide; the palette in
   three stylesheets; a list's shape is built by hand three times; a link has two forms that
   are translated back and forth.
2. **No surface has a written standard.** Each round wrote its help, messages, empty
   states and copy afresh: 41 of 88 one-line descriptions run past 100 characters, 43
   arguments have no help, "unknown ID" has three wordings, "waiting for you" five.
3. **Modules grew by accretion.** `review.rs` (3,892 lines) holds the phase checklist and
   560 lines of HTTP adapter; `site.rs` holds the app's JSON API; the frontmatter editor
   lives in `init.rs` and the git helper in `parallel.rs` (audit C2).
4. **Nothing closes a record when the plan changes**, and `validate` cannot see that it
   should.

---

## 2. Four moves

Everything in section 5 is one of these, applied to one surface.

1. **One source for each fact, and a check for each rule.** Where a fact has copies, pick
   the source and derive or test the rest: the entity registry, the rule fragments, the
   token file, the list window, the link form. Where `AGENTS.md` says "must", make a check
   say it (audit G lists fourteen rules kept by prose or by nothing).
2. **One standard for everything a person reads**: the words, the shape of a help line, a
   message, an exit code, an empty state, a date. It is section 6, it becomes
   `docs/style.md`, and tests hold what tests can.
3. **Split along the seams that are already there.** Moves without logic changes, then one
   implementation for each repeated job.
4. **Say what the project is, once, and close what ended.** One identity paragraph used by
   every front door; a current architecture beside the archived one; phases, experiments
   and questions brought to their real state.

**What the experiment changed.** Before recommending a check of the prose against the
binary, `EXP-20261222-fdfkad` measured one. It is fit for `nix flake check` (2 s, 87%
precise after three rules), and it showed the drift in command names is small: five causes,
the largest the binary's own help. So the plan does not generate more of the guide from the
binary. It also showed what such a check cannot see: a rule that changed while its commands
stayed (audit E2). That is why move 1 includes writing each rule once (phase 5), not only
checking names.

---

## 3. Decisions that are ank's

Each is yours to make; each has a recommendation and says what waits on it. An agent
records the outcome as a decision record, `Status: proposed` unless you made it in the
conversation.

| # | Decision | Recommendation | Waits on it |
|---|---|---|---|
| D1 | **What yajna is.** Do the README, the guide, the project page and the architecture lead with the control loop (the statement in `notes/scratch.md`), with the lab notebook as what it runs on? | Yes. A draft is in step 5.1 for you to edit; it is your sentence, not an agent's | Phase 5 |
| D2 | **The bench and institution track**: Phase 1 (ELN upload, Benchling), 1b (`mirror`, `import` mode), 2 (`experiment`, `autoresearch`), 2b (run sheets, inventory), the protocol framework's seven open items. Keep, defer or drop, one by one | Defer all five: the code and its tests stay, the phases say so on their page, the guide moves them under "Lab work", and no polish is spent on them in this plan. Dropping is not proposed: the brief is to lose no function, and what they cost to keep is their tests' running time | Phase 0 records it; phase 5 places the guide pages |
| D3 | **MCP** in Phase 3's title and first item | Drop it from the phase; the node and hub took its place. A new phase if it returns | Phase 0 |
| D4 | **Two interfaces in `yajna serve`.** The same page is the app at `/p/<ID>` and the classic page at `/<ID>.html` (audit D2) | In `serve` and the node, `/<ID>.html`, `/index.html`, `/log.html`, `/tasks.html` redirect to the app's routes; `yajna site` keeps writing the classic pages for publishing. One interface per server, no function lost. Check with saarthi first (4.4) | 4.4 |
| D5 | **Exit codes** (audit B2) | Three, kept simple: 0 done, 1 failed or found problems, 2 the command line was wrong. The change is that usage errors caught by hand move from 1 to 2. "Found problems" against "could not run" is told apart in `--json`, not by more codes | 2.6 |
| D6 | **Shared flags.** `--author` once, on `yajna` itself; `--json` on every command that lists or shows; `--dry-run` on every command that renames, moves or deletes | Yes to all three: they add and break nothing (`log --author x` keeps working). Do not rename `--at`, `--to`, `--from`: agents and the skill know them; say in each one's help what it takes | 2.3 |
| D7 | **Where a command's result goes.** Today "the last line is the path" holds for three commands (audit B3) | stdout carries the result and nothing else; notes and hints go to stderr. `f=$(yajna … \| tail -1)` then works everywhere it is used | 2.5; run X1 first |
| D8 | **The word for a human's signature**: "approve", "sign" and "sign off" are all in use (audit E5) | "approve" is the command and the frontmatter, so it is the verb everywhere; "signed" is not used in new text; the `[review] sign` key keeps its name | Section 6, then 2.7 and 4.6 |
| D9 | **The skill's size.** About 7,000 tokens in every agent's context, phases explained in six places (audit E6) | A core of about 150 lines that keeps the whole phase procedure, with docs and sync, reproducible runs in detail, worktrees, designing, and stale sessions as reference files beside it, read when needed. Run X3 first: it is a change to how agents behave | 5.4 |
| D10 | **Private names in the public guide**: a tailnet host name, machine names, `/data/ank/…` (audit E4) | Replace with one example lab (`ada`, `mylab`, `bench1`, `gpu1`) in the guide, `conventions.md`, the skill, the help text and `nix/node.nix`. The host name is on GitHub Pages now; the replacement is the first step of phase 5 and can be made today on its own. It stays in git history unless you rewrite it, which this plan does not propose | 5.2 |
| D11 | **What the guide publishes as "Design"**: the architecture as it is, and all 57 ADRs as sidebar entries | Publish `current` design documents under *Design* and proposals under *Proposals*, each with a banner made from its status line; keep the decision records but folded under one sidebar entry (`book.toml` already folds sections) | 5.3 |
| D12 | **The guide's look.** Its palette is a third one, copied from the neusis docs on purpose (audit D6) | Give it the app's tokens so the guide, the app and a published site read as one product. Lowest priority; skip it if the neusis family resemblance matters more | 4.5 |
| D13 | **Releases.** The last tag is `v0.19.0` | Cut one at the end of phase 6 (or now, on its own, if you want the binary current sooner), then one a month or when a user asks; the docs stop pinning a tag (1.6) | 6.4 |
| D14 | **A browser check for the app.** It has no test runner, and the flake has no browser, so the app's bugs and phase 4's "done" are judged by hand (the project page's open question from October) | A check on Linux only, with the Playwright browsers nixpkgs ships, that opens the screens of 4.0 at 390 and 1280 px and fails on a console error, a sideways scroll, or a failed comment on a diff line; skipped on darwin. Without it, phase 4 is checked by hand against X5's pictures | 4.0; the tests of 0.3 a, b, g, h |

Smaller calls that are also yours, asked where they come up: whether the `--review` token
may be kept for the tab's life (0.3g); whether your check of 2026-12-07 answers
`EXP-20261023-kjvkas` (0.2); the names of the command groups (2.2); what the second
*Reviews* in the sidebar is called (4.6).

Not a decision, but yours alone: the owner's queue in step 0.1.

---

## 4. Rules for the implementing agent

1. **Nothing a user relies on stops working.** A step that changes what a user sees, what
   a script reads, or what input is accepted is marked **[visible]**; it carries a test for
   the new behaviour, a line in the guide where the old one was described, and, where
   section 3 lists it, ank's decision first. Refusing input that only ever produced a
   broken page (an empty title, a date that does not exist) is a fix, and still marked.
2. **Moves and changes never share a commit.** A commit that moves code changes no logic:
   the tests pass unchanged before and after it. Then the change, on its own.
3. **Green before and after every step**: `cargo test --workspace` and `cargo clippy
   --workspace --all-targets` in `tools/`, the Neovim tests, `yajna validate`, and `nix
   flake check` before a phase is closed. A message a test asserts changes in the same
   commit as the test. A change under `tools/yajna-serve/web/src` rebuilds the bundle in
   the same commit (`nix run .#web`), or `checks.web-bundle` fails. A change to the skill
   or the plugin runs `yajna skill` and both `claude plugin validate` forms by hand.
   **A cargo test sees only `tools/`, `schema/`, `templates/` and `plugins/`** under Nix
   (`flake.nix`, the crane source): a check that reads `docs/` or `notes/` belongs in a
   flake check that takes the whole source, as `checks.docs` does.
4. **Leave these alone**: the Xet format (`tools/yajna-xet`); `mirror.rs`'s merge; what is
   on disk in users' notebooks (the YAML quoting of `yamlfmt.rs`, `True`/`False` in
   `results.tsv`, the ID patterns with their older forms); every path in audit H, which is
   an inventory of what keeps older notebooks working, not a removal list.
5. **saarthi reads this API and embeds this crate** (ADR-0038, ADR-0053). A change to a
   route, a response shape or a plain-text body it may match gets a handoff note in
   `docs/reports/`, as `2026-12-17-saarthi-handoff.md` did, before it lands.
6. **Line numbers in the audit are those of `3325464`.** Find a place by its symbol.
7. **This repo's own procedure applies**: a `PHS` page per phase below (`yajna new phase
   "<title>"`), started before its work, every commit claimed, closed when ticked, its
   review pre-reviewed; a session page per task; one version bump per round in the three
   files; decisions as ADRs. Where a step rests on something nobody has measured, the
   experiment is named (X1 to X5) and runs first.
8. **Do not fix what you find on the way** unless it is in the step. Add it to the phase's
   *Notes* or to `yajna todo`.

Experiments to run before the step that rests on them:

| | Question | Before |
|---|---|---|
| X1 | Who reads yajna's stdout? Search the skill, the plugin's commands, the Neovim plugin, and the run scripts and docs of every notebook `yajna repos` lists for `$(yajna`, `\| tail`, `\| head` and backticks; list each consumer and what it expects | 2.5 |
| X2 | How many new failures does each new or tightened `validate` rule produce on the notebooks this machine has (`yajna repos`)? A rule that fails an existing notebook starts on a date, as the log-day check does (`session.rs:19`) | 1.4, 1.5, 1.7 |
| X3 | Do agents follow the phase and review procedure as well with the shorter skill? The same three scripted tasks in a scratch notebook under the old and the new skill, judged by `validate`, `phase log` and whether the session was closed | 5.4 |
| X4 | What does a first load of the app cost through the hub, before and after cached assets? `EXP-20261214-g3c206`'s instruments are still mounted (`/api/hub/tick`, `/api/hub/bytes`) | 4.2.4 |
| X5 | What does the app look like now? Every screen in 4.0's list at 390 and 1280 px, light and dark, kept with `yajna data` as the baseline the refactor is compared with by eye | 4.3 |

---

## 5. The phases

Seven phases, in this order: 0, 1, then 3's moves (3.1 and 3.2, merged quickly, because
phases 2 and 4 edit the files they split and git does not carry an edit into a split
file), then 2, 4 and 5, then 3's remaining steps and 6. After 3's moves, phase 2 (strings
and flags in `tools/yajna/src`), phase 4 (`tools/yajna-serve`, its app, and the two adapter
modules `pages_api.rs` and `review/served.rs`) and phase 5 (prose) can be in separate
worktrees; where two of them meet, the step says which owns the piece.

### Phase 0. The record says what is true

No code except the bug fixes in 0.3. Title: `Cleanup 0: the record says what is true`.

**0.1 The owner's queue (ank).** Only a human can do these; an agent prints them and waits
for none of them.

```
yajna review inbox                                   # what follows, as the tool sees it
yajna review approve REV-20261214-dg8abz REV-20261216-dhaghp   # approves 5 experiments with them
yajna review approve REV-20261118-gdmj5b             # a phase closed on 2026-12-07
yajna approve EXP-20261128-qdp45p EXP-20261214-cqe8pw EXP-20261216-c00qxp EXP-20261217-cj6z69 \
              EXP-20261218-0jm6ws EXP-20261218-b9azzq EXP-20261218-crmb4p EXP-20261221-dxqex6
yajna adr list                                       # 0035 and 0050 to 0057 are proposed
yajna adr accept <path>                              # for each you accept
git commit --only notes/experiments/EXP-20261124-gq45yv-*.md   # approved a week ago, never committed
```

Read before approving: `EXP-20261217-cj6z69` is a negative outcome on the scaling
acceptance, and its leftovers are 0.2's second item.

Also yours: `EXP-20261106-3t3nn2`, `-3t40bg` and `-3t4cyw` (Xet) are `active`, approved by
you on 2026-11-18, and each says "conclusion for ank to write". Write them, or tell an agent
to draft them (the page then goes back to `review: pending`, which only your word allows).
Phases 1e and 2 each wait on one check only you can make ("Verified: … from a fresh clone");
say whether you will make it or the item is to be reworded.

**0.2 Records an agent brings up to date** (audit A2 to A4). Each is an edit to a page,
committed as `docs(notes): …`.

- `PHS-20261106-2m7rq5` (Phase 4): `status: abandoned`.
- `PHS-20261216-dh6v39`: its four "Left open" items become items of a new phase (`Scaling:
  what the acceptance left open`) or of `yajna todo`; then `yajna phase done`.
- Phase 3: tick the hub item (ADR-0050, `049bea7`); the MCP item and the title follow D3.
- Phases 1, 1b, 2, 2b and the protocol framework: what D2 decides, written in each page's
  *Notes* with the date. A deferred phase stays `active` or `planned` with a first line
  under *Goal* saying "Deferred on <date> by ank: <why>"; the schema has no `paused` for a
  phase and this plan does not add one.
- Phase 1b: tick "folders and citations against the real Drive" (`RUN-20261023-d7vw53`).
- Draft the conclusion the runs already carry (ADR-0042), `review: pending`:
  `EXP-20261023-cy5j5f`. Not the three Xet experiments: they are approved pages whose
  conclusion is ank's (0.1). Conclude the laptop halves of `EXP-20261023-kjtach` and `-kjtrwp`, saying in each conclusion that
  `EXP-20261216-c00qxp` and `-g2cy0z` later measured the same at scale.
  `EXP-20261023-kjv5wy`: `status: abandoned`, it asks about a workbench ADR-0041 removed.
  `EXP-20261023-kjvkas`: ask ank whether his check of 2026-12-07 answers it; do not guess.
- Remove `review: pending` from the experiments still planned or active after the above
  that `[review] sign` no longer asks to carry it (`yajna review inbox --json` lists them).
- `notes/README.md`: delete the dead open question (counter IDs); rewrite the ones about
  authentication and the files viewer against ADR-0030, 0041 and 0049; bring *Design* to
  ADR-0041, 0047, 0049, 0050, 0052 and 0055; add the lessons since October (the quadratic
  validator, the counter lock, the tests that filled the registry, a check that passed
  because it ran no tests). The *Introduction* waits for D1.
- `docs/decisions/README.md`: the introduction names `proposed` and says what it means; the
  four rows that disagree with their file agree (0019, 0027, 0030, 0031); rows 0005, 0007,
  0009 and 0012 say what amended or replaced them. Rows only: an accepted record is not
  rewritten.
- Strays: `git rm scratch.md` (tracked, empty); `.gitignore` line 4. `notes/scratch.md` is
  ank's and untracked: leave it, and tell him it holds the statement D1 needs.

**0.3 Bugs found by the audit, each its own commit.** They are here because they are wrong
today and none depends on a later phase. Those in the CLI each get a test (c to f, i, j;
e and f are **[visible]**). Those in the app (a, b, g, h) cannot: it has no test runner
(D14). Until it has, each is checked by hand in a browser at 390 and 1280 px, with what was
done and seen written in the phase's *Notes*, and the bundle is rebuilt in the same commit.

| | Bug | Fix | Audit |
|---|---|---|---|
| a | Commenting on a line in Changes very likely crashes the app | `changes.tsx` reads the window through `api.ts`; an error boundary around the routed screen so one screen's throw cannot take the shell | D1.1 |
| b | Signing rows and the draft banner unreadable at 390 px; the Log screen scrolls sideways | The command wraps under the text below the breakpoint; the log row's content may break | D1.3, D1.4 |
| c | `yajna new --help` omits `phase`; the unknown-type error lists another set | Both print the types `yajna new` creates, from the registry | B1, E1 |
| d | The quickstart ends in a failing `validate` | Commit before the run and add `yajna run record` after it, in the page; step 2.10 makes the page a check | B5.1 |
| e | `log` accepts `--date 2026-13-45`, `--time 25:99`, `--author ""` | Parse all three where they enter (2.4 generalises this) | B5.2 |
| f | `review resolve REV T2 T3` records "T3" as a comment | Accept several threads, as `review approve` accepts several reviews; text that is only `T<n>` is a thread | B5.3 |
| g | `serve --review` loses its token on reload and keeps showing write controls | The controls go, with a line saying why, on the first refused write; keeping the token for the tab's life (`sessionStorage`) is the better fix if the token may be kept there, which is ank's call | D1.2 |
| h | The node's home shows skeletons forever on an error | Show the error with a retry, as other screens do | D1.5 |
| i | The OAuth verifier and state come from `fastrand` | The `getrandom` crate, as `serve.rs:113` uses (already a dependency of `yajna`) | C1 |
| j | `phase done` help says "once every item is ticked"; it closes with open items and a note | The help says what it does (ank closes phases with items left open, audit A2) | B5.4 |

**Done when**: `yajna validate` passes; `yajna tasks` lists only work that is planned;
`yajna review inbox` holds only what ank chose to leave; each CLI bug's test fails before
its fix and passes after; each app bug has its hand check in *Notes*.

### Phase 1. Checks where there was prose

Title: `Cleanup 1: checks where there was prose`. Every later phase leans on these.

**1.1 Clippy and formatting in `nix flake check`.** crane's `cargoClippy` and `cargoFmt`
on the dependency artefact the package already builds (`flake.nix`, `cli pkgs`). The first
`cargo fmt` is one commit on its own with nothing else in it, listed in a new
`.git-blame-ignore-revs`. Before it, try `max_width` 100 and 120 and take the one with the
smaller diff (`data.rs` has 55 lines past 120, so the code was not formatted at one width).
`rustfmt.toml` goes under `tools/`, which is the crane source's root. Fix the two clippy
warnings. Add `neovim` to the dev shell so the command in `AGENTS.md` runs anywhere.

**1.2 `checks.prose-current`: the prose names what the binary has.** Port
`notes/runs/RUN-20261222-fdqk04/drift.py` (with `DRIFT_RULES=2`) into `docs/guide/build.py`
or beside it, run by a flake check that takes the whole source and has `yajna` on its
path, as `checks.docs` does. Two things change from the experiment's script:

- **It reads the command tree from the binary as data, not from `--help`.** A hidden
  `yajna __tree` prints the clap tree as JSON (each command's path, group, description,
  arguments and their help). `build.py`'s command reference and this check read it. Parsing help text would break the day 2.2 groups the top level: both
  `build.py:32-44` and `drift.py` find commands under a `Commands:` line.
- **It walks the source it is given** instead of calling `git ls-files`: the sandbox has
  no git, and a flake's source holds only tracked files.

It fails on:

- `yajna <command> [<subcommand>]` in a code span or a shell block that is not in the
  command tree, and a `--flag` the command does not take;
- an `ADR-NNNN` with no file here. Another repo's record is written with the repo's name
  directly before it (`saarthi's ADR-0082`), which the check skips; reword the ones that
  are not (`docs/review.md:392`, `docs/architecture.md:857`);
- a `YAJNA_*` variable read in `tools/*/src` and missing from `reference/environment.md`.

The keys of `yajna.toml` are not in this check: nothing outside the crate can see the
config structs. Step 5.6 corrects `reference/config.md` by hand; if you see a cheap way to
hold it (a unit test that the commented `yajna.toml` `init` writes names every table the
structs accept, and the reference copied from that), propose it there.

Scope: `README.md`, `AGENTS.md`, `docs/guide/src/**`, `docs/conventions.md`,
`docs/files-viewer.md`, `review.md`, `reproduce.md`, `from-anywhere.md`, `data.md`,
`plugins/**`, `templates/**`, the small READMEs, and the help text itself. Not
`docs/architecture.md` until 5.3 replaces it, not the proposals, the ADRs or
`docs/reports/`. Step 5.3 changes this list to "every design document marked `current`".

The two false alarms left in the run are sentences that say a command does not exist; reword them so the non-command is not in a code span (`docs/review.md:77`,
`guides/protocols-as-code.md:173`) rather than adding a way to mark exceptions. Fix the 13
true hits in the same phase.

While in `build.py`: recurse the command reference to every depth (`hub token new` is
missing today), and check anchors, not only files.

**1.3** is step 2.2's test; it lands there, so this phase can be closed before phase 2.

**1.4 One registry of page types, and a test that the copies agree** (audit F1).
`Entity` in `vault.rs` gains what the code already distinguishes in separate lists:
- how its ID is made: a counter, a date ID for a curated page (`DATED_PREFIXES`), or a date
  ID for a volume page (`VOLUME_PREFIXES`); plus whether an older counter form is still
  read (EXP and ANA, which are in both halves of `ID_PATTERN`);
- where it lives: a lab only (`PRO`, `MAT`, `EQP`, `BLD`), a project (`PROJECT_SCOPED`), or
  either (project, session, doc, review).

`ID_PATTERN`, the three prefix lists, and the lists at `parallel.rs:17-22`,
`commands.rs:287` and `conventions.rs:605,611` are derived from it. `init.rs`'s directory
lists stay as they are (they also hold `log` and `references`, which are not page types,
and changing what `init` creates is not part of this step); a test asserts each page-type
directory in them is the registry's.

A cargo test (it reads only `schema/` and `templates/`): every entity has a schema whose
`id` pattern fits how its ID is made, and a template; every `# a | b | c` comment in a
template equals the schema's enum. A list of old IDs parses before and after (audit H).
The prose tables (`docs/conventions.md`, `concepts/notebook.md`, the date-ID lists) are
held by `checks.prose-current`, which can read `docs/`: every prefix `yajna __tree`
reports appears in each.

What the registry will show wrong, each **[visible]** and after X2: `conventions.rs:611`
omits `phase` from the placement check (adding it is a new failure for a phase page in the
wrong place); the aliases lack `phs`, `doc`, `rev`; `reference.json`'s `created` lacks
`format: date` (a schema change: template, `conventions.md` and a test with it).

**1.5 Decision records checked.** **[visible]** In `yajna validate`, for a notebook with a
decisions directory: every record has a row, and the first word of the row's status is the
first word of the record's `Status:` (`accepted (ank, 2026-12-22)` in the file and
`accepted, amended by 0036` in the row agree; `proposed` against `accepted` does not). The
rest of a row is free, which is where 0.2 writes what amended a record. Run X2 first.

**1.6 No pinned tag anywhere.** A release exists for few versions (three tags in 65), so
the docs cannot name "the version". `release.yml` uploads each archive under a second name
without the tag (`yajna-<target>.tar.gz`); the README and `install.md` download
`releases/latest/download/yajna-<target>.tar.gz` and say that `yajna --version` tells you
what you have, and that the reference on the site describes `main`. `release.yml` fails
when the tag is not the workspace version, and names `tools/Cargo.toml` (as `AGENTS.md:52`
should). The new snippets work from the next release (6.4); land them with it, or have ank
add the tagless names to `v0.19.0`'s assets first (`gh release upload`).

**1.7 `validate` says what waits to be closed** (cause 4 of section 1). **[visible]** Notes on stderr
that do not fail the run: a phase `active` with every item ticked ("close it: `yajna phase
done PHS-…`"); a review open on a phase that is `done`; an experiment `active` whose newest
run is older than 30 days. Run X2 first, to see how noisy they are on real notebooks; drop
a note that fires on more than a handful.

**1.8 `AGENTS.md` names the check beside each rule** and loses the rules a check now holds
as prose. What stays prose after this phase: `claude plugin validate` (the tool is not in
the sandbox), an integration test for every behaviour change, and the Xet comparison rerun.

**Done when**: `nix flake check` fails on each of: a clippy warning, an unformatted file, a
guide page naming `yajna nosuch`, a template comment with a status the schema lacks; and
`yajna validate` fails on a decision record whose row says another status.

### Phase 2. One voice on the command line

Title: `Cleanup 2: one voice on the command line`. Write `docs/style.md` from section 6
first (2.1), with D5 to D8 decided; every step after it applies that document.

**2.2 Help.** Each command: a one-line description of at most 72 characters; the rest in
`long_about`; one to three real invocations under `Examples:` in `after_help`; help on every
argument. No ADR numbers and no repo paths; where more is worth reading, the guide's URL.
`yajna help` and `yajna help <command>` work (remove `disable_help_subcommand`).

Its test (`tools/yajna/src/cli.rs`, `#[cfg(test)]`, over the clap tree) lands with the
rewrite and holds it afterwards: every one-line description is at most 72 characters and
cites no `ADR-` and no `docs/` path; every argument and option has help; every command is
in exactly one group; every command in 2.3's lists has its flag.

The top level is grouped. clap 4.6.7, the version in `Cargo.lock`, has one heading for
all subcommands (`subcommand_help_heading`) and none per subcommand (read in
`clap_builder`'s `command.rs`), so the root's `help_template`
prints a list built from one table in `cli.rs` that gives each command its group; the test
above holds the table complete, and `yajna __tree` (1.2) reports the group, so the guide's
reference is grouped the same way. Proposed groups (the names are ank's to change):

| Group | Commands |
|---|---|
| Every day | `new`, `log`, `todo`, `tasks`, `result`, `show`, `timeline`, `tree`, `runs`, `validate` |
| Working with agents | `agent`, `phase`, `review`, `approve`, `adr`, `worktree` |
| Runs and data | `run`, `data` |
| The app and sharing | `serve`, `node`, `hub`, `site`, `sync`, `export`, `import` |
| References | `ref`, `checkrefs` |
| Setting up and upkeep | `init`, `adopt`, `skill`, `repos`, `index`, `renumber`, `graduate`, `migrate-ids`, `migrate-lines` |

**2.3 Shared flags** (D6). **[visible]**, all additions.
- `--author` is one global option on `Cli`; the twenty separate declarations go (all are
  `Option<String>`); it gains the commands that write and lacked it (`todo`, `phase *`,
  `run record`, `review about`, `review update`). Three things to get right: handlers
  receive `&Cmd`, not `Cli`, and the menu keeps only the command (`main.rs`, `tui.rs:516`),
  so the value travels with the vault or a small context through all four entry points;
  `init lab|project --author` (the notebook's author, default `$USER`) and `review
  pre-review --author` (the reviewer) keep their meaning, which is the same person; and
  `todo` and `sync` set `args_conflicts_with_subcommands`, so `yajna todo --author x done
  3` needs a test that `done` is still the subcommand.
- `--json` on `tasks`, `repos`, `show`, `timeline`, `tree`, `runs`, `validate`,
  `review list`, `review show`, `review todo`, `agent stale`, `phase log`, `data status`,
  `data check`, `hub token list`. **A list prints what the HTTP API answers for the same
  list** (`{items, next, total}`, the same field names): one shape for the CLI and the API.
  Phase 2 calls the serialisers the API has today; the one function that builds every
  window is phase 4's (4.2). `review show --json` also lets `review.lua` stop parsing REV pages
  one day (6.1).
- `--dry-run` on `renumber`, `graduate`, `data drop`, `data free`, `run clean`,
  `review merge`: it prints what would change and changes nothing.

**2.4 Arguments checked where they enter.** **[visible]** `new <TYPE>`, `--type`, `--outcome` and the
values of `--kind` for a given type are validated against the registry and the schema's
enum, completed by the shell, and listed in the error ("one of …", all values, never "or 3
other candidates"). Typed parsers for a date, a time, an author handle (`AUTHOR_RE`, one
copy) and a title that is not empty. A wrong value is a usage error (exit 2).

**2.5 The output contract** (D7; X1 first). **[visible]** One small module (`out.rs`) with
`result`, `note`, `next`, `warn`, replacing 238 `println!` and 58 `eprintln!` by hand. This
and 2.6 are the largest steps of the plan: `tests/cli` refers to `stdout` 505 times and
`stderr` 437 times, and asserts exit code 1 in 93 places. Go one command group of 2.2 at a
time, a commit each, the tests of that group changed with it:
- stdout: the result and nothing else. For a command that creates a page, the page's path,
  alone on the last line (`new`, `adopt`, `result`, `review open`, `phase start`,
  `data add`). For a command that lists, the list.
- stderr: `note:`, `next:`, `warning:` lines and progress.
- An empty list prints one line saying so (`no open tasks`) on stderr, so a pipe gets
  nothing and a person still reads a sentence.
- A write that has a side effect says it: `data add` names the `.gitignore` it touched,
  `new project --code` each file it scaffolded, `log --in` from outside that it committed
  (and `log --help` says it does).

**2.6 Errors** (D5). **[visible]**
- `main.rs` prints `error: <message>`; clap already does.
- One resolver from an ID to a page, used by every command: the same "no page `X`" and
  "`PRJ-0001` is a project, not an experiment" everywhere, matching without regard to case
  and by unique prefix, and suggesting the nearest ID when there is one. It replaces
  `Vault::find`, `query::find`, `review::find` and their three messages (audit B4, C1).
- An io error names its path: a `.at(path)` on io results, replacing the 114 pathless
  conversions (audit B4).
- One message for "not in a notebook". One behaviour for a missing argument without a
  terminal: exit 2 and "`show` needs a page: `yajna show <ID>`".
- `validate`: problems grouped by file in path order, with the line where there is one;
  the summary `4 problems in 3 of 17 pages`; both on stdout, so one redirection keeps the
  report whole. A malformed link (`[[EXP-nope]]`) and a markdown file without frontmatter
  under the vault are reported.

**2.7 Words.** Apply section 6's vocabulary to every help string and message: "notebook",
not "vault" or "repo" (git's repo stays "repo"); "page", not "entity". One `plural(n,
"page")`, so no `(s)`. `a`/`an` from one helper.

**2.8 The menu.** **[visible]** It offers the "Every day" and "Working with agents" groups from 2.2's
table, in that order, not its own list of nine; any command the tree parses is accepted;
a command missing an argument asks for it, as `new` does, or says what to type. `init`,
`node`, `hub` and `serve --socket`, which run before a notebook is opened, are answered
with "run this outside the menu" until 3.2 gives the dispatch one entry. Errors go
to stderr; leaving with an error is exit 1. One prompt style: sentence case, no colon after
a question mark, defaults as `[y/N]`. The three prose lists of what the menu offers become
one sentence that needs no upkeep.

**2.9 Completion** (audit B7): `result --experiment` completes experiments; `approve`
offers pages that are `review: pending`; `phase log` offers phases; `--in` the registry;
`todo done` the open todos; `--session` sessions; matching ignores case.

**2.10 The quickstart is checked.** `docs/guide/quickstart.sh` is the quickstart as one
script: every command the page shows, in order, with `git init`, the commit and the run's
script written out, IDs taken from each command's output, and nothing that does not return
(`serve`). A flake check (`checks.quickstart`, with `yajna` and `git`, the whole source)
runs it in a scratch directory and requires the last `validate` to pass. The same check
holds the page to the script: every `yajna` line in `quickstart.md`'s shell blocks, with
each ID reduced to its prefix, is a line of the script (lines with `serve` excepted). The
page's sample outputs are corrected once by hand from the script's log (`tasks` with its
numbers, `show` with its `asks`); nothing regenerates them.

**2.11 Smaller repairs**, each with a test and each **[visible]** (audit B5): `review approve` on an approved
review says so and changes nothing; `review update` and `review comment` on an approved
review warn; `new project ""` is refused; a duplicate title warns; `new agent` by a human
and `review open` by an agent without `about` are refused at the command, not found by
`validate` later; `init lab` inside a notebook asks; a notebook under a temp directory that
is not registered says why in `repos` and `tasks --all`; `result` with two `===RESULT===`
lines is an error, as the guide says; `tasks --done` marks done items and its path column
does not overflow; `runs` uses one column separator and a fixed set of columns.

**2.12 `yajna result` writes through `templates/run.md`** like every other page (audit
B5.7). **[visible]**: new RUN pages from `result` gain `asks:`, *Notes* and *Reproduce*,
and a `.yajna/templates/run.md` is honoured. Then `Vault::write_page` has no caller and
goes.

**Done when**: 2.2's test passes with no exceptions; `checks.quickstart` passes; no line
of `yajna --help` is wider than 100 columns; `docs/style.md` has no rule the code breaks
that a grep can find (`"vault"`, `"entity"`, `(s)` in user-facing strings).

### Phase 3. The CLI crate along its seams

Title: `Cleanup 3: the CLI crate along its seams`. Moves first, each a commit that changes
no logic; then one implementation for each repeated job. 3.1 and 3.2 come before phases 2
and 4 start; 3.3 to 3.5 can follow them.

**3.1 The tests, by feature.** `tools/yajna/tests/cli/` as one test binary: `main.rs`,
`common.rs` (the harness of `cli.rs:9-142`, one command builder that every spawn uses with
explicit opt-outs for the tests that need none of the isolation, one HTTP client) and the
ten groups of audit C4. First, because every later step is checked by them.

**3.2 Moves.**
- `review.rs` → `review/` with `page.rs`, `resolve.rs`, `show.rs`, `update.rs`,
  `verdict.rs`, `inbox.rs`, `served.rs` (its own section markers are the seams); the
  *Progress* checklist and phase-commit code to `phase.rs`, which stops importing it back.
- `site.rs` → `site.rs` (the classic pages) and `pages_api.rs` (lines 883 on).
- `commands.rs` keeps the dispatch; `create` → `new.rs`, `cmd_result` and the TSV code →
  `result.rs`.
- The dispatch gets one entry (a change, in its own commit after the moves): `main.rs`'s
  five branches that run before a notebook is opened and `commands::run` become one
  function that takes the command and an optional vault, so no arm is written twice and
  none is `unreachable!`. The arms for `Node`, `Hub`, `Serve{socket}` and `Init` in
  `commands::run` are unreachable today only because the menu admits nine words
  (`tui.rs:479-481`); 2.8 lifts that, so they must work, not go. The five
  `Vault::open(..).ok()` + `remember` become one.
- `anywhere.rs`'s user config, XDG lookup and registry → `user.rs`; the frontmatter editor
  out of `init.rs` → `frontmatter.rs`; the git helpers out of `parallel.rs` → `git.rs`;
  `data.rs`'s large-file check → beside `validate`; the graduation commit mapper out of
  `reproduce.rs` → beside `graduate`.
- `rerun.rs` and `reproduce.rs` have each other's names: `run/` with `record.rs`,
  `shell.rs`, `reproduce.rs`, `diff.rs`, `remote.rs`.
- In the same pass if the tree is quiet, along the seams audit C2 lists: `data.rs` →
  `data/` (stores, add, transfer, drop), `sync.rs` → `sync/` (drive, oauth, render,
  commands; `mirror.rs` stays as it is), `index.rs` → `index/` (update, query).

**3.3 One implementation each** (audit C1).
- **git**: `git.rs` with the runner, a variant that returns bytes untrimmed (`sync.rs:1513`
  and `review.rs:3645` need exact bytes), `with_input`, and `rev`, `short`,
  `is_ancestor`, `head`, `show_prefix`, `worktrees` (one parser for `worktree list
  --porcelain`, used by the server too through the existing seam). The eleven raw
  `Command::new("git")` and the two duplicate helpers go.
- **frontmatter**: `set_fields(path, …)`, `remove_key`, `replace_block` beside the existing
  editor; the three wrappers, about fifteen inline key edits and five fence searches use
  them. Keep what each site meant: `with_verdict` keeps a trailing comment
  (`review.rs:2470-2476`).
- **sections**: one fence-aware `section_range` and `append_to_section` for the nine
  scanners. `anywhere::section_end` is not fence-aware today; making it so is a fix, with a
  test.
- **small ones**: one XDG lookup; one random-token function (`getrandom`; the two
  `/dev/urandom` readers go, which also gives the node a Windows path); one file hasher;
  one `AUTHOR_RE`; one checkbox regex; one table printer for the fifteen padded `format!`s.
- **time**: every "now" through `vault::clock`; overdue tasks use the vault's zone, as due
  dates do (`anywhere.rs:1234` against `:785`), with a test.

**3.4 Names that outlived their reason.** Comments and names that speak of the Python CLI
say what the code is for now ("the YAML quoting pages are written with", not "byte-identical
with the Python one"); `vault.rs:1` says `notes/`; `markdown_for_viewer` is the app's
renderer. Comments only; the formats on disk do not change.

**3.5 Persisted names pinned.** `DefaultHasher` names files in the write ledger, the run
worktrees, the keeper, the index and the history cache; the standard library does not
promise its output across releases. Do not change the hash (that would orphan today's
state for certain to avoid a possible orphaning later): add one unit test asserting the
hash of a fixed input, so a toolchain that changes it fails the build instead of silently
losing a ledger.

**Done when**: `review.rs`, `site.rs`, `commands.rs` and `anywhere.rs` each hold one job
and no module imports its own logic back from another; `rg 'Command::new\("git"\)'
tools/yajna/src` finds only `git.rs`; `rg 'fn section_end|fn find_section|fn
section_lines'` finds none (one `section_range` replaced them); the test suite is unchanged
in what it asserts and passes; each move commit, read with `git show --color-moved=zebra`,
shows moved lines and the `mod`, `use` and visibility lines that moving needs, nothing else.

### Phase 4. One app

Title: `Cleanup 4: one app`. Start with X5 (the baseline pictures) and 4.0's list, and with
D14 decided: with the browser check, each "done" below is a yes or no; without it, each is
a hand check written in the phase's *Notes*. `docs/style.md` (2.1) must exist before 4.6.
This phase owns `pages_api.rs` and `review/served.rs` once 3.2 has made them.

**4.0 The screens**, each to be opened at 390 and 1280 px, light and dark, before and
after: the overview, a project, an experiment (a drafted one), a run, a phase, the log,
tasks, search, the reviews inbox, one review with a diff, changes and one file's diff,
files and one file, the node's home, the hub's home, and the three not-found states.

**4.1 One response and one auth layer in `yajna-serve`** (audit D4).
- Every `/api/` error is `{"error": …}` through one type with one `blocking` helper; no
  plain-text bodies under `/api/`. A read that failed is a 500 with a retry in the app, not
  a 404 that reads "There is nothing here."
- An `auth` module: the constant-time compare, the cookie, the `token=` query, the origin
  check (one rule, for http and https), and the owner-or-token guard as one extractor. The
  refusal says what applies to the request ("this server is read-only", not "start it with
  `yajna serve --review` to comment" for a refused commit).
- `lib.rs` → `node.rs`, `auth.rs`, `assets.rs`, `classic.rs`; one runtime builder; one MIME
  table.
- An unknown path that is not under `/api/` or `/assets/` gets the app's shell, which shows
  its not-found screen. **[visible]**
- A handoff note for saarthi before any status code or body changes (rule 5).

**4.2 One API surface.** **[visible]** to saarthi.
1. `/api/files/list` and `/api/git/log` answer `{items, next, total}` with a key cursor
   (ADR-0053 allows the break; handoff note). The window is built by one function, used by
   the CLI's `--json` too (2.3).
2. One shape for a commit (`{sha, short, time, subject}`), one name for a notebook
   (`namespace` is the config's word; keep it), one shape for `/api/info`.
3. In the app, every fetch and its key live in `api.ts`; one hook pages every list (the git
   log's serial re-fetch of every loaded page goes); the reviews filter asks the server.
4. Assets: content-hashed chunks are `immutable`, `index.html` is `no-cache`, both with an
   ETag (X4 before and after).
5. The app's routes are listed once in Rust: the router is built from that list,
   `index.html`'s base script is rendered from it, and a test compares it with
   `router.tsx`. A notebook, branch or project named like a route (`files`, `log`, `p`)
   gets a test.

**4.3 Parts, and a scale** (audit D5, D6; compare with X5's pictures).
- Tokens for type size (six steps, not sixteen values), weight (three), radius and spacing,
  in one `tokens.css`; the 170 inline styles become classes.
- One of each: `Row` (a link or a button, so the keyboard reaches it), `Menu` (arrow keys,
  Escape, focus returned), `Segmented` (`aria-pressed`), `DiffView` (one renderer for the
  server's unified diff and the review's two texts, one line-picking behaviour), `Skeleton`,
  `Empty` (always the same frame), `WriteError`, `NotFound` (one wording, always a way
  back), and `Command`: text beside a command to copy, which stacks below the breakpoint.
  `Command` is the part whose absence broke the signing rows (0.3b).
- Every input has a label; the drawer closes on Escape and holds focus; a target a finger
  uses is at least 40 px on a phone.
- `tsc` with `noUnusedLocals`; the two dead `eslint-disable` lines go.

**4.4 One link form, one interface** (D4; audit D2). **[visible]** The renderer is told who it renders
for: the app gets app routes (`/p/<ID>`, `/files/<root>/<path>`), `yajna site` and the
export get `<ID>.html`. The four places that strip `files/#` and the app's three
translations go; old `files/#…` and `<ID>.html` links inside pages keep resolving. With D4:
in `serve` and the node the classic paths redirect to the app. Ask saarthi's side first
whether it links to `.html` pages (rule 5).

**4.5 One palette.** `tokens.css` is the file: the app imports it, `site.rs` takes it with
`include_str!` in place of its hand copy (and so does the export), and both get the same
dark switch. Labels for page types and the status-to-colour table come from the server
(`positive` and `negative` are coloured in the app as they are in the tree). The guide
follows D12.

**4.6 Copy and detail** (audit D3, D5), by section 6:
- one name for what waits on the reader ("Waiting for you"), one "Reconnecting…";
- "1 project"; "No tasks." under *All*;
- one date and time format, one short SHA, one title form (`<thing> · <notebook>`; a
  project's tab is its title, not "yajna · yajna");
- a review row shows the phase's or page's title, then its ID;
- a run is listed by its `asks:`, never as its ID twice;
- inline markdown in `asks:` and `found:` is rendered;
- the sidebar's two *Reviews* get two names (the inbox is "Reviews"; the page type under
  *Pages* is "Review pages", or leaves the list);
- a project page shows its phases once and its experiments once (the app's lists; the
  page's own *Progress* and *Experiments* sections are folded when the app shows the same);
- the sidebar reserves the height of what loads late;
- file roots are shown normalised.

**4.7 Stale text** in this slice (audit D7): the comments and the `serve` and `index` help
that describe re-rendering, the crate's description, "the viewer".

**Done when** (by D14's check, or by hand against X5's pictures): the screens of 4.0 show
no sideways scroll and no text column under 120 px at 390 px; every screen's error and empty state uses the shared part; `rg 'style=\{\{'
tools/yajna-serve/web/src` finds under twenty; `rg '"error"' tools/yajna-serve/src` finds
one constructor; keyboard alone can open a review and comment on a line; `checks.web-bundle`
passes. `tests/cli` refers to `.html` 48 times and `api/files/list` 10: they change with
4.2 and 4.4.

### Phase 5. The prose

Title: `Cleanup 5: the prose says what is`. D1 and D10 first.

**5.1 The identity paragraph** (D1). A draft for ank to rewrite; the point is that it is
written once and used four times (README, the guide's introduction, the project page's
*Introduction*, the architecture's first paragraph):

> yajna is a notebook for work done with coding agents. Agents write at a speed no one can
> read, so yajna gives the person in charge the places to stay in charge: every task is a
> session with a record, every piece of work goes under a review that does not stop the
> next one, a plan is a phase made of its commits, a decision or a conclusion is a draft
> until a human approves it, and all of it is there on a phone. Underneath is a lab
> notebook in plain markdown and git (projects, experiments, runs that can be re-created,
> a daily log), because what an agent did has to be recorded somewhere a human can read,
> diff and query. It began as a notebook for bench and dry-lab work, and still is one.

**5.2 Private names out** (D10; audit E4). One example lab, used everywhere: author `ada`,
namespace `mylab`, machines `bench1` and `gpu1`, a hub at `hub.example.org`. The guide,
`conventions.md`, the skill, the plugin's commands, the help text (`node` and `hub` name
sandhi, `cli.rs:716-717,732`) and `nix/node.nix`. The replacement needs nothing else and
can be made today. When 1.2 exists, it gains a rule for text that is published or
installed (the guide, `conventions.md`, the skill and plugin, the templates, the help; not
the README or `AGENTS.md`, which rightly name ank's lab): no host under `.ts.net`, no
`/data/<user>/` path, and none of a short list of our machines' names (`ghost001`, `oppy`,
`rogue`, `lgspark1`, `sandhi`). A pattern where one will do, so the check does not itself
keep the names it guards.

**5.3 Design documents say what they are.** Every design document (`docs/*.md` except
`conventions.md`, `style.md`, the brief `cleanup.md` and this plan) opens with `Status:
current | proposal | historical` and `As of: <version>`; decision records keep their own
`Status:` words. `build.py` refuses a design document without one, publishes `current`
ones under *Design* and `proposal` ones under *Proposals*, each under a banner made from
its status line, and leaves `historical` ones out (D11). A proposal stays published
because guide pages link to it (`guides/protocols-as-code.md:7,8,175`).
- `docs/architecture.md` becomes the system as built, about 250 lines: the principle; the
  page types (from the registry); the pieces and what each knows (CLI, index, server, app,
  node and hub, stores, plugins); how a write and a read travel; how a review, a phase and
  a session fit; what is a cache; how it may grow. Today's text moves to
  `docs/history/architecture-v0.5.md`, unchanged, marked `historical`.
- Fix or mark: `files-viewer.md` (current, after the corrections in audit E3; its title
  becomes the app's), `review.md`, `data.md` (`--verify`, `annex`), `reproduce.md`,
  `from-anywhere.md`, `data-walkthrough.md`, `index-by-content.md` (current after
  corrections); `protocol-framework.md`,
  `protocol-corpus.md`, `microfluidic-compiler.md` (`proposal`, each saying what is built);
  `context.md` (`historical`, with a title and date); the reports (`historical`).
- `schema/README.md` and `templates/init/README.md` lose `tools/migrations/` and gain the
  missing directories.

**5.4 Each rule written once** (D9; X3 first). **[visible]** to agents. `docs/rules/` holds
one fragment per topic:
IDs and links, the log, sessions, phases, reviews and approval, experiments and
conclusions, runs, data, worktrees, docs and sync, decisions. Then:
- `docs/conventions.md` is those fragments in order under a short introduction, assembled
  by a script the flake checks (as `skill-current` checks the skill's copy).
- The skill is a core (who you are, the session, the commands, the phase procedure whole,
  what needs approval, finishing) plus `references/<topic>.md` assembled from the same
  fragments. The assembled files are committed under `plugins/yajna/skills/yajna/`, because
  the binary embeds that directory and its build does not see `docs/`; a flake check with
  the whole source (`checks.rules-current`) fails when they differ from what the fragments
  assemble to.
- `yajna skill` today writes one file, is compared with `cmp`, and a test asserts it prints
  that file's path (`commands.rs:509-525`, `flake.nix:175-179`). It comes to write the
  directory, to remove files of its own that are no longer part of the skill, and to print
  the core's path last; `skill --print` prints the core; `checks.skill-current` compares
  directories. Run both `claude plugin validate` forms by hand.
- The guide explains and links; it does not restate a rule. Where it must, it includes the
  fragment.
- Fix in the fragments what audit E2 lists, so the three stop disagreeing by construction.
- The templates stop writing "(ADR-0056)" into users' pages and "Written once, by a human"
  into experiments.

**5.5 The README.** What it is (5.1), a five-line quickstart, the layout table with every
crate and directory, how to develop, where the documents are. No *Status* section (the
project page's *Progress* is the status), no ADR count, no pinned tag.

**5.6 The guide, around the loop.** A new `SUMMARY.md`:

| Section | Pages |
|---|---|
| Getting started | Install · Quickstart |
| Concepts | The notebook · IDs and links · The daily log · Authors, agents and approval |
| Working with agents | Claude Code · **Sessions** (new) · **Phases** (new, from Projects and Reviews) · Reviews · **Decisions** (new) · Working in parallel |
| The app | **The web app** (from "Files") · The node and the hub · Publishing a static site |
| Recording work | Projects · Experiments · Runs and results · **Data** (new) · Tasks and queries (with `todo` and `--in`) |
| Lab work | Protocols, materials and equipment · Protocols as code · References · Docs and Google Docs · Exporting and importing |
| Editors | Neovim |
| Reference | Command line · yajna.toml · Page types · Environment variables |
| Design | Architecture and the `current` design documents · Conventions · Proposals · Decision records (folded under one entry, D11) |

Each page: what it is for in two sentences, the commands with their output shown (from
2.10's run where it can be), and where to go next. No ADR numbers, no "since 0.51", no "the
previous viewer". The pages to write are the four marked new; the 16 commands with no guide
page (audit E1) are all in them. `reference/config.md` gains `[data]`, `[review]`,
`[stores]` and `.yajna/hosts.toml`; `reference/environment.md` the six missing variables
(1.2 then holds both).

**Done when**: `checks.prose-current` passes with the name list; a search of
`docs/guide`, `docs/conventions.md` and `README.md` for `qmd`, `git-annex` and `dockview`
finds nothing; every `docs/*.md` has a
status; the skill's core is under 160 lines and X3 found no loss; a reader who opens only
the README can say what yajna is for.

### Phase 6. The edges

Title: `Cleanup 6: the edges`.

- **6.1 Neovim** (audit F2): a namespace with `-` gets backlinks; `:YajnaFind` shows a
  run's `asks:`; the README's example IDs and path. Optional, for ank: `review.lua` reading
  `yajna review show --json` instead of its own parser (about 140 lines less; it gives up
  "reading needs only git").
- **6.2 `tools/zotero` and `tools/corpus`** become flake apps (`nix run
  github:leoank/yajna#zotero-export`), with a syntax check in `nix flake check`, so the
  guide can point at something a lab can run without a checkout.
- **6.3 `tools/yajna-protocol`**, whatever D2 says of its phase: `notes/`, not `lab/`;
  `render.py`'s attribute list against `schema/step.json`.
- **6.4 Releases** (D13): `release.yml` runs its tests in the flake's environment; cut the
  release; 1.6's tagless download names then point at it.
- **6.5 The flake**: drop `sqlite` and `zstd` if a build without them passes; CI stops
  building `.#yajna` twice.

---

## 6. The standard

This section becomes `docs/style.md` in step 2.1, after ank has edited the vocabulary. It
is short on purpose: a rule that needs a paragraph of exceptions is not here.

### Words

| Say | For | Not |
|---|---|---|
| notebook | a repo with `yajna.toml`; "lab" and "project notebook" for its two shapes | vault (code only), repo (git's only), repository |
| page | one markdown file with frontmatter | entity, entry, note |
| log line | one line of the daily log | entry |
| the app | what `yajna serve` and the node show | the site, the viewer, the files viewer |
| a static site | what `yajna site` writes | the site, alone |
| node, hub | `yajna node`, `yajna hub` | service, server, daemon |
| session, session page | an agent's task and its `AGS` page | AGS page, agent session |
| approve, approval | what a human does to a review, a page or a decision (D8) | sign, sign off |
| phase | a `PHS` page | milestone |
| todo, task | a loose item in `tasks.md`; any open checkbox | to-do |

### The command line

- **A one-line description**: at most 72 characters, lowercase, no full stop, says what the
  command does to what. Detail goes in the long help.
- **Help never points where the reader cannot go**: no ADR numbers, no paths in this repo.
  The guide's URL when more is worth reading.
- **Every argument and option has help**, and says what form it takes (`RUN-…`, a date as
  `YYYY-MM-DD`, a commit).
- **Examples**: one to three, real, under `Examples:`.
- **Shared flags mean one thing**: `--author <handle>`, `--json`, `--dry-run`, `--in
  <notebook>[/<project>]`, `--project PRJ-…`.
- **stdout is the result; stderr is the conversation.** A created page's path is the last
  line of stdout. `note:`, `next:`, `warning:`, `error:` begin stderr lines.
- **An error** names the thing first, says what is wrong, then what to do: `error:
  PRJ-0001 is a project, not an experiment; yajna runs takes an experiment`. No trailing
  full stop, no stack of colons, never a bare OS error without its path.
- **Exit codes** (D5): 0 done; 1 failed, or found problems; 2 the command line was wrong.
- **Counts are grammatical**: `1 page`, `2 pages`; `an experiment`.
- **A list that is empty says so**, in one line.
- **Nothing is written without being named**: every file a command creates or changes is
  printed.
- **A missing argument** is asked for on a terminal and is a usage error off one.

### The app

- Sentence case. One name for one thing, the same name the CLI uses.
- Every screen has four states from the shared parts: loading (a skeleton of the real
  layout), empty (what would be here, and how it gets here), error (what failed, and
  Retry), and the content.
- Dates are `2026-12-22`, times `14:06`; "3 h ago" only within a day, with the full time in
  its title. A short SHA is seven characters.
- A tab's title is `<thing> · <notebook>`.
- A page is listed by its one line (`asks:` for an experiment and a run, the title for the
  rest), with its ID beside it, never the ID alone.
- Everything that can be clicked can be reached and used from the keyboard, and has a name
  a screen reader can say.
- It works at 390 px before it is called done.

### The prose

- The guide says what is, to someone who was not here: no decision numbers, no versions
  ("since 0.51"), no "the previous", no machine or person of ours.
- One example lab: `ada`, `mylab`, `bench1`, `gpu1`, the yeast heat-shock project.
- A rule is written once, in `docs/rules/`; everything else includes or links it.
- A command shown is a command run: its output is beside it.
- A design document says at its top whether it is current, a proposal or history.

---

## 7. Order, size and risk

| Phase | Depends on | Size | Main risk |
|---|---|---|---|
| 0 The record | D2, D3 for part | half a day of an agent; an hour of ank's for the queue | ank's hour |
| 1 Checks | 0; X2 | 400 lines of Rust, Python and Nix; one large formatting commit | clippy or formatting backlog blocking CI: land the fixes in the same merge |
| 3.1, 3.2 The crate, moved | 1 | 5,500 lines of source and 9,657 of tests moved | conflicts with work in other worktrees: a quiet week, merged the day it is done |
| 2 The command line | 1; 3.1 and 3.2; D5 to D8; X1 | **the largest**: 88 help texts, about 300 print sites, 114 error conversions, and several hundred test assertions on stdout, stderr and exit codes | tests and agents that match old text: X1, one command group a commit, the skill updated in the same round |
| 4 The app | 0.3; 3.2; 2.1; D4, D8, D12, D14; X4, X5 | server about −350 lines, app about −450; two API shapes and the link form change | no browser tests unless D14: X5's pictures; saarthi: the handoff note |
| 5 The prose | D1, D9 to D11; X3; 1.2; 2 for sample output | one new architecture, four new guide pages, the rule fragments, the skill's packaging | the skill change altering how agents behave: X3 |
| 3.3 to 3.5 The crate, one of each | 3.2; best after 2 | about 450 lines removed | a helper that looked the same and was not (trimming, fences) |
| 6 The edges | 2, 5 | small | the release workflow has not run since 0.19 |

If only part is done, the order of value is: 0 (truth, and the crash), 5.2 (the leaked host
name, an hour), 1 (so nothing drifts again), 2.2 to 2.6 (what every user and agent meets on
every command), 4.3 and 4.6 (the phone), 5.4 and 5.6 (the rules and the guide), 3, the rest.

---

## 8. What not to do

- **Do not remove a compatibility path** (audit H) or a command nobody seems to use (audit
  A6). The brief is to lose no function, and the evidence of use is one notebook's log.
- **Do not replace `Result<_, String>` with an error enum.** It is 317 signatures for a
  gain 2.6 gets with a prefix, a resolver and `.at(path)`.
- **Do not generate the guide from the binary beyond the reference.** The experiment found
  the names mostly right; what was wrong was meaning, which generation does not fix.
- **Do not put `$ref` into the schemas.** Sixteen copies were compared and have not
  drifted; `schema/README.md` chose copies on purpose. Test them (1.4) instead.
- **Do not type the trait seam** between the crates end to end. One typed window and one
  typed error are enough; the rest is JSON the app reads.
- **Do not rename flags** that work (`--at`, `--to`, `--from`), nor directories or page
  fields. Agents and eight notebooks know them.
- **Do not add a command for hygiene** (`doctor`, `lint`). `validate` gains notes (1.7).
- **Do not restyle the app.** Its look is good; the work is making every screen use it.
- **Do not rewrite accepted decision records** to add back-references. The index carries
  them.
