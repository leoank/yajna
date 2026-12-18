#!/bin/sh
# EXP-20261218-crmb4p: yajna built under Nix with three release profiles: fat (lto = true,
# codegen-units = 1, as now), thin (lto = "thin", codegen-units = 16), off (lto = false,
# codegen-units = 16); each cold as the repo's package and with crane (dependencies, yajna,
# yajna after a one-line change), wall time and binary size; then each binary's speed on
# the report's generated 100 k-page notebook (speed.py). A scratch flake on the repo's
# nixpkgs; each build waits until the 1-minute load is under 3. Run from the repo root.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../../.." && pwd)
tmp=${BENCH_TMP:-$(mktemp -d)}
system=$(nix eval --impure --raw --expr builtins.currentSystem)
nixpkgs=$(python3 -c "import json; print(json.load(open('$repo/flake.lock'))['nodes']['nixpkgs']['locked']['rev'])")
echo "system $system, nixpkgs $nixpkgs, yajna $(git -C "$repo" rev-parse --short HEAD), $(sysctl -n hw.ncpu 2>/dev/null || nproc) cores"
rm -rf "$tmp/flake"; mkdir -p "$tmp/flake"
stamp=$(date +%s)
for p in fat thin off; do
  git -C "$repo" archive HEAD tools schema templates plugins | (mkdir -p "$tmp/flake/$p" && tar -x -C "$tmp/flake/$p")
  case $p in
    fat) prof='lto = true\ncodegen-units = 1' ;;
    thin) prof='lto = "thin"\ncodegen-units = 16' ;;
    off) prof='lto = false\ncodegen-units = 16' ;;
  esac
  python3 - "$tmp/flake/$p/tools/Cargo.toml" "$prof" <<'PY'
import re, sys
p, prof = sys.argv[1], sys.argv[2].replace("\\n", "\n")
t = open(p).read()
t = re.sub(r"(\[profile\.release\]\n)(.*?)(\n\n)", lambda m: m.group(1) + "strip = true\n" + prof + m.group(3), t, count=1, flags=re.S)
open(p, "w").write(t)
PY
  # a run of its own: nothing it builds is in the store yet
  echo "// $stamp" >> "$tmp/flake/$p/tools/yajna-xet/src/lib.rs"
  cp -R "$tmp/flake/$p" "$tmp/flake/$p-touched"; echo "// a one-line change" >> "$tmp/flake/$p-touched/tools/yajna/src/main.rs"
  grep -A3 '^\[profile.release\]' "$tmp/flake/$p/tools/Cargo.toml" | tr '\n' ' '; echo
done
python3 -I "$here/flake.py" "$tmp/flake" "$system" "$nixpkgs" fat thin off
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
  printf 'build\t%s\t%.1f\tbinary %s bytes\tload %s\n' "$1" "$(python3 -c "print($t1 - $t0)")" "$size" "$load"
}
(cd "$tmp/flake" && nix flake lock 2>/dev/null)
for p in fat thin off; do
  for v in "" -crane-deps -crane -crane-touched; do build "$p$v"; done
done
# speed: the report's generator at 100 k pages, each profile's binary
nb="$tmp/p100000"; rm -rf "$nb"; git init -q "$nb"
fat=$(nix path-info "path:$tmp/flake#fat")/bin/yajna
(cd "$nb" && YAJNA_AUTHOR=ank YAJNA_CACHE="$tmp/cache-init" "$fat" init project --namespace bench --author ank Bench >/dev/null 2>&1)
python3 -I "$repo/notes/runs/RUN-20261216-c0e283/gen.py" "$nb" 100000
for p in fat thin off; do
  quiet
  python3 -I "$here/speed.py" "$nb" "$p" "$(nix path-info "path:$tmp/flake#$p")/bin/yajna"
done
[ -n "${BENCH_TMP:-}" ] || rm -rf "$tmp"
