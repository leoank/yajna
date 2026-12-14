# ADR-0047: A phase is its commits, and its review reads them

Status: accepted
Date: 2026-12-14
Builds on: ADR-0034 (phases as pages), ADR-0046 (one review per phase)
Rests on: EXP-20261214-cqe8pw (RUN-20261214-cr6kdg)

## Context
A phase's work was the range between two commits: `since`, written by `phase start`, and
`until`, written by `phase done`. Its review read `since..until` (ADR-0034, ADR-0046).
ank switches between phases often. A phase also stays open until ank has verified it,
often weeks after its last commit. Everything committed in between falls inside the range:
other phases' work, CI and fixes made along the way.

EXP-20261214-cqe8pw measured this on yajna's own history from 2026-11-17 to 2026-12-12,
against 76 commits labelled by hand:
- **Ranges were mostly wrong.** Precision was 0.11 to 0.37: 16 to 47 other commits fell in
  each range. Each range also missed the commit that closed its phase.
- **The commits that changed the phase's page were always its own work** (precision 1.0),
  but they were only 0.45 of it. Code and its notes are committed separately here, and only
  the notes commit changes the page.
- **Guessing more was not good enough.** Also taking the commits just before a notes commit
  reached 0.77 recall, but precision fell to between 0.27 and 0.8.
- **One commit in four belonged to no phase.**
- **One diff per file is readable for most files.** For 93 % of the files a phase changed,
  no other commit touched the file between the phase's first and last.

## Decision
1. **A phase's work is a set of commits.** A phase page with `commits:` in its frontmatter
   has two kinds of work:
   - every commit that changes the page;
   - every commit listed in `commits:`.

   `yajna phase claim PHS-… [<sha>…]` adds commits to `commits:`, HEAD when none is given.
   It skips a commit that already changes the page, and one already listed. This fits the
   two-commit habit: the notes commit that records the work claims the code commits before
   it, and is in the set itself because it changes the page. A commit can serve two phases.
   `yajna phase log PHS-…` lists the set, newest first, and says why each commit is in it.
2. **`since` and `until` are dates, not bounds,** for a page with `commits:`. `phase start`
   and `phase done` still write them, and still open the phase's review or move it.
3. **The review reads exactly the set.** A review of such a phase reads the phase's commits
   that no approved review of the phase covers yet, as follows:
   - **Ends.** `base` is the parent of the oldest of these commits and `head` the newest.
     `review update` moves both. `phase start`, `phase done` and `phase claim` move them too.
   - **One diff or several.** A file no other commit changed between the phase's first and
     last commit to it is one diff. Any other file is shown once per phase commit that
     changed it, each between that commit and its parent.
   - **Rounds.** A round is the set's commits after the previous head.
   - **Threads.** A thread is anchored at the commit it was written on, as before.
   - **Signing.** Approving the review signs only the pending pages the set's commits
     change, not pages other work in the range changed.
   - **Not in the review yet.** This lists only what is not committed yet: commits after
     the head belong to other work.
   - **Views.** `review show --diff`, `--round` and `--files`, the web app and Neovim all
     read the same per-file list.
4. **Old pages keep their range.** A page without `commits:` is still its `since..until`.
   Every new page gets `commits: []` from the template. `phase migrate` leaves the field
   out, because a migrated phase's past work never changed its page. The first `phase
   claim` on an old page adds the field and makes it a set of commits.
5. **Checks and graduation.** `validate` fails a claimed commit that is not in the
   repository. `graduate` remaps a phase's `commits`, `since` and `until` the way it
   remaps a run's commit.

## Alternatives considered
- **Several spans per phase** (a start and a stop each time work switches). This still
  takes in another phase's commits whenever the two are interleaved, which is how ank
  works.
- **Phases by path** (a phase declares the files it owns). Phases that change the same
  code (the web app, the actions and phase 3 here) could not be told apart.
- **A current phase and a commit hook** (`phase switch` writes `.yajna/phase`, and a
  `post-commit` hook records each commit to it). A commit cannot hold its own hash, so the
  hook would need git notes, which are easy to lose and not pushed by default, or a
  further commit. A forgotten switch would also misattribute work without anyone noticing.
  This may come back later, but only as a reminder of which page to claim on.
- **Guessing the code commits before a notes commit.** The experiment measured this at
  precision 0.27 to 0.8, too low to sign pages on.
- **Commit trailers** (`Phase: PHS-…`). ank's commits carry no trailers.

## Consequences
- **Agents claim their commits.** After a commit of a phase's work that does not change
  its page, an agent runs `yajna phase claim PHS-…` and commits the page with its notes.
  The skill says so.
- **Shared commits show in both reviews.** A commit that changes several phase pages (two
  phases started in one commit) is in each phase's set, and its diff appears in each
  review.
- **Late claims miss a round.** A commit claimed late that is older than the last round's
  head is in the review's full diff, but not in *since round N*.
- **Work outside any phase is unchanged.** It is a quarter of the commits here, and it
  still goes under a range review or a branch's (ADR-0046). The same mechanism could
  later give such a review a `commits:` list of its own.

## Amendment, 2026-12-14
A page converted by its first `phase claim` would have taken in every commit that ever
changed it: its creation, a migration, weeks of planning. Once a phase has a `since`, only
the commits after it that change the page are its work; claimed commits count whenever
they were made.
