# ADR-0060: An agent may build on a decision it proposed, before a person accepts it

Status: accepted (ank, 2026-12-22)
Date: 2026-12-22
Decided by ank on 2026-12-22, asked after a review found the rule written down by nobody's decision
Builds on: ADR-0046 (a review holds up nothing), ADR-0048 (proposed decisions are accepted by a person)

## Context
An agent's record is `proposed` until a person accepts it, and nothing said what the agent may do meanwhile. In practice
it built: ADR-0050 to 0057 were `proposed` while the work resting on them shipped in fifteen versions. A review holds up
nothing but a merge; a decision that held up its own work would be the one place where an agent waits.

## Decision
1. An agent may build on a decision it proposed.
2. Its report says which work rests on a decision nobody has accepted.
3. A person who decides otherwise says so; a new record replaces the proposal, and the work is changed.

## Alternatives considered
- **Wait for acceptance.** The person is then what limits the speed, for decisions they will mostly accept.
- **Build on some and wait on others**, by a mark in the record. Nobody has asked for the difference yet.

## Consequences
Work may be thrown away when a decision is turned down. `yajna review inbox` lists proposed decisions, so that one
which much is resting on is not found last.
