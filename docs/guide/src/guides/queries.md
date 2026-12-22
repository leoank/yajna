# Tasks and queries

## Tasks

Any checkbox on any page is a task:

```markdown
- [ ] order more YPD
- [x] book the spinning disk for Thursday
```

Put a task next to what it is about: on the experiment it belongs to, in a meeting's
*Actions*, in a project's *Progress*. Loose ones go in `notes/tasks.md`.

```console
$ yajna tasks
  1  notes/tasks.md:7 Tasks: order more YPD
```

lists every open task with its file, line and section. `!` marks an overdue one, and `--done`
includes the ticked ones, marked `x`. There is no separate tracker; ticking the box is closing the task.

A thought that belongs to no page yet is a todo:

```sh
yajna todo "order more YPD" --due fri -p 1    # into notes/tasks.md
yajna todo done 1                             # tick number 1 of the last listing
yajna todo done YPD                           # or the one with these words
```

`--due` takes a date, `today`, `tomorrow`, a weekday, `+3d` or `+2w`; `-p` is 1 (highest) to 3.

## From anywhere

`--in` names another notebook on the machine, or a project in it, from any directory:

```sh
yajna todo --in mylab "order agarose"
yajna log --in mylab/yeast "the 42C block reads 41.2"     # the project whose name starts with yeast
yajna tasks --all                                          # every notebook's
yajna repos                                                # the notebooks this machine knows
```

It is written to that notebook's main checkout and committed there on its own, unless the file had changes of
yours in it. Nothing is pushed. Without `--in`, outside a notebook, it goes to the `default` of [your own
settings](../reference/config.md#the-user-config).

## Questions about the notebook

These commands read an index of the notebook, a SQLite file in `~/.cache/yajna/` made from
the pages. Every query first takes in what changed, so it is never stale and never needs
committing. A page that does not validate is in it like the rest.

### `yajna show <ID>`

One page: its frontmatter, what it links to, what links to it, and how many log lines
mention it.

```console
$ yajna show EXP-20261022-cwr123
EXP-20261022-cwr123 planned                 Does a 42C pulse slow growth?
path       notes/projects/PRJ-0001-yeast-heat-shock/experiments/EXP-20261022-cwr123-does-a-42c-pulse-slow-growth.md
project    PRJ-0001
status     planned
created    2026-10-22
author     ada
tags       ["growth"]
links out
  PRJ-0001  (project)
links in
  PRJ-0001  (body)  Yeast heat shock
  RUN-20261022-cwx0rf  (experiment)  RUN-20261022-cwx0rf
```

### `yajna timeline <ID>`

Everything recorded about something, oldest first: when it was created, every page that
links to it (runs with their metrics), and every log line that mentions it. Most useful for
materials and equipment: *what has happened to this strain since we got it?*

```console
$ yajna timeline EXP-20261022-cwr123
2026-10-22       created experiment EXP-20261022-cwr123 by ada
2026-10-22       project PRJ-0001 (body)  Yeast heat shock
2026-10-22 12:44 run RUN-20261022-cwx0rf compute done  doubling_h=2.4 temp_c=42
```

### `yajna tree <PRJ>`

A project's experiments grouped by theme (the first tag), each with status, outcome and
number of runs, and `<- EXP-…` for the experiments that influenced it. In a project
repository the project argument can be left out.

```console
$ yajna tree PRJ-0001
PRJ-0001  Yeast heat shock

growth
  EXP-20261022-cwr123 planned                 Does a 42C pulse slow growth?  (1 run)
```

### `yajna runs <EXP>`

An experiment's runs with the metrics from its `results.tsv`, sorted with `--by <metric>`
(ascending, or `--desc`). See [Runs and results](runs.md).

### For scripts

A command's result is on stdout and nothing else is; notes, hints and errors are on stderr. The
last line of a command that makes one page is the page's path. Every list takes `--json`, which
prints `{"items": […], "next": null, "total": 3}`; `adr list` and `checkrefs` print the array
alone, and `review inbox` an object of its three lists. The exit code is 0 when it is done, 1 when it
failed or found problems, and 2 when the command line was wrong.

```sh
page=$(yajna new experiment "Does a 42C pulse slow growth?" --project PRJ-0001 | tail -1)
yajna runs EXP-20261022-cwr123 --json | jq '.items[].metrics'
```

### `yajna index`

Rebuilds the index by hand and prints what is in it. You rarely need it.

## Words

[The app](web-app.md) searches every page and log line as you type. In a terminal, the pages are text files: `grep -r
"induction stressed" notes/`.

## Next

- [The web app](web-app.md): the same, in a browser.
