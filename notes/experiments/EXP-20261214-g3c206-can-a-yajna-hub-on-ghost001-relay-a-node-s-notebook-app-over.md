---
id: EXP-20261214-g3c206
type: experiment
schema_version: 1
title: Can a yajna hub on ghost001 relay a node's notebook app over sandhi, saarthi-style, fast enough to use from another machine?
project: PRJ-0001
status: concluded         # planned | active | paused | concluded | abandoned
outcome: positive         # null | positive | negative | inconclusive | infra
influenced_by: []
created: 2026-12-14
author: agent:claude
protocols: []
materials: []
tags: [node, hub, sandhi]
review: pending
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
- [[RUN-20261214-jtkv87]] the relay through ghost001: a small GET in 274 ms to lgspark1, SSE unbuffered, 1 MB at 0.88 MB/s, a small GET during it 0.75 s (the hairpin to rogue: 2.5 s)
- [[RUN-20261214-mq4q3h]] the baseline without a hub: 4 MB at 0.54–1.35 MB/s rogue→ghost001 over sandhi; the spark's leg not measured (host key)
- [[RUN-20261214-mqpdce]] link cuts: a node restart back in 0.29 s; a hub restart up to 24 s, the backoff's bug
- [[RUN-20261214-mzdjpc]] link cuts after the fix: a hub restart back in 1.2–1.75 s
- [[RUN-20261214-rpmx34]] the hairpin with the built hub's 256 KiB answer window: a small GET behind 1 MB in 0.57 s (was 2.5 s), 1 MB at 1.02 MB/s (was 0.39)
- [[RUN-20261214-jtkv87]] compute run, not yet described
- [[RUN-20261214-mq4q3h]] compute run, not yet described
- [[RUN-20261214-mqpdce]] compute run, not yet described
- [[RUN-20261214-mzdjpc]] compute run, not yet described
- [[RUN-20261214-rpmx34]] compute run, not yet described

## Conclusion
Draft by agent:claude, for ank to approve.

H1 holds, and better than predicted: the relay costs one round trip between hub and node,
not two.
- **Small requests.** A small GET through the hub to lgspark1 took 274 ms. That is one new
  TCP connection to the hub plus a request to it (two rogue–ghost001 round trips, about
  90 ms each), plus one ghost001–lgspark1 round trip (about 89 ms). The open message
  carries the request's head, and the answer comes back on a stream of the existing
  connection.
- **Server-sent events.** They arrive unbuffered, 201 ms apart for 200 ms.
- **Throughput.** 1 MB through the hub moved at 0.88 MB/s, inside the 0.54–1.35 MB/s that
  plain TCP managed from rogue to ghost001 over the same relayed paths. The network sets
  the rate, not the relay. The baseline has only two passes, and the spark's leg has none.
- **A small request behind a large one.** One hub–node connection held a small GET to
  0.75 s, within the criterion. The hairpin, where the large answer crosses the same
  relayed path twice, held it to 2.5 s. Separate HTTP/2 streams do not stop TCP-level
  queueing on a path of about 1 MB/s, so large transfers through the hub need a limit or a
  way around it. ADR-0050 has to settle this.
- **Reconnecting.** A restarted node is back in 0.29 s. A restarted hub is back in
  1.2–1.75 s, once the node resets its backoff on every link it makes (fixed in 0.53.2;
  before, the wait reached 24 s).

What the network taught:
- Every path between rogue, ghost001 and lgspark1 was relayed, through derp nyc, derp lhr
  or a peer relay; none was direct.
- One direction (rogue to ghost001) failed for several minutes while the other worked.
- A spark has sandhi but no TUN, so its node reaches the hub through `--hub-proxy-command
  'sandhi connect %h %p'`.
- A spark's launcher waits for anything it starts.

The pattern holds. Build the hub on it (ADR-0050), with a limit on large transfers and
per-notebook rules on top.
