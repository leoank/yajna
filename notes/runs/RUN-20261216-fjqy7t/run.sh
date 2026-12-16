#!/bin/sh
# EXP-20261216-fjqymm: two writers on one index. A 10 k-page notebook from
# RUN-20261216-c0e283's gen.py (seed 7); each arm gets a fresh copy of it and a fresh index,
# then writers.py runs its editors, updaters and readers for SECONDS_PER_ARM (default 60);
# four arms, TRIALS times (default 3).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tmp=${BENCH_TMP:-$(mktemp -d)}
n=${PAGES:-10000}
nb="$tmp/p$n"
if [ ! -d "$nb/notes" ]; then
  rm -rf "$nb"; git init -q "$nb"
  (cd "$nb" && YAJNA_AUTHOR=ank yajna init project --namespace bench --author ank Bench >/dev/null 2>&1)
  python3 -I "$here/../RUN-20261216-c0e283/gen.py" "$nb" "$n"
fi
for trial in $(seq ${TRIALS:-3}); do
  for arm in ${ARMS:-rule no_racy no_txn_stat control}; do
    echo "trial $trial"
    rm -rf "$tmp/$arm"; cp -R "$nb" "$tmp/$arm"
    python3 -I "$here/writers.py" "$tmp/$arm" "$tmp/$arm.db" "$arm" "${SECONDS_PER_ARM:-60}"
    rm -rf "$tmp/$arm" "$tmp/$arm.db" "$tmp/$arm.db-wal" "$tmp/$arm.db-shm"
  done
done
[ -n "${BENCH_TMP:-}" ] || rm -rf "$tmp"
