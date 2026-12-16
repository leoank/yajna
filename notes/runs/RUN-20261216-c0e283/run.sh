#!/bin/sh
# EXP-20261216-c00qxp, RUN A: how yajna's operations grow with a notebook's pages. Generated
# project notebooks of 1 k, 10 k and 100 k pages (gen.py, seed 7), each timed by measure.py
# with the yajna on PATH (0.54.0); the index and site caches in the run's temp directory.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tmp=${BENCH_TMP:-$(mktemp -d)}
yajna --version
for n in ${SIZES:-1000 10000 100000}; do
  nb="$tmp/p$n"
  rm -rf "$nb"; git init -q "$nb"
  (cd "$nb" && YAJNA_AUTHOR=ank yajna init project --namespace bench --author ank Bench >/dev/null 2>&1)
  t0=$(date +%s)
  python3 -I "$here/gen.py" "$nb" "$n"
  echo "generated $n in $(( $(date +%s) - t0 )) s; $(du -sh "$nb/notes" | cut -f1) of notes"
  python3 -I "$here/measure.py" "$nb" "p$n"
done
[ -n "${BENCH_TMP:-}" ] || rm -rf "$tmp"
