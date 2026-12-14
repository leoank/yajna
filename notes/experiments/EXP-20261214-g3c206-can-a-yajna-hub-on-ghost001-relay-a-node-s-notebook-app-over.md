---
id: EXP-20261214-g3c206
type: experiment
schema_version: 1
title: Can a yajna hub on ghost001 relay a node's notebook app over sandhi, saarthi-style, fast enough to use from another machine?
project: PRJ-0001
status: planned           # planned | active | paused | concluded | abandoned
outcome: null             # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-12-14
author: agent:claude
protocols: []
materials: []
tags: [node, hub, sandhi]
---

## Question
ank chose (2026-12-14) a yajna hub on ghost001 that serves every machine's notebooks by
talking to each machine's node (ADR-0049). It follows saarthi's pattern (its ADR-0052,
ADR-0057):
- the node dials out to the hub and holds one link;
- for each request the hub sends the request's head down the link;
- the node opens a new stream back to the hub carrying the request and its answer.

sandhi is the network: the node dials the hub's sandhi name as plain TCP. No pairing of
caller and identity survives sandhi's forward, so tokens and per-notebook rules live in
yajna.

Measured before the run: `sandhi ping` gives about 95 ms from rogue to ghost001 through a
peer relay, and 196 ms to lgspark1, not direct. saarthi measured 260 ms for a small request
over 3 round trips at 86 ms before ADR-0057 cut it to 2.

Is this fast and robust enough to use the app from another machine through the hub?
- A small API request, like a page's JSON.
- A server-sent event, a thread or a live file.
- A 1 MB file, with a small request at the same time.
- The link coming back after it drops.

## Hypothesis and predictions
H1: per request, the relay costs about 2 round trips between hub and node on top of the
direct path, as in saarthi after its ADR-0057.

- A small GET through the hub from rogue to a node on lgspark1 (hub on ghost001) takes
  under 2 × (rogue–ghost001 + ghost001–lgspark1 RTT) + 50 ms. If it takes 3 round trips or
  more, the head must travel with the open message, as ADR-0057 does.
- An SSE event reaches the browser within 1.5 RTT of the node writing it, and arrives
  unbuffered.
- A 1 MB file reaches at least 70 % of plain TCP throughput over the same sandhi path.
  A small request made during it still finishes within 1 s, because it is on its own
  stream.
- After the node's link is cut (the node killed and restarted, or the network dropped), the
  node is reachable again within 5 s of the network returning (backoff from 1 s).
- If H1 is false: more than 3 round trips per request, or SSE buffered until it ends, or a
  small request held behind a large file. The design then changes before anything is built
  on it.

## Plan
1. A prototype, not the product:
   - `yajna hub` on ghost001 listening on one TCP port, published to the sandhi network by
     a forward in ghost001's sandhi config (neusis);
   - a node option to dial it and hold the link: one long-lived HTTP/2 connection, with
     open messages streamed down and a new HTTP/2 request per relayed answer;
   - a fixed token on both sides.
2. RUN 1, the baseline over sandhi with no hub: plain TCP RTT and throughput rogue→ghost001
   and ghost001→lgspark1 (`run.sh`).
3. RUN 2, the relay: from rogue, through the hub, to the node on lgspark1, and to rogue's
   own node through the hub (the hairpin). Per case, 20 samples of a small GET, 20 SSE
   events, five 1 MB files with a small request during each, and 5 link cuts.
4. Decide the design (ADR-0050) from the numbers: which messages carry what, keepalive,
   backoff, buffering, and where tokens and per-notebook rules are checked.

## Success criteria
- H1 holds for the small request and the SSE event, and no small request waits more than
  1 s behind a large file: build the hub on this pattern.
- The 1 MB file under 70 % of TCP throughput: look at HTTP/2 flow-control windows (saarthi
  RUN-20261116-ca6zg1 kept tonic's defaults: 9.8 MB/s against 7.4 MB/s adaptive) before
  deciding.
- A reconnect over 5 s, or one that needs a restart: fix backoff and keepalive before
  building, and record what saarthi's link incidents (AGS-20261116-jw3ytk) already showed.

## Runs
One line per run after its link, what was tried and what it showed; `yajna validate`
rejects a bare link here. Metric runs also land in results.tsv.
- [[RUN-20261214-jtkv87]] the relay through ghost001 to lgspark1 and back to rogue; the loopback control so far: the hub adds 0.3 ms and buffers no events
- [[RUN-20261214-jtkv87]] compute run, not yet described

## Conclusion
Written when status becomes `concluded`; an agent's draft waits for a human to approve it.
