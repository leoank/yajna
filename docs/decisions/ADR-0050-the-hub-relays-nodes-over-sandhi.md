# ADR-0050: The hub relays each machine's node over sandhi, one round trip per request, with per-notebook grants

Status: accepted (ank, 2026-12-22)
Date: 2026-12-14
Builds on: ADR-0049 (the node, and a hub later)
Rests on: EXP-20261214-g3c206 (RUN-20261214-jtkv87, -mq4q3h, -mqpdce, -mzdjpc)

## Context
ADR-0049 left the hub to an experiment. ank chose, after reading saarthi's hub and auth and
sandhi's crates:
- sandhi as the network;
- saarthi's relay pattern;
- the hub on ghost001;
- authorization per notebook from the start.

The prototype in 0.53 measured, over sandhi's relayed paths of about 90 ms:
- A small request through the hub took one hub–node round trip.
- Events arrived unbuffered.
- 1 MB moved at the network's own rate.
- A restarted node or hub was back within 2 s, once a backoff bug was fixed.
- One case failed its criterion: when a large answer crosses the same relayed path twice,
  as in the hairpin through the hub back to the asking machine, a small request waited
  2.5 s behind it.

## Decision
1. **The link.**
   - A node dials the hub and holds one HTTP/2 connection. `GET /node/link` streams JSON
     open messages to it, each carrying a request's head and, for a small body, the body.
   - The node answers on a new request on the same connection,
     `POST /node/answer/<id>`, whose body is the answer, streamed to the client as it
     comes.
   - A request without a body costs one round trip between hub and node.
   - Keepalive is every 15 s on both ends. The node's backoff runs from 1 s doubling to
     30 s while dialling fails, and resets once a link is made.
2. **The network is sandhi.**
   - The hub listens on loopback on ghost001, port 7465, and sandhi forwards
     `sandhi-ghost001.tail73031.ts.net:7465` to it (neusis c3b6d6f).
   - A node reaches it through sandhi's TUN where there is one. Elsewhere, such as a
     spark's proot home, it uses `--hub-proxy-command 'sandhi connect %h %p'`.
   - yajna has no network code of its own beyond HTTP over a stream.
3. **Who is who, as in saarthi's ADR-0082** (`yajna hub token new|list|revoke`).
   - Each node has its own token, and so does each client device. A token is 32 random
     bytes with a prefix, `yn_` for a node and `yc_` for a client. It is shown once and
     stored as its SHA-256, compared in constant time, and revocable.
   - A node's name is the hub's record for its token, never what the node says.
   - The hub keeps its records in its own state directory on ghost001.
   - A browser keeps its client token in an HttpOnly, SameSite=Strict cookie, as the
     node's port does.
4. **Per-notebook grants.**
   - A client token carries grants: `(node, notebook namespace or *, read | write)`.
   - The hub checks every request against them. `/m/<node>/n/<namespace>/…` needs a grant
     for that notebook, and a write needs `write`.
   - A node-level path (`/api/home`, `/api/notebooks`) is answered only with what the grants
     cover; the hub filters the node's answer by notebook.
   - The node trusts what reaches it over its link. The hub decides, as in saarthi's
     ADR-0081, but per notebook rather than per node.
5. **Large answers do not hold up small ones.**
   - The hub gives each answer's stream a 256 KiB HTTP/2 window (`ANSWER_WINDOW`). At the
     relayed paths' 1 MB/s, a small request on the same link then waits behind about
     0.25 s of answer at most.
   - Measured with the built hub (RUN-20261214-rpmx34): on the hairpin, a small request
     behind 1 MB now takes 0.57 s instead of 2.5 s, and 1 MB moves at 1.02 MB/s instead of
     0.39.
   - Sending a client on a node's own machine to the node's port instead is not possible
     here: sandhi's forward hides who calls, so the hub cannot tell where a client is. The
     guide says to use the node's port on its own machine.
6. **What stays out for now:**
   - binary request bodies beyond the open message's text body (uploads), which will move
     on the answer request's reverse direction;
   - push notifications, which are saarthi's;
   - a second hub.

## Alternatives considered
- **Reverse HTTP/2**, the hub speaking HTTP/2 to the node over the node's connection.
  It is equal in round trips here, since the head travels in the open message. ank chose
  saarthi's pattern.
- **Embedding sandhi's iroh backend or tailnet crate.** Their libraries are shaped around
  sandhi's daemon and have no embedding API; using sandhi as the network needs none.
- **Authorizing per node, as saarthi does.** That is too coarse once a collaborator should
  see one project.

## Consequences
- The hub is one more service on ghost001, declared in neusis from a module this flake
  exports, as the node's is.
- The relay's speed is the network's. The paths measured were all relayed through DERP or
  a peer relay, at about 1 MB/s; a direct path would raise both alike.
- sandhi's reachability is the hub's. One direction failed for several minutes during the
  experiment. The node's backoff covers that, but the app should say when a node is not
  linked.
