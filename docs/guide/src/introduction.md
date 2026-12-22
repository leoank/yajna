# yajna

yajna is a notebook for work done with coding agents. Agents write at a speed no one can
read, so yajna gives the person in charge the places to stay in charge: every task is a
session with a record, every piece of work goes under a review that does not stop the
next one, a plan is a phase made of its commits, a decision or a conclusion is a draft
until a human approves it, and all of it is there on a phone. Underneath is a lab
notebook in plain markdown and git (projects, experiments, runs that can be re-created,
a daily log), because what an agent did has to be recorded somewhere a human can read,
diff and query. It began as a notebook for bench and dry-lab work, and still is one.

A notebook is a directory of markdown files, made and checked by one command line tool, `yajna`:

```text
notes/
  projects/PRJ-0001-yeast-heat-shock/
    README.md                                   the project page
    experiments/EXP-20261022-cwr123-does-a-42c-pulse-slow-growth.md
    runs/RUN-20261022-cwx0rf.md
  protocols/PRO-0003-yeast-transformation.md
  materials/MAT-0012-strain-by4741.md
  log/2026/2026-10-22.md                        what happened today, line by line
```

## What it gives you

**To stay in charge of agents**

- **Sessions.** Each task you hand an agent is a page: what was asked, what it did, what it decided without
  asking, whether it finished. One left open shows as stale.
- **Phases.** A piece of the plan with its checklist and the exact commits that did it, whatever else was
  committed in between.
- **Reviews.** Comments on the lines of a change, answered by the agent with the commit that fixes them, read
  by a second agent before you, and never in the way of the next piece of work.
- **Approval.** A conclusion or a decision an agent wrote is a draft until you approve it, and one list has
  everything that waits for you.
- **An app** that shows and writes all of it, on a phone as well as a desk, for one notebook or every machine
  you have.

**To keep what was learned**

- **Typed pages.** Projects, experiments, runs, protocols, materials and more, each a markdown file with YAML
  frontmatter and a template. `yajna new` fills the template and allocates an ID.
- **Links that are checked.** Pages link to each other as `[[EXP-20261022-cwr123]]` and cite papers as
  `@shih2015cloning`. `yajna validate` fails on a link to nothing, a field with the wrong value, or a
  script that is not there.
- **A daily log.** `yajna log "..."` appends a timestamped line to today's file. The log is the journal; the
  pages are the curated record.
- **Runs that can be made again.** A run records the commit, the script, the machine and the hashes of what it
  made; `yajna run reproduce` runs it again and compares.
- **Questions answered.** `yajna timeline`, `tree`, `runs` and `show`: everything that happened to a material, a
  project's experiments by outcome, an experiment's runs by a metric.
- **Large files** beside the page that describes them, stored once however many versions share their bytes.
- **Sharing.** A static site, Google Docs that people who never open the repo can comment on, and read-only
  bundles for an institutional ELN.

## What it is not

yajna is not a database with a web front end, a LIMS, or a real-time collaborative editor, and
it does not run agents.
The markdown files are the record; the index, the app, the site and the Google Docs are all made
from them and can be thrown away and made again. One person owns a notebook, together with
the agents working for them.

## Where to go next

- [Install](install.md) the CLI, then follow the [Quickstart](quickstart.md) to make a
  notebook and record a first experiment in ten minutes.
- [The notebook](concepts/notebook.md) and [IDs and links](concepts/ids-and-links.md)
  explain the few ideas everything else rests on.
- [Claude Code](guides/claude-code.md) and the pages after it are about working with agents;
  [The web app](guides/web-app.md) is where you see and answer what they did.
- The [Reference](reference/cli.md) lists every command, setting and field, and
  [Architecture](design/architecture.md) says how it is built and why.
