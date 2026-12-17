#!/bin/sh
# EXP-20261217-cj6z69, RUN A: the acceptance's pages axis. The report's generator
# (RUN-20261216-c0e283/gen.py, seed 7) at 1 k, 10 k and 100 k pages, each timed by
# measure.py: the CLI's query commands, then `yajna serve` keeping the notebook. YAJNA_BIN
# names the binary timed (a release build of the commit under test), SIZES the sizes.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
gen="$here/../RUN-20261216-c0e283/gen.py"
bin=${YAJNA_BIN:-yajna}
tmp=${BENCH_TMP:-$(mktemp -d)}
"$bin" --version
for n in ${SIZES:-1000 10000 100000}; do
  nb="$tmp/p$n"
  rm -rf "$nb" "$tmp/cache-p$n"; git init -q "$nb"
  (cd "$nb" && YAJNA_AUTHOR=ank YAJNA_CACHE="$tmp/cache-p$n" "$bin" init project --namespace bench --author ank Bench >/dev/null 2>&1)
  t0=$(date +%s)
  python3 -I "$gen" "$nb" "$n"
  echo "generated $n in $(( $(date +%s) - t0 )) s; $(du -sh "$nb/notes" | cut -f1) of notes"
  YAJNA_BIN="$bin" python3 -I "$here/measure.py" "$nb" "p$n"
  [ -n "${BENCH_TMP:-}" ] || rm -rf "$nb" "$tmp/cache-p$n"
done
[ -n "${BENCH_TMP:-}" ] || rm -rf "$tmp"
