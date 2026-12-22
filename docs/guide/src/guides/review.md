# Reviews

A review keeps the comments on a set of changes in the notebook, as a `REV` page, instead
of in a chat that ends with the session (ADR-0030). It can be of a branch, a commit range,
a page, a run, an experiment or a phase of a project.

```sh
yajna review open toy-model/speedup            # a branch against main (--base for another)
yajna review open 84ce40f..a1da1b4             # a commit range
yajna review open PRO-0012                     # a page, since its last approved review
yajna review open RUN-20261023-nvfv0n          # a run, against the run before it
yajna review open EXP-20261021-0k3m9x          # an experiment, from its start to its last run
yajna review open PHS-20261103-k2m9qa         # a phase, from its since to its until
yajna review open PRJ-0005 --phase "E1c"       # a phase of a project not yet migrated
```

| Target | From | To |
|---|---|---|
| run | the previous run's `commit` | the run's `commit` |
| experiment | before its page was created | its last run's `commit`; now, while it is planned or active |
| phase | its commits (`yajna phase log`), each file between its own; a page without `commits:`: its `since` | its `until`; now, while it runs |
| phase, not migrated | the item's `(since <sha>)`, else when the item before it was ticked | when it was ticked; now, while it is open |

An agent working in a phase does not open reviews of its own: `phase start` opens the
phase's review when an agent runs it, and `phase claim` and `phase done` move it to the
phase's newest commit (opening it if there is none). Outside a phase an agent opens one
review per piece of work.

A phase's review reads the phase's commits only (ADR-0047), so work on other phases
committed in between stays out of it. A file nobody else changed in between is one diff;
a file another phase also changed is shown once per commit of this phase, marked with the
commit. `yajna review show REV-… --files` lists them with the two commits each is read
between.

A run, experiment or phase review covers the project's code (its `code` field) and the
page with its directory; when the base or head is a guess the page's `## Summary` says
how it was found. For a run, `show --diff` adds the two runs' directories as they are now,
since a run's script is usually committed after the code it ran.

```sh
yajna phase start PHS-20261103-k2m9qa          # status: active, since: <HEAD>
yajna phase claim PHS-20261103-k2m9qa 3f2a1c9  # a commit that did not change the page is the phase's work
yajna phase done PHS-20261103-k2m9qa           # status: done, until: <HEAD>, ticked on Progress
yajna phase start PRJ-0005 "E1c"               # not migrated: appends (since <HEAD>) to the item
```

Phases are pages since ADR-0034; the projects guide has `phase migrate`.

`open` resolves the target to a base and a head commit, writes the page and prints its
path. A branch review is written on the branch, in the worktree that has it checked out, so
it merges with the work; a review of anything in a project goes under the project's
`reviews/`. `--paths` limits the diff, `--title` names it.

## Threads

```sh
yajna review comment REV-20261027-k3m8vd --at code/x.py:120-126 "why a fixed 32?"
yajna review comment REV-20261027-k3m8vd --at notes/projects/PRJ-0005-…/README.md#Plan "…"
yajna review comment REV-20261027-k3m8vd "add a test for the empty case"
```

A comment opens a thread on lines, on a heading, or on the whole review, and quotes what
it points at in the review's head commit. The page then reads:

````markdown
### T1 (open) code/x.py:120-126 @ a1da1b4
```py
os.environ["OMP_NUM_THREADS"] = "32"
```
- 2026-10-27 14:02 ank: why a fixed 32?
- 2026-10-27 14:31 agent:claude-vpi addressed in 5e6f7a8: reads the job's cores
- 2026-10-27 15:10 ank resolved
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

Only a human approves, and only once every thread is resolved. `yajna review approve REV-a
REV-b … ["text"]` approves several, or none if one is not ready. Approving signs the pages
the review covers that wait for review (its target when that is a page, run or experiment,
every page in `about`, and for a phase or a branch every page its diff changed):
`review: pending` becomes

```yaml
review: approved
approval: {by: ank, on: 2026-10-27, in: REV-20261027-k3m8vd}
```

A page is signed off without a review with `yajna approve EXP-20261021-0k3m9x`, which
leaves no `in`.
`request-changes` can come from anyone with a reason. Each verdict is a dated line under
`## Summary`.

`merge` is for a branch review, run from the checkout of the branch it goes into. It
refuses while the review is not approved or a thread is unsettled (`--force` merges anyway
and writes why into the page), while the branch's worktree has uncommitted changes or the
review page is not committed there, and when the branch does not validate against the
branch it goes into. Then it merges with `--no-ff`, and the merge commit carries the page
with `status: merged`, `merge: <the tip merged>` and a line in the summary.

## What waits for you

Reviews do not hold up an agent's next piece of work (ADR-0046); they wait for you instead,
and `yajna review inbox` puts them in the order that unblocks most:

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

What waits for your signature is set in `yajna.toml`:

```toml
[review]
sign = ["conclusion", "protocol", "material"]   # the default; add "experiment" for every experiment page
```

`conclusion` is an experiment an agent concluded (`status: concluded` or an `outcome`).
Everything else an agent does is recorded and checked, not signed. The inbox ends with
the pending pages no open review covers and the `yajna approve` line for them, then the
decisions an agent proposed (`Status: proposed` in a `docs/decisions/`) with the `yajna adr
accept` line; `--json` gives the same for a script or the app.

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

## In the browser

```sh
yajna serve --review --open
# reviews, writable: http://127.0.0.1:8765/?token=…
```

`--open` opens that writable URL in the browser.

*Reviews* in the app's sidebar lists them, unfinished first (ADR-0041), under *Waiting for
you*: the inbox, grouped and ordered as `yajna review inbox` orders it, with an *Approve*
button on each review that is ready and *Approve the N ready* for every one ready to approve
or merge (from `GET /api/inbox`). Pages no review covers have their own *Approve*, and
proposed decisions an *Accept*; a page waiting for your signature also has *Approve* at its
top. *New review* opens one from the app: pick an active phase, or type any target
`yajna review open` takes. A review has three
tabs: *Overview*, with the summary, the verdict buttons, the open threads and a comment on
the whole review; *Threads*, every thread with its replies; and *Files*, the changed files,
then what changed since the last round, each fix on its own, and what is *Not in the
review yet* (later commits and uncommitted work). A file opens as a one-column diff with
its threads under their lines, the same on a phone; *Whole file* shows every line. Tap a
line, then another, to comment on them; on work not in the review yet the comment is
anchored `@ work`, and `yajna review update` moves it to the commit that takes the lines.
Reply, resolve and reopen from the thread; ⌘/Ctrl-Enter sends. The review is read again
every few seconds, so an agent's reply appears while you read.

Writing needs the printed URL, or the socket (ADR-0036): the URL carries a token the page
keeps in memory, so a reload, or `yajna serve` without `--review`, is read-only. A write made after someone else changed
the page is refused and the tab reloads with your text kept. Nothing is committed for you.
What you write is signed with the notebook's author from `yajna.toml`, even when the
server was started in an agent's worktree or shell, where `yajna` writes as the agent.

## What an agent owes

```sh
yajna review todo
```

lists the `open` and `outdated` threads on reviews of the branch you are on, and on the
other unfinished reviews of the checkout, oldest first, each with its last reply.
`yajna validate --against main` notes reviews of the branch that are not approved yet.

## What a review is about

A review has one target, and so one diff. The pages the work in it served go in `about`, which
an agent has to give for a branch or a range:

```sh
yajna review open HEAD..HEAD --title "Faster loader" --about EXP-20261021-0k3m9x
yajna review about REV-20261027-k3m8vd RUN-20261022-p4q8z1 PRJ-0002
yajna review list --target RUN-20261022-p4q8z1    # reviews of it, and about it
```

## Reviewing the past

Targets resolve from history, so work that was never reviewed can be:

```sh
yajna review open 1a2b3c4..9f8e7d6 --title "The loader rewrite" --about EXP-20261003-a7k2m1
yajna review open PRJ-0002 --phase "loader"       # a ticked Progress item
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

The skill asks agents to do this when other work has landed after a range review's head.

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
