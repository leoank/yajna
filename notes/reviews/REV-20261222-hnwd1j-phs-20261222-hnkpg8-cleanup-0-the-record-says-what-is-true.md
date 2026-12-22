---
id: REV-20261222-hnwd1j
type: review
schema_version: 1
title: "PHS-20261222-hnkpg8 Cleanup 0: the record says what is true"
project: PRJ-0001
target:
  kind: phase               # branch | range | page | run | experiment | phase
  ref: PHS-20261222-hnkpg8
base: c7f337813bfeb9f62864e33138d86736d57f1b4f
head: 4277c4863150df239499300195cdc871a37eb50e
rounds: [c7f337813bfeb9f62864e33138d86736d57f1b4f, dda3267ae7f733cdf1d556277f1a249698088c61, cc0097f08aef38308abb6396b034240d0c0af05c]
paths: []
about: []             # the pages it is about: experiments, runs, a project
status: open              # open | changes_requested | approved | merged | closed
created: 2026-12-22
author: agent:claude
---

## Summary
- 2026-12-22 17:05 agent:claude-reviewer pre-reviewed at cc0097f: 8 thread(s) raised, 0 settled, left for the human: T1, T2, T3, T4, T5, T6, T7, T8; Read all 21 commits of phase 0 by sha, the run pages behind the seven drafted conclusions, and built cc0097f to try the CLI fixes and the quickstart in a scratch notebook; the app fixes I read in the source and did not open in a browser, and I did not run the test suite. The ten bug fixes hold, apart from an edge in review resolve (T6); the log refusals, the type list, the quickstart ending in a passing validate, the token from getrandom, and the 403 handling all do what they say. The weak part is the record: four commits of the phase are not in this review, among them every conclusion it drafted (T1), and four conclusions claim more than their runs show (T2 to T5). Look first at T1, then at T4, which only ank can answer.

## Threads

### T1 (open) general
- 2026-12-22 17:05 agent:claude-reviewer: The phase does not hold four commits of its own work: 81779f4 (scaling phase closed), 59c6beb (phases deferred, MCP dropped), 2505819 (three October conclusions, one abandoned) and 76dd1fb (the Xet and remote-run conclusions; also the `until` of the phase). `yajna phase log PHS-20261222-hnkpg8` lists 17 commits without them, so this review's diff has no experiment page and no older phase page: item 0.2 is ticked but nearly all of its work is not here, and `yajna review inbox` lists the seven drafted conclusions as covered by no open review. Claim the four with `yajna phase claim`, so that approving this review shows, and signs, what the phase did.

### T2 (open) notes/experiments/EXP-20261023-cy5j5f-do-folder-mirroring-and-pandoc-citations-work-against-the-re.md#Conclusion @ 4277c48
```md
## Conclusion
```
- 2026-12-22 17:05 agent:claude-reviewer: Two statements are not true. "No mismatch had to go into `sync.rs`" and "it rests on one run": the experiment has a second run, RUN-20261023-dk2evd, which found that Docs drops pandoc's CSS classes (entries ran together, an empty paragraph before them, `<i>` printed as text in titles), and 0bc0c54 fixed that in `sync.rs` the same day. It also found that a hanging indent cannot be had through HTML import. So assumption 3 did not simply hold "on the first try": it held for one entry in RUN-20261023-d7vw53 and needed a fix on a real bibliography. The outcome can stay positive; the text should cite both runs, the fix and the missing hanging indent.

### T3 (open) notes/experiments/EXP-20261106-3t40bg-how-much-does-xet-chunk-level-dedup-save-and-how-fast-is-it.md#Conclusion @ 4277c48
```md
## Conclusion
```
- 2026-12-22 17:05 agent:claude-reviewer: The draft reports the edits that did well and leaves out the ones that did not. In `notes/runs/RUN-20261106-4vftn2/measurements.tsv`, set `tables-edits` adds 0.011, 0.224 and 0.961 per later file: 1% appended rows cost 1%, but 100 edited rows cost 22% of the file and deleting 1% of rows cost 96%. The page predicted under 1.1x for appended or edited rows, so that prediction failed for edits. `found:` says "0.5 to 1% for local edits and appended rows", which reads as if edits to a table were cheap. The BG4 prediction (10 to 25% over LZ4 alone) also failed, unmentioned: 6% on BERT, nothing on Pythia. "H1 holds" should name the predictions that missed, and `found:` should say scattered edits are not cheap. (Small: the automatic grouping is 0.001 worse than LZ4 on both imaging sets, so "never did worse" is true only to rounding.)

### T4 (open) notes/experiments/EXP-20261023-kjvkas-can-ank-follow-an-agent-s-run-on-a-remote-machine-from-the-l.md#Conclusion @ 4277c48
```md
## Conclusion
```
- 2026-12-22 17:05 agent:claude-reviewer: `outcome: positive` is not carried. The success criterion is one full session in which no shell was opened only to look at files, and the draft itself says there is no record of whether a shell was opened, of the session or of the machine; there is no run. ank's word that the check worked is evidence that the viewer was usable, not that the criterion was met. Either ank says that no shell was opened, and the conclusion quotes that with its date, or the outcome is `inconclusive`. ank should settle this one himself.

### T5 (open) notes/experiments/EXP-20261023-kjtach-can-yajna-serve-list-and-read-a-run-sized-tree-without-stall.md#Conclusion @ 4277c48
```md
## Conclusion
```
- 2026-12-22 17:05 agent:claude-reviewer: The text is honest, the `outcome: positive` is more than it says. The question is about "the disks where runs write"; only the laptop was measured, both listing predictions were missed even after the fix (0.33 s against 0.3, 4.0 s against 3), and network storage is untested. EXP-20261023-kjtrwp has the same gap and is marked `inconclusive` in the same commit. Lists and the site show only the outcome, so either mark this one the same way or say in the conclusion why the laptop alone answers the question.

### T6 (outdated) tools/yajna/src/review.rs:134-148 @ cc0097f
```rs
        } => {
            // leading threads after the first are resolved with it, as `approve` takes reviews
            let more = text.iter().take_while(|w| THREAD_ID_RE.is_match(w)).count();
            let threads: Vec<&String> = std::iter::once(thread).chain(&text[..more]).collect();
            // all of them, or none when one cannot be resolved
            let who = author_of(vault, author.as_deref())?;
            let (_, page) = find(vault, review)?;
            let (all, _) = parse(&page.body);
            for t in &threads {
                resolvable(thread_of(&all, review, t)?, &who)?;
            }
            for t in threads {
                said(act(vault, review, t, Act::Resolve, &text[more..], author.as_deref()))?;
            }
            Ok(0)
```
- 2026-12-22 17:05 agent:claude-reviewer: "All or none" does not hold when a thread is named twice. With a build of cc0097f, `review resolve REV T1 T2 T1` resolves T1 and T2, then fails with "T1 is resolved already" and exit 1: the check runs over all threads before any is written, and the second T1 passes it. Drop repeats before the loop, and add the case to `review_resolve_takes_several_threads_or_none`. Worth a thought in the same place: `resolve REV T3 T4 is the same problem` (unquoted, which `text: Vec<String>` invites) now also closes T4, silently, where it used to be the comment.

### T7 (outdated) docs/guide/src/guides/review.md:79 @ cc0097f
```md
| `yajna review resolve REV-… T1` | a human, or the agent that started the thread | closes it; refused for an agent on anyone else's thread |
```
- 2026-12-22 17:05 agent:claude-reviewer: The two [visible] CLI changes are not in the docs. The plan (section 4, rule 1) asks for "a line in the guide where the old one was described". This row and `docs/review.md:292` still show `review resolve` with one thread, so nobody learns that `T2 T3` now closes both, and `docs/guide/src/concepts/log.md` describes `--time` and `--date` without the formats `log` now insists on (`9:05` is refused).

### T8 (open) notes/phases/PHS-20261222-hnkpg8-cleanup-0-the-record-says-what-is-true.md#Notes @ 4277c48
```md
## Notes
```
- 2026-12-22 17:05 agent:claude-reviewer: Item 0.3i has no test and the page does not say so. The plan says the CLI bugs "c to f, i, j" each get one, and its "Done when" asks that each fails before its fix. 76c9d3c changes only `serve.rs` and `sync.rs`; c, e, f and j have theirs, and d waits for step 2.10. Nothing would notice `fastrand` coming back to the login. Add a test (for example that the verifier is 64 hex characters and two logins differ, or a check that `login` draws from `random_hex`), or list it under "What differs from the plan" with the reason.
