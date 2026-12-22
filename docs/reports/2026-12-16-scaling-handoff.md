# Handoff: make yajna's cost follow the change, not the notebook

Status: historical
As of: 0.55.0

Date: 2026-12-16 · for the agent that implements the scaling work · written by agent:claude
(`AGS-20261216-d97zd5`) from `docs/reports/2026-12-16-scaling.md` (the report) and ank's
answers of the same day.

Read the report first: it has the measurements, the causes with file and line, and the
options A to H. This document does not repeat them. It says which options were chosen, the
shape they take together, what must not change, and how the work is judged. Everything
below the level of these decisions is yours: table layouts, module boundaries, names, the
order inside a stage. Where you find a decision here is wrong, say so with a measurement
before building around it, not after.

Each decision is marked with who made it:

- **ank** chose it on 2026-12-16, from options with their trade-offs. Not yours to reverse.
- **design** is my recommendation for how the chosen options fit together. ank has not
  ruled on it. Overturn it if an experiment says so, and record why in the ADR.

## 1. The goal

Today every request pays for the whole notebook: it walks the vault to decide whether the
index is stale, a single changed file rebuilds everything behind a full validation, and
every question to git is a new process whose answer is thrown away. The goal is one
property:

> **The cost of an operation is proportional to what it returns and to what changed since
> the last operation, never to the size of the notebook or the length of its history.**

Judge each piece of code you touch against that sentence. The four root causes in the
report's summary are the four ways the code breaks it today.

### Acceptance (ank)

Measured on rogue with the report's two run scripts, extended as section 5 says:

- **At 100 k pages and at 1 M commits, with the node running**: every screen of the app and
  every query command answers in under **300 ms** warm, and in under **1 s** for the first
  request after one page was edited.
- **The node's home page on rogue's real notebooks**: `/api/home/waiting` under 300 ms warm.
- **Nothing in the design rules out 1 M pages.** One run at 1 M pages is made at the end
  and reported. It does not gate, but an operation that is still linear in pages there is
  a finding to explain.
- **No node**: the CLI alone stays correct everywhere, and pays at most one `stat` walk of
  the vault per invocation (section 3, D3). That floor is accepted; do not spend effort
  removing it.

## 2. What must not change

- **Markdown is the only write model (ADR-0001).** The index, the site, search and every
  cache added here stay disposable: delete them and they come back, identical. No fact may
  live only in a cache, and nothing is migrated: a schema bump rebuilds.
- **The CLI works with no node**: offline, in CI, on a fresh clone, in `nix build`'s
  sandbox. The node makes things faster; it is never required for a correct answer.
- **Caches stay outside the repository** (ADR-0019), and no cache is committed.
- **`yajna validate` reports the same problems** on the same vault as before, and CI fails
  on them as before. Only when and how they are computed changes.
- **A phase's `commits:` stay in its frontmatter** (ADR-0047). ank declined moving them.
- **Git remains the `git` binary.** No libgit2, no gitoxide (D5).
- **`yajna-serve` stays notebook-free** (ADR-0027): it knows HTTP and files; the CLI crate
  gives it callbacks.

## 3. The decisions

### D1. One index per notebook, on disk, kept between requests, updated per file (ank)

The index stops being "fresh or rebuilt". It becomes a store that whoever opens it brings
up to date by replacing the rows of the pages that changed. The CLI and the node link the
same code and open the same file. The node does not own it, and the CLI is not the node's
client (ADR-0036 stands).

- Two processes will update it at once (a CLI command while the node runs, two agents in
  two worktrees). That needs SQLite in WAL mode, short write transactions, and one rule for
  who applies a change that both saw. Getting this right is the heart of the work.
- A full rebuild remains: on a schema bump, a missing file, or `yajna index`. It must give
  byte-for-byte the tables an incremental history gives. Test that property directly:
  apply random edits incrementally, rebuild from scratch, compare.
- SQLite stays the one store, at this scale and at 1 M pages. No second engine for text or
  for git facts (the report's question 3): FTS5 covers search.

This replaces ADR-0019's "rebuilt when stale" and its per-checkout file.

### D2. Pages are stored by content; a worktree is a list of paths (design)

This is the answer to the report's option B and question 2, and the decision with the most
consequences, so read it critically.

Split the index in two:

- **Parsed pages, keyed by the hash of their bytes.** Frontmatter, body, links, tasks,
  citations, log lines, per-page problems: everything that is a pure function of one
  file's content. Use git's blob ID as the hash, so a committed file's key is known
  without reading it. A row never changes and is never invalidated; it is only collected
  when nothing points at it.
- **A manifest per worktree**: path → (content hash, size, mtime). This is the only thing
  an edit changes: one row.

Everything a reader sees is a join of one worktree's manifest with the parsed pages.
Cross-page facts (backlinks, project membership, listings, "does this link resolve")
are queries over that join, or small tables maintained from it, never stored inside a
page's rows.

Why this shape:

- **Uncommitted edits need no special case.** An edited file is just new bytes with a new
  hash. Git is not asked, nothing is "overlaid": the manifest always describes the working
  tree. The report's worry about B (most edits are uncommitted for a while) does not arise.
- **Worktrees share almost everything.** manthan's seven worktrees become seven manifests
  over one set of parsed pages, instead of seven indexes built and invalidated apart.
  ADR-0043's *All projects* view becomes one query across manifests, not N index opens.
- **A branch switch or a pull costs its diff**, since most hashes are already parsed.
- **Validation of a page is cached for free** (D4).

The file is named after the repository (its git common directory plus the notebook's path
inside it), not after the checkout path. A vault that is not in a git repository, as some
test fixtures are, is one worktree keyed by its path.

What I have not checked, and you must before building on it (section 5): that the join
stays within budget at 100 k pages for the heavy readers (overview, log, search, scope
membership), and what FTS5 looks like when keyed by content and filtered by manifest.
If the join costs too much, the fallback is per-worktree derived tables maintained from
manifest changes; the content-keyed parse cache stays either way.

### D3. Finding what changed: three sources, one arbiter (design)

The arbiter of whether a file changed is the comparison of its (size, mtime), and then its
hash, with the manifest. Everything else is a hint that says where to look.

1. **The node watches** each served worktree's vault (`notify` is already in
   `yajna-serve`, ADR-0028) and applies changes as they arrive, so its requests never walk.
   A watcher is not proof: this project has already seen FSEvents hold back writes to an
   open file (the project page's *Lessons*, `EXP-20261023-kjtrwp`). The node therefore
   also reconciles by walking, at start and at a slow interval, in the background.
2. **A CLI command with a node running** asks the node, over its socket, to settle pending
   events and say it is current, then reads the index. One cheap call; if the node does
   not answer at once, the command does step 3. This is the only thing the CLI ever asks
   of the node.
3. **A CLI command alone** walks the vault with `stat` only, compares with the manifest,
   and reads just the files that differ. O(files) in `stat`, O(changes) in reads and
   writes: about 0.3 s at 100 k pages on rogue. This is the accepted floor.

Two traps to design for from the start:

- **Same-tick edits.** A file changed twice within the timestamp's granularity keeps its
  size and mtime the second time. Use git's rule for its own index: an entry whose mtime
  is not older than the moment the manifest was written is not trusted, and is hashed.
- **`yajna.toml`, the bibliography and the schemas** are inputs too. A change to one can
  change what every page means; that case may rebuild, and should be rare and explicit.

The git-tree shortcut of option B (an unchanged tree hash proves a directory unchanged)
is an optimisation of step 3 only. Do not build it unless the 1 M-page run shows the walk
is what hurts.

### D4. Validation is a query, and no longer a gate (ank)

Invalid pages are indexed too. "An invalid vault has no index" (ADR-0019) is dropped: one
bad page no longer takes `show`, the app and the node down with it.

- **Per-page checks** (schema, frontmatter shape, step numbering, file name against ID)
  are functions of the content: computed once when the page is parsed, stored as problem
  rows beside it.
- **Cross-page checks** (a link to nothing, a duplicate ID, a missing child line, a
  counter behind an ID in use) are queries over the index.
- **Checks against the world** (a run's script exists, a claimed commit is in the
  repository) stay as they are, run by `validate` itself.
- `yajna validate` brings the index up to date and reports all three. Its output and exit
  code are unchanged, which a test must pin against the current validator on the fixtures
  before the old code is removed. The quadratic of the report's 5.4 disappears with the
  old code; do not optimise it in place.
- A reader that genuinely needs a valid vault (decide which: `export` and `graduate` are
  candidates) asks the index whether there are problems and refuses itself.
- The app should show a page's problems on the page. Small, and it makes the dropped gate
  visible instead of silent.

### D5. Git: one module, batched, remembered by object ID (ank)

Three rules, in the order of what they buy:

1. **Remember what cannot change.** "Which paths did commit C change", C's parents and
   date, the laid-out segments of a review at a given set of commits: all pure functions
   of object IDs. Keep them on disk, per repository (worktrees share objects), with no
   invalidation at all. After the first load a review's cost is its new commits.
2. **Ask in batches.** `diff-tree --stdin`, `cat-file --batch`, `rev-list --stdin`,
   `rev-parse` of many names at once: a review should cost a handful of processes, not
   472. All git access goes through one module with a small typed surface (today `git()`
   is called from over a hundred places); that module is also the seam where a library could go
   later, if one is ever needed.
3. **Never walk the whole history.** Every walk is bounded by something the caller already
   knows (a phase's `since`, a review's base, the commits in hand). Ordering a few dozen
   known commits does not need `rev-list HEAD`.

Diffs shown to a person stay git's own output. A library is reconsidered only if, after
these three, a measurement shows the remaining spawns alone break the budget; that would
be a new experiment and a new decision for ank.

The report's 6.1 (one `diff-tree` per review in `changed_pages`, `covered()` once per
review) is the first step of this, ships by itself as 0.54.1, and has been waiting.

### D6. Every list is a query with a limit (design)

No endpoint or command returns a collection whose size grows with the notebook: tasks,
inbox, search, the lists on the overview, the log. Filters and scope (ADR-0043) are pushed
into SQL; overview screens ask for counts and the first page; search is FTS5; nothing
loads every entity to answer about a few (`ix.entities("", &[])` and `Vault::pages()` as
lookups are the pattern to remove, 5 and 31 call sites).

This changes the shape of some API answers, and the React app with them. saarthi's app
reads the same API (ADR-0036): list which endpoints changed shape in your report so ank
can check saarthi, and prefer additions (a default limit and a cursor) over breaks.

### D7. `serve` and the node render a page when it is asked for (ank)

`yajna serve` and `yajna node run` listen at once. The classic page at `/{name}` is
rendered on its first request and cached by the content it was rendered from, which with
D2 includes what it shows of other pages (backlinks, log mentions), so think about that
key. `yajna site` still renders everything, for publishing; making it incremental is not
part of this work.

### D8. A project's experiment list is derived, not written (ank)

The project page no longer has to carry one hand-kept line per experiment. The line moves
onto the experiment, as a frontmatter field, and lists are shown from the index. This
removes the one file that grows without bound and that parallel agents conflict on.

- It is a schema change: schema, template, `docs/conventions.md`, the skill (both copies),
  `yajna new`, the validator's bare-link rule, the site and the app, and a `yajna migrate`
  step that moves existing lines into the field as an ordinary git change (architecture
  section 10). The outcome an agent rewrites into the line today
  ("…; positive: …") must still have a home and still be asked of the agent.
- ank approved this for **experiments on a project page**. Runs listed on an experiment
  page have the same shape and an autoresearch experiment could hold thousands. Propose
  the same treatment in the ADR; do not apply it unasked.
- The phases under *Progress* stay written by hand: they are few and curated.

Do this last. Nothing else depends on it, and D4 already removes its quadratic cost.

### D9. The node serves summaries from memory (design)

Follows from D1, D3 and D5: the node knows when a notebook's pages or refs changed, so
each notebook's home and inbox summary is computed when that happens, in parallel across
notebooks, and requests read the last one. `git status` in every worktree per page load
goes the same way. The hub is untouched.

## 4. Order of work

Each stage ships by itself, leaves every test green, and is measured before the next.

| stage | what | proves |
|---|---|---|
| 0 | The inbox fix (report 6.1) as 0.54.1 | the home page on rogue, at once |
| 1 | The experiments of section 5 | D2, D3 and D1's concurrency, before code rests on them |
| 2 | D5: the git module, batching, the cache by ID | the commits axis of the acceptance |
| 3 | D1 to D4: the index by content, manifests, incremental update, validation as a query | the pages axis for `show`, a page, an edit |
| 4 | D6, D7: lists as queries, FTS5, render on demand | the pages axis for every remaining screen |
| 5 | D9: the node's watcher and summaries | the node's budget, warm and after an edit |
| 6 | D8: the derived experiment list | nothing measured; a convention |

Stages 2 and 3 are independent and could go to two worktrees. Stage 3 is the large one
and the one to design on paper first (a design document beside `docs/files-viewer.md` and
its ADR, before code). The report's local fixes (6.2) are not a stage: most of them fall
out of stages 3 and 4, and patching code that a later stage deletes is wasted.

## 5. What to measure first, and how the result is judged

The decisions marked *design* rest on assumptions nobody has run. Per this project's rule,
each gets an experiment with predictions and a scripted run before the code that depends
on it. A new `EXP` each, naming `EXP-20261216-c00qxp` in `influenced_by` (its draft
conclusion is not yours to edit).

1. **The join (D2).** A prototype schema, loaded from the generator's 100 k-page notebook
   with seven manifests that differ by a few hundred pages: time a page with backlinks,
   the overview's counts, a page of the log, an FTS5 search within a project scope,
   replacing one page's rows. Prediction to beat: each under 50 ms, the replace under
   100 ms. If not, which facts need a maintained table.
2. **Two writers (D1).** The node's updater and CLI commands changing and reading the same
   notebook at once, as `EXP-20261128-qdp45p` did for counters: no lost update, no
   reader error, no reader waiting more than a set bound.
3. **The watcher at size (D3).** 100 k files under FSEvents and under inotify
   (aarch64-linux; one of ank's Linux machines): events missed and their delay, for
   editor saves, `git checkout` of a branch that differs in thousands of files, and a
   process appending to an open file. This sets the reconcile interval.
4. **Batched git (D5).** One phase review at 1 M commits, cold and with the cache: number
   of processes and seconds. Prediction: under ten processes; under 300 ms cached.

Acceptance is then the report's two runs made again. Their scripts time a CLI without a
node and have no "node running" or "after one edit, through the node" case: extend them
(new `RUN` pages under a new experiment, same generators and seeds, so the tables line up
with the report's column for column).

## 6. Working here

`AGENTS.md` and the yajna skill are the rules; these are the points specific to this work.

- **Phases.** Create a phase per stage, or one phase with the stages as items, on the
  project page's *Progress*; start it, claim commits, close it, as the skill says.
- **ADRs, all `proposed`**, each citing this document for what ank chose: one that
  supersedes ADR-0019's rebuild-when-stale and validation gate (D1 to D4); one for git
  access (D5); one for render on demand (D7, amends ADR-0027 and ADR-0039); one for the
  derived listing (D8). ADR-0043's "each project worktree's index opened per request"
  is amended by the first. `docs/architecture.md` sections 5.4 and 6 follow.
- **Tests.** An integration test in `tools/yajna/tests/cli.rs` per behaviour change. The
  ones that matter most here are properties: incremental equals rebuild; the new validator
  equals the old on every fixture; a query on an invalid vault answers.
- **`SCHEMA`** in `index.rs` bumps with the tables; old index files are simply orphaned,
  and something should remove them.
- **Versions** move with each stage, the plugin's with the CLI's.
- **Commits** only when ank asks, one concern each.

## 7. For ank, not for you to settle

Raise these when you reach them; do not decide them.

- Which commands, if any, should still refuse an invalid vault (D4).
- The name and wording of the experiment's one-line field, and whether runs follow (D8).
- Any API answer whose shape must break rather than grow (D6), because of saarthi.
- Anything that would make the node required, add a dependency for git, or put a fact
  only in a cache: those reopen decisions made above.
