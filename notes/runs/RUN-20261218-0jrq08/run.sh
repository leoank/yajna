#!/bin/sh
# EXP-20261218-0jm6ws: cold release builds of yajna's dependencies as they are (full),
# without the server (cli) and without the data stores too (cli-nodata), twice each, then
# the real yajna crate once; wall times, and each build's --timings page kept beside this
# script. Each build waits until the machine's 1-minute load is under 3. Run in the dev
# shell (nix develop -c notes/runs/RUN-20261218-0jrq08/run.sh) from the repo root.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
tmp=${BENCH_TMP:-$(mktemp -d)}
cargo --version; uname -m; sysctl -n hw.ncpu 2>/dev/null || nproc
python3 -I "$here/variants.py" "$repo" "$tmp"
quiet() {
  i=0
  while [ $i -lt 120 ]; do
    l=$(sysctl -n vm.loadavg 2>/dev/null | awk '{print $2}' || cut -d' ' -f1 /proc/loadavg)
    awk "BEGIN{exit !($l < 3)}" && return 0
    i=$((i + 1)); sleep 15
  done
}
build() { # label, then cargo's arguments
  label=$1; shift
  quiet
  load=$(sysctl -n vm.loadavg 2>/dev/null || cat /proc/loadavg)
  t0=$(python3 -c 'import time; print(time.time())')
  cargo build --release -q --timings "$@"
  t1=$(python3 -c 'import time; print(time.time())')
  printf '%s\t%.1f\tload %s\n' "$label" "$(python3 -c "print($t1 - $t0)")" "$load"
}
for v in full cli cli-nodata; do
  for i in 1 2; do
    rm -rf "$tmp/target-$v"
    (cd "$tmp/$v" && build "$v deps, try $i" --target-dir "$tmp/target-$v")
    cp "$tmp/$v/target/cargo-timings/cargo-timing.html" "$here/timings-$v-$i.html" 2>/dev/null \
      || cp "$tmp/target-$v/cargo-timings/cargo-timing.html" "$here/timings-$v-$i.html" 2>/dev/null || true
  done
done
rm -rf "$tmp/target-yajna"
(cd "$repo/tools" && build "yajna, the whole build" -p yajna --target-dir "$tmp/target-yajna")
cp "$repo/tools/target/cargo-timings/cargo-timing.html" "$here/timings-yajna.html" 2>/dev/null \
  || cp "$tmp/target-yajna/cargo-timings/cargo-timing.html" "$here/timings-yajna.html" 2>/dev/null || true
python3 -I "$here/units.py" "$here/timings-yajna.html"
[ -n "${BENCH_TMP:-}" ] || rm -rf "$tmp"
