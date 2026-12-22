# Quickstart

Ten minutes from an empty directory to a project with an experiment, a recorded run, a
log and a browsable site. Every output below is what yajna prints; your IDs will differ.

## 1. Make a notebook

A notebook is a git repository with a `yajna.toml` at its root.

```console
$ git init mylab && cd mylab
$ yajna init lab --author ada
created yajna.toml
created notes/README.md
created notes/tasks.md
created notes/counters.yaml
created references/library.bib
created .claude/skills/yajna/
lab mylab ready
next: yajna new project "<title>"
```

`--author` is your handle on every page you write; it defaults to your login name.
`timezone` is your system's; log times and dates are written in it.

```toml
shape = "lab"
namespace = "mylab"
author = "ada"
vault = "notes"
timezone = "Europe/London"
bibliography = "references/library.bib"
```

A *lab* holds many projects plus the protocols, materials and equipment they share. If you
want a notebook for one piece of software inside its own repository instead, run
`yajna init project "<title>"` there; see [The notebook](concepts/notebook.md).

## 2. Start a project

```console
$ yajna new project "Yeast heat shock"
notes/projects/PRJ-0001-yeast-heat-shock/README.md
```

Open the page. It has sections to fill: *Introduction* (what this is, for someone who has
never heard of it), *Progress* (its phases), *Current belief*, *Open
questions*, *What not to try again* and *Experiments*.

## 3. Ask a question

An experiment is one question with a plan for answering it.

```console
$ yajna new experiment "Does a 42C pulse slow growth?" --project PRJ-0001
notes/projects/PRJ-0001-yeast-heat-shock/experiments/EXP-20261022-cwr123-does-a-42c-pulse-slow-growth.md
```

Open the page and replace the template's text in *Question*, *Hypothesis and predictions*,
*Plan* and *Success criteria* with yours, before the first run: `yajna validate` asks for
all four once the experiment has one. A few lines are enough:

```markdown
## Question
Does a 30-minute pulse at 42C slow growth in YPD?

## Hypothesis and predictions
It does: the doubling time rises above 2 h. If it does not, the pulse is too short.

## Plan
1. Grow with and without the pulse, and fit a doubling time to each.

## Success criteria
A doubling time for both, from three plates each.
```

Put a theme first in `tags` (`tags: [growth]`); the experiment tree groups by it. `asks:` in
the frontmatter is the experiment's one line in every list; it starts as the title.

## 4. Keep a log

```console
$ yajna log "Streaked plates for the heat shock work. #bench"
notes/log/2026/2026-10-22.md: 12:44 Streaked plates for the heat shock work. #bench
```

The log is append-only and timestamped. Write in it as you go; link what you mention with
`[[ID]]`.

## 5. Commit

```console
$ git add yajna.toml notes references .claude
$ git commit -m "notebook: first project"
```

The files are the record. Everything yajna derives from them (the index, a site) lives
outside the repository and is rebuilt when needed. Commit before the first run too: a run
records the commit it ran at, so that it can be run again.

## 6. Record a run

A run is one execution worth keeping: a bench session, a simulation, an analysis script.
For a script that prints its numbers, have it print one line starting `===RESULT===`:

```sh
#!/usr/bin/env bash
# grow.sh
echo "fitting growth curve..."
echo '===RESULT=== {"doubling_h": 2.4, "temp_c": 42}'
```

```console
$ chmod +x grow.sh
$ git add grow.sh && git commit -m "growth curve fit"
$ ./grow.sh | yajna result --experiment EXP-20261022-cwr123 --script grow.sh
note: a row in notes/projects/PRJ-0001-yeast-heat-shock/experiments/EXP-20261022-cwr123/results.tsv
notes/projects/PRJ-0001-yeast-heat-shock/runs/RUN-20261022-cwx0rf.md
```

That wrote a run page with the numbers, the script that produced them and the commit it ran
at. It also added a row to the experiment's `results.tsv`. For a bench session, use
`yajna new run --experiment EXP-20261022-cwr123 --kind bench` and write the page by hand.

## 7. Check it

```console
$ yajna validate
ok: 4 pages valid
```

Validation checks every page's frontmatter against its schema, every `[[link]]` and
`@citation`, and that every run's script exists. Run it before you commit.

## 8. Ask the notebook

```console
$ yajna tree PRJ-0001
PRJ-0001  Yeast heat shock

growth
  EXP-20261022-cwr123 planned                 Does a 42C pulse slow growth?  (1 run)

$ yajna runs EXP-20261022-cwr123 --by doubling_h
run                  finished          status  doubling_h  temp_c
RUN-20261022-cwx0rf  2026-10-22T12:44  done    2.4         42

$ yajna timeline EXP-20261022-cwr123
2026-10-22       created experiment EXP-20261022-cwr123 by ada
2026-10-22 12:44 run RUN-20261022-cwx0rf compute done  doubling_h=2.4 temp_c=42
```

## 9. Look at it in a browser

```console
$ yajna serve --open
```

opens [the app](guides/web-app.md) at `http://127.0.0.1:8765/`: every page, the log, the tasks, what is not
committed and the files, live as you edit, with search.

## Next

- Use `yajna` with no arguments for a menu, or any command without its arguments to be
  asked for them, with tab completion of IDs and titles.
- Read [The notebook](concepts/notebook.md) and [IDs and links](concepts/ids-and-links.md).
- Give an agent the next piece of work: [Claude Code](guides/claude-code.md) installs what it needs to know, and
  [Phases](guides/phases.md) and [Reviews](guides/review.md) show what comes back.
