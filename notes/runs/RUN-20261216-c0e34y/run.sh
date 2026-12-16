#!/bin/sh
# EXP-20261216-c00qxp, RUN B: what a phase review costs as the history grows. Histories of
# 1 k, 100 k and 1 M commits (history.py through git fast-import), a project notebook on top,
# one phase with 20 claimed code commits and 20 notes commits that change its page, and its
# open review; measure.py times the inbox and the git under it, without and with a
# commit-graph. The yajna on PATH (0.54.0).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tmp=${BENCH_TMP:-$(mktemp -d)}
yajna --version; git --version
export YAJNA_AUTHOR=ank
for n in ${SIZES:-1000 100000 1000000}; do
  nb="$tmp/c$n"
  rm -rf "$nb" "$tmp/cache-c$n"; git init -q -b main "$nb"
  t0=$(date +%s)
  python3 -I "$here/history.py" "$n" | git -C "$nb" fast-import --quiet
  git -C "$nb" checkout -q main
  echo "history of $n commits in $(( $(date +%s) - t0 )) s; $(du -sh "$nb/.git" | cut -f1) of .git"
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
  python3 -I "$here/measure.py" "$nb" "c$n"
  [ -n "${BENCH_TMP:-}" ] || rm -rf "$nb"
done
[ -n "${BENCH_TMP:-}" ] || rm -rf "$tmp"
