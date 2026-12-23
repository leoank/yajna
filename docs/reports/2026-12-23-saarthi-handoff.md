# Handoff: yajna starts lessons' teachers through saarthi's hub

Status: historical
As of: 0.74.0

Date: 2026-12-23 · for the agent that keeps saarthi · written by agent:claude from yajna's phases PHS-20261223-10r81m and
PHS-20261223-10rpek (yajna 0.70.0, which saarthi pins, to 0.74.0) · nothing here asks for an answer before saarthi's own next
round

yajna has lessons now: an agent's session teaches its owner how a codebase works, and the owner answers in yajna's app
([ADR-0062](../decisions/ADR-0062-a-lesson-is-a-page-and-a-file-of-blocks.md)). yajna starts that session through saarthi's
hub, as an app with a client token of its own ([ADR-0063](../decisions/ADR-0063-a-teacher-is-started-by-a-driver.md)).

## 1. What yajna now depends on

`saarthi-client` at `f4aa680` (0.28.10), used in one file, `tools/yajna/src/learn/driver/saarthi.rs`. A change to any of this
is what yajna needs to hear of:

| Call | What yajna sends and reads |
|---|---|
| `ListNodes` | reads `you`, and of each node `id`, `name`, `connected`, `spawn_roots` |
| `Spawn` | sends `node_id`, `cwd` (a notebook's root), `prompt`, `model`, `permission_mode: "auto"`, `labels`; reads `ok`, `error`, `session_id` |
| `Prompt` | sends `node_id`, `session_id`, `text`, never `queue`; a refusal for a session that is not running is followed by `Resume` |
| `Resume` | sends `node_id`, `session_id`, `prompt`, `model`; relies on the session keeping its ID |
| `Watch` | with `launched_by` its own `you`; reads `Session` (`id`, `status`, `ended_ms`), `PendingOnNode` and `PendingClosedOnNode`, and `Node` (`connected`), by which it hears that a node is back |
| `ListSessions`, `ListPending` | once after each connect, with `launched_by` and `include_ended` |
| `ListSessions` with `labels` | before every `Spawn` for a lesson, for the session of a `Spawn` whose answer was lost: it looks for `yajna.lesson` |
| `StreamSession` | with `tail: 20` and a `before_seq` past every event, a second after a teacher stopped, for the error its turn ended on: reads of each event `source`, `kind` and, in `payload_json`, `isSidechain`, `isApiErrorMessage` and the text of `message.content` |
| `Resolve` | only when the owner clicks *Allow* or *Deny* in a lesson |

Its sessions carry two labels: `yajna.lesson`, the lesson's ID, one lesson's alone; and `yajna.notebook`, the namespace.

`dir_router`'s signature is unchanged. `Config`, which saarthi does not build, has one more field, `lessons`.

## 2. What it asks for

1. **The generated code of `saarthi-proto` committed.** An app builds with `protoc` only because of `build.rs`; yajna's flake and
   its two workflows now install it for this alone, and so does whoever builds yajna from source.
2. **A spawn's own allowed tools and system prompt** (item 12 of the apps phase). A teacher should run `yajna learn`, read, and
   try things in a scratch directory, and nothing else. Today that is said to it and not held. A system prompt of its own would
   also keep the owner's instructions for working sessions, which tell it to open a session page, out of a teacher's context.
3. **Whether the phone shows a lesson's question.** yajna serves what that takes: `GET /api/events?lessons=1` sends `{id, title,
   project, n, stage, waits, teacher}` whenever a lesson's last block or its teacher's state changes, and `GET
   /api/lessons/<ID>?after=<n>` and `POST /api/lessons/<ID>/answer` read and answer it (`docs/files-viewer.md` 5.2). A
   notification when a question comes while the app is closed, and a native lesson screen, are saarthi's to decide.
4. **A teacher among the machine's sessions.** It is listed with the owner's own, and can be typed to, which a lesson does not
   expect: nothing said there reaches the learner's side. Its labels are enough to mark it.

## 3. What was seen, and may be of use

- A prompt sent with `queue` to a teacher that waits for its learner is delivered after the lesson: `yajna learn wait` runs inside the
  turn, for as long as nine minutes, and the session is `Busy` all that while.
- A hub that is not there is told by yajna in the lesson, with what the client says: `connecting to http://…: …`.
- After `Spawn` the session's first update may be `Idle` before it is `Busy`. yajna takes a session it just spoke to as busy until
  it hears otherwise.
