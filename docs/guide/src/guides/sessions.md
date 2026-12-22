# Sessions

A session is one task you handed an agent, on a page of its own: what you asked, what it did, what it decided without
asking, and whether it finished. It is how you find out next week what happened, without reading a transcript.

```console
$ yajna new agent "Fit growth curves for the heat shock runs"
notes/agents/AGS-20261022-cx7q4r-fit-growth-curves-for-the-heat-shock-runs.md
```

An agent opens it before the work and closes it at the end; the [Claude Code plugin](claude-code.md) teaches it to. A
new request in the same conversation is a new session.

```yaml
harness: claude-code
session_id: 5f0c…            # the harness's own ID, so a review can be sent back to it
host: bench1
started: 2026-10-22T10:10+01:00
active: 2026-10-22T11:42+01:00   # the last time it logged
finished: null
outcome: pending             # done | failed | aborted | pending
```

The page has two sections, *Task* and *What happened*. The second is worth your time: it is where an agent says which
choices it made that you might have made otherwise.

## Closing one

```console
$ yajna agent finish "Growth fit done, the review is pre-reviewed. [[PHS-20261022-cx3m7k]]"
AGS-20261022-cx7q4r: done, finished 2026-10-22T12:05+01:00
notes/log/2026/2026-10-22.agent-claude.md: 12:05 [[AGS-20261022-cx7q4r]] Growth fit done, the review is pre-reviewed. [[PHS-20261022-cx3m7k]]
```

`--outcome failed` or `aborted` says it did not end well. A session waiting for your answer stays `pending`.

## Stale ones

A session with nothing for three days is *stale*: usually work that was finished and never closed, sometimes work that
was dropped. The app marks it, and any agent that starts a session is shown the list:

```sh
yajna agent stale
yajna agent finish --session AGS-20261022-cx7q4r --outcome aborted "Left before the third plate."
```

A stale session is dated from its last activity, not from when somebody noticed.

## What is checked

`yajna validate` fails when an agent logged on a day it had no session open, when a finished session has no
`finished` or `harness`, and when a page an agent wrote is signed with your name.

## Next

- [Phases](phases.md): the plan a session's work belongs to.
- [Reviews](review.md): how you answer what a session did.
