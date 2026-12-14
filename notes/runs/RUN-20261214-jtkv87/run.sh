#!/bin/sh
# RUN-20261214-jtkv87: yajna's hub prototype relaying a node over sandhi (EXP-20261214-g3c206).
# From the yajna repo root on rogue, inside `nix develop`, once ghost001 forwards 7465 into
# sandhi. YAJNA_BIN_LINUX is the aarch64-linux yajna at the commit this run records, already
# in the remote stores (nix copy); tokens are made fresh for the run and removed after.
set -eu
dir=notes/runs/RUN-20261214-jtkv87
hub=sandhi-ghost001.tail73031.ts.net:7465
: "${YAJNA_BIN_LINUX:?the aarch64-linux yajna}"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
node_tok=$(openssl rand -hex 24); rogue_tok=$(openssl rand -hex 24); client_tok=$(openssl rand -hex 24)
printf 'lgspark1 %s\nrogue %s\n' "$node_tok" "$rogue_tok" > "$tmp/nodes"
echo "$client_tok" > "$tmp/clients"
echo "$rogue_tok" > "$tmp/rogue-token"
# the hub on ghost001, the node on lgspark1 (no notebooks needed: info, tick and bytes)
scp -q "$tmp/nodes" "$tmp/clients" ghost001:/tmp/
ssh ghost001 "nohup $YAJNA_BIN_LINUX/bin/yajna hub run --listen 127.0.0.1:7465 --node-tokens /tmp/nodes --client-tokens /tmp/clients > /tmp/yajna-hub.log 2>&1 &"
# a spark's store is in its proot home: the node runs through its launcher, in the
# foreground of an ssh session held for the run (proot waits for what it started, so a
# detached start never returns); it has no sandhi TUN, so it reaches the hub through
# `sandhi connect`
echo "$node_tok" | ssh lgspark1 "cat > /tmp/yajna-hub-token"
ssh lgspark1 "~/.neusis/hosts/lgspark1/bin/launcher -c 'exec $YAJNA_BIN_LINUX/bin/yajna node run --no-port --socket /tmp/yajna-node.sock --hub http://$hub --hub-token-file /tmp/yajna-hub-token --hub-proxy-command \"sandhi connect %h %p\"'" > "$tmp/spark-node.log" 2>&1 &
spark_ssh=$!
# rogue's own node, for the hairpin, from the release build of the same commit
rogue_bin=$(nix build .#yajna --no-link --print-out-paths)/bin/yajna
"$rogue_bin" node run --no-port --socket "$tmp/n.sock" --hub "http://$hub" --hub-token-file "$tmp/rogue-token" > "$tmp/rogue-node.log" 2>&1 &
rogue_node=$!
sleep 8
ssh ghost001 'cat /tmp/yajna-hub.log'
for node in lgspark1 rogue; do
  python3 -I "$dir/measure.py" --base "http://$hub/m/$node" --token-file "$tmp/clients" --label "via-hub-$node" || echo "measure: $node failed"
done
kill "$rogue_node" "$spark_ssh" || true
cat "$tmp/spark-node.log"
ssh lgspark1 "~/.neusis/hosts/lgspark1/bin/launcher -c 'pkill -f \"yajna node run --no-port --socket /tmp/yajna-node.sock\"'; rm -f /tmp/yajna-hub-token" || true
ssh ghost001 'cat /tmp/yajna-hub.log; pkill -f "yajna hub run --listen 127.0.0.1:7465"; rm -f /tmp/nodes /tmp/clients'
