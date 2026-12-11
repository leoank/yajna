# ADR-0046: Reviews that do not wait on the human: one per phase, a signature policy, an agent's pre-review and an inbox

Status: accepted
Date: 2026-12-11
Builds on: ADR-0030 (code review in the notebook), ADR-0034 (phases as pages), ADR-0042
(agents draft conclusions)

## Context
Since v0.6 an agent puts each piece of work under its own `REV` page, and the skill told it
to ask the human to finish that review before starting the next major piece. Every
experiment, protocol and material an agent touched carried `review: pending` until the
human signed it. The human became the bottleneck. On 2026-12-11 manthan had four open
reviews, the oldest 29 days old, and 26 pages waiting for a signature. Three of those
reviews were still `HEAD..HEAD`, opened before the work and never updated, so they showed
nothing to read. Agents waited, or worked on and left the queue to grow.

## Decision
1. **Reviews do not block.** An agent never waits for a review to be approved before the
   next piece of work. Approval decides what is signed and what may be merged, not what an
   agent may work on. A branch still merges only once its review is approved.
2. **One review per phase.** Work in a phase goes under the phase's review
   (`review open PHS-…`, `since..until`). `yajna phase start` and `phase done`, run by an
   agent, open it when there is none. When one is open they move its head, whoever runs
   them. An agent opens a review of its own only for work outside any phase
   (`HEAD..HEAD`, updated after each commit), or on a branch.
3. **A signature policy.** `[review] sign` in `yajna.toml` lists what of an agent's work
   waits for a human:
   - `conclusion`: an experiment an agent concluded, meaning `status: concluded` or an
     `outcome` set;
   - `experiment`: any experiment page an agent wrote;
   - `protocol`;
   - `material`.

   The default is `conclusion`, `protocol` and `material`. `validate` holds an agent's
   session to `review: pending` only on those. Logs, session pages, runs with a script and
   a commit, and code that passes the repo's checks are recorded and checked, not signed.
   Approving a phase's or a branch's review signs the pending pages its diff changed, as
   well as its target and `about`. A commit range's diff may hold other work, so a range
   review signs only what it names.
4. **An agent pre-reviews.** A second agent with a fresh context, under its own handle
   (`agent:claude-reviewer`), reads the review, raises threads and settles them:
   - It resolves a thread it started itself once the fix holds. An agent never resolves a
     thread a human or another agent started, and never approves, requests changes or
     merges.
   - `yajna review pre-review REV-… "<what it read and thinks>"` records the pass in the
     Summary: the threads it raised, how many it settled, and what is left for the human.
     It refuses the review's own author.

   The Claude Code plugin ships the reviewer as the `pre-reviewer` agent.
5. **An inbox.** `yajna review inbox` lists what waits for the human, ordered by what it
   unblocks:
   1. branches to merge;
   2. reviews whose approval signs pages the policy asks for;
   3. reviews only to read.

   Each review is shown with what it covers, its threads, its pre-review (marked when the
   head has moved since), and the command when it is ready. The inbox also lists pending
   pages that no open review covers, with the `yajna approve` line. `--json` gives the
   same for the web app. `yajna review approve REV-a REV-b …` approves several reviews at
   once, or none if one is not ready.

## Alternatives considered
- **Approval by default after N days.** A review nobody read would look the same as one
  somebody approved. If this is wanted later, it should be a distinct `unreviewed` state,
  never `approved`.
- **Agents approve low-risk work.** This crosses the rule that only a human signs. A
  pre-review gives most of the benefit, and the human still decides.
- **Sampling, reviewing one in N closely.** Left out because nothing yet says which work is
  risky enough to always read.

## Consequences
- Pages already carrying `review: pending` that the policy no longer asks for keep it. The
  inbox counts them, and `yajna approve` or a review clears them.
- A phase review opened at `phase start` has an empty diff until `phase done` (or `review
  update`) moves its head.
- An agent's review of a phase needs no `about`: its target says what it serves.
- `validate` accepts an agent's resolution of a thread it started, and still rejects an
  agent resolving anyone else's.
