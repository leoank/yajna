"""EXP-20261218-b9azzq: make `yajna serve`, `yajna node` and `yajna hub` unreachable in a
copy of the source, so the release build's link-time optimisation drops the server's code:
the CLI-only binary's final step, without cutting the code apart. The server's crates are
still compiled (their cost is measured apart, RUN-20261218-0jrq08).

usage: python3 -I stub.py <copy of the repo>
"""
import sys

p = f"{sys.argv[1]}/tools/yajna/src/commands.rs"
t = open(p).read()
for call in ["crate::node::run(action)", "crate::node::hub(action)",
             "crate::serve::cmd_serve(vault, out.as_deref(), *port, *open, &[], false)",
             "crate::serve::cmd_serve_socket(socket)",
             "crate::serve::cmd_serve(vault, out.as_deref(), *port, *open, hosts, *review)"]:
    assert call in t, call
    t = t.replace(call, 'Err("not in this build".to_string())')
open(p, "w").write(t)
print("stubbed: serve, serve --socket, node, hub")
