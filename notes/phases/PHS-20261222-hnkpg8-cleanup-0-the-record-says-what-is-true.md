---
id: PHS-20261222-hnkpg8
type: phase
schema_version: 1
title: "Cleanup 0: the record says what is true"
project: PRJ-0001
status: done
since: c7f337813bfeb9f62864e33138d86736d57f1b4f
until: 76dd1fb250a152fadc00ae1285bd7500a6765337
commits: [dda3267ae7f733cdf1d556277f1a249698088c61, eb9b97e7fddadff26ea6d0bcf8f51882df34922c, 2acca45d6100a18c1f080bb442efe5fef3127757, 9727ee13828c079dd478f475fcde185691b36aa9, 9e8e24faee6a08d3363291d4fbae7c7d4e6b8a14, 2717efabdd874f0ea56b0c99e31adf520e8fa063, ba7b5fbe855d1ab1c7b57a6e8fadfc5948262f64, 76c9d3c16d73acd4ffb13818ab7d5c9e97342192, cfcb5cbb78ace5e0ed6d14e3fdfad85db85acb8b, 39e6fdb3e32dbd6f1e9de2f7316c0512ebd6b7dc, 4f1941c0d105609b575e113375089f7306babb7c, fc2e47450286939399a220e6bf8f2aed046bcaaf, b18fbfa932f2a4cdfefe9a0ea36414db4cfb9cfe, d1c43a24de93701d50bac4fbf35e0f66bc74af93, 01bdb8e213196119913510ee925aa922e7d3ad55, 81779f4f2181a17ed9ef036e617bccc51ad2ff76, 59c6beb718004e9b9d0a518f4f6fcdc3ba7aca18, 2505819e76b3d82ce9959caf4448fda4d22f1ea8, 76dd1fb250a152fadc00ae1285bd7500a6765337, 5632c86c98aae23fa7be2dc1d9835d2cbd3df217, f28a2b0f9615f6f149b1062f253c6dcc4e4cac4e, 922e8a20f33f0672efe2190e43da14a514d509ea, 4277c4863150df239499300195cdc871a37eb50e]
created: 2026-12-22
author: agent:claude
tags: []
---

## Goal
The notebook, its decision records and its phases say what is true today, and the bugs the audit found
(`docs/reports/2026-12-22-cleanup-audit.md`) that depend on no later phase are fixed. Phase 0 of
`docs/cleanup-plan.md`.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.
- [x] 0.1 The owner's queue printed for ank (his to act on; nothing waits for it)
- [x] 0.2 Phases, experiments, open questions, design, lessons and the decision index brought to their real state
- [x] 0.3a Commenting on a line in Changes reads the reviews window; an error boundary around the routed screen
- [x] 0.3b Signing rows, the draft banner and the Log screen fit 390 px
- [x] 0.3c `new --help` and the unknown-type error print the types `new` creates
- [x] 0.3d The quickstart ends in a passing `validate`
- [x] 0.3e `log` refuses a date, a time or an author that cannot exist
- [x] 0.3f `review resolve` takes several threads
- [x] 0.3g The app drops its write controls once a write is refused
- [x] 0.3h The node's home shows an error with a retry
- [x] 0.3i The OAuth verifier and state come from `getrandom`
- [x] 0.3j `phase done` help says what it does

## Notes
Phase 0 of `docs/cleanup-plan.md`, done on 2026-12-22 (0.65.1).

What differs from the plan:
- 0.3d: the quickstart did not need `yajna run record`. Once the repo has a commit, `yajna result`
  records it. What failed was the experiment page left as its template, so the page now has it filled in.
- 0.3g: ank allowed the token in the tab's session storage, so a reload keeps writing. A refused write
  still takes the controls away and says why; text typed in the log and todo box stays.
- 0.2: ank confirmed that his check of 2026-12-07 answers [[EXP-20261023-kjvkas]], and asked for the three
  Xet conclusions to be drafted.

The app's fixes, checked by hand (no browser check until D14), with Chromium against a clone of this
notebook, one server with `--review` and one read-only:
- a, 1280 px: a comment on a changed line of `README.md` was added to the branch's review. A tasks answer
  of the wrong shape showed the error inside the shell, and the Log opened from there.
- b, 390 px: the log, tasks, reviews, search, changes, files, a project, a phase, a drafted experiment and
  the lists of experiments and runs have no sideways scroll, and no list row has a text column under
  120 px. At 1280 px the same. A list of experiments had shown no titles at all on a phone, which the audit
  had not seen; the same change fixes it. Not looked at: dark mode, and a phone's own browser.
- g: the token survived a full reload. In a tab without it, the first write was refused, the banner said
  why, and the typed text was kept.
- h: with `/api/home` and `/api/home/waiting` failing, the node's home showed both errors with a retry and
  no skeleton. This was with answers faked in the browser, not a real node.

Found on the way, for phase 4: `postJson` does not catch a network failure (audit D1.6); a drafted
experiment's three chips wrap onto a second line in a phone's list.
