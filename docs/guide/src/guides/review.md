# Reviews

A review is a set of changes and the comments on them, on a page of the notebook instead of in a chat that ends with
the session. An agent's work always goes under one. It does not hold up the agent's next piece of work: it waits for you.

## Where they come from

An agent opens them. Work in a [phase](phases.md) goes under the phase's review, which `yajna phase start` opens and `phase
claim` moves. Work outside a phase gets one of its own:

```sh
yajna review open HEAD..HEAD --project PRJ-0001 --title "Faster loader" --about EXP-20261022-cwr123
yajna review update REV-20261022-cx8d2p         # after new commits
```

You can open one of anything, now or long after:

```sh
yajna review open toy-model/speedup            # a branch against main (--base for another)
yajna review open 84ce40f..a1da1b4             # a commit range
yajna review open PRO-0012                     # a page, since its last approved review
yajna review open RUN-20261022-cwx0rf          # a run, against the run before it
yajna review open EXP-20261022-cwr123          # an experiment, from its start to its last run
yajna review open PHS-20261022-cx3m7k          # a phase: its commits, and no others
```

It shows the project's code and the page with its directory. A phase's shows the phase's commits only; a file other
work changed in between is shown once per commit. For a run, `show --diff` adds the two runs' scripts as they are now.
`--paths` limits a review, `--title` names it, and `--about` lists the pages the work serves, which are approved with it.

A branch's review is written on the branch, so it merges with the work.

## Threads

```sh
yajna review comment REV-20261027-k3m8vd --at code/x.py:120-126 "why a fixed 32?"
yajna review comment REV-20261027-k3m8vd --at notes/projects/PRJ-0005-…/README.md#Plan "…"
yajna review comment REV-20261027-k3m8vd "add a test for the empty case"
```

The review opens with its **overview**: what changed and why, what to look at first, what was checked and what is left. The
author writes it when the work can be read, and again when it has moved on:

```sh
yajna review overview REV-20261027-k3m8vd - < overview.md
```

`yajna review todo` reminds an agent of a review of its own without one, no agent can pre-review it before, and your inbox says so.

A comment opens a thread on lines, on a heading, or on the whole review, and quotes what
it points at in the review's head commit. The page then reads:

````markdown
### T1 (open) code/x.py:120-126 @ a1da1b4
```py
os.environ["OMP_NUM_THREADS"] = "32"
```
- 2026-10-27 14:02 ada: why a fixed 32?
- 2026-10-27 14:31 agent:claude-vpi addressed in 5e6f7a8: reads the job's cores
- 2026-10-27 15:10 ada resolved
````

| Command | Who | Does |
|---|---|---|
| `yajna review reply REV-… T1 "…"` | anyone | answers in the thread |
| `yajna review address REV-… T1 --commit <sha> "…"` | whoever fixed it | marks it addressed; for a branch review the commit must be on the branch (default `HEAD`) |
| `yajna review resolve REV-… T1 [T2 …] ["…"]` | a human, or the agent that started the thread | closes the threads named, all of them or none; refused for an agent on anyone else's thread |
| `yajna review reopen REV-… T1` | anyone | opens it again |

Lines are appended, never edited, like the log. The page can also be edited by hand in the
same format; `yajna validate` checks the threads, that each heading's state follows from its
replies, that no agent resolved a thread someone else started, and that the commits named
exist (outside shallow clones).

## Reading

`yajna review list [--open]` lists the reviews in this checkout and every other worktree
of the repository, with how many threads are open. `yajna review show REV-…` prints the
threads, `--diff` the changes under review (`git diff base head -- paths`).

## Approving and merging

```sh
yajna review request-changes REV-20261027-k3m8vd "explain the 32 first"
yajna review approve REV-20261027-k3m8vd "good"
yajna review merge REV-20261027-k3m8vd            # from main
```

Only a person approves, and only once every thread is resolved. `yajna review approve REV-a
REV-b … ["text"]` approves several, or none if one is not ready. Approving a review approves the
pages it covers that wait for it: its target when that is a page, run or experiment,
every page in `about`, and for a phase or a branch every page its diff changed. There
`review: pending` becomes

```yaml
review: approved
approval: {by: ada, on: 2026-10-27, in: REV-20261027-k3m8vd}
```

`yajna approve EXP-20261022-cwr123` approves a page without a review. `request-changes` can come from anyone with a reason. Each verdict is a dated line under
`## Summary`.

`merge` is for a branch review, run from the checkout of the branch it goes into. It
refuses while the review is not approved or a thread is unsettled (`--force` merges anyway
and writes why into the page), while the branch's worktree has uncommitted changes or the
review page is not committed there, when files changed on the branch after it was approved
(`yajna review update`, then approve what came since), and when the branch does not validate against the
branch it goes into. Then it merges with `--no-ff`, and the merge commit carries the page
with `status: merged`, `merge: <the tip merged>` and a line in the summary.

## What waits for you

`yajna review inbox` puts what waits in the order that unblocks most:

```console
$ yajna review inbox
To merge: branches waiting for your approval
  REV-20261211-a1b2c3  toy-model/speedup, 2d old
      branch toy-model/speedup 84ce40f..a1da1b4
      threads: 0 open, 1 addressed, 0 outdated, 3 resolved
      pre-reviewed by agent:claude-reviewer at a1da1b4: 4 threads raised, 3 settled, left for the human: T2

To approve: a yes approves the pages listed too
  REV-20261209-hzcvqd  PHS-20261103-k2m9qa Phase 1: data sources, 2d old
      phase PHS-20261103-k2m9qa c47b190..c57cd7c
      approves EXP-20261021-b2c00g
      threads: 0 open, 0 addressed, 0 outdated, 2 resolved
      pre-reviewed by agent:claude-reviewer at c57cd7c: 2 threads raised, 2 settled, nothing left for the human
      ready: yajna review approve REV-20261209-hzcvqd

To read when you like: nothing waits on these
  …
```

It ends with the pending pages no open review covers, then the [decisions](decisions.md) an agent proposed, each with the
command that settles it. Which pages wait for you is [`[review] sign`](../reference/config.md#review) in
`yajna.toml`.

## Pre-review

Before you read a review, another agent can pre-review it, with a fresh context, under its
own handle. It raises threads, the author fixes or answers them, and it resolves the ones
it started once the fix holds. Then it records the pass:

```sh
YAJNA_AUTHOR=agent:claude-reviewer yajna review pre-review REV-… "read the diff, ran the tests; the loader change is the one to look at"
```

The Summary gets a line with the threads it raised, how many it settled and what is left
for you; the inbox shows it, and says when the head has moved since. A pre-reviewer never
approves, requests changes, merges, or resolves a thread it did not start. In Claude Code
the plugin's `pre-reviewer` agent does this.

## In the app

*Reviews* in [the app](web-app.md) is the inbox, on a phone as well: *Approve* on each review that is ready, *Approve the N
ready* for all of them, *Approve* and *Accept* on pages and decisions, and *New review*.

A review has its summary and verdict, its threads, and its files, with what changed since the last round, each fix on
its own, and what is *Not in the review yet*. A file is a diff in one column with its threads under their lines. Tap a line,
then another, to comment on them; ⌘/Ctrl-Enter sends. It is read again every few seconds, so an answer appears while you
read.

Writing needs `yajna serve --review` and the address it prints, or a [node](node.md). What you write is signed as you and is
not committed for you. A write made after someone else changed the page is refused, with your text kept.

## What an agent owes

```sh
yajna review todo
```

lists the `open` and `outdated` threads on reviews of the branch you are on, and on the
other unfinished reviews of the checkout, oldest first, each with its last reply.
`yajna validate --against main` notes reviews of the branch that are not approved yet.

## What a review is about

`yajna review about REV-20261027-k3m8vd RUN-20261022-cwx0rf PRJ-0002` adds pages the work served, and `yajna review list
--target RUN-20261022-cwx0rf` finds the reviews of a page and those about it.

## Reviewing the past

Targets resolve from history, so work that was never reviewed can be:

```sh
yajna review open 1a2b3c4..9f8e7d6 --title "The loader rewrite" --about EXP-20261003-a7k2m1
yajna review open PRJ-0002 --phase "loader"       # an item of a Progress without phase pages
```

When the fixes it asks for are committed, move the range on rather than opening another
review: `yajna review update REV-… --to HEAD`. It refuses a commit that does not come after
the review's head.

## Reading only the fixes

Say a review covers a feature as `C1..C2`, you then build something else on main, and the
agent's fixes for the review land after that. `C1..<the fixes>` would show your other work
too, and git cannot leave out commits from the middle of a range. Two views read only what
is new:

```sh
yajna review show REV-20261027-k3m8vd --fixes     # each "addressed in" commit on its own
yajna review show REV-20261027-k3m8vd --round     # since the last review update
```

`--fixes` diffs every commit named in an `addressed in` reply against its parent, in the
review's paths, so the other work is in none of them. In the browser each fix is a group
under the files; select lines in it to comment on the fix itself (`review comment … --at
code/x.py:4 --commit <sha>` from the CLI).

Each `review update` keeps the head it moved from in `rounds:`, and `--round` (the *Since
round N* group in the browser) is that head to the new one. For a range that is everything
in between, so the round is only the fixes when they were made on a branch from the
review's head:

```sh
git worktree add ../fix-k3m8vd -b fix/k3m8vd <the review's head>
# the agent commits the fixes there and addresses the threads with them
yajna review update REV-20261027-k3m8vd --to fix/k3m8vd
git merge fix/k3m8vd                               # when approved
```

Agents do this when other work has landed after a range review's head.

## Keeping up

```sh
yajna review update REV-20261027-k3m8vd
```

After new commits, `update` moves the review's head to where its target is now (the
branch tip, or the target resolved again) and moves each open or addressed thread with
it: the file is followed through renames and the lines it pointed at are looked for in the
new version, exactly and then ignoring whitespace, nearest first. An open thread whose
lines are gone becomes `(outdated)` and keeps its old anchor; it can still be answered and
resolved. An addressed thread whose lines are gone stays addressed: the fix changed them,
and you still check it and resolve or reopen.

## Next

- [Phases](phases.md): what most reviews are of.
- [Authors, agents and approval](../concepts/authors.md): what waits for you, and what does not.
- [Working in parallel](parallel.md): branches, and merging them.
