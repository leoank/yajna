# Style: what a person reads, one way

How yajna speaks on the command line, in the app and in its documents, so that each round does not
invent it again (ADR-0058). It is short on purpose: a rule that needs a paragraph of exceptions is not
here. Tests in `tools/yajna/src/cli.rs` hold the rules on help, `checks.prose-current` the names, and a
reader the rest.

## Words

| Say | For | Not |
|---|---|---|
| notebook | a repo with `yajna.toml`; "lab" and "project notebook" for its two shapes | vault (code only), repo (git's only), repository |
| page | one markdown file with frontmatter | entity, entry, note |
| log line | one line of the daily log | entry |
| the app | what `yajna serve` and the node show | the site, the viewer, the files viewer |
| a static site | what `yajna site` writes | the site, alone |
| node, hub | `yajna node`, `yajna hub` | service, server, daemon |
| session, session page | an agent's task and its `AGS` page | AGS page, agent session |
| approve, approval | what a human does to a review, a page or a decision | sign, sign off |
| phase | a `PHS` page | milestone |
| lesson | an `LSN` page and its blocks; one of kind practice is a practice lesson | session (the agent's), course, tutorial |
| todo, task | a loose item in `tasks.md`; any open checkbox | to-do |

## The command line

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
- **Exit codes**: 0 done; 1 failed, or found problems; 2 the command line was wrong.
- **Counts are grammatical**: `1 page`, `2 pages`; `an experiment`.
- **A list that is empty says so**, in one line.
- **Nothing is written without being named**: every file a command creates or changes is
  printed.
- **A missing argument** is asked for on a terminal and is a usage error off one.

## The app

- Sentence case. One name for one thing, the same name the CLI uses.
- Every screen has four states from the shared parts: loading (a skeleton of the real
  layout), empty (what would be here, and how it gets here), error (what failed, and
  Retry), and the content.
- Dates are `2026-12-22`, times `14:06`; "3 h ago" only within a day, with the full time in
  its title. A short SHA is seven characters.
- A tab's title is `<thing> · <notebook>`.
- A page is listed by its one line (`asks:` for an experiment, a run and a lesson, the
  title for the rest), with its ID beside it, never the ID alone.
- Everything that can be clicked can be reached and used from the keyboard, and has a name
  a screen reader can say.
- It works at 390 px before it is called done.

## The prose

- The guide says what is, to someone who was not here: no decision numbers, no versions
  ("since 0.51"), no "the previous", no machine or person of ours.
- One example lab: `ada`, `mylab`, `bench1`, `gpu1`, the yeast heat-shock project.
- A command shown is a command run: its output is beside it.
- A design document says at its top whether it is current, a proposal or history.
