---
id: AGS-20261227-55f20m
type: agent_session
schema_version: 1
title: Decisions open from the reviews page, a phase's large review opens at once, and the real-claude script on saarthi 0.30
model: claude-opus-5-6
harness: claude-code
session_id: 3fb01a58-864f-4468-9fe3-47a43668f48e
host: rogue
started: 2026-12-27T04:42+00:00
active: 2026-12-27T08:03+00:00
finished: null
created_entities: [REV-20261227-55hag9, RUN-20261227-5db02e]
edited_entities: [PHS-20261225-rpecqm, REV-20261225-ryenhe]
outcome: pending          # done | failed | aborted | pending
created: 2026-12-27
author: agent:claude
---

## Task
Go on with [[PHS-20261225-rpecqm]], whose open item is the script with the real claude on saarthi 0.30. And two faults ank met: a decision
opened from the Reviews page says that nothing is there, and an open phase review of the saarthi notebook takes very long to open.

## What happened
- Both faults were reproduced on a server of my own over the saarthi notebook, and mended under [[REV-20261227-55hag9]].
- ank added three more: no way back to all notebooks, a worktree that looks chosen and is not, and "nothing is here" behind it. All under the
  same review.
- The machine restarted at 05:18, while the checks, two test lessons and saarthi's builds ran at once. Two entries of the Nix store had
  lost their files; they were dropped from its list and made again. The checks have run two builds at a time since.
- The script is ported as [[RUN-20261227-5db02e]]: `saarthi ctl` does what the old one built a program for.
