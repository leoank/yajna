# ADR-0048: Proposed decisions are accepted by a human, from the CLI or the app, and the app signs pages and opens reviews

Status: accepted
Date: 2026-12-14
Builds on: ADR-0042 (agents draft conclusions), ADR-0046 (the inbox)

## Context
Agents write decision records as they design. Some are the human's own choices, written
down. Others are the agent's proposals, marked `Status: proposed`. In manthan, three of
PRJ-0005's ADRs had been `proposed` since October, and nothing listed them. Pages
waiting for a signature (an agent's draft conclusion) could be signed only with `yajna
approve` in a terminal, and a review could be opened from the app only for a branch with a
comment on it. ank asked to approve ADRs and experiments, and to open reviews, from the
app (notes/tasks.md, 2026-12-14).

## Decision
1. **An ADR an agent records is `Status: proposed`**, with its README row `proposed` too,
   unless the human made the decision in the conversation. Only a human accepts one.
   `yajna adr list` lists the proposed records of `docs/decisions/` and of every code
   project's `<code>/docs/decisions/`. `yajna adr accept <path>…` rewrites the first
   `Status:` line to `accepted (<who>, <date>)` and the row's last cell to `accepted`.
   ADRs stay plain files, not pages: they have no ID or frontmatter, and their numbers
   repeat across projects, so each is named by its path.
2. **The inbox lists proposed decisions** after the pages no review covers, in
   `yajna review inbox` and in its `--json` (`decisions`).
3. **The app writes what the CLI writes**, as the person at the viewer and under the same
   token and origin checks as review writes:
   - `POST /api/approve {ids}` signs pages, as `yajna approve` does.
   - `POST /api/decisions/accept {paths}` accepts decisions; every path is checked before
     any is written.
   - `POST /api/reviews {target, title}` opens a review of anything `review open` takes,
     as well as the existing `{branch}`.

   In the app:
   - The inbox has *Approve* on each page and *Accept* on each decision.
   - A page with `review: pending` has *Approve* at its top.
   - *Reviews* has *New review*, which offers the active phases.

## Alternatives considered
- **Make ADRs pages**, with an ID and `review: pending` like any curated page. This would
  rewrite every repository's decisions and their links for a status that one line already
  carries.
- **Accept a decision by approving the review it came under.** A design decision is often
  made outside any review, and a phase review already signs a lot. Accepting a decision
  should stay a separate, explicit act.

## Consequences
- The server no longer prints what `review open` and `approve` say. Its stdout may be a
  closed pipe, and a write that printed there failed.
- The CLI's `yajna adr` and the app's buttons are the only writers of an ADR's status.
  An agent never accepts its own.
