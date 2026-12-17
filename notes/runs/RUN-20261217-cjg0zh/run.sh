#!/bin/sh
# EXP-20261217-cj6z69, RUN B: the acceptance's commits axis. RUN-20261216-c0e34y's setup
# (history.py through git fast-import, a project notebook, one phase with 20 claimed code
# commits and 20 notes commits, its open review) at 1 k, 100 k and 1 M commits; measure.py
# times the CLI and then `yajna serve` keeping the notebook. YAJNA_BIN names the binary.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
hist="$here/../RUN-20261216-c0e34y/history.py"
bin=${YAJNA_BIN:-yajna}
tmp=${BENCH_TMP:-$(mktemp -d)}
"$bin" --version; git --version
export YAJNA_AUTHOR=ank
for n in ${SIZES:-1000 100000 1000000}; do
  nb="$tmp/c$n"
  rm -rf "$nb" "$tmp/cache-c$n"; git init -q -b main "$nb"
  export YAJNA_CACHE="$tmp/cache-c$n"
  t0=$(date +%s)
  python3 -I "$hist" "$n" | git -C "$nb" fast-import --quiet
  git -C "$nb" checkout -q main
  echo "history of $n commits in $(( $(date +%s) - t0 )) s; $(du -sh "$nb/.git" | cut -f1) of .git"
  (
    cd "$nb"
    git config user.name bench; git config user.email bench@example.invalid
    "$bin" init project --namespace bench --author ank Bench >/dev/null 2>&1
    "$bin" new phase "Bench phase" >/dev/null 2>&1
    git add -A; git commit -qm "notebook and its phase"
    pid=$(basename notes/phases/*.md | cut -c1-19)
    "$bin" phase start "$pid" >/dev/null
    git add -A; git commit -qm "start $pid"
    i=0
    while [ $i -lt 20 ]; do
      i=$((i + 1))
      echo "phase work $i" >> "src/f$((i * 37)).c"; git commit -qam "code $i"
      "$bin" phase claim "$pid" >/dev/null
      "$bin" log "step $i of [[$pid]]" >/dev/null
      git add -A; git commit -qm "notes $i"
    done
    "$bin" review open "$pid" >/dev/null
    git add -A; git commit -qm "review of $pid"
  )
  YAJNA_BIN="$bin" python3 -I "$here/measure.py" "$nb" "c$n"
  [ -n "${BENCH_TMP:-}" ] || rm -rf "$nb" "$tmp/cache-c$n"
done
[ -n "${BENCH_TMP:-}" ] || rm -rf "$tmp"
