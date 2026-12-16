#!/bin/sh
# EXP-20261216-fmvhvw: batched git for a phase review. The notebooks of RUN-20261216-c0e34y
# (history.py through git fast-import, then a phase with 20 claimed code commits, 20 notes
# commits and its review), built by the same steps; batched.py measures the yajna on PATH
# as the baseline (YAJNA_BINS, paths of the binaries to time; default the yajna on PATH) and
# the batched prototype, without and with a commit-graph.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tmp=${BENCH_TMP:-$(mktemp -d)}
yajna --version; git --version
export YAJNA_AUTHOR=ank
for n in ${SIZES:-1000 1000000}; do
  nb="$tmp/c$n"
  rm -rf "$nb" "$tmp/batched-cache-c$n.json" "$tmp/shim-c$n"; git init -q -b main "$nb"
  python3 -I "$here/../RUN-20261216-c0e34y/history.py" "$n" | git -C "$nb" fast-import --quiet
  git -C "$nb" checkout -q main
  (
    cd "$nb"
    git config user.name bench; git config user.email bench@example.invalid
    yajna init project --namespace bench --author ank Bench >/dev/null 2>&1
    yajna new phase "Bench phase" >/dev/null 2>&1
    git add -A; git commit -qm "notebook and its phase"
    pid=$(basename notes/phases/*.md | cut -c1-19)
    yajna phase start "$pid" >/dev/null
    git add -A; git commit -qm "start $pid"
    i=0
    while [ $i -lt 20 ]; do
      i=$((i + 1))
      echo "phase work $i" >> "src/f$((i * 37)).c"; git commit -qam "code $i"
      yajna phase claim "$pid" >/dev/null
      yajna log "step $i of [[$pid]]" >/dev/null
      git add -A; git commit -qm "notes $i"
    done
    yajna review open "$pid" >/dev/null
    git add -A; git commit -qm "review of $pid"
  )
  python3 -I "$here/batched.py" "$nb" "c$n"
  [ -n "${BENCH_TMP:-}" ] || rm -rf "$nb"
done
[ -n "${BENCH_TMP:-}" ] || rm -rf "$tmp"
