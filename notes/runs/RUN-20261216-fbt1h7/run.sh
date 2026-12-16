#!/bin/sh
# EXP-20261216-fbm01a: D2's join at 100 k pages. The notebook comes from RUN-20261216-c0e283's
# gen.py (seed 7) unchanged; join.py loads a prototype content-keyed schema with seven
# worktree manifests and times the heavy readers and a replace. Needs `yajna` on PATH for
# `yajna init project` only.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tmp=${BENCH_TMP:-$(mktemp -d)}
n=${PAGES:-100000}
nb="$tmp/p$n"
if [ ! -d "$nb/notes" ]; then
  rm -rf "$nb"; git init -q "$nb"
  (cd "$nb" && YAJNA_AUTHOR=ank yajna init project --namespace bench --author ank Bench >/dev/null 2>&1)
  python3 -I "$here/../RUN-20261216-c0e283/gen.py" "$nb" "$n"
fi
rm -f "$tmp/join.db" "$tmp/join.db-wal" "$tmp/join.db-shm"
python3 -I "$here/join.py" "$nb" "$tmp/join.db"
[ -n "${BENCH_TMP:-}" ] || rm -rf "$tmp"
