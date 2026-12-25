# Architecture

Status: current
As of: 0.68.0

yajna is a notebook for work done with coding agents. Agents write at a speed no one can read, so yajna gives
the person in charge the places to stay in charge: every task is a session with a record, every piece of work
goes under a review that does not stop the next one, a plan is a phase made of its commits, a decision or a
conclusion is a draft until a human approves it, and all of it is there on a phone. Underneath is a lab
notebook in plain markdown and git (projects, experiments, runs that can be re-created, a daily log), because
what an agent did has to be recorded somewhere a human can read, diff and query. It began as a notebook for
bench and dry-lab work, and still is one.

This page is the system as it is built: what the parts are, what each one knows, and how a write and a read
go through them. Why each part is as it is, with what else was considered, is in the
[decision records](decisions/README.md). The design this grew from, with the options and the reading behind
it, is `docs/history/architecture-v0.5.md`.

## 1. The principle

**The markdown files are the record; everything else is made from them.** A page is a text file with typed
YAML frontmatter, in a git repository its owner holds. The index, the app, the static site and the Google Docs
are read from the pages and can be thrown away and made again. Three things follow:

- A notebook is readable, searchable and mergeable with nothing of yajna's installed.
- There is no server that has to run, no account, and no migration to survive: the history is git's.
- Whatever writes, a person in an editor, the CLI, an agent, the app on a phone, writes the same files, and one
  checker, `yajna validate`, says whether they hold together.

Two kinds of content are treated differently. **Pages** are curated: rewritten until they say what is believed
now. **The log** is appended to and never rewritten. An agent that finds a page and the log in disagreement can
trust the log for what happened and the page for what it meant.

## 2. The pages

A page's type is the first letters of its ID, and decides its directory, its template and its schema. The
registry of them is one table, `ENTITIES` in `tools/yajna/src/vault.rs`; the schemas, the templates and the
prose are held to it by tests.

| | Types | IDs |
|---|---|---|
| The plan | project (`PRJ`), phase (`PHS`) | a project counts, a phase takes the date |
| The work | experiment (`EXP`), run (`RUN`), analysis (`ANA`), artifact (`ART`) | the date and time, so branches never collide |
| Who and what checked it | agent session (`AGS`), review (`REV`) | the date and time |
| What a person was taught of it | lesson (`LSN`) | the date and time |
| What the bench shares | protocol (`PRO`), material (`MAT`), equipment (`EQP`), build (`BLD`) | counted, few, referred to by name |
| The rest | doc (`DOC`), reading note (its citation key), a day of the log | |

`[[EXP-…]]` links a page, `[[PRO-0012@3]]` a version, `[[lab/PRO-0012]]` another notebook's, `@key` a paper. A
notebook has one of two shapes: a **lab** holds many projects and what they share; a **project notebook** sits
inside one code repo, under `notes/`, and links to a lab's shared pages by its namespace. The rules a writer
follows are in [the conventions](conventions.md).

## 3. The parts

```mermaid
flowchart LR
  subgraph record [The record, in git]
    PAGES[(pages, log, tasks)]
    CODE[(code)]
  end
  subgraph caches [Made from it, outside git]
    INDEX[(index)]
    STORES[(data stores)]
  end
  CLI[yajna, the CLI] --> PAGES
  CLI --> INDEX
  CLI --> STORES
  AGENT[agents, by the skill] --> CLI
  NVIM[Neovim plugin] --> PAGES
  SERVE[yajna serve, the node] --> CLI
  APP[the web app] --> SERVE
  HUB[the hub] --> SERVE
```

| Part | Where | What it knows |
|---|---|---|
| The CLI | `tools/yajna` | Everything about a notebook: its types, templates, schemas, rules, reviews, lessons, runs and index. One binary, with the schemas, the templates and the skill inside it |
| The server | `tools/yajna-serve` | HTTP and files, and nothing of notebooks: what it says of pages, reviews and lessons comes from the CLI through four traits |
| The web app | `tools/yajna-serve/web` | How to show and write a notebook in a browser. React, bundled into the binary |
| Data | `tools/yajna-xet` | The Xet format, byte for byte: chunks, hashes, stores. Nothing of notebooks |
| Protocols as code | `tools/yajna-protocol` | A protocol as a Python program that renders to a page's steps |
| Editors and agents | `tools/yajna.nvim`, `plugins/yajna` | Following links and reading reviews in Neovim; the skills and the commands that teach an agent the rules |
| The contract | `schema/`, `templates/` | What a page's frontmatter may hold, and what a new page starts as |

The arrows go one way. The server crate does not depend on the CLI, so another program can mount its files and
changes views over a directory of its own; the Xet crate depends on neither.

### The index

A SQLite file in the cache directory, one per notebook, shared by its worktrees. It is keyed by content: a file
is read again only when what it holds changed, and what `validate` says of a page is kept beside the page, so a
question about a notebook of a hundred thousand pages costs what changed since the last one
([the index by content](index-by-content.md)). Its version is in its file name; another version of yajna makes
its own. Deleting it loses nothing.

### The server, the node and the hub

`yajna serve` answers for one notebook on a loopback port, `yajna node` for every notebook on a machine, always
on, and a hub for every machine, over one link each node opens to it, so no machine opens a port. The same
router answers at every level under a prefix: `/n/<notebook>/`, `/w/<branch>/` for a worktree,
`/project/<slug>/` for a project from its own worktree, `/m/<node>/` at a hub. `yajna serve`'s port may be read by anyone on
the machine; a node's port and a hub ask for a token to read as well as to write. Writing needs the owner's socket,
or a token that may write and a request from the app the server itself served ([the web app](files-viewer.md)).

A watcher keeps a served notebook's index current from the file system's events, and each request waits until
the watcher has seen everything written before it.

### Data stores

A large file is an `ART` page in git and its bytes in a store outside it: a directory on this machine, on a
mounted disk, or on another machine over ssh. Files are cut into chunks by content, so what two versions share is
kept once ([data stores](data.md)).

## 4. How a write goes

1. **A command makes the page.** `yajna new` allocates the ID, fills the template and writes the file; `yajna
   log` appends a line to the author's own file for the day. The template is filled as text, so its order and its
   comments survive, and later edits change lines, not a parsed tree.
2. **The author is on it.** A person's handle, or `agent:<name>`. What an agent writes can be told from what a
   person wrote on every page and every line of the log.
3. **It is checked.** `yajna validate` reads the frontmatter against the schema and the whole against the rules:
   links, citations, IDs, sections, who approved what. It runs before a commit and in CI.
4. **Git keeps it.** Committing is yours. yajna makes three commits, each when told to: a line sent to a notebook you
   are not in, `yajna review merge`, and what you staged and committed from the app. A counted
   ID allocated on two branches is found by `validate --against` and changed by `renumber`.

From the app the same functions run behind the API. A write carries the client's own ID, so one sent again after a
lost answer is applied once, and a write to a review carries the version it was read at, so nothing unseen is
written over.

## 5. How a read goes

`yajna show`, `timeline`, `tree`, `runs` and the app's API open the index, bring it up to date with the files, and
answer from it. A list is a window with a cursor, the same shape in the API and in `--json`. The app keeps what it
last read on the screen while it asks again.

## 6. How the loop fits

What an agent does between two of a person's looks at it:

- **A session** (`AGS`) is one task: what was asked, what was decided without asking, when it was last active. One
  that goes quiet for three days is stale, and any agent may close it.
- **A phase** (`PHS`) is a piece of the plan and the set of commits that did it: those that changed its page and
  those it claims. Which commits came between does not matter, so two phases can be worked on in turn.
- **A review** (`REV`) reads a phase's commits, a branch, or a range. Its threads are anchored to lines and follow
  them as the code moves. An agent answers a thread with the commit that fixes it; a second agent reads the work
  first; approving stays a person's. An open review holds up nothing but a merge.
- **A draft** is a conclusion, a decision, or a page an agent wrote that waits for a person: `review: pending`, or
  a decision `proposed`. `yajna review inbox` and the app show all of it in the order it unblocks work.
- **A lesson** (`LSN`) is how a person catches up with what agents built: an agent's session finds out what they hold and
  teaches a checked step at a time, and they answer in the app. yajna prints the method and holds the order; it runs no
  agent, and asks saarthi for the teacher's session where a machine is set up for it. What was established stays on the
  page, anchored to the code. What they go off to ask is a tangent, a lesson forked from the lesson (ADR-0065).
- **A run** (`RUN`) names the commit, the script, the machine and the hashes of what it made, so a conclusion rests
  on something that can be done again ([reproducing runs](reproduce.md)).

The rules an agent follows are the skill's, which the CLI writes into a notebook. What a rule can be checked by, a
check checks: `validate` for the notebook, and the flake's checks for this repo.

## 7. What is a cache, and what is not

| Lost, and it is made again | Lost, and it is gone |
|---|---|
| the index, the git cache, worktrees of `run shell`, a static site | the pages and the log (git has them) |
| the list of notebooks this machine knows | the bytes in the last store that holds them |
| the app's files (they are in the binary) | the tokens of a node and a hub (made anew, and handed out again) |

## 8. How it may grow

- **A field** is added to a schema, a template and the conventions; every schema accepts fields it does not know,
  so a page may carry one before that.
- **A page type** is a row in the registry, a schema and a template. A test fails until the prose lists it.
- **A rule** that existing notebooks break starts on a date, or not at all: it is tried first on the notebooks at
  hand.
- **A rename** keeps the old name working: an ID from before a migration still resolves, a link to an old address
  still leads.
- **A decision** that changes any of this is a record in `docs/decisions/`, with what was not chosen, resting on an
  experiment where it rests on a fact nobody had checked.
