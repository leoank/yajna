# Tasks

Loose todos not tied to a page. Anything tied to an experiment, run or material belongs on
that page instead.

- [ ] review update twice on the review of a finished phase moves its base to its head, an empty diff (found by the pre-review of [[REV-20261222-ke81x6]], also in 0.65.0) p:2
- [ ] claiming a commit older than the head a phase's review was approved at opens a new review with no changes in it, so nobody is shown that commit (found by the pre-review of [[REV-20261222-ke81x6]], not from its phase) p:2
- [ ] The app through a hub shows a read-only client the controls to write: /api/info says write: true, and the write answers 403
- [ ] check what the teacher of [[EXP-20261222-q5wbnn]] reported: yajna phase claim of an older commit after the phase review was approved opens an empty review and shows the commit in the approved one (resolve_phase_page in tools/yajna/src/review/resolve.rs); docs/rules/phases.md says late is fine p:2
- [x] Two pages made in the same tenth of a second can get the same date ID, and with one title the second overwrites the first: found by a lesson's teacher in [[RUN-20261223-21xy9x]], not looked at done:2026-12-25

