# The node

A node is one `yajna` service per machine that serves every notebook on it, always on
(ADR-0049). Its home page shows all of them at once: every project with its active
phase, what is waiting for you, the agents at work, and what happened lately. Each entry
links into that notebook's own app.

```console
$ yajna node run
notebook: manthan -> /Users/you/workspace/manthan
notebook: yajna -> /Users/you/workspace/yajna
node on /Users/you/.local/state/yajna/serve.sock
node on http://127.0.0.1:7464/ (yajna node url gives the address that can write)
```

The notebooks are those in your registry, as `yajna repos` lists them. Each is served
under `/n/<namespace>/`, exactly as `yajna serve` serves one at `/`. The node listens in
two places:

- **The unix socket** (`serve.sock` in yajna's state directory, `--socket` to change it).
  Only you can open it, so everything works there, writes included, with no token. Other
  programs on the machine use it, such as saarthi's node while it moves onto this one.
- **A loopback port**, 7464 by default (`--port`; `--no-port` for the socket only), for a
  browser on this machine. Other users of the machine can reach a loopback port too, so
  every request needs the node's token, reading as much as writing. Open the address
  `yajna node url` prints once; the browser keeps the token in a cookie from then on:

  ```console
  $ yajna node url
  http://127.0.0.1:7464/?token=3f9c…
  ```

  The token is made once and kept in yajna's state directory, so the address stays the
  same when the service restarts. Without it the port answers 401.

## Always on

The flake ships a home-manager module that runs the node as a user service: a launchd
agent on macOS and a systemd user unit on Linux.

```nix
{
  inputs.yajna.url = "github:leoank/yajna";
  # in a home-manager configuration
  imports = [ inputs.yajna.homeManagerModules.node ];
  services.yajna-node.enable = true;
  # services.yajna-node.port = 7464;    # null: the socket only
  # services.yajna-node.socket = null;  # default: serve.sock in yajna's state directory
}
```

On macOS its output goes to `~/Library/Logs/yajna-node.log`. On Linux, `journalctl --user
-u yajna-node` shows it; give the user lingering if the node should run without a login.

A node is optional. The CLI, agents and git work the same with it stopped; it holds
caches, never the only copy of anything.

## Later: a hub

A hub will serve the notebooks of every machine you have, by talking to each machine's
node (ADR-0049). A prototype is being measured (EXP-20261214-g3c206): `yajna hub run`
takes nodes' links on one port, and `yajna node run --hub http://<hub>:7465
--hub-token-file <file>` dials it and holds the link; a client with a hub token reaches a
node at `/m/<node>/`. The network between them is sandhi's. Per-notebook rules, and the
design itself, come after the measurements.
