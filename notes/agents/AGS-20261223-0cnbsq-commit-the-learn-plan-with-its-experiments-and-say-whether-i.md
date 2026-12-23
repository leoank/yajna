---
id: AGS-20261223-0cnbsq
type: agent_session
schema_version: 1
title: Commit the learn plan with its experiments, and say whether it is ready to hand over
model: claude-fable-5-2
harness: claude-code
session_id: f9d94a1f-3c20-479c-b664-7349059593fa
host: rogue
started: 2026-12-23T00:21+00:00
active: 2026-12-23T00:31+00:00
finished: 2026-12-23T00:34+00:00
created_entities: []
edited_entities: []
outcome: done
created: 2026-12-23
author: agent:claude
---

## Task
ank approved the three experiments and the design's review ([[REV-20261222-q5w87f]]), will have the implementing
agent open the pull request on neusis for the global file, and asked: commit, then say whether things are ready
for the handover.

## What happened
- The repository is public, so before committing I took the hub's listing of ank's other machines out of the
  runs' `whoami.json` files and of three `run.log` lines, noted it on [[RUN-20261222-ra198f]] and
  [[RUN-20261223-01wyme]], and recorded the first again for the changed file.
- A session with a fresh context read `docs/learn-plan.md` whole for leftovers of the two earlier drivers and for
  claims about the code, before the commit.
- What the reader found, each checked and corrected in the plan: `checks.prose-current` refused the plan itself
  (157 findings), so `learn-plan.md` is in `OURS_TO_READ` of `docs/guide/prose.py`, as the cleanup's plan is, and the
  plan now says where that check bites the implementer (text naming `yajna learn` lands with the command; the
  published text may not name saarthi until phase 3 changes the rule, which is a question for ank);
  `yajna learn start` asked a server over a socket the CLI has no client for, and now calls the driver itself;
  phase 3's experiment came before what it tests; nobody was named as the learner where an agent may not answer;
  the handle of a teacher is new code, not `agent_harness()`'s; the extractor is started by the server; and four
  stale sentences.
- `nix flake check` passed on what was staged. Three commits: `5ea799c` the plan with its two check exemptions,
  `3cd31f1` the notes, and one more for ank's decision on neusis and for `protoc`.
- The design's review was approved by ank before any commit and I left it as it is, not moved to the commits.

## Decided without asking
- The plan is exempt from the published-text check, and stays out of the design documents' list.
- Other machines' names were taken out of the runs' files before they went into a public repository.
- ank's brief, `docs/learn-harness.md`, is theirs and untracked; I did not commit it, though the plan names it.
