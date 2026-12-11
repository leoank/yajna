---
id: AGS-20261211-rgyjj1
type: agent_session
schema_version: 1
title: "Reviews without ank as the bottleneck: non-blocking, per phase, a signature policy, agent pre-review and an inbox"
model: claude-opus-5-5
harness: claude-code
session_id: 98b826a5-8997-48d7-8bb1-ef05b362666e
host: rogue
started: 2026-12-11T22:19+00:00
finished: 2026-12-11T22:30+00:00
created_entities: []
edited_entities: []
outcome: done             # done | failed | aborted | pending
created: 2026-12-11
author: agent:claude
---

## Task

ank said they had become the bottleneck on reviews and asked for alternatives. From the
six proposed, they chose to build five: reviews that do not block, one review per phase, a
signature policy, an agent's pre-review and an inbox with batch approval. Approval by
default after N days was left out.

## What happened

- Recorded the design as ADR-0046.
- `[review] sign` in yajna.toml (default `conclusion`, `protocol`, `material`) now decides
  which pages an agent wrote must carry `review: pending`. `validate` reports an unknown
  entry.
- `phase start` and `phase done` run by an agent open the phase's review when there is
  none. When one is open they move its head, whoever runs them.
- Approving a phase's or a branch's review also signs the pending pages its diff changed.
  A commit range covers only its target and `about`, because on manthan a range's diff
  would have signed other projects' experiments.
- `yajna review pre-review`: an agent other than the author records its pass. An agent
  may now resolve a thread it started itself, and `validate` accepts that.
- `yajna review inbox [--json]` lists what waits for the human. `review approve` takes
  several reviews and approves all or none.
- The plugin has a `pre-reviewer` agent (`yajna:pre-reviewer`).
- The skill no longer tells agents to wait for approval, and adds a *Pre-review* section.
- conventions.md, review.md and the guide are updated. The version is 0.50.0.
- Tests: two new CLI tests. Run read-only on manthan, the inbox shows 2 reviews to sign
  and 2 only to read, where 4 waited before; 17 of the 26 pending pages are no longer
  asked for under the default policy.

Decided without asking:
- The default policy leaves an agent's unconcluded experiments unsigned.
- A human's `phase start` opens no review.
- The pre-reviewer's handle convention is `agent:<harness>-reviewer`.
- No route in `yajna serve` for the inbox yet; `--json` is there for it.

