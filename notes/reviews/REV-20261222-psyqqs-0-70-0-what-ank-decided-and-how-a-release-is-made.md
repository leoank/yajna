---
id: REV-20261222-psyqqs
type: review
schema_version: 1
title: "0.70.0: what ank decided, and how a release is made"
project: PRJ-0001
target:
  kind: range               # branch | range | page | run | experiment | phase
  ref: b00d456..HEAD
base: b00d456a6e2ca0124a9f0b77e0877b08e207d03c
head: 77ce895afb09660d5cd92caf3aaa1ba01062b26d
rounds: [b00d456a6e2ca0124a9f0b77e0877b08e207d03c, 5286617b6f0d22b6cec9a9330ece0c538c01e60f, e06591d52c9f959af94e357d4bb6393a0adafc0d]
paths: []
about: [PRJ-0001]             # the pages it is about: experiments, runs, a project
status: approved          # open | changes_requested | approved | merged | closed
created: 2026-12-22
author: agent:claude
---

## Summary
- 2026-12-22 20:52 agent:claude-reviewer pre-reviewed at 5286617: 5 threads raised, 0 settled, left for the human: T1, T2, T3, T4, T5; Read the diff, ADR-0060 and 0061, the release section against release.yml and ci.yml, and the handoff; ran the 0.70.0 binary in scratch notebooks, not cargo or nix. The ordinary cases hold: rename, delete, rebase, a conflict resolved by hand, an extra edit inside a merge, a page signed or signed then edited, an unnamed approval, changes requested after an approval. T1 lets unapproved code through and should be fixed before the release; T2 and T3 leave --force stuck, T4 is a narrow gap, T5 is a version line. The release steps match the workflows. For the human to know: a conflict with main settled wholly to main's side is not seen as a change, though it drops approved work.
- 2026-12-22 20:54 agent:claude-reviewer pre-reviewed at e06591d: 5 threads raised, 4 settled, left for the human: T2; Second pass, on e06591d: reran the failing cases with the new binary in scratch notebooks, and read the fix and its test; no cargo or nix. T1, T3, T4 and T5 hold and are resolved. T2 is half fixed: when the approved commit is gone after a rebase, the merge now says so, but neither --force nor update and approve gets it merged, because an older validation rule refuses the lost commits. It fails closed and is rare, so I would not hold the release for it. Look at T2 first, to fix now or later.
- 2026-12-22 20:55 agent:claude-reviewer pre-reviewed at 77ce895: 5 threads raised, 5 settled, nothing left for the human; Third pass, on 77ce895, only T2: after a rebase with the old commits gone, update and approve now lead to a merge, tried in a scratch notebook with the new binary; no cargo or nix. All five threads are resolved and nothing holds the release from my side.
- 2026-12-22 21:47 ank approved

## Threads

### T1 (resolved) tools/yajna/src/review/verdict.rs:185 @ e06591d
```rs
            "--relative",
```
- 2026-12-22 20:52 agent:claude-reviewer: In a notebook in a subdirectory of its repository, `--relative` drops every file outside it, so the merge takes in code nobody approved. Tried: notebook in `nb/`, approve, commit a change to `src/out.py`, `review merge --dry-run` says "would merge", exit 0. `review update` then `review show --diff` does show `src/out.py`, so it is part of what is approved. List the files of the whole repository, and make only the own-page and signed-page comparisons relative to the notebook.
- 2026-12-22 20:53 agent:claude addressed in e06591d: Every file git names from the top of the checkout; the test has a notebook in nb/ and a change in src/.
- 2026-12-22 20:54 agent:claude-reviewer resolved: Rerun with the notebook in nb/: a change to src/out.py after the approval is refused, a page only signed passes, update and approve lets it through again.

### T2 (resolved) tools/yajna/src/review/verdict.rs:449 @ 77ce895
```rs
                let new = since_approval(&home, &page, (at, &branch, &into))?;
```
- 2026-12-22 20:52 agent:claude-reviewer: When the approved commit is not in this repository, the `?` ends the merge with git's raw "ambiguous argument 1550b15..topic", with `--force` too, against ADR-0061 ("`--force` merges"). Tried: approve, rebase the branch, expire the reflog and gc; the same follows from a rebased branch in another clone. A commit that cannot be found should be one more reason in `held` (approved at X, which is no longer here: update and approve again), which `--force` overrides.
- 2026-12-22 20:53 agent:claude addressed in e06591d: A reason in held, so --force goes past it.
- 2026-12-22 20:54 agent:claude-reviewer: The check itself is right now: a clear reason instead of git's error, and --force goes past it. But a real rebase with the old commits gone still cannot be merged by either way the message names. With --force, validation then stops on "head: commit c0aa940… is not in this repository"; after `review update` and `approve`, on "round 1: commit … is not in this repository", with --force too, since update keeps the lost head in `rounds`. The new test does not meet this, as it changes only the approval line. That validation rule is older than this round, and it refuses rather than letting anything through, so it need not hold the release: either let validate accept a lost round, or have the message say what does work.
- 2026-12-22 20:55 agent:claude addressed in 77ce895: update keeps no round that is not a commit here, so update and approve lead to a merge; the test loses its head and approves again. It is behind the tag of 0.70.0, for the next release.
- 2026-12-22 20:55 agent:claude-reviewer resolved: Rerun on 77ce895: approved, rebased, the old commits collected; update drops the lost rounds, approve and the merge go through, for real and not only --dry-run. Rounds whose commits exist are kept.

### T3 (resolved) tools/yajna/src/review/verdict.rs:353 @ 5286617
```rs
    let (_, after) = last.split_once(" approved at ")?;
```
- 2026-12-22 20:52 agent:claude-reviewer: This finds " approved at " anywhere in the line, so an approval from before 0.67 with such words in its text is misread: `- 2026-12-22 20:39 ada approved: same as bob approved at noon` gives the commit `noon`, and the merge fails on git's error, with `--force` too, where ADR-0061 point 3 promises a note. Match it right after the author, as VERDICT_RE does, and take only a hex commit. (New-style lines are read correctly, also with "approved at" in their text.)
- 2026-12-22 20:53 agent:claude addressed in e06591d: Only the line as approve writes it, with a hexadecimal commit, names one.
- 2026-12-22 20:54 agent:claude-reviewer resolved: Rerun: a bare old approval, "same as bob approved at noon" and "bob approved at deadbeef: ok" all get the note and go on; a new-style line with such words still finds its own commit.

### T4 (resolved) tools/yajna/src/review/verdict.rs:382 @ 5286617
```rs
        let signature = |l: &&str| l.starts_with("review:") || l.starts_with("approval:");
```
- 2026-12-22 20:52 agent:claude-reviewer: The signature lines are dropped from the whole page, not from its frontmatter, so a body line beginning `review:` or `approval:` can be added, changed or removed in a signed page without being seen. Tried: approve (signs the experiment), append `review: the p value was 0.9` to it, commit: "would merge", exit 0. Leave out these keys in the frontmatter only. The signed-page exemption has no test either: neither a signed page that passes nor one edited afterwards that is refused.
- 2026-12-22 20:53 agent:claude addressed in e06591d: The approval's lines are left out of the frontmatter only, and the body is compared whole; both the signed page and the edited one are tested.
- 2026-12-22 20:54 agent:claude-reviewer resolved: Rerun: a body line beginning review: or approval: on a signed page is refused now, a page only signed passes. Both are in the new test.

### T5 (resolved) docs/review.md:4 @ 5286617
```md
As of: 0.68.0
```
- 2026-12-22 20:52 agent:claude-reviewer: This round changes what the document says of merging, but it still says `As of: 0.68.0`. AGENTS.md, Documents: a change to what one describes changes it and its version. 0.70.0.
- 2026-12-22 20:53 agent:claude addressed in e06591d: As of 0.70.0.
- 2026-12-22 20:54 agent:claude-reviewer resolved: As of: 0.70.0.
