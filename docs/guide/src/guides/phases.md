# Phases

A phase is a piece of a project's plan: a goal, a checklist, and the exact commits that did it. It answers *how far are
we* and *what did that take* from the same page, whatever else was committed in between.

```console
$ yajna new phase "Phase 1: a growth curve" --project PRJ-0001
note: listed under PRJ-0001's Progress
notes/projects/PRJ-0001-yeast-heat-shock/phases/PHS-20261022-cx3m7k-phase-1-a-growth-curve.md
```

The page has a *Goal*, a *Progress* checklist and *Notes*; its line is on the project page's *Progress*. `yajna tasks`
lists its open items with the rest.

## From start to done

An agent runs these; so can you.

```console
$ yajna phase start PHS-20261022-cx3m7k
note: PHS-20261022-cx3m7k active since 01f43ff
note: phase PHS-20261022-cx3m7k: 01f43ff..01f43ff, no changes in its paths
notes/projects/PRJ-0001-yeast-heat-shock/reviews/REV-20261022-cx8d2p-phs-20261022-cx3m7k-phase-1-a-growth-curve.md
```

The phase is `active`, and, when an agent starts it, the [review](review.md) all its work goes under is opened.

After a commit of its work:

```console
$ yajna phase claim PHS-20261022-cx3m7k
f8ac000 feat(fit): the steepest window, so a lag at the start does not count
note: PHS-20261022-cx3m7k: 1 commit claimed
next: commit the page, with the notes on them
REV-20261022-cx8d2p: head 01f43ff -> f8ac000
```

Then tick the item on the page and commit it. The page's own commits are the phase's without a claim:

```console
$ yajna phase log PHS-20261022-cx3m7k
d72a09f 2026-10-22 docs(notes): the fit ticked on phase 1  (page)
f8ac000 2026-10-22 feat(fit): the steepest window, so a lag at the start does not count  (claimed)
```

When every item is ticked:

```console
$ yajna phase done PHS-20261022-cx3m7k
PHS-20261022-cx3m7k done at d72a09f
note: ticked on notes/projects/PRJ-0001-yeast-heat-shock/README.md
REV-20261022-cx8d2p: head f8ac000 -> d72a09f
```

## Why a set of commits

You move between phases, and agents work on two at once. A phase read as everything from its first commit to its last
would be mostly other work. A phase read as *its own* commits is what its review shows, and approving the review
approves only what they changed.

A commit that serves two phases is claimed on both. `phase claim` takes several commits, and late is fine. `--at <commit>`
on `start` or `done` records one that began or ended earlier.

## What only you can tick

An item such as *Verified: a week of real use* is yours: an agent leaves it, says so in its report, and you close the
phase with `yajna phase done` once it holds.

## From a flat checklist

A project whose *Progress* is one long checklist becomes phases with

```sh
yajna phase migrate PRJ-0005 --dry-run   # the phases it would make
yajna phase migrate PRJ-0005
```

Items with the same label before `:` (`Phase 1e:`, `Phase 1e verified:`) become one phase, named by it; nested items
become its checklist. The pages are a draft: read them, and write each goal. Such a page names no commits, so it is
read from its `since` to its `until` until the first `claim`.

## Next

- [Reviews](review.md): reading what a phase did.
- [Projects](projects.md): the page the phases are listed on.
