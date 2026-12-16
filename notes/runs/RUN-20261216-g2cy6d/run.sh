#!/bin/sh
# EXP-20261216-g2cy0z: a recursive notify watcher at 100 k files. The notebook from
# RUN-20261216-c0e283's gen.py (seed 7), a branch `other` changing CHECKOUT runs, the
# watchprobe built offline from notify 8.2.0, then watch.py's three scenarios.
# Needs cargo and `yajna` (for `yajna init project`) on PATH.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
tmp=${BENCH_TMP:-$(mktemp -d)}
n=${PAGES:-100000}
nb="$tmp/p$n"
uname -a
if [ ! -d "$nb/notes" ]; then
  rm -rf "$nb"; git init -q -b main "$nb"
  (cd "$nb" && YAJNA_AUTHOR=ank yajna init project --namespace bench --author ank Bench >/dev/null 2>&1)
  python3 -I "$here/../RUN-20261216-c0e283/gen.py" "$nb" "$n"
fi
git -C "$nb" checkout -q main
if ! git -C "$nb" rev-parse -q --verify other >/dev/null; then
  git -C "$nb" checkout -q -b other
  ls "$nb/notes/runs" | awk -v seed=5 -v k="${CHECKOUT:-5000}" 'BEGIN{srand(seed)} {a[NR]=$0} END{for(i=1;i<=k;i++){j=int(rand()*NR)+1; print a[j]}}' \
    | sort -u | while read -r f; do echo "changed on other" >> "$nb/notes/runs/$f"; done
  git -C "$nb" -c user.name=bench -c user.email=bench@example.invalid commit -qam "other"
  git -C "$nb" checkout -q main
fi
CARGO_TARGET_DIR="$tmp/target" cargo build -q --release --manifest-path "$here/watchprobe/Cargo.toml" \
  ${CARGO_OFFLINE:---offline}
mkdir -p "$tmp/work"
python3 -I "$here/watch.py" "$nb" "$tmp/target/release/watchprobe" "$tmp/work"
[ -n "${BENCH_TMP:-}" ] || rm -rf "$tmp"
