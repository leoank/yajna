#!/bin/sh
# Link cuts for EXP-20261214-g3c206, again after the backoff fix (RUN-20261214-mqpdce's script): the hub on ghost001, rogue's node linked over sandhi.
# 1. the hub killed and started again after 5 s: how long until rogue's node answers through
#    it again; 2. the node killed and started again: how long until it answers. Five each.
set -eu
: "${YAJNA_BIN_LINUX:?the aarch64-linux yajna}"
hub=sandhi-ghost001.tail73031.ts.net:7465
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
node_tok=$(openssl rand -hex 24); client_tok=$(openssl rand -hex 24)
printf 'rogue %s\n' "$node_tok" > "$tmp/nodes"; echo "$client_tok" > "$tmp/clients"; echo "$node_tok" > "$tmp/token"
scp -q "$tmp/nodes" "$tmp/clients" ghost001:/tmp/
start_hub() { ssh ghost001 "nohup $YAJNA_BIN_LINUX/bin/yajna hub run --listen 127.0.0.1:7465 --node-tokens /tmp/nodes --client-tokens /tmp/clients >> /tmp/yajna-hub.log 2>&1 &"; }
stop_hub() { ssh ghost001 'pkill -f "yajna hub run --listen 127.0.0.1:7465"' || true; }
bin=$(nix build .#yajna --no-link --print-out-paths)/bin/yajna
start_node() { "$bin" node run --no-port --socket "$tmp/n.sock" --hub "http://$hub" --hub-token-file "$tmp/token" >> "$tmp/node.log" 2>&1 & echo $! > "$tmp/node.pid"; }
# seconds until rogue's node answers through the hub, polling every 100 ms
until_up() {
  python3 -I - "$hub" "$client_tok" <<'PY'
import sys, time, urllib.request
hub, tok = sys.argv[1], sys.argv[2]
t0 = time.time()
while time.time() - t0 < 120:
    try:
        r = urllib.request.urlopen(urllib.request.Request(f"http://{hub}/m/rogue/api/info", headers={"Authorization": f"Bearer {tok}"}), timeout=5)
        if r.status == 200:
            print(f"{time.time() - t0:.2f}"); sys.exit()
    except Exception:
        pass
    time.sleep(0.1)
print("timeout")
PY
}
start_hub; sleep 2; start_node; echo "first link: $(until_up) s"
for i in 1 2 3 4 5; do
  stop_hub; sleep 5; start_hub; echo "hub restarted after 5 s: back in $(until_up) s"
done
for i in 1 2 3 4 5; do
  kill "$(cat "$tmp/node.pid")"; sleep 1; start_node; echo "node restarted: back in $(until_up) s"
done
kill "$(cat "$tmp/node.pid")" || true
stop_hub; ssh ghost001 'rm -f /tmp/nodes /tmp/clients /tmp/yajna-hub.log'
