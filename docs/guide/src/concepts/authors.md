# Authors, agents and approval

A notebook belongs to one person, and more than one hand writes in it: theirs, and those of the agents working for
them. Every page and every log line says whose, in `author`. What an agent claims is a draft until the person approves
it.

## Who is writing

The author of anything yajna makes is, in order:

1. `--author <handle>` on the command,
2. the `YAJNA_AUTHOR` environment variable,
3. `.yajna/author` at the root of a worktree, which `yajna worktree` writes for the agent there (never committed),
4. `author` in `yajna.toml`: you.

A handle is lowercase letters, digits, `-` and `_`. An agent's is `agent:<name>`, set once:

```sh
export YAJNA_AUTHOR=agent:claude
```

An agent's log lines go to its own file for the day (`2026-10-22.agent-claude.md`), so yours and its never conflict.

**The author of a run is whoever executed it.** If an agent ran the script the run page says `agent:claude`, though you
asked for it.

## What an agent may do

An agent writes any page, runs experiments, concludes them, records decisions, commits, and answers comments. It does not
approve, accept or merge, and it never waits for you to: the next piece of work goes on.

## What waits for you

Most of what an agent leaves is a record, and needs nothing from you. Some of it is a claim:

| A draft | Says | You |
|---|---|---|
| A conclusion, a protocol, a material | `review: pending` | `yajna approve <ID>`, or approve the review it is in |
| A decision record | `Status: proposed` | `yajna adr accept <path>`, or `yajna adr reject <path> "<why>"` |
| A set of changes | its review is `open` | `yajna review approve REV-…` |

Which pages wait is yours to set, with [`[review] sign`](../reference/config.md#review) in `yajna.toml`. Approving writes who,
when and in which review into the page:

```yaml
review: approved
approval: {by: ada, on: 2026-10-22, in: REV-20261022-cx8d2p}
```

A draft conclusion says so wherever it is shown: `yajna tree` marks it, the app has a *draft* chip on it, and the
experiment tree draws it faded.

`yajna review inbox`, or *Reviews* in the app, has all of it in one list, first what unblocks most.

## Next

- [Sessions](../guides/sessions.md), [Phases](../guides/phases.md) and [Reviews](../guides/review.md): the three places an agent's
  work is recorded.
- [Claude Code](../guides/claude-code.md): the plugin that teaches an agent all of this.
