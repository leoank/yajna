# Claude Code

An agent works in a notebook with the same commands you do. The `yajna` plugin for Claude Code teaches it how, so that
what it does is recorded, reviewed and finished without you asking each time.

## Installing the plugin

In Claude Code:

```text
/plugin marketplace add leoank/yajna
/plugin install yajna@yajna
```

or from a shell, `claude plugin marketplace add leoank/yajna` and `claude plugin install yajna@yajna`. Update with `/plugin
marketplace update yajna`. In settings that are written for you, by Nix for example:

```json
{
  "extraKnownMarketplaces": {
    "yajna": { "source": { "source": "github", "repo": "leoank/yajna" } }
  },
  "enabledPlugins": { "yajna@yajna": true }
}
```

## The repository's AGENTS.md

The skill also says how to write and keep `AGENTS.md`, the file every agent reads first: what earns a line there, that each command
in it is run before it goes in, and that your rules of conduct are yours to change. Ask for one with *write an AGENTS.md for this
repository*, or have an old one read against the code.

## What it gives the agent

**The `yajna` skill**, loaded whenever a task touches a notebook: a short page every task needs, and a file for each topic
it reads when it gets there. An agent that follows it

- writes as `agent:claude`, never as you, and makes pages only through the CLI;
- opens a [session](sessions.md) for each task and closes it;
- starts the [phase](phases.md) it works on, records every commit on it and closes it when it is done;
- puts its work under a [review](review.md), answers every comment, and has another agent read it before you;
- writes down what it expects before it measures, concludes what the runs answer, and leaves the conclusion for you to
  approve;
- goes on with the next piece of work instead of waiting.

The rules themselves are in [Conventions](../design/conventions.md).

**The `pre-reviewer` agent**, which reads a review with a fresh context.

**Project commands**, which start a project with an interview rather than a guess:

| Command | For |
|---------|-----|
| `/yajna:project <brief>` | Any project |
| `/yajna:code-project <brief>` | Software: the architecture, then `code/<slug>/` with a flake, a design with decision records, and the first spikes as experiments |
| `/yajna:bio-project <brief>` | Wet lab: the question, system, readouts, protocols, materials, controls and safety |
| `/yajna:ml-project <brief>` | Machine learning: data, baseline, metric, compute and the sweep plan |
| `/yajna:hardware-project <brief>` | Builds: purpose, interfaces, parts, revisions, assembly and characterization |

Each reads the notebook first, asks you one topic at a time until the question, the success criteria, the scope and the
risks are pinned down, and only then makes the pages.

## Without the plugin

The skill is in the binary too, and `yajna init` writes it into a new notebook. After an update:

```console
$ yajna skill
.claude/skills/yajna/SKILL.md
```

It writes `.claude/skills/yajna/`, a core and its references, and prints what changed. `yajna skill --print` shows the core.
The rules are not specific to Claude: point another agent at the same directory, and have its harness set
`YAJNA_HARNESS` and `YAJNA_SESSION_ID`.

## Working with an agent

- Name what you want done as a phase or a question, and the record follows from it.
- Give it a worktree of its own when you are working too: `yajna worktree PRJ-0003 <topic>` ([Working in
  parallel](parallel.md)).
- Ask what was found of the notebook, not of the agent's memory: *which run did best?* is `yajna runs`.
- Look at `yajna review inbox`, or *Reviews* in the app, when you have time. Nothing stops while you do not.
