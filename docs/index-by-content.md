# The index by content

Status: current
As of: 0.76.2

Decision: ADR-0052 (built, and still `proposed`), which supersedes ADR-0019's rebuild when stale. Section 12 says where the build departed
from the design.

## 1. What it is for

Until 0.56 the index was one SQLite file per checkout, either fresh or rebuilt. Every command
that opened it walked the vault to find the newest mtime; one changed page rebuilt every
table, behind a full validation, and a vault with one bad page had no index at all, so
`show`, the site, `serve` and the node failed with it. A lab with seven worktrees had seven
indexes, built and invalidated apart. In sections 4 to 8 "today" is that index.

This design keeps one property:

> The cost of an operation is proportional to what it returns and to what changed since
> the last operation, never to the size of the notebook.

For the index that means: a command pays one `stat` walk (the accepted floor without a
node) plus the files that changed; a page's parse is done once per content, ever, and
shared by every worktree that has it; a bad page is a page with problems, not a missing
index.

What does not change: markdown is the only write model; the index is
a cache outside the repository that comes back identical when deleted; the CLI needs no
node; `yajna validate` prints the same problems and exits the same way.

## 2. Decisions at a glance

| Question | Decision | Record |
|---|---|---|
| How many files | One per notebook in a repository: named after the git common directory and the notebook's path inside it, so every worktree shares it; a vault outside git is keyed by its path | 0052 (D1, D2) |
| What is in it | Parsed pages keyed by the hash of their bytes, never changed, collected when nothing points at them; a manifest per worktree, path → (hash, size, mtime) | 0052 (D2) |
| The key | Git's blob ID of the file's bytes, computed in-process with the `sha1` crate (section 4.1) | 0052 (D2) |
| What readers see | The old tables, as views over one worktree's manifest joined with the parsed pages; readers' SQL does not change in this stage | 0052 |
| Keeping it current | Whoever opens it walks with `stat`, compares with the manifest, reads only what differs, and writes in one short transaction | 0052 (D3, step 3) |
| Two writers | SQLite WAL, no owner; stat, read, stat; stat again inside `BEGIN IMMEDIATE`; an entry within 1 s of its mtime is racy and rehashed; an unchanged hash is not rewritten | 0052, EXP-20261216-fjqymm |
| Schema and parser changes | The file name carries the binary's version; another version builds its own file, old ones are removed after a day unused | 0052 |
| Full rebuild | `yajna index`, a missing file, another version. Equal, table for table, to any incremental history (a property test) | 0052 (D1) |
| Validation | Per-page problems stored with the parse; path problems with the manifest row; cross-page checks as queries; checks against the world run by `validate` | 0052 (D4) |
| The gate | Dropped: an invalid vault is indexed; `show`, the site and the node answer | 0052 (D4) |
| Who refuses an invalid vault | `export` only, as today | 0052 (D4) |

## 3. The file

- **Where**: `index::cache_dir()`, as today (outside the repository, ADR-0019).
- **Name**: `index-<version>-<key>.sqlite`, where `<key>` is a hash of the repository's
  git common directory plus the vault root's path relative to the worktree's top (a
  project notebook in `code/<slug>/` of a lab is its own notebook), the same derivation
  `history` uses for its file (ADR-0051). Outside git, `<key>` hashes the vault root.
- **Mode**: WAL, `synchronous=NORMAL`, `busy_timeout` 5 s.
- **Version**: the binary's `CARGO_PKG_VERSION`. The tables and the parser change
  together and often; tying the file to the version means a parser change can never be
  served from rows an older parser wrote, without a constant someone has to remember to
  bump. An upgrade costs one full build per notebook. Two binaries of different versions
  (an older node and a newer CLI) use two files and never fight over rows. On open, files
  of the same `<key>` and another version whose mtime is older than a day are deleted, git
  histories (section 5) too.

## 4. Tables

### 4.1 Parsed content, keyed by hash

```
blob(rid INTEGER PRIMARY KEY, hash TEXT UNIQUE NOT NULL, kind TEXT NOT NULL)
  -- kind: page | log | tasks | results | bib | other
page(rid PRIMARY KEY, id, type, title, status, kind, outcome, project, experiment,
     created, author, tags, previous_id, meta, body)
link(rid, src, dst, ns, version, context, note)
log_entry(rid, line, date, author, time, text)
mention(rid, line, id)
task(rid, line, id, section, done, text)
citation(rid, key)
result(rid, run, finished, key, value, num)        -- from a results.tsv
bibkey(rid, key)                                   -- from a .bib file
problem(rid, pass, seq, msg)                       -- per-page problems, section 7
```

Every row is a pure function of the bytes behind `rid` and the binary's version.
Nothing here depends on the path, the config or another page. A row is written once and
never updated.

The key is git's blob ID of the bytes: SHA-1 of `blob <length>\0` followed by the bytes,
computed in-process with the `sha1` crate (RustCrypto, the family of the `sha2` already
used); git is not asked. It was chosen on 2026-12-16 over SHA-256, which needs no new
dependency: with git's ID a committed file's key is the one `git ls-files -s` and
`ls-tree` print, so a later shortcut (the first walk of a new worktree taking keys from
git's index instead of reading every file) needs no change of key. Nothing in this stage
uses that: the arbiter of change is the manifest's `stat`, then the bytes (D3). In a
repository that uses SHA-256 object names the key is still the SHA-1 form, and that
shortcut would not apply there.

### 4.2 Worktrees and manifests

```
worktree(wt INTEGER PRIMARY KEY, root TEXT UNIQUE NOT NULL, config TEXT, is_project INTEGER)
manifest(wt, path, rid, size, mtime_ns, seen_ns, owner,
         PRIMARY KEY (wt, path))  -- path relative to the vault root
path_problem(wt, path, seq, msg)
INDEX manifest_rid ON manifest(rid, wt)
```

- `seen_ns` is when the entry's `stat` was taken; an entry is racy while
  `seen_ns < mtime_ns + 1 s` (section 5.2).
- `owner` holds the one fact a file's meaning takes from its path: a `results.tsv`'s
  experiment is its directory's name.
- `path_problem` holds the checks that compare a page's path with its content: file name
  against ID, a log's file name against its date, a reference's against its citekey, a
  project page that is `README.md` in its directory (or the vault's own, in a project
  notebook, which is why `worktree.is_project` is kept). They are computed when the
  manifest row is written, from the row's path and the page's `id` and `type`, and
  recomputed for every row when `yajna.toml` changes (`worktree.config` is its hash).
- A worktree whose root no longer exists is removed on open, with its manifest.

### 4.3 What readers see

Each connection opens views in its `temp` schema with the old tables' names and columns,
filtered to its worktree (the `wt` is a literal in the view's SQL):

```
CREATE TEMP VIEW entity AS
  SELECT p.id, p.type, p.title, ..., m.path, p.meta, p.body
  FROM manifest m JOIN page p ON p.rid = m.rid WHERE m.wt = 3;
CREATE TEMP VIEW link AS SELECT l.src, l.dst, ... FROM manifest m JOIN link l ... ;
CREATE TEMP VIEW log_entry AS SELECT m.path, e.line, ... ;
-- and task, mention, citation, run_result (experiment = m.owner)
```

`Index`'s methods keep their SQL, so this stage changes how the index is kept, not what
any reader asks. EXP-20261216-fbm01a measured this join at 100 k pages and seven
manifests: a page with its backlinks, a page of the log and a replace are far inside
budget; counts over a whole worktree (the overview, 126 ms), membership of every page
(200 ms) and ranking a common word (56 to 66 ms) are not. Those readers are stage 4's
(D6): it adds the maintained counts per worktree (0.02 ms to read) and FTS5 with the
project as a column, measured in RUN-20261216-ffbyrd, and rewrites the lists as queries
with a limit. This stage adds no maintained table, so it cannot get one wrong before the
reader that needs it exists.

Cross-worktree questions (ADR-0043's *All projects*) become one query over several
`wt`s of one file instead of one index open per project worktree. That reader changes in
stage 4.

## 5. Keeping it current

### 5.1 The walk

`Index::open(vault)` (no `force`) does, in order:

1. Open the file, or build it (section 6) if it is missing or damaged (5.4).
2. Find or add this worktree's row. If `yajna.toml`'s hash changed, recompute the
   worktree's path problems in the transaction of step 5.
3. Walk the inputs with `stat` only: every `*.md` under `notes/` (as `Vault::pages`
   finds them), the registered docs directories, every `results.tsv` under `notes/`, the
   notebook bibliography and pages' own `bibliography:` files. For each, compare
   `(size, mtime_ns)` with the manifest.
4. For each file that differs, or is racy, or is new: read it, `stat` it again, and
   keep it only if the two `stat`s agree (else it is being written; leave the old entry
   and mark it racy, so the next open looks again). Hash it. If the hash is the entry's
   and the entry is no longer racy, there is nothing to write but clearing the mark;
   if it is still racy, write nothing.
5. If anything is left to write: `BEGIN IMMEDIATE`; for each file, `stat` it a third
   time and drop it if it changed since step 4 (a slower writer must not put older bytes
   over a newer entry); insert `blob` and its parsed rows if the hash is new (`INSERT OR
   IGNORE` on `hash`: if another process parsed it first, its rows stand); point the
   manifest at it; delete entries for files that are gone; collect every `rid` the
   transaction stopped pointing at that no manifest still uses; `COMMIT`.

Parsing happens before `BEGIN IMMEDIATE`, so the write lock is held for inserts only.

Cost: the walk is O(files) in `stat` (the accepted floor; the report measured about
0.3 s at 100 k pages on a laptop), O(changes) in reads, parses and writes. With nothing
changed, step 5 does not run, and nothing is written.

### 5.2 Two writers

Two processes may do section 5.1 at once: a CLI command while the node runs, two agents in
two worktrees. EXP-20261216-fjqymm ran a node updater, three CLI writers and two readers
on one file at 12 000 edits a minute: with this rule no update was lost in three trials,
no reader saw an error or a torn read, and a write lock was waited for 10 ms at p99. The
control lost updates in every trial; the racy mark is what prevents the loss (without it
a same-size rewrite within the mtime's granularity was lost in two trials of three). Two
writers that saw the same change both apply it, and the content key makes the second a
no-op. Skipping the write of an unchanged hash came from the same run: rehashing racy
entries made the rule's transactions three times longer than the control's.

There is no owner, and no lock beyond SQLite's for reading and writing (5.4 has the one for starting a file again). The CLI is not the node's client
(ADR-0036 stands); stage 5 adds the one call the CLI makes to a running node (D3 step 2),
and until then the node does what the CLI does, per request.

### 5.3 Inputs that change every page's meaning

- **`yajna.toml`**: its hash is on the worktree row. It changes the namespace, the
  repositories namespaced links resolve against, whether this is a project notebook and
  which docs directories are walked. A change recomputes the worktree's path problems
  and walks; the parsed rows do not depend on it.
- **Bibliographies**: parsed into `bibkey` like any file; "citation not in the
  bibliography" is a query (section 7), so a `.bib` edit costs that file.
- **The schemas and the parser**: compiled into the binary; a new version is a new file
  (section 3).

### 5.4 A damaged file

A machine under load damaged two of these files once, and nothing noticed but a service that failed every five minutes for
a day: opening a database reads its first page and no more.

- **A failure is looked into.** When a command cannot open or update the index, it asks SQLite to read the whole file (`PRAGMA
  quick_check`). Damage, or no database at all, and the file is taken away and built again, once, with a note. Anything
  else, a lock above all, is the error it is and the file stays: the index was once deleted for any failure to open, which is
  a way to damage it while another process writes.
- **SQLite is listened to.** A query that meets damage gives most who ask an empty answer, so SQLite's own log says it: a command then takes
  the file away, says that its answer may lack something and exits 1; a service does so before it opens the index again.
- **`yajna index` and a service's walk look first**, every time.
- **Nobody's open file is taken away.** Whoever uses the file holds a shared lock on `<name>.lock` beside it, and it is taken
  away under an exclusive one, by a process that has looked again under it.
- A worktree that is new to the file is walked whole, whatever the watcher has to say.

The history cache (`git-2-<key>.sqlite`, ADR-0051; the number changes with what is kept) is looked over in the same two places.

## 6. A full rebuild

`yajna index`, a missing file and another version build from scratch: the worktree's
manifest is emptied and section 5.1 runs as if every file were new (rows already parsed
by another worktree stay). There is one code path for both, so the property the handoff
asks for (a full rebuild equals any incremental history) is about the walk, not about
two writers of the tables.

The property test: a fixture notebook, a seeded sequence of random operations (edit a
page's body, its frontmatter, a link, a task, a log line; add a page; delete one; rename
one; rewrite a page with the same size within the same second; add a bad page), the index
opened after each; then a dump of every view, ordered, compared with the same dump from a
fresh file. It runs in `tools/yajna/tests/cli/index.rs` with a fixed seed, and a larger number
of steps behind an environment variable.

## 7. Validation as a query (D4)

`validate::validate` today walks every page twice and returns lines in a fixed order.
After this stage the same lines come from four places:

| Kind | Examples | Where |
|---|---|---|
| Per page | schema errors, unknown type, ID prefix against type, conflict markers, protocol steps and their attribute schema, a listed child without its line, a review's thread syntax | `problem`, written with the parse |
| Path against content | file name against ID, log date, citekey, project README | `path_problem`, written with the manifest row |
| Across pages | duplicate ID, link to an unknown ID (or one now named otherwise via `previous_id`), a step's unknown ID, citation not in the bibliography, namespace not in `[repos]`, counter below an ID in use | queries over the views |
| Against the world | a run's `script`, a protocol's `source`, `code`, a page's own bibliography file, IDs in another checked-out repository, a review's commits exist, `[files]` roots, `notes/tasks.md` headings, conventions, `--against` | `validate` itself, as today |

- `yajna validate` opens the index (which brings it up to date), runs the queries and the
  world checks, and prints the lines in the old order: the config and tasks lines, then
  per page in `Vault::pages` order the first pass's lines and then the second's, then the
  counters'. Each stored problem carries `pass` and `seq` for that, and so does each
  reference a cross-page check resolves (a step's IDs sit between that step's schema
  errors), so a query's line lands where the old loop printed it.
- The pinning test: until the old validator is removed, a test runs both on every fixture
  the CLI tests build and on this repository's own notes, and requires equal output and
  exit code. The last commit of the stage removes the old code and keeps that test's
  expectations as golden files. The old validator's quadratic (report 5.4) goes with it.
- A review's "commit does not exist" checks, one `git cat-file -e` per commit today, go
  through `history::resolve` in one process (ADR-0051).

### 7.1 The gate

`Index::build` no longer validates, and nothing fails because a page is invalid: the
page is indexed with its problems. `show`, `timeline`, `tree`, `runs`, the site, `serve`
and the node answer on an invalid vault. The app shows a page's problems on the page
(`GET /api/page` gains `problems`, a list of strings; an addition, nothing else in the
answer changes).

`yajna export` already validates by itself and refuses; it is the only command that
does (section 9). `yajna site` prints the vault's problems to stderr and renders.

## 8. What this stage does not do

- Maintained counts, FTS5, lists with a limit, *All projects* across manifests: stage 4.
- The node's watcher, and the CLI asking a running node whether it is current: stage 5.
  Until then a node request pays the walk, as a CLI command does.
- The git-tree shortcut for the walk (option B of the report): only if the 1 M-page run
  shows the walk is what hurts.
- `Vault::pages()` as a lookup (31 call sites): stage 4, except `Vault::find`, which
  `show` uses and which becomes an index lookup here.

## 9. Decided

Settled by the notebook's owner on 2026-12-16:

1. **Which commands refuse an invalid vault**: only `export`, which already does. `site`
   prints the problems to stderr and renders; `graduate` copies pages as they are.
2. **The key**: git's blob ID (section 4.1), with the `sha1` crate as a new dependency.

## 10. Order of work

1. The tables, the walk and the views behind `Index::open`, with the rebuild as the
   same path; the property test. Readers untouched.
2. Per-page and path problems stored; the cross-page queries; `validate` from the index,
   pinned against the old validator.
3. The gate dropped; `/api/page` problems; `Vault::find` through the index.
4. The old validator and `index::newest` removed; the architecture's sections on it.

Each step leaves every test green. Measured at the end with the report's runs for
`show`, a page and an edit, at 100 k pages, without a node.

## 11. Experiments

- EXP-20261216-fbm01a (the join, D2): runs RUN-20261216-fbt1h7 and RUN-20261216-ffbyrd.
- EXP-20261216-fjqymm (two writers, D1): run RUN-20261216-fjqy7t.
- EXP-20261216-g2cy0z (the watcher, D3; stage 5): runs RUN-20261216-g2cy6d and
  RUN-20261216-hf3jzc.

## 12. As built

Where steps 1 to 3 differ from the sections above:

- **The file name carries a schema number** as well as the version
  (`index-<version>-s<schema>-<key>.sqlite`), so two builds of one unreleased version do not
  read each other's rows.
- **Frontmatter and body live in one table for every markdown file** (`ptext`, with the
  page's kept `Checks`), including log pages and files without frontmatter; `page` keeps the
  columns readers filter on. `Index::pages` gives them back in `Vault::pages`' order, so
  `validate` and the conventions read the index instead of the files.
- **No `path_problem` table.** The checks that compare a path with its content, and the
  cross-page ones, run in `validate` over the rows: one pass over frontmatter already
  parsed, with every page's content-only problems precomputed. That keeps the old output
  order by construction and needs no recomputation when `yajna.toml` changes. At 100 k
  pages `yajna validate` takes 3.5 s.
- **The conventions moved too.** `conventions::check`, which `yajna validate` runs after
  the form checks, held the report's quadratic (5.4): it re-parsed the project page per
  experiment, scanned every page per experiment, and ran one git process per compute
  run's commit. It now reads the index, parses each page's links once, and resolves every
  run's and phase's commits in one `cat-file --batch-check`.
- **The pin is a test harness switch, not golden files.** Every `yajna validate`, `site`
  and `export` in the CLI tests runs both validators (`YAJNA_VALIDATE_PIN`) and fails on a
  difference; on eight real notebooks the outputs are also identical to 0.54.1's. Step 4
  (0.57.1) removed the old walk and the switch once the pin had held through steps 2 and 3;
  the tests' own assertions on `validate`'s lines remain. `index::newest` stays: the
  rendered site still asks it whether to render again.
- **A page's problems** come from `validate::page_problems`, the same two passes for one
  page, with the other pages asked of the index; `GET /api/pages/{id}` carries them as
  `problems` and the app shows them above the page's details.

