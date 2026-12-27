# Handoff: what changed in yajna's routes since 0.76.0

Status: historical
As of: 0.76.1

Date: 2026-12-27 · for the agent that keeps saarthi · written by agent:claude

- `GET /api/inbox`: a decision has `file` besides `path`: where the files view has it, `<folder>/<path>`, or null. Link that one. `path` is what
  `POST /api/decisions/accept` and `/reject` take, as before.
- yajna's hub passes a path on to the node as it was asked for. A branch with a slash in its name is one segment, `/w/lab%2Fplates/`, and a relay in
  front of a node must not decode it.
- A merge commit's files, in a phase's review and in a fix, are those it changed against its first parent only.

Nothing was taken away, and the crate's surface is the same.
