#!/usr/bin/env bash
# the two rules of `yajna validate` that step 2.6 adds, malformed links and files among the pages
# without frontmatter, over every notebook this machine knows (EXP-20261222-jthe4q): with the
# day the first begins on, and with no such day. Counts only; the notebooks are read, never written.
#   run.sh [<rev>]
set -euo pipefail
rev=$(git rev-parse "${1:-HEAD}")
out=${YAJNA_RUN_DIR:-$(dirname "$0")}
tmp=$(cd "$(mktemp -d)" && pwd -P); trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/src"; git archive "$rev" | tar -x -C "$tmp/src"
sed -i.bak 's/const MALFORMED_FROM: &str = "[0-9-]*"/const MALFORMED_FROM: \&str = "0000"/' "$tmp/src/tools/yajna/src/validate.rs"
if cmp -s "$tmp/src/tools/yajna/src/validate.rs"{,.bak}; then echo "no MALFORMED_FROM at $rev" >&2; exit 1; fi
rm "$tmp/src/tools/yajna/src/validate.rs.bak"
build() { nix build --no-link --print-out-paths "$1#yajna"; }
build "git+file://$PWD?rev=$rev" > "$tmp/dated" & a=$!
build "path:$tmp/src" > "$tmp/undated" & b=$!
wait $a; wait $b
yajna repos | awk '$2 != "missing" {print $1, $3}' > "$tmp/repos"
while read -r name path; do
  for side in dated undated; do
    YAJNA_CACHE="$tmp/cache-$name-$side" "$(cat "$tmp/$side")/bin/yajna" --root "$path" validate \
      > "$tmp/$name.$side.out" 2> /dev/null || true &
  done
done < "$tmp/repos"
wait
count() { grep -c "$1" "$2" || true; }
{
  printf 'notebook\tproblems\tmalformed links\tof them in a log\tno frontmatter\tproblems, undated\tmalformed links\tof them in a log\n'
  while read -r name _; do
    row=$name
    for side in dated undated; do
      f="$tmp/$name.$side.out"
      row+=$'\t'$(grep -vcE '^ok: |^[0-9]+ problems? in ' "$f" || true)$'\t'$(count 'malformed link' "$f")
      row+=$'\t'$(count '^notes/log/.*malformed link' "$f")
      [ $side = dated ] && row+=$'\t'$(count 'no frontmatter, so it is not a page' "$f")
    done
    echo "$row"
  done < "$tmp/repos"
} > "$out/counts.tsv"
column -t -s $'\t' "$out/counts.tsv"
