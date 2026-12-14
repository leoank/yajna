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

## The hub

A hub serves every machine's notebooks in one place (ADR-0050). Each machine's node dials it
and holds one link, so no machine opens a port to the network, and the hub relays a
browser's request for `/m/<node>/…` down that link. sandhi carries the link: the hub listens
on loopback on ghost001, where sandhi forwards `sandhi-ghost001.tail73031.ts.net:7465` to it.

On the hub's machine, issue a token for each node and for each device that will read:

```console
$ yajna hub token new node rogue
yn_5c1f…
$ yajna hub token new client phone --grant rogue:manthan:write --grant 'lgspark1:*:read'
yc_9a07…
$ yajna hub token list
3f1a09bc  node   rogue
8d22e410  client phone            rogue:manthan:write lgspark1:*:read
$ yajna hub token revoke 8d22e410
```

A token is shown once; the hub keeps only its SHA-256, in `tokens.json` in its state
directory, and reads it again when it changes, so an issue or a revocation takes effect at
once. A grant is `<node>:<notebook>:<read|write>`, with `*` for every node or notebook:
- a notebook's own pages and API need a grant on it, and a write needs `write`;
- the node's home page and its list of notebooks show only the notebooks granted;
- a write outside one notebook needs `<node>:*:write`.

Each node gets its token and dials the hub:

```console
$ yajna node run --hub http://sandhi-ghost001.tail73031.ts.net:7465 --hub-token-file ~/.config/yajna/hub-token
$ yajna node run --hub http://sandhi-ghost001.tail73031.ts.net:7465 --hub-token-file … \
    --hub-proxy-command 'sandhi connect %h %p'    # where sandhi has no TUN, as on a spark
```

A browser opens `http://<hub>/?token=<client token>` once and keeps the token in a cookie:
*All machines* lists the nodes it may reach, each opening that node's home page under
`/m/<node>/`.

The flake's `homeManagerModules.hub` runs the hub (`services.yajna-hub.enable = true;`), and
the node's module takes `services.yajna-node.hub.{url, tokenFile, proxyCommand}`.

What a relay costs was measured before it was built (EXP-20261214-g3c206):
- one round trip between hub and node per request;
- events unbuffered;
- the network's own rate;
- back within 2 s of either end restarting.
