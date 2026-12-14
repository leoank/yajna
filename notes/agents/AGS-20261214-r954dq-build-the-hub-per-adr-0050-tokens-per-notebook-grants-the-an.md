---
id: AGS-20261214-r954dq
type: agent_session
schema_version: 1
title: "Build the hub per ADR-0050: tokens, per-notebook grants, the answer window, its page and modules"
model: claude-opus-5-5
harness: claude-code
session_id: 98b826a5-8997-48d7-8bb1-ef05b362666e
host: rogue
started: 2026-12-14T22:06+00:00
finished: 2026-12-14T22:48+00:00
created_entities: [RUN-20261214-rpmx34]
edited_entities: []
outcome: done             # done | failed | aborted | pending
created: 2026-12-14
author: agent:claude
---

## Task
Build the hub as ADR-0050 proposes. ank said to start building; the ADR stays `proposed`
until ank accepts it.

## What happened
- **Tokens:** `yajna hub token new|list|revoke` issue a token per node and per client
  (`yn_`/`yc_` with 32 random bytes) and keep only its SHA-256 in `tokens.json`. The hub
  reads that file again when it changes, so a revocation ends a client's requests at once
  and a node's link within 15 s.
- **Grants:** `<node>:<notebook>:<read|write>`, checked on every relayed request. A node's
  home page and list of notebooks are filtered to the granted notebooks.
- **The hub's server:** hyper-util's builder with a 256 KiB window on each answer's
  stream.
- **The app:** *All machines* at the hub's root, and a node's page working under
  `/m/<node>/`.
- **Modules:** `homeManagerModules.hub`, and the node's module takes `hub.{url, tokenFile,
  proxyCommand}`; the flake check evaluates both.
- **Checks:** 90 CLI tests, grants and filtering unit-tested, clippy, Neovim. In the
  browser: a read-only client saw only its two granted notebooks.
- **The window, measured:** [[RUN-20261214-rpmx34]], with the hub built on ghost001. On the
  hairpin, a small request behind 1 MB took 0.57 s instead of 2.5 s.
- **Dropped from the ADR:** sending a client on a node's own machine to the node's port.
  sandhi's forward hides who calls, so the hub cannot tell.

