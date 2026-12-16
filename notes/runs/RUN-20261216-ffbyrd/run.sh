#!/bin/sh
# EXP-20261216-fbm01a, the fallback: RUN-20261216-fbt1h7's run.sh makes the same 100 k-page
# notebook and prototype database (kept in BENCH_TMP), then fallback.py times maintained
# per-worktree counts, two search variants and membership per page on that database.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tmp=${BENCH_TMP:-$(mktemp -d)}
BENCH_TMP=$tmp sh "$here/../RUN-20261216-fbt1h7/run.sh" >/dev/null
python3 -I "$here/fallback.py" "$tmp/join.db"
[ -n "${BENCH_TMP:-}" ] || rm -rf "$tmp"
