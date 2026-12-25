# Decisions

A decision that shapes a design is a record: what was chosen, what else was on the table, and why not. An agent writes
one as a draft while it works; it is a decision once you accept it.

Records are numbered files in `docs/decisions/` of a project's repository (`code/<slug>/docs/decisions/` in a lab), with a
row each in the `README.md` beside them:

```markdown
# ADR-0001: Fit in log space

Status: proposed

## Context
## Decision
## Alternatives considered
## Consequences
```

`yajna new project --code` and `yajna init project` make the directory, with its index and the format.

## Accepting one

```console
$ yajna adr list
docs/decisions/ADR-0001-fit-in-log-space.md  -  Fit in log space
$ yajna adr accept docs/decisions/ADR-0001-fit-in-log-space.md
docs/decisions/ADR-0001-fit-in-log-space.md: accepted, and in its README
```

The record then says who and when, `Status: accepted (ada, 2026-10-22)`. The app lists proposed ones under *Reviews*, with
*Accept* and *Reject*. Only a person can: the commands refuse an agent.

## Rejecting one

```sh
yajna adr reject docs/decisions/ADR-0001-fit-in-log-space.md "the noise is not multiplicative"
```

The record stays, with `Status: rejected (ada, 2026-10-22)` and `Rejected because:` with your reason under it, and its row in the index says
*rejected*. An agent reads the rejected ones before it proposes something near them, so a choice you turned down does not
come back in other words.

Work does not wait for it: an agent may build on a decision it proposed, and says in its report which work rests on which. If
you decide otherwise, reject the record and say on the review of that work what to do instead; the work is changed, and a new record
says what was chosen when that shapes the design.

## Changing one

An accepted record is not rewritten. A new record supersedes or amends it, and the old one's row says which. That keeps
the reason a choice was once right, which is what stops it being tried again without knowing.

`yajna validate` fails when a record has no row, a row has no record, or the two disagree about the status.

## Next

- [Experiments](experiments.md): a decision that rests on something nobody has checked rests on an experiment first.
- [Projects](projects.md#projects-with-code): where the design itself is kept.
