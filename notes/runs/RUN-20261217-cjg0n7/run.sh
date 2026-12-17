#!/bin/sh
# EXP-20261217-cj6z69, RUN C: the node's home on this machine's real notebooks. A second node
# on its own socket and port, beside any node already running: its state (token) and cache
# in a scratch directory, the notebooks it serves from a copy of the user's registry
# (repos.toml) and their config; nothing of the running node's is read or written but the
# registry, copied. measure.py times /api/home and /api/home/waiting warm and after one
# line logged. YAJNA_BIN names the binary.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin=${YAJNA_BIN:-yajna}
tmp=${BENCH_TMP:-$(mktemp -d)}
"$bin" --version
mkdir -p "$tmp/state/yajna"
state=${XDG_STATE_HOME:-$HOME/.local/state}
[ -f "$state/yajna/repos.toml" ] && cp "$state/yajna/repos.toml" "$tmp/state/yajna/"
YAJNA_BIN="$bin" XDG_STATE_HOME="$tmp/state" YAJNA_CACHE="$tmp/cache" python3 -I "$here/measure.py" "$tmp"
[ -n "${BENCH_TMP:-}" ] || rm -rf "$tmp"
