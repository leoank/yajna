#!/bin/sh
# EXP-20261218-b9azzq: yajna built under Nix, each build cold in the store: as the repo
# builds it (buildRustPackage, the release profile), with the server unreachable
# (stub.py), and with crane (the dependencies in a derivation of their own, then yajna;
# then yajna again after a one-line change, on the same dependencies). A scratch flake on
# the repo's nixpkgs (flake.nix.in); each build waits until the 1-minute load is under 3.
# Run from the repo root.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
tmp=${BENCH_TMP:-$(mktemp -d)}
system=$(nix eval --impure --raw --expr builtins.currentSystem)
nixpkgs=$(python3 -c "import json; print(json.load(open('$repo/flake.lock'))['nodes']['nixpkgs']['locked']['rev'])")
echo "system $system, nixpkgs $nixpkgs, yajna $(git -C "$repo" rev-parse --short HEAD), $(sysctl -n hw.ncpu 2>/dev/null || nproc) cores"
rm -rf "$tmp/flake"; mkdir -p "$tmp/flake/now"
git -C "$repo" archive HEAD tools schema templates plugins | tar -x -C "$tmp/flake/now"
cp -R "$tmp/flake/now" "$tmp/flake/stub"; python3 -I "$here/stub.py" "$tmp/flake/stub"
cp -R "$tmp/flake/now" "$tmp/flake/touched"; echo "// a one-line change" >> "$tmp/flake/touched/tools/yajna/src/main.rs"
# a run of its own: nothing it builds is in the store yet
echo "// $(date +%s)" >> "$tmp/flake/now/tools/yajna-xet/src/lib.rs"
cp "$tmp/flake/now/tools/yajna-xet/src/lib.rs" "$tmp/flake/stub/tools/yajna-xet/src/lib.rs"
cp "$tmp/flake/now/tools/yajna-xet/src/lib.rs" "$tmp/flake/touched/tools/yajna-xet/src/lib.rs"
sed -e "s/@SYSTEM@/$system/g" -e "s/@NIXPKGS@/$nixpkgs/" "$here/flake.nix.in" > "$tmp/flake/flake.nix"
quiet() {
  i=0
  while [ $i -lt 120 ]; do
    l=$(sysctl -n vm.loadavg 2>/dev/null | awk '{print $2}' || cut -d' ' -f1 /proc/loadavg)
    awk "BEGIN{exit !($l < 3)}" && return 0
    i=$((i + 1)); sleep 15
  done
}
build() {
  quiet
  load=$(sysctl -n vm.loadavg 2>/dev/null || cat /proc/loadavg)
  t0=$(python3 -c 'import time; print(time.time())')
  nix build --no-link "path:$tmp/flake#$1"
  t1=$(python3 -c 'import time; print(time.time())')
  out=$(nix path-info "path:$tmp/flake#$1" 2>/dev/null || true)
  size=$( [ -n "$out" ] && [ -f "$out/bin/yajna" ] && wc -c < "$out/bin/yajna" | tr -d ' ' || echo -)
  printf '%s\t%.1f\tbinary %s bytes\tload %s\n' "$1" "$(python3 -c "print($t1 - $t0)")" "$size" "$load"
}
(cd "$tmp/flake" && nix flake lock 2>/dev/null)
for p in now stub crane-deps crane crane-touched; do build "$p"; done
[ -n "${BENCH_TMP:-}" ] || rm -rf "$tmp"
