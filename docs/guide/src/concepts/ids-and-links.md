# IDs and links

Every page except log days and reading notes has an `id`, and its file name starts with it:
`EXP-20261022-cwr123-does-a-42c-pulse-slow-growth.md`. The rest of the name is decoration;
renaming the file never breaks a link. IDs are allocated by the CLI and are never reused or
edited by hand.

## Two kinds of ID

**Date IDs** for the pages there are many of: experiments, runs, phases, reviews, lessons, docs,
agent sessions and every other type but the five below.

```text
EXP-20261022-cwr123
    ^^^^^^^^ ^^^^^^
    UTC date  4 characters of time of day + 2 random
```

The six characters after the date sort by the time of creation, so a plain `ls` lists a
day's runs in order. Two people, two branches or two agents can create them at the same
moment without colliding, and nothing needs a central counter.

**Counter IDs** for the pages there are few of, which people refer to by name:
projects (`PRJ`), protocols (`PRO`), materials (`MAT`), equipment (`EQP`) and builds (`BLD`).

```text
PRJ-0002   PRO-0012   MAT-0210   EQP-0007   BLD-0003
```

The next number for each prefix is in `notes/counters.yaml`. Because a counter can be
advanced on two branches at once, create these on `main`; [Working in
parallel](../guides/parallel.md) has the rules and the fix when it goes wrong.

In one working tree, any number of `yajna` commands and `yajna serve` can create pages at
once: each takes a lock on `counters.yaml` for the moment it takes a number, and a date ID that was given in the last day,
in any worktree of the repository, is not given again.

On the command line an ID may be typed in any case, or by its beginning when no other page's
begins so: `yajna show exp-20261022-cwr`.

IDs are global within a notebook, not per project: `EXP-20261022-cwr123` is that one
experiment wherever it is mentioned.

## Links

Link to any page by ID in double brackets, anywhere in a body:

| Write | Means |
|-------|-------|
| `[[EXP-20261022-cwr123]]` | that experiment |
| `[[EXP-20261022-cwr123\|the heat shock run]]` | the same, shown with other text |
| `[[PRO-0012@3]]` | version 3 of a protocol |
| `[[mylab/PRO-0012]]` | a page in another notebook (below) |
| `@shih2015cloning` or `[@shih2015cloning]` | a paper, by citation key |

Frontmatter fields that name other pages (`project`, `experiment`, `influenced_by`,
`materials`, `protocols` and so on) take the bare ID. Links inside code spans and code
blocks are left alone.

`yajna validate` fails on a link to an ID no page has. That is the point: a notebook whose
links all resolve can be trusted to mean what it says a year later.

## A page's own line

An experiment and a run say in one line each what they ask and what came of it, in their frontmatter:

```yaml
asks: does a 42C pulse slow growth in YPD?
found: yes, the doubling time goes from 1.5 h to 2.4 h
```

Every list shows it: the project's page, the app, search and `yajna tree`. Nothing is listed by hand. `yajna new
experiment` writes `asks:` from the question and `yajna result` writes a run's `found:`; a concluded experiment without
`found:` fails validation. In a notebook from before this, `yajna migrate-lines` moves the lines from the parent pages.

A phase is the exception: its project's *Progress* lists it, `- [ ] [[PHS-…]] <what it is>`, by the command that makes it.

## Other repositories

A notebook can link into another one by its *namespace*, the name it gives itself in its
`yajna.toml`. List the ones you link to under `[repos]`:

```toml
namespace = "mylab"

[repos]
growth = "github:ada/growth"                                   # where it lives
yajna = { url = "github:leoank/yajna", path = "../yajna/main" }  # and where it is checked out
```

Then `[[growth/EXP-20261003-k7f3x1]]` links into `growth`. A namespace missing from `[repos]`
fails validation; the target ID itself is checked only when the other repository has a
`path` that exists on disk. A project repository links to its lab's protocols and
materials this way.

## When IDs change

Two commands change IDs, and both rewrite every reference across the notebook:

- **`yajna renumber <ID>`** gives a page with a counter ID the next free number. It exists
  to fix two branches that allocated the same number; see [Working in
  parallel](../guides/parallel.md).
- **`yajna migrate-ids`** moves a notebook from older ID forms (counter experiments and
  analyses like `EXP-0007`, and date IDs with a four-character suffix like
  `RUN-20261016-k7f3`) to the current ones. It is deterministic, so every clone and
  worktree that runs it gets the same new IDs. `--dry-run` lists them first.

A migrated page keeps its old ID as `previous_id`. Commands still accept the old ID, and
validation names the new one when it finds a stale link.

## Next

- [The daily log](log.md): where most links are written.
- [Working in parallel](../guides/parallel.md): IDs made on two branches.
