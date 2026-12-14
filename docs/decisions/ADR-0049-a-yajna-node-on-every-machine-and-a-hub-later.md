# ADR-0049: A yajna node on every machine, always on, with a home page; a yajna hub later

Status: accepted
Date: 2026-12-14
Amends: ADR-0036 (the per-user service, reached through saarthi)

## Context
ADR-0036 made `yajna serve --socket` one per-user service for every registered notebook.
saarthi's node started it on demand and its hub relayed the phone to it, and yajna was to
know nothing of hubs. On 2026-12-14 ank asked for more:
- a node that is always running and serves every project on the machine, with a home page;
- later, a hub that serves the notebooks of all his machines by talking to each node;
- the node should carry the event streams already planned.

ank chose that yajna has its own node and hub, as the first option below says. There can
be nodes with no saarthi on the machine, only yajna, and saarthi will move over time to
using yajna nodes in place of the yajna it embeds today. The node listens on its socket
and on a loopback port, and the user-service modules live in yajna for neusis to import.

## Decision
1. **`yajna node run` is the node.** It serves every notebook in the registry, under
   `/n/<namespace>/`, the way `serve --socket` does, in two places:
   - **The owner's unix socket** (default `serve.sock` in yajna's state directory, the path
     saarthi already uses), with no token, as in ADR-0036.
   - **A loopback port**, 7464 by default, behind a front door:
     - it answers only requests addressed to a loopback name;
     - reading needs nothing;
     - a write needs the node's token and an `Origin` naming the host, the same check
       as `--review`;
     - `/api/info` tells a viewer without the token that it can only read.

   The token is made once and kept 0600 in the state directory. `yajna node url` prints
   the address with it.
2. **A home page at the node's root.** `/api/info` says `node: true`, and the app then shows
   the home page instead of a notebook's overview.
   - `/api/home` gives every project with its active phase and progress, the newest log
     lines and commits, the agent sessions still open from the last two weeks, and the
     worktrees with uncommitted changes.
   - `/api/home/waiting` gives, for each notebook, what its inbox holds: branches to
     merge, reviews to sign or read, pages to approve and decisions to accept. It is a
     separate request because it reads every review's diff. On ank's machine it took
     5.4 s for eight notebooks, against 0.9 s for the rest.
3. **Always on through home-manager.** The flake exports `homeManagerModules.node`
   (`services.yajna-node.{enable, package, port, socket, path}`). It is a launchd agent
   (`KeepAlive`) on macOS and a systemd user unit (`Restart=on-failure`) on Linux,
   running `yajna node run`. neusis imports it; yajna does not depend on home-manager, and
   a check evaluates the module against stubs of the options it sets.
4. **Event streams live on the node.** The per-notebook streams (`/api/events`) are already
   reachable through it. The streams the roadmap planned for run metrics and agent
   sessions will be added there; they are a separate item of phase 3.
5. **A hub, later, is yajna's own.** It will serve every machine's notebooks by talking to
   each machine's node, with saarthi moving onto it rather than relaying through its own.
   Two things are open:
   - how the hub reaches nodes on other machines: over the tailnet, or by nodes calling
     the hub;
   - how a node knows the hub, since today a node never listens beyond loopback.

   These assumptions have not been checked, so they will be settled by an experiment
   before the hub is built.

## Alternatives considered
- **Keep saarthi as the hub, relaying to yajna's socket (ADR-0036 as it was).** A machine
  without saarthi would have no node. yajna would depend on another project for reaching
  its own notebooks, and saarthi would keep a second copy of yajna embedded.
- **Socket only.** A browser on the same machine could not reach the node without
  saarthi.
- **Listening on the tailnet now.** This needs authentication between machines that
  nobody has designed or tested; it waits for the hub's experiment.
- **One `/api/home` with everything.** Measured at 7.2 s on ank's machine, almost all of it
  in the inboxes; the split shows the page in under a second.

## Consequences
- **`serve --socket` and `node run` share the same socket path,** so only one runs at a
  time. `serve --socket` stays for saarthi's on-demand start until saarthi uses the node.
- **The home page reads every notebook on each load**: pages, logs, git and worktrees. It
  refreshes every 30 s, and the waiting counts every 60 s.
- **The app sends the token on reads too,** so a node's port can tell a viewer with the
  token from one without.

## Amendment, 2026-12-14: the port needs the token for reading too
saarthi's ADR-0052 kept its services off loopback because other users of a shared machine
can reach a loopback port. The node's open reads would have shown every notebook to them
on a shared Linux machine. Every request on the port now needs the token:
- in `X-Yajna-Token`;
- or as `?token=` on a GET, which sets an HttpOnly, SameSite=Strict `yajna_node` cookie so
  that a reload keeps working;
- or in that cookie.

A write must also carry an `Origin` naming the host. Without the token, the port answers
401. The socket is unchanged.
