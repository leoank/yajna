---
id: PHS-20261222-hnkq8v
type: phase
schema_version: 1
title: "Cleanup 3: the CLI crate along its seams"
project: PRJ-0001
status: done
since: a83219baa8d0742f5640bbdd468d368f6bb41414
until: 7952bf82dd64e54f751c7b87b5c0a3b8a704f25a
commits: [fdb6958cfd9865b832f88694667851ff0f94641c, 6e711a79c65daeacf44831ae117233d929c0a721, 4be971b5a1de3d662263e9c253119bda02cd66c2, 733b82088c4af875ebf942153920934378300b5e, 4b681471fea93f29712b251363751f91e6e620a3, 071d53933baa1b9038664bcf77578f198331e0e0, 747d7a8c7e4b73c0aed2715a99fefc7e0c0eebf9, ad3eb4560abde029cb99e7905e27124442b0d3b7, dbf17591a43ff6b1b7369ee53a0e1d5e2c27c91c, 2e3a9c6098e7fcb8a987d7c5927da6473794e62f, 3c8ba4621c561b314e1c9846bffa6a584c03310d, 6c2f8161721f527d7209396dcf469122114e5350, 05292a38b452e629697bd8faccf9b4eb44d9f200, bcf3662120d73045ae50bf015e5ffed360d67751, ee41f618c992f0cab75e0f42dbe4707caed9dcd4, 57d2d030909c7ffbfeb4cbf9cf325221c1dd5237, b0cd6c4d334f92cdf03812ba1d150c5fcbbccbef, cb8af00e59c87f755755f6156a8e1574e6a205d8, 0f1524a346a203af4eea07b62fa7b38518a3b7b8, 275b4e02b41bfbd23a9e440f15399da62c739f2d, 0ae2522ecd8929cff2c607c2a141706ad534ef2a, c23d3ee35115a9c7bf1b033764d911d81e45040a]
created: 2026-12-22
author: agent:claude
tags: []
---

## Goal
Each module of the CLI crate holds one job and each repeated job has one implementation, with no change
in behaviour. 3.1 and 3.2 come before phases 2 and 4. Phase 3 of `docs/cleanup-plan.md`.

## Progress
One item per piece of work, ticked when it lands; add items as the plan grows and keep the
done ones. The project page's *Progress* lists this phase on one line.
- [x] 3.1 The integration tests split by feature, on one harness
- [x] 3.2 Moves: `review/`, `pages_api.rs`, `new.rs`, `result.rs`, `user.rs`, `frontmatter.rs`, `git.rs`, `run/`, and one dispatch
- [x] 3.3 One implementation each: git, frontmatter, sections, the small ones, time
- [x] 3.4 Names that outlived their reason
- [x] 3.5 Persisted hash names pinned by a test

## Notes
Phase 3 of `docs/cleanup-plan.md`. 3.1 and 3.2 landed on 2026-12-22, before phases 2 and 4 as the plan
asks; 3.3 to 3.5 follow phase 5.

- 3.1: eleven files on one harness, 1 660 assertions before and after. Sixteen tests built their own
  environment, and some could reach this machine's registry or data store; none can now. The index property
  test took 20 s of the suite's 22 and makes its two builds side by side, 13 s.
- 3.2: the largest module was `review.rs`, 4 190 lines after formatting; it is `vault.rs` now, 1 243. The
  moves were made by a script and checked by comparing what each commit removes and adds, token by token,
  without imports, module lines and visibility: the only differences are the `mod tests {}` and `impl {}`
  around code that is now in two files.
- Two names differ from the plan. The mapper of commits across a graduation is `remap.rs`, since `init.rs` has
  a git helper of its own until 3.3. The check for large files is `large.rs`, which both `data check` and
  `validate` use.
- The commit that moved the user's registry also moved `rev`, `short` and `is_ancestor` to `git.rs`; its
  message does not say so.
- 3.3: `git.rs` runs git for the whole crate and the server crate reads its worktree list; `frontmatter.rs` and `sections.rs` are
  the only code that knows where a key's lines or a section end; `hash.rs`, `vault::{clock, checkbox, links_as_text}`,
  `user::xdg`, `out::columns` and `yajna_serve::random_hex` replaced two to four copies each. Left as they are: `review/update.rs`
  still moves lines of a review by number, which is what re-anchoring is; the two editors opened by `$EDITOR`, which open
  different things; percent-coding, which differs by what is coded.
- What a reader sees of it: a heading in a code block no longer ends a section; a todo is overdue by its notebook's
  calendar; lists align to their widest cell; the index's schema is 9, so it is built once more.
- 3.5 pins the hash of a string, a path, a pair of paths and a pair of strings, the four shapes that name files. Names
  made by the build before and after 3.3 were compared: the same.
- The pre-review compared the build from before 3.3 with the one after and found six differences my tests had not, all mended in
  0ae2522: the worst let `review approve` take a review with an open thread, when a line above the threads began with a code
  span in three backticks. Said here because the commit that brought them (0f1524a) does not: an edit goes before a `#` line
  now, where `yajna new` once went past it.
- Not built for Windows here: an export had come between a `cfg` and what it guards. CI's Windows job will be the first to say.
