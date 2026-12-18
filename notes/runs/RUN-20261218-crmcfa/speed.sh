#!/bin/sh
# EXP-20261218-crmb4p, the rest of RUN-20261218-crmcfa after run.sh's builds: re-times the
# fat profile's crane dependencies (run.sh's timing, 3 130 s, was an outlier), then builds
# each profile's binary with an out-link (a GC root: run.sh's --no-link outputs were
# collected before its speed step) and times each on the report's 100 k-page notebook.
# Usage, from the repo root: BENCH_TMP=<run.sh's directory> notes/runs/RUN-20261218-crmcfa/speed.sh
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
tmp=$BENCH_TMP
quiet() {
  i=0
  while [ $i -lt 120 ]; do
    l=$(sysctl -n vm.loadavg 2>/dev/null | awk '{print $2}' || cut -d' ' -f1 /proc/loadavg)
    awk "BEGIN{exit !($l < 3)}" && return 0
    i=$((i + 1)); sleep 15
  done
}
now() { python3 -c 'import time; print(time.time())'; }
f="path:$tmp/flake"
quiet
load=$(sysctl -n vm.loadavg)
# the same derivation with one inert attribute more: a fresh build, cold (`nix build
# --rebuild` also checks the output is identical, and crane's dependency archive is not)
system=$(nix eval --impure --raw --expr builtins.currentSystem)
t0=$(now)
nix build --no-link --impure --expr "((builtins.getFlake \"$f\").packages.$system.fat-crane-deps).overrideAttrs { RETIME = \"$(date +%s)\"; }"
t1=$(now)
printf 'retime\tfat-crane-deps\t%.1f\tload %s\n' "$(python3 -c "print($t1 - $t0)")" "$load"
mkdir -p "$tmp/bins"
for p in fat thin off; do nix build -o "$tmp/bins/$p" "$f#$p"; done
nb="$tmp/p100000"; rm -rf "$nb" "$tmp"/cache-*; git init -q "$nb"
(cd "$nb" && YAJNA_AUTHOR=ank YAJNA_CACHE="$tmp/cache-init" "$tmp/bins/fat/bin/yajna" init project --namespace bench --author ank Bench >/dev/null 2>&1)
python3 -I "$repo/notes/runs/RUN-20261216-c0e283/gen.py" "$nb" 100000
for p in fat thin off; do
  quiet
  python3 -I "$here/speed.py" "$nb" "$p" "$tmp/bins/$p/bin/yajna"
done
