# ADR-0067: A person chooses between the checkouts of a notebook, and a guess is not written to

Status: proposed
Date: 2026-12-25
Source: the report of agent:claude (neusis), 2026-12-25, on `manthan` on five machines
Amends: ADR-0032 (the first recorded of two checkouts is used)

## Context
What is written from elsewhere (`yajna log` outside a notebook) goes to the one checkout recorded for a namespace: the first that yajna ran in. With
two clones the order of use decided for good, and only an edit of the config changed it, which on ank's machines is a
read-only file. A clone of one branch that is not `main` had that branch taken for the notebook's own, so a line meant for
the lab was committed to a project's branch. One whose default branch was checked out nowhere looked right in the list and
failed at every write. When the recorded one was moved away, the good one beside it was forgotten too.

## Decision
1. **`yajna repos use <path>` chooses**, in the state file. What is chosen is written to as it is, whatever branch it is on: the choice
   says so. An entry of the config still wins, and is a choice too: it is written to where it is when its default branch is checked out nowhere.
2. **Without a choice, one that can be written to comes before one that cannot**, and then the first recorded. That is asked at each write from elsewhere, since a branch may be
   changed after it was recorded.
3. **The default branch is not guessed where there is a doubt.** It is what `origin/HEAD` says, `main`, `master`, or the only branch of a
   repository without a remote. Else a write from elsewhere is refused, with the two ways to settle it.
4. **`yajna repos` says what it knows**: the checkouts that are not used, and why one cannot be written to. `prune` drops what is gone, and a
   checkout that is left takes the place of one that is.

## Alternatives considered
- **The checkout seen last.** A scratch clone takes the name over (ADR-0032).
- **A namespace for each clone.** They are one notebook, and links name it by one name.
- **Writing to the guessed branch with a warning.** An agent does not read it, and the line is on a branch nobody merges.

## Consequences
- On a machine with a single clone of a side branch, `yajna log` from elsewhere now fails until its owner chooses, where it wrote to that
  branch before.
