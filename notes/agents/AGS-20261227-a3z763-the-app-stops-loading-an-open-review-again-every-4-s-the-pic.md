---
id: AGS-20261227-a3z763
type: agent_session
schema_version: 1
title: The app stops loading an open review again every 4 s, the picker shows where the keyboard is, and old review caches are removed
model: claude-opus-5-6
harness: claude-code
session_id: 3fb01a58-864f-4468-9fe3-47a43668f48e
host: rogue
started: 2026-12-27T09:12+00:00
active: 2026-12-27T09:16+00:00
finished: 2026-12-27T18:05+00:00
created_entities: [REV-20261227-a42mzj]
edited_entities: []
outcome: done
created: 2026-12-27
author: agent:claude
---

## Task
The faults that 0.76.1 named and left: the app loads an open review again every 4 s, the worktree picker does not show the keyboard on the
row that is shown, and the review caches of earlier versions stay on the disk.

## What happened
- All three under [[REV-20261227-a42mzj]], as 0.76.2.
- The server still works an open review out every 4 s, 0.3 s for saarthi's of 787 commits; what is saved is sending it and reading it in the app.
- The pre-review found that a reply just sent could be gone for up to 4 s; mended, with a check in a browser.
- `yajna review show --diff` is left as it is: 40 s for that review, but 469,000 lines, which begin at once.
- The release run got no macOS machine from GitHub for the Intel build, twice; the third try, a while later, went through. Nothing in the code or the workflow was changed for it.
