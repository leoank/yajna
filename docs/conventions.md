# Conventions

What to do in a notebook, a topic a section, for people and agents alike. Why it is so is in
`docs/architecture.md` and `docs/decisions/`. An agent has the same rules as its skill.

## The notebook and its pages

Everything under `notes/` is the notebook: pages in markdown with YAML frontmatter, made by the `yajna` CLI and
never by hand. `yajna.toml` at the root of the repo says which of two shapes it has. A **lab** (`yajna init lab
[dir]`) holds many projects and what they share: protocols, materials, equipment and builds. A **project
notebook** (`yajna init project "<title>"` at the root of a code repo) is one project's: `notes/README.md` is its
page, `PRJ-0001`, with its experiments, runs and the rest beside it, and `docs/architecture.md` and
`docs/decisions/` unless the repo has them. It has no protocols, materials, equipment or builds of its own and links
to the lab's. The commands, IDs, templates and schemas are the same in both; in a project notebook `--project` is
never needed.

```toml
shape = "lab"             # or "project"
namespace = "mylab"       # this notebook's name in links from others
author = "ada"
timezone = "Europe/London"
bibliography = "references/library.bib"

[repos]                   # the notebooks this one links to, by namespace
growth = "github:ada/growth"
```

### Making a page

```
yajna new project "Archaeal division under confinement"
yajna new phase "First growth curves" --project PRJ-0001
yajna new experiment "Does confinement change ESCRT timing?" --project PRJ-0001
yajna new run --experiment EXP-20261021-0k3m9x --kind bench
yajna new analysis "Ring constriction timing" --project PRJ-0001
yajna new artifact "Time-lapse 2026-10-15" --project PRJ-0001
yajna new protocol "Sulfolobus transformation"
yajna new material "Strain xyz" --kind strain
yajna new equipment "Spinning disk"
yajna new build "Bench camera rig" --project PRJ-0004
yajna new doc "Committee meeting" --kind meeting --dir thesis
yajna new agent "Plate layout draft"
```

Each fills a template and prints the new page's path. Fill every section and replace its placeholder lines (`If H1 is
true we expect ...`, an empty `1. `); keep the one-line instructions under headings such as *Runs*. Where a page
goes:

| Page | Path |
|------|------|
| `PRJ` | `notes/projects/PRJ-0001-<slug>/README.md` |
| `EXP`, `RUN`, `ANA`, `ART` | the project's `experiments/`, `runs/`, `analyses/`, `artifacts/` |
| `PHS`, `REV`, `LSN` | the project's `phases/`, `reviews/` and `lessons/`; a review or a lesson of no one project's work in `notes/reviews/` or `notes/lessons/` |
| `PRO`, `MAT`, `EQP`, `BLD`, `AGS` | `notes/protocols/`, `materials/`, `equipment/`, `builds/`, `agents/` |
| `DOC` | the `--dir` given, `notes/docs/` without one |
| the log | `notes/log/<year>/<date>.md`, a file per day per author |

Files that belong to one experiment or run (scripts, `results.tsv`, figures) go beside its page, in a directory
named by the bare ID: `experiments/EXP-20261021-0k3m9x/`.

### What a command prints

Its result is on stdout and nothing else is: for a command that makes one page, the page's path is the last line
(`f=$(yajna new … | tail -1)`). What it has to say about it begins `note:`, `next:`, `warning:` or `error:` and is on
stderr; read both. Every list takes `--json`; whatever renames, moves or removes takes `--dry-run`. The exit code is 0
when it is done, 1 when it failed or found problems, 2 when the command line was wrong. On a terminal a missing
argument is asked for, with completion, and `yajna` alone is a menu; without one a missing argument is an error.

### What `yajna validate` checks

Run it before a commit; CI runs it too. It holds every page to its schema and the notebook to the rules here that can
be checked:

- every ID, link, citation, protocol pin (`PRO-0012@3.s4`) and file a page names exists;
- pages sit under their project, dates are days that exist, log lines are `- HH:MM text`;
- an experiment with runs has its question, hypothesis, plan and success criteria, and a concluded one its
  `outcome`, `found:` and conclusion;
- a finished compute run records its `commit` (or `unknown`, with why under *Notes*), an agent's has a `script` that
  can be run, and no run's `env` names a credential;
- each day an agent logged has a session of its own open that day, and a finished session has `finished` and a
  `harness`;
- a page an agent wrote that waits for a human carries `review: pending`, and an approved one says who approved it;
- an approved or merged review has no unsettled thread, and a decision record agrees with its row;
- a lesson's blocks are numbered in order and each is of its kind, the learner's never by an agent, and its claims name
  claims, blocks and places that are there.

A `note:` names what waits to be closed (a phase with every item ticked, an open review of a phase that is done) and
fails nothing. A page that breaks a rule is still found, shown and linked. A notebook being filled in from before
passes with `yajna validate --since YYYY-MM-DD`, which holds only pages made and logs dated from that day on.

## IDs and links

- Every page has an `id`, and its file's name starts with it: `EXP-20261021-0k3m9x-escrt-timing.md`. What follows the
  ID is decoration: renaming the file breaks no link.
- **Counted IDs**, `PRO-0012`, are for what a notebook has few of and refers to by name: projects (`PRJ`), protocols
  (`PRO`), materials (`MAT`), equipment (`EQP`) and builds (`BLD`). `notes/counters.yaml` holds the counters.
- **Date IDs**, `EXP-20261021-0k3m9x`, are for every other type: the UTC date and six characters that sort by the time
  of day, so two branches never make the same one.
- The CLI allocates them. Never write, reuse or change an ID or a counter by hand. The one change there is, `yajna
  renumber`, settles a counted ID made on two branches.
- A command takes an ID in any case, or its beginning when no other page's begins so. An ID from before `yajna
  migrate-ids` still works in commands (the page keeps it as `previous_id`); write the current one in pages.
- Link with `[[EXP-20261021-0k3m9x]]`, or `[[EXP-20261021-0k3m9x|the timing experiment]]`. Pin a protocol's version with
  `[[PRO-0012@3]]`. Cite a paper with `@citekey`, from the bibliography. A link or a citation to nothing fails
  validation.
- Link into another notebook by its namespace, `[[growth/EXP-20261003-a7k2m1]]`, `[[growth/PRO-0012@3]]`. The namespace
  must be in `[repos]`; the target is checked when that notebook is on this disk. An ID field in the frontmatter
  takes one too.
- **An experiment and a run say their own line**, in their frontmatter: `asks:` (what it asks; a run: what was tried) and
  `found:` (what came of it; a run: what it showed). Every list shows them from there, so nothing is listed by
  hand on a project's or an experiment's page. `yajna new experiment` writes `asks:` from the question and `yajna
  result` a run's `found:`; the rest are yours to write. A notebook from before this keeps its lines on the parent pages
  until its owner runs `yajna migrate-lines`.
- A phase is listed on its project's *Progress*, `- [ ] [[PHS-…]] <what it is>`, by the command that makes it.

## The daily log

```
yajna log "Started induction for [[EXP-20261021-0k3m9x]] with [[MAT-0210]], 0.2 mM. #bench"
yajna log --time 14:20 "Cells look stressed at 0.2 mM. Halving next time. Note for [[PRO-0012]]."
```

- **The log says what happened; a page says what is believed now.** Rewrite *Current belief*; put events in the log, not
  in a page's text.
- Lines are `- HH:MM text`, appended, never edited or reordered. Link everything a line is about.
- Log when you start, when something surprises you, and when you finish. An agent links its session page.
- Each author has a file per day, `notes/log/<year>/<date>.<author>.md` for an agent, so two never collide.
- `--in <notebook>[/<project>]` logs in another notebook of this machine, from any directory (see *Tasks and queries*).
  `-e` opens an editor, a line per paragraph.
- Photos and audio of the process go in `notes/log/<year>/<date>/` and are embedded from the line. What is the result
  of a run is an `ART` page instead.

## Sessions

Each task a person hands an agent has a session page, `AGS-…`: what was asked, what came of it, what was decided without
asking. A new request in the same conversation is a new session. A session that teaches a lesson opens no page: the
lesson is its record.

1. **Open it before the work**: `yajna new agent "<task>"`. Fill `model` and `harness`, and *Task* in a few lines.
2. **Keep it while you work**: *What happened* as you go, with every choice you made that the person might have made
   otherwise; `created_entities` and `edited_entities` current. Log at least once a day: `yajna log` keeps `active:`
   current, and a session with nothing for 3 days is **stale**. A day you logged without a session open that day fails
   `yajna validate`.
3. **Close it when the task is done**: `yajna agent finish "<closing line>"` (`--outcome failed` or `aborted` when it did
   not end well). It sets `outcome` and `finished` and logs the line. Never leave a finished session `pending`. One that
   waits for the person's answer is not finished: leave it `pending`, and log when you resume.

`yajna new agent` lists the stale sessions, as `yajna agent stale` does: usually work that was finished and not closed.
Close those you find. Read the page and the log lines around its last activity (`yajna show AGS-…`), then `yajna agent
finish --session AGS-… --outcome …`: `done` when they show the task finished, `aborted` when it was left partway, with
what was left in the closing line. Ask when you cannot tell, or when it may still be running in another worktree or on
another machine. Commit those apart from your own work (`docs(notes): stale sessions closed`).

## Phases

A project's plan is its phases: a `PHS` page each, with a *Goal*, a *Progress* checklist and *Notes*, listed on one line
of the project page's *Progress*. **A phase's work is a set of commits**: those that changed its page since it started, and
those its `commits:` names. What was committed in between does not matter, so work on several phases can alternate. The
phase's review reads exactly that set, and a commit in neither is work nobody reviews. Do this every time:

1. **Start it when you take it up.** Read the page (`yajna show PHS-…`), and before you change anything run `yajna phase
   start PHS-…`: the phase is `active`, and the review its work goes under is opened. Do not open another.
2. **Record every commit**, in this order:
   - commit the work, its tests and its documents;
   - `yajna phase claim PHS-…` for that commit (HEAD), or `yajna phase claim PHS-… <sha>…` for several: they are written
     into `commits:`, and the review moves to them;
   - tick the item on the phase's *Progress*, or add one the plan grew by; never delete an item that is done;
   - commit the page and the other notes (`docs(notes): …`). That commit changes the page, so it is the phase's by itself.

   Work and notes committed together need no claim. A commit that serves two phases is claimed on both; one that serves
   none, on none.
3. **Check it**: `yajna phase log PHS-…` lists the phase's commits. Claim what is missing; late is fine.
4. **Close it as soon as every item is ticked**, in the same session: `yajna phase done PHS-…`. The phase is `done`, its line
   on the project page is ticked and the review has all of it. Commit those pages, write the review's
   overview (`yajna review overview`), then have it pre-reviewed.
   If you may not commit, say in your report that it is ready to close, with the command.
5. **A check only a person can make is theirs** (`Verified: …`, a week of real use, their data or hardware): never tick it on
   your own. When such items are all that is left, report which, and that `yajna phase done PHS-…` closes the phase once
   they are made. When the person says one is verified, or asks you to close the phase, tick it, noting that the check was
   theirs, and close it.

`yajna new phase "<title>" --project PRJ-…` adds a phase. `phase start` and `phase done` take `--at <commit>` when they were
run late. A page without `commits:` (older, or made by `phase migrate`) is read as `since..until`, so `since` is the commit
before its work and `until` its last, until the first claim makes it a set. A project page with a flat checklist
is turned into phases by `yajna phase migrate PRJ-…`, only when its owner asks.

## Reviews and approval

A review is a `REV` page: a set of changes, and threads on their lines. An agent's work always goes under one, and **the
review never holds up the next piece of work**: it holds up nothing but a merge, and its reader comes to it when they
can.

### Which review

- **Work in a phase** goes under the phase's review. `yajna phase start` opens it; `phase claim` and `phase done` move it.
- **Work outside a phase** gets one review per piece of work. Look first (`yajna review list --open`, `yajna review todo`) and
  go on with one that is unfinished. Otherwise, before the first change: `yajna review open HEAD..HEAD --project PRJ-…
  --title "<the work>" --about <ID>…`, where `--project` keeps other projects' commits out of it and `--about` names what
  the work serves (`yajna review about REV-… <ID>…` adds to it). On a worktree's branch, `yajna review open <branch>`.
  After each commit, `yajna review update REV-…`.
- **Anything can be reviewed**, now or later: a branch, a range `<sha>..<sha>`, a page, a run (against the run before it),
  an experiment (from its creation to its last run), a phase.

Link the review from your session page and your log.

### The overview

**Say what the review is, before anybody is sent to it**: `yajna review overview REV-… "<text>"`, or `-` with the text on stdin. Its reader has
none of your context and starts there. In a few short paragraphs or a list, in words that need no other page:

1. **What changed, and why**: what somebody could not do before and can now, or what went wrong and no longer does.
2. **What to look at first**: the one or two places where you were least sure or chose for the reader, by file or page.
3. **How it was checked**, and what was not.
4. **What is left** for the person: a decision, a check only they can make.

Not a list of commits or files, which the review has. Write it again when the work has moved on; it stands at the top of
*Summary*, over the dated lines, which are yajna's. Only its author and a person write it, and only while the review is open. `yajna review todo` lists the reviews of yours that lack one, and
`pre-review` refuses them.

### Threads

```
yajna review show REV-…                                  # its threads; --diff the changes, --round what came since
                                                         #   the last update, --fixes each fix on its own
yajna review comment REV-… --at code/x.py:120-126 "<text>"   # on lines; --at <path>#<heading>; no --at: the whole review
yajna review reply REV-… T3 "<text>"
yajna review address REV-… T3 --commit <sha> "<what changed>"
yajna review todo                                        # the threads you owe an answer
```

- **Answer every thread on your work**, whoever started it: `reply`, or fix it, commit, and `address` it with that commit,
  one commit a fix where you can, since the reader reads each on its own. Run `yajna review todo` when you start and before
  you report.
- A person resolves threads. An agent resolves only one it started itself, once the fix holds.
- A comment on lines not committed yet is anchored `@ work`: change them, commit, `yajna review update REV-…` moves it to
  the commit, and address it.
- `review update` re-anchors open threads as lines move. One whose lines are gone is `outdated`; answer it like the rest.
- A line of a thread is dated and never edited.
- **Fixing a past range after other work has landed**: `git worktree add ../fix-REV-… -b fix/REV-… <head>`, fix there,
  address with those commits, and tell the reader to run `yajna review update REV-… --to fix/REV-…`, so the next
  round is the fixes alone, and to merge the branch.

### Pre-review

A person reads a review once; make that short. When you close a phase or finish a piece of work, with its commits in the
review:

1. **Write its overview**, or bring it up to date.
2. **Have it read by another agent with a fresh context**, never by yourself: in Claude Code the plugin's `pre-reviewer`
   agent (`yajna:pre-reviewer`), elsewhere a new session of your harness, given the review's ID and the list below.
3. **Answer its threads** as you would a person's. When you disagree, say why.
4. **Send it back** to resolve those it started whose fix holds, and to record its pass. Two rounds are enough; leave a
   real disagreement open for the person.

The pre-reviewer works as `YAJNA_AUTHOR=agent:<harness>-reviewer`, in a worktree too. It reads the review, its diff, its
target and what it is about, runs the repo's cheap checks, and starts a thread for each real problem: a bug, behaviour
nothing tests, a claim the runs do not carry, a ticked item whose work is missing, a decision without its record. It ends
with `yajna review pre-review REV-… "<what you read and ran, what to look at first>"`. It changes nothing but the review,
and never resolves another's thread, approves, requests changes or merges.

### Approval

**Only a person approves**, a review, a page or a decision, and only a person merges.

- `[review] sign` in `yajna.toml` lists what of an agent's work waits for one: by default `conclusion` (an experiment it
  concluded), `protocol` and `material`; a notebook may add `experiment`, for every experiment page an agent writes.
  Such a page carries `review: pending` until it is approved. The rest, log, sessions, runs with a script and a
  commit, code that passes its checks, needs no flag.
- `yajna review approve REV-… [REV-…]` approves reviews whose threads are settled, and with each the pending pages of its
  target, its `about` and its diff. `yajna approve <ID>…` approves pages without a review, `yajna adr accept <path>` a
  decision, `yajna adr reject <path> "<why>"` refuses one. The page then says who, when and in which review.
- `yajna review inbox` lists what waits, first what unblocks most; the app's *Reviews* shows the same.
- `yajna review merge REV-…`, from the branch it goes into, merges an approved branch that validates against it. It refuses one
  that changed since it was approved: `yajna review update REV-…`, and approve what came since.
- An agent never edits a conclusion or a decision a person has approved. A new finding is a new experiment, a changed
  decision a new record.

## Lessons

A lesson, `LSN-…`, is what one person asked to understand about the codebase and how an agent taught them: a page with
the goal, what they held at the start, the plan and what was established, and beside it `LSN-…/blocks.jsonl`, everything
that was said. `yajna learn start "<goal>"`, or *Start a lesson* in the app, makes one; an agent's session teaches it.

- **The teacher is an agent, the learner a person.** The teacher writes with `yajna learn post` and never the learner's side,
  as an agent never approves. The learner answers in the app, or with `yajna learn answer`.
- **A session that teaches opens no session page and writes no log line.** The lesson is its record, with the session's ID on
  it. Its rules are what `yajna learn brief` prints.
- **A tangent is a lesson of its own** (`kind: tangent`, with its `parent:` and the block it went off `from:`): what the learner went off
  to ask, with a teacher of its own, while the lesson goes on. `yajna learn tangent LSN-… --on <N> "<question>"`, or *Go off on a tangent* in the
  app. One that grew is put on the lesson's plan with `yajna learn link`. A session teaches a lesson or its tangent, never both.
- **What was said is never rewritten.** `blocks.jsonl` is appended to by the commands and the app alone.
- **A claim is a line a person may correct**: `- C1 <one statement, true without the lesson around it>` under *Claims*, with
  lines for what it `rests on`, where the repository says it (`at`), the block it is `from` and who recorded it (`by`). Its
  name elsewhere is `LSN-…#C1`. A number is never given twice.
- **How lessons are taught here is the notebook's to change**: `yajna learn method --sources` lists the parts of the method, and a
  file of the same name in `notes/lessons/method/` replaces one.
- **Learning gates nothing**: a lesson on a review does not hold up its approval.
- **Lessons are committed by their owner**, or not at all: a lesson holds what somebody got wrong. A notebook that wants its
  lessons private ignores `notes/lessons/` in git, and links them from no page it commits: the link leads nowhere in another
  checkout.

## Experiments and conclusions

- **Write what you expect before you look.** *Question*, *Hypothesis and predictions*, *Plan* and *Success criteria* are filled
  before the first run. `asks:` is the question in one line.
- `status` moves `planned`, `active`, `paused`, `concluded`, `abandoned`. Never delete a page: `abandoned` (a run: `aborted`)
  is the record.
- `influenced_by` names the experiments that led to this one, the dead ends above all. The first of `tags` is its theme,
  the row it has in the project's tree.
- **When a design rests on something nobody has checked against the real thing** (what an API returns, a file system, a
  size, a speed), make an experiment of it and run it before building on it.
- **Conclude what the runs answer**: *Conclusion* says what was found, resting on which runs, and what it means for the
  project; `status: concluded`; `outcome` is `positive`, `negative`, `inconclusive` or `infra` (it was
  about tooling or set-up rather than a hypothesis); `found:` is it in one line. Do not leave finished work `active`, waiting for someone.
- An agent's conclusion is a draft: it carries `review: pending` until a person approves it, by itself or with the review
  of the work it is in. An agent never rewrites an approved one; a new finding goes into a new experiment that names
  this one in `influenced_by`.
- `yajna checkrefs [<page>|<dir>|<file>.bib]` asks doi.org and Crossref whether the papers you cite are real.

## Runs

A `RUN` page is one execution worth a record: `kind: compute` for anything a machine executed, `bench` for a session at
the bench. One page per result the experiment's conclusion will rest on, not one per command.

```
yajna new run --experiment EXP-… --kind compute          # then write its script, at the path its page names
yajna run record RUN-… --env <VAR>… --outputs <file>…    # commit, machine, variables, hashes of what it made
yajna result --experiment EXP-… run.log --script <path>  # or, for a run that prints numbers: all of it at once
```

### A run can be made again by someone who has only the repo

1. **`script`** in the frontmatter names an executable, relative to the root of the repo: `runs/RUN-<id>/run.sh` beside
   the page. The run's ID is not known before the page is, so make the page first. `yajna new run --script <path>` writes
   a stub there.
2. The script runs from the root, inside the project's dev shell (`nix develop ./code/<slug> -c <script>`), pins or derives
   what it needs (data paths, seeds, model versions, variables), and writes to `$YAJNA_RUN_DIR` when yajna runs it and
   beside itself otherwise, as the stub does; never outside the repo, but under a root named in `env`.
3. **`yajna run record`** writes the full `commit` it ran at (HEAD, or `--commit <sha>`; `unknown` when it cannot be found,
   with why under *Notes*), the machine as `host` (`--host gpu1` for a run that ran there), the variables it needed from
   outside git as `env` (`NAME` takes the value here, `NAME=VALUE` another; never a credential) and the files its result rests
   on, hashed, as `outputs`.
4. `asks:` says what was tried and `found:` what it showed. *Notes* has what was done and how it differed from the plan, and
   *Reproduce* what the script cannot control: hardware, network, time.
5. A run made by hand, a probe in a shell, says so under *Notes*. An agent's always has a script that gets as close as it can.

The author of a run is whoever executed it.

### Runs that print numbers

When many runs give comparable numbers (a sweep, a benchmark), the script prints one line:

```
===RESULT=== {"loss": 0.42, "steps": 3000, "tag": "baseline"}
```

`yajna result --experiment EXP-… run.log --script <path>` writes the `RUN` page from it, recorded as above, and a row in the
experiment's `results.tsv`, which is kept in git and gains a column for each new key. `yajna runs EXP-… --by loss` sorts
them.

### Running one again

- `yajna run shell RUN-…` opens the project's dev shell in a worktree at the run's commit, with the run's directory copied in
  (`--working-tree`: as it is on disk now) and its `env` set. `-c "<command>"` runs one command there. It says what does not
  line up: a script that did not exist then, another machine, a path missing here.
- `yajna run reproduce RUN-…` runs the script there into a new run, with `reproduces` and a `verdict`: `reproduced`, `differs` or
  `failed`, by the hashes of `outputs` and the metrics (`--tolerance <rel>` for numbers). It needs a run that recorded
  either. Outputs under an `env` root need `--out-root VAR=<scratch dir>`, so it never writes over the original's.
- `yajna run diff RUN-a RUN-b` shows what differs between two. `yajna run clean` removes the worktrees.
- `--on <host>` (alone: the run's own) does `shell`, `reproduce` or `clean` on another machine over ssh, driven from here: in
  the checkout `.yajna/hosts.toml` names (`[gpu1] root = "~/mylab"`, `ssh = "-A"`; not committed), cloned when it is
  missing. The commit must be pushed. The new page and its outputs come back here. That machine needs git, tar and Nix, not
  yajna.

## Data

A file too large for git goes into a data store, outside it, and an `ART` page in git says what it is and names it by its
hash.

```
yajna data add <file>… --project PRJ-… [--run RUN-…]     # store it, and write its ART page
yajna data push [--to <store>]                           # copy to another store
yajna data get [ART-…|RUN-…|<path>…]                     # write it out where its page says, checked
yajna data status                                        # what is here, and which stores hold it
yajna data check --staged                                # before a commit: staged files too large for git
```

- **Nothing over 5 MB goes into git** (`[data] git_max`). `data check --staged` lists such files with the command that stores
  each, and exits 1. An agent asks before adding anything over a few MB to git itself.
- **Adding** stores the file in this machine's `local` store, leaves it where it was, and writes a page with `store: xet`, its
  hashes, `size` and `path`: where `data get` writes it, `data/<ART id>/<name>` for a file from outside the repo, its own
  path for one inside, added to `.gitignore`. What versions or files share is stored once.
- **A folder** (an imaging session, a dataset) is one page, a bundle: `yajna data add <folder>`. `data get --only '*.tif'` writes
  out part of it.
- **A run's outputs** of 1 MB or more (`[data] outputs_min`) are stored when `run record --outputs` or `result --outputs` records
  them; `yajna data get RUN-…` brings them back, never over a changed one.
- **Stores** are named per machine in `~/.config/yajna/config.toml`; `[data] push` in `yajna.toml` lists those `data push` copies
  to, and `data pull` brings what `local` lacks. A store on another machine needs only ssh, sh and tar there.

  ```toml
  [stores]
  lab  = "/mnt/lab-storage/yajna-store"
  gpu1 = { ssh = "gpu1", path = "/data/yajna-store" }
  ```

- **Removing is a person's to ask for.** `yajna data free <ART…>` deletes a written-out copy that is unchanged and stored.
  `yajna data drop <ART…> --from <store>` removes data from a store, once `[data] copies` others (1 when unset) hold it
  whole.
- `[data] compression = "zstd"` makes images and tables much smaller, readable by yajna only; the default, `lz4`, is the Xet
  format's own.
- A page that only names a path (`store: path`) is stored with `yajna data add --art ART-… [<path>]`.

## Designs and decisions

- **A new project starts with an interview, not a guess**: `/yajna:project <brief>`, or the `code-`, `bio-`, `ml-` and `hardware-`
  one, reads the notebook, asks its owner until the question, the scope, what success is and the risks are pinned down,
  and only then makes the pages. Without the plugin, do the same: read, ask, then make them.
- **A code project's design lives with its code**: `docs/architecture.md`, kept as the system is, and `docs/decisions/`, a numbered
  record a decision and a row each in its `README.md`. In a lab both are under `code/<slug>/`, which `yajna new project
  "<title>" --code` makes, with a flake that is an input of the lab's; `git add` it before any `nix` command, and lock both
  (`nix flake lock ./code/<slug> && nix flake lock .`).
- **What is the owner's to decide**: scope, trade-offs, what to depend on, what users will see. Ask with the options and a
  recommendation, in rounds, since one answer changes the next question. Settle conventional details yourself and say so.
- **Every decision that shapes the design is a record** (`ADR-0007-short-title.md`), with the alternatives and why not. Never
  rewrite an accepted one: a new record supersedes or amends it, and the old one's row says so.
- **An agent's record is `Status: proposed`**, its row too, unless the person made the decision in the conversation. A person
  accepts it: `yajna adr list`, `yajna adr accept <path>`, or *Accept* in the app. Or
  rejects it, with the reason: `yajna adr reject <path> "<why not>"`, or *Reject*. The record stays, `Status: rejected`, with `Rejected because:`
  under it.
- **Read the rejected ones before you propose** something near them, and do not propose the same again unless what the reason
  rests on has changed. When yours is rejected, change what was built on it and say in your report what that was; what is
  done instead, if it shapes the design, is a new record.
- **An agent may build on a decision it proposed** without waiting for it to be accepted, and says in its report which work
  rests on which. When the person decides otherwise, a new record says so and that work is changed.
- A feature too large for a section of the architecture has a design document of its own, linked from there.
- **An experiment for each assumption** the design rests on that nobody has checked, run before the step that depends on it. Its
  predictions say which result changes the plan. See what another system really returns before designing a round trip
  on it.
- **The plan is phases**: a page each, its *Goal* what it is for, its *Progress* a step an item, naming the experiment that
  takes the risk out of it.
- **When an approach is dropped**, a line in the project page's *Lessons* (*What not to try again* on a research project): what
  was tried, why it failed, with links.
- The project page opens with an *Introduction* for a reader who has never heard of it; *Current belief* and *Open questions* are
  rewritten as they change.

## The project's AGENTS.md

`AGENTS.md` at the root of a repository is what every agent reads before it works there, whatever its harness. It is the
owner's, and yours to keep true. Everything in it is read at each task by somebody who cannot tell a stale line from a
true one, so each line has to earn its place.

### What goes in it

A line belongs there when **an agent that reads the code would still get it wrong without it**:

- **How to run things**, as commands that work when they are pasted: enter the environment, build, run one test and all of
  them, format. Which are slow, which need a network or a machine.
- **What must hold and no check will say.** Mark what is by hand, so that nobody takes a passing check for enough, and name
  the check for what one does hold.
- **Where things are**, when the names do not tell: the two or three directories that matter, what each knows and must not
  know, which files are generated and from what.
- **What this project does unlike most**: a tool it never uses, a command that is the owner's to run, how commits are written.
- **What takes a person's yes**: a push, a release, a migration, data that cannot be made again.

What does not: what the code or `--help` says, a tour of every file, the history of a choice (a decision record), what was
tried and dropped (the project page's *Lessons*), the state of the work (its phases), advice that holds anywhere ("write
clean code"), and anything secret. The rules of the notebook are this skill's: link to it, do not copy them.

### How to write one

1. **Read before you write**: the README, the flake or the manifest, CI, the last commits. Take the commands from there and
   **run each one** before it goes in. What you could not run, say so to the owner and leave it out.
2. **Ask the owner** for what no file says: what agents keep getting wrong here, what they may never do. Those are the
   best lines it will have.
3. **Order it by need**: a sentence on what this is and where its design is kept, the commands, the rules, then git. Imperative,
   one rule a bullet, with the reason when somebody would otherwise be tempted to break it.
4. **Keep it short.** Over some 150 lines it is skimmed, and the rule that mattered is missed. A part that only concerns one
   directory goes into an `AGENTS.md` in it; a long procedure into a document that is linked with when to read it.
5. **One file.** Where a harness reads another name, that file only points here: `CLAUDE.md` with the line `@AGENTS.md`.

### How to keep it true

- **A change that makes a line wrong changes the line**, in the same commit: a renamed command, a check that now holds what was
  by hand, a directory that moved.
- **When you did something wrong that a line would have prevented**, or the owner corrects you on something that will come up
  again, propose the line. When a check could hold it instead, propose the check: it is not forgotten.
- **Take out** what is no longer true, what a check has taken over, and what nobody would get wrong. A file that only grows is
  not kept.
- **The owner's rules are the owner's.** Mend a fact, a path or a command as you go and say so; never loosen, drop or add a rule of
  conduct (what may be pushed, deleted, installed, approved) without being asked. When a rule stands in the way of the task,
  say so and follow it.
- **Before you report**, when you touched what it describes, read it once against what you changed.

## Working in parallel

Several agents can work on one notebook, each in a git worktree on a branch of its own.

```
yajna worktree PRJ-0003 aero-map        # branch <project>/aero-map in its own worktree, with its own author
yajna validate --against main           # before merging: a counted ID made on both sides?
yajna renumber PRJ-0004                 # the fix, on the branch: the next free ID, every link rewritten
```

- **One agent a worktree, one project a branch.** Two agents never work on one project at once; split it by experiment, and
  let one branch edit the project page. Stay inside your branch's project.
- **`.yajna/author`** at the root names the agent of a worktree. Do not set `YAJNA_AUTHOR` over it, unless you are
  pre-reviewing another's work there.
- **What is shared is made on `main`**: projects, protocols, materials, equipment and builds. Experiments, analyses and runs are
  made on the branch; their date IDs never collide.
- **Merge `main` into the branch** before you allocate a counted ID there, and daily while it lives. In a conflict on
  `counters.yaml` take the larger number of each; `flake.lock` is made again with `nix flake lock`, never by hand.
- **Before you report a branch as ready**: `yajna validate --against main`. It fails on a counted ID made on both sides, a shared
  page changed on the branch, and a branch that changes more than one project. Renumber on the branch, commit, then
  merge: after a merge nobody can tell which link meant which page.
- Todos go on the page they belong to, not in `notes/tasks.md`, on a branch.
- Never a bare `git stash`: worktrees share the stack.

## Tasks and queries

- **Any `- [ ]` on any page is a task.** Put it beside what it is about. A loose one goes in `notes/tasks.md`: `yajna todo "<text>"
  --due fri -p 1` writes it, under its project's heading in a lab. It may end in `due:YYYY-MM-DD` and `p:1` (highest) to `p:3`.
- `yajna tasks` lists the open ones, numbered, overdue first (`--done`: ticked ones too; `--all`: every notebook here). `yajna
  todo done 3` ticks item 3 of that list, unless its line has changed since; `yajna todo done <words>` the one that matches.
- **From any directory**, `--in <notebook>[/<project>]` on `log`, `todo` and `tasks` names a notebook by its namespace: those in
  `~/.config/yajna/config.toml`, and every one yajna has run in (`yajna repos`). Without it, the notebook around you, else
  `default` in that file, else a choice. It is written to the main checkout, never to a branch's worktree, and committed
  there on its own unless the file had other changes. Nothing is pushed.

```
yajna show EXP-20261021-0k3m9x          # a page: its fields, links out and in, how often the log names it
yajna timeline MAT-0210                 # everything recorded about it, oldest first
yajna tree PRJ-0001                     # a project's experiments by theme, with outcome, runs and what led to what
yajna runs EXP-20261021-0k3m9x --by loss   # an experiment's runs by a metric
yajna serve --open                      # all of it in the browser, live, with search
```

Answer a question about earlier work from these, not from memory. The index they read is a cache outside the repo, brought
up to date by whatever opens it.

## Protocols, materials and references

### Protocols

A `PRO` page is free markdown but for `## Steps`, an ordered list where a step may end with a block of attributes:

```markdown
## Steps
1. Thaw [[MAT-0210]] on ice. {duration: 15m, materials: [MAT-0210], check: "tube on ice"}
2. Add 200 uL of buffer to each tube. {duration: 5m, materials: [MAT-0042], volume: 200uL}
3. Spin at 4000 g. {duration: 10m, equipment: [EQP-0007], hazard: "balance the rotor"}
4. Incubate at 37C. {duration: 2h, wait: true, equipment: [EQP-0002]}
```

- Known attributes: `duration` (`15m`, `1h30m`, `90s`), `wait`, `parallel`, `materials`, `equipment`, `volume`, `temp`, `measure`,
  `record`, `check`, `hazard`, `checkpoint`, `actor`. Others are allowed.
- Steps are numbered from 1 without gaps. `PRO-0012@3.s4` is step 4 of version 3: raise `version` whenever a step changes, and
  say why under *Notes*.
- **A codified protocol's steps are generated.** With `stage: codified` they come from the Python file in `source:`,
  `notes/protocols/PRO-0012/protocol.py`. Change the code, raise the version in its `metadata` and on the page together,
  then `yajna-protocol page <page>`; never edit those steps by hand (`--check` fails when they are stale). The first time,
  `yajna-protocol page <page> --source <file>`. `yajna-protocol render <file> -p n=4` prints the steps for a run's parameters.

### Materials

Keep `status` (`in_stock`, `low`, `out`, `ordered`), `location` (freezer, rack, box, position), `quantity` and `unit` current.
A hardware part is a material of `kind: part`, with `supplier`, `part_number`, `url` and `lead_time`.

### References

Papers live in Zotero, exported to `references/library.bib`; a paper's citation key is its identity.

- Cite from any page: `the cloning chip of [@shih2015cloning]`. A page may add a bibliography of its own, `bibliography:
  proposal.bib`, relative to it.
- `yajna ref shih2015cloning` shows the entry and the pages that cite it; `--note` makes its reading note,
  `notes/references/shih2015cloning.md`, for what the paper means to this work.
- File a paper in Zotero under `Projects/PRJ-0001 <slug>` for each project it serves, and tag it `to-read`, `skimmed` or
  `read`.

## Documents and Google Docs

Documents for people (meeting notes, proposals, reports, admin) are `DOC` pages:

```
yajna new doc "Committee meeting" --kind meeting --dir thesis   # meeting, proposal, report, admin, logistics, note
yajna adopt thesis/g2a-proposal.md --type doc --kind proposal --dry-run   # a file that exists becomes a page
```

- Ask where one should live, if its owner has not said. The first in a directory outside `notes/` adds that directory to
  `[docs] dirs`. Only files there with a yajna `id` are pages.
- **A meeting document is a series**: a `## <date>` section each, the newest first, with agenda, notes, decisions, actions as
  checkboxes and transcript; `date` is the latest.
- **`yajna adopt`** keeps a file's body and history and renames it to begin with its ID, so say so, and run `--dry-run`
  first. A `doc` stays in its directory, any other type moves to where it lives.

### Google Docs

People who never open the repo read and comment there. A page with `sync: {provider: gdoc, mode: publish}` is published; a
document is from the start.

```
yajna sync login --client client_secret.json   # once, by the owner of the documents
yajna sync --dry-run                            # what would be made or changed
yajna sync [ID …]                               # publish, and bring comments back
yajna sync pull [ID …]                          # for mode: mirror, bring edits back too
```

- The document keeps its address for good, and its folder follows the page's.
- Comments come back under the page's `## Review` as checkboxes. Tick one to resolve it there at the next sync. That section
  is never published.
- **`mode: mirror`** brings edits back: `yajna sync pull` merges them into the page as an uncommitted change. Show the owner the
  `git diff`, and leave conflict markers for them unless they ask. A mirror page is published only once it is
  committed. A pull can be thrown away and pulled again, but then `yajna sync` refuses to publish over what is not in
  the page: `--overwrite`, which discards the document's edits, is the owner's to ask for.
- A page that cites papers needs pandoc on PATH, for its *References*.
- The credentials are in `~/.config/yajna/gdoc.json`, never in a repo, and reach only documents yajna made.

## Exporting, importing and moving out

**To an institution's ELN.** `yajna export` cuts a read-only bundle of the pages changed since the last one (`--dry-run`, `--since
<commit>`, or IDs): a page of HTML each, their markdown, a manifest and checksums, under `~/.cache/yajna/exports/`. The
notebook must validate and have nothing uncommitted. Commit the row it adds to `notes/exports.tsv`, and upload the bundle by
hand. Nobody edits there, and nothing comes back.

**From Benchling.** `yajna import benchling exports/ --project PRJ-0004 --dry-run` reads files exported by hand: a GenBank record
becomes a `MAT` page, an entry saved as the API gives it an `EXP` page. Parts bound to Benchling are named, not imported.
Importing the same files again skips them.

**A project into a repo of its own.** `yajna graduate PRJ-0002 --to github:ada/growth`, with the new repo checked out empty beside
the lab (or `--into <path>`), when its owner asks:

- its code moves with its history and becomes the root of the new repo; its notebook goes with it, its page as
  `notes/README.md`, `PRJ-0001`. Experiments and runs keep their IDs, and links to what stays in the lab gain its
  namespace;
- the lab's page says `status: moved` and where to, and the lab's copy is never edited again;
- the commits its runs and reviews name become those of the new history; what has no match is reported, and such a run gets
  `commit: unknown` and why (`--commits-only` does this part alone);
- left to do: `nix flake lock`, the commits in both repos, the new one's remote and push, and a log line.
