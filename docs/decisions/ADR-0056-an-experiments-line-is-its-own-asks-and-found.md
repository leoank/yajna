# ADR-0056: An experiment's line is its own `asks:` and `found:`; lists of experiments and runs are derived

Status: accepted (ank, 2026-12-22)
Date: 2026-12-17
Amends: the listing convention of `docs/conventions.md` (a project page lists its
experiments, an experiment page its runs, each with one line)
Builds on: ADR-0052 (the index by content), ADR-0053 (lists as queries)
Decided by ank in: `docs/reports/2026-12-16-scaling-handoff.md`, D8 (experiments); on
2026-12-17: two fields, `asks` and `found`, and runs follow

## Context
A project page carries one hand-kept line per experiment (`- [[EXP-…]] what it asks; what
came of it`) and an experiment page one per run. `yajna new` appends to that page, agents
rewrite the line when the outcome is known, and `validate` rejects a bare link. At 20 k
experiments the project page is one 20 k-line file that grows without bound, that every
`yajna new experiment` writes, and that parallel agents conflict on (report 5.5). The line is
a fact about the experiment, kept on another page.

## Decision
1. **An experiment and a run say their own line**, in two frontmatter fields:
   - `asks:` what it asks (a run: what was tried). `yajna new experiment` writes the
     question it was given; a run starts without one.
   - `found:` what came of it (a run: what it showed). Written when the experiment is
     concluded; `yajna result` writes a run's metrics there.
   Both are optional strings in the schemas.
2. **Lists are derived from the index**: the site's experiments and runs tables, the app's
   lists and search show `asks; found` (either alone when the other is missing). A page not
   yet migrated still shows the line its parent gives it.
3. **`yajna new` no longer appends** an experiment to its project page or a run to its
   experiment page. Phases stay listed by hand under the project's *Progress*: they are few
   and curated.
4. **The conventions move with the line**: "is not listed on its project's (experiment's)
   page" is dropped; a concluded experiment without `found:` (and without a line on its
   project page, before migration) is a problem: the outcome is still asked of the agent.
   `validate` no longer rejects a bare `[[EXP-…]]` or `[[RUN-…]]` in a list; a bare
   `[[PHS-…]]` in *Progress* still is.
5. **`yajna migrate-lines`** moves the existing lines into the fields as an ordinary git
   change: the text before the first `; ` becomes `asks:`, the rest `found:`; the moved
   lines leave the parent's section, which says where the list now comes from. Lines for
   pages of another project, and pages that already have the fields, stay as they are.
   `--dry-run` lists what would change.

## Consequences
- A project page and an experiment page no longer grow with their children, and two agents
  making experiments in one project no longer write the same file.
- The skill (both copies), `docs/conventions.md`, the templates, `yajna new`, `yajna result`,
  the validator, the conventions, the site and the app change together.
- A notebook keeps working unmigrated: lines on parent pages are still read until it runs
  `yajna migrate-lines`.

## Alternatives considered
- **One field (`summary` or `in_short`) for the whole line.** Simpler, but an agent rewrites
  a line that mixes the question and the outcome; two fields keep the question as written.
- **Experiments only.** Runs have the same shape and an autoresearch experiment can have
  thousands; ank chose both.
