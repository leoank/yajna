# Sessions

Each task a person hands an agent has a session page, `AGS-…`: what was asked, what came of it, what was decided without
asking. A new request in the same conversation is a new session. A session that teaches a lesson opens no page: the
lesson is its record.

1. **Open it before the work**: `yajna new agent "<task>"`. Fill `model` and `harness`, and *Task* in a few lines.
2. **Keep it while you work**: *What happened* as you go, with every choice you made that the person might have made
   otherwise; `created_entities` and `edited_entities` current. Log at least once a day: `yajna log` keeps `active:`
   current, and a session with nothing for 3 days is **stale**. A day you logged without a session open that day fails
   `yajna validate`.
3. **Close it when the task is done**: `yajna agent finish "<closing line>"` (`--outcome failed` or `aborted` when it did
   not end well). It sets `outcome` and `finished` and logs the line. Never leave a finished session `pending`. One that
   waits for the person's answer is not finished: leave it `pending`, and log when you resume.

`yajna new agent` lists the stale sessions, as `yajna agent stale` does: usually work that was finished and not closed.
Close those you find. Read the page and the log lines around its last activity (`yajna show AGS-…`), then `yajna agent
finish --session AGS-… --outcome …`: `done` when they show the task finished, `aborted` when it was left partway, with
what was left in the closing line. Ask when you cannot tell, or when it may still be running in another worktree or on
another machine. Commit those apart from your own work (`docs(notes): stale sessions closed`).
