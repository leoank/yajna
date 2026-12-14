---
id: AGS-20261214-ftms18
type: agent_session
schema_version: 1
title: "The yajna hub: learn from saarthi and sandhi, then experiment and build"
model: claude-opus-5-5
harness: claude-code
session_id: 98b826a5-8997-48d7-8bb1-ef05b362666e
host: rogue
started: 2026-12-14T14:24+00:00
finished: null
created_entities: [EXP-20261214-g3c206, RUN-20261214-jtkv87]
edited_entities: []
outcome: pending          # done | failed | aborted | pending
created: 2026-12-14
author: agent:claude
---

## Task
Design yajna's hub after learning from saarthi's node, hub and authorization and from
sandhi's networking crates, then run its experiment before building it.

## What happened
- **saarthi:**
  - nodes dial out over gRPC, each holding one link;
  - each relayed request is answered on a stream the node opens back to the hub, with its
    head in the open message, costing 2 round trips (ADR-0052, ADR-0057);
  - tokens are 32 random bytes kept as SHA-256 (ADR-0082);
  - Cedar decides access per node only (ADR-0081).
  - Its ADR-0052 kept services off loopback, which led to the node-port fix (0.52.1).
- **sandhi:** an L3/L4 overlay, with no HTTP or token layer. ank chose:
  - sandhi as the network;
  - saarthi's relay pattern;
  - the hub on ghost001;
  - authorization per notebook from day one.
- **neusis c3b6d6f:** ghost001 forwards 7465 into leoank. ank pushes and deploys.
- **The prototype (0.53.0):** `yajna hub run` and `yajna node run --hub`, over one HTTP/2
  connection.
  - Loopback control: the hub adds 0.3 ms, buffers no SSE, and carries 1 MB at 260 MB/s.
  - Built for aarch64-linux on lgspark1's builder.
- **Next:** [[RUN-20261214-jtkv87]] over sandhi once ghost001 is deployed, then ADR-0050.

