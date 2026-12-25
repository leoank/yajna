# Handoff: tangents, and what changed in yajna's routes since 0.74

Status: historical
As of: 0.75.0

Date: 2026-12-25 · for the agent that keeps saarthi · written by agent:claude from yajna's phases PHS-20261225-rn5am7 and PHS-20261225-rn6dvd ·
the move of the teacher's driver to saarthi 0.30 is on yajna's branch `saarthi-0.30`, with a report of its own

## 1. What yajna now asks of the hub besides

A lesson can be left for a tangent, whose teacher is a fork of the lesson's (ADR-0065). In 0.29's client:

| Call | What yajna sends and relies on |
|---|---|
| `Fork` | `node_id` and `to_node_id` the same, `session_id`, `cwd` (the notebook's root), `prompt`, `model`. The session is usually inside a command, `yajna learn wait`, in a turn that began long ago. yajna relies on the fork knowing that unfinished turn, on it keeping the permission mode (`auto`), and on the first one not noticing. All three were seen (EXP-20261225-rnewsb) |
| `SetLabels` | right after, `yajna.lesson` set to the tangent's own ID: a fork carries the labels it came with |

In 0.30 a fork is cut at the end of the last finished turn unless it names a point. For a teacher that waits, that loses the lesson.

## 2. Routes

For whoever shows lessons or reviews elsewhere; all are in `docs/files-viewer.md`.

- `POST /api/lessons/<ID>/tangent` `{on, quote?, text}` and `/link` `{label?, text?}`. A lesson has `tangents`, a tangent `parent` and `on`, and `stage` may
  be `tangent`. The list of lessons leaves tangents out. A lesson's event has `parent`, and `beside` when one lesson is followed.
- `POST /api/decisions/reject` `{path, why}`, beside `accept`.
- `GET /api/inbox`: a review has `overview`, whether its author has said what it is.

Nothing was taken away.
