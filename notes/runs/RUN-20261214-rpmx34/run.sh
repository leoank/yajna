#!/bin/sh
# The hairpin again with the built hub (ADR-0050): does a 256 KiB window on each answer's
# stream keep a small request behind 1 MB under 1 s? RUN-20261214-jtkv87 measured 2.5 s
# without one. The hub on ghost001 with tokens it issues in a fresh state directory, rogue's
# node linked over sandhi, the client on rogue; measure.py is jtkv87's.
set -eu
: "${YAJNA_BIN_LINUX:?the aarch64-linux yajna, built on ghost001}"
hub=sandhi-ghost001.tail73031.ts.net:7465
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
st=/tmp/yajna-hub-state
ssh ghost001 "rm -rf $st"
ssh ghost001 "$YAJNA_BIN_LINUX/bin/yajna hub token new node rogue --state $st 2>/dev/null" > "$tmp/node"
ssh ghost001 "$YAJNA_BIN_LINUX/bin/yajna hub token new client run --grant 'rogue:*:read' --state $st 2>/dev/null" > "$tmp/client"
chmod 600 "$tmp/node" "$tmp/client"
ssh ghost001 "nohup $YAJNA_BIN_LINUX/bin/yajna hub run --listen 127.0.0.1:7465 --state $st > /tmp/yajna-hub.log 2>&1 &"
bin=$(nix build .#yajna --no-link --print-out-paths)/bin/yajna
"$bin" node run --no-port --socket "$tmp/n.sock" --hub "http://$hub" --hub-token-file "$tmp/node" > "$tmp/node.log" 2>&1 &
node=$!
sleep 6
python3 -I notes/runs/RUN-20261214-jtkv87/measure.py --base "http://$hub/m/rogue" --token-file "$tmp/client" --label "via-hub-rogue-window" || echo "measure failed"
kill "$node" || true
ssh ghost001 "pkill -f '[y]ajna hub run --listen 127.0.0.1:7465'; cat /tmp/yajna-hub.log; rm -rf $st /tmp/yajna-hub.log"
