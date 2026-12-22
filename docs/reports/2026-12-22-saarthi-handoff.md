# Handoff: what the cleanup changes for saarthi

Date: 2026-12-22 · for the agent that updates saarthi · written by agent:claude from yajna's work of
PHS-20261222-hnkqpc (yajna 0.68.0)

saarthi uses yajna as in the [handoff of 2026-12-17](2026-12-17-saarthi-handoff.md): the crate's
`dir_router` in `crates/node`, the binary's `yajna serve --socket` relayed to the app's web view, and the
flake input. This note lists only what a client of the HTTP API, or a program that mounts `dir_router`, now
gets that it did not get before. The web app that ships with the binary uses the new shapes, so the web view
needs nothing.

**The crate's surface is unchanged**: `dir_router(roots, render, version)`, `Rendered`, `files::{Root,
Watch}`. Bump the revision, the `outputHashes` key and the flake input as the last note says.

## 1. Errors

| | Before | Now |
|---|---|---|
| Any failure under `/api/` | `{"error": …}` from most routes, a line of plain text from about twenty (a worktree or notebook that is not there, a bad query, an unknown route, `/api/events` refusing) | always `{"error": "<what>"}`, `application/json` |
| A review that could not be read | 404, the same as one that does not exist | 500; 404 only when no review has the ID, or the file is not one of its |
| A write that is refused | "this server is read-only; start it with yajna serve --review to comment", for any write | "this server is read-only"; "this page may only read: open the address yajna serve --review printed"; "a write must come from the app this server serves" |
| An address nobody knows, not under `/api/` or `/assets/` | 404, `no such page: /x` as text | 404 with the app's page, which shows its own not-found |

A program that matched the old words of an error has to match the status instead: 403 a write refused, 404
nothing there, 409 changed meanwhile, 422 the write itself is wrong, 500 the notebook could not be read.

The `Origin` rule is one for every server now: a write's `Origin` is the host it was sent to, over http or
https. A node's port took http only.
