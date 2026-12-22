#!/usr/bin/env bash
# `yajna validate` before and after the tightened rules, over every notebook this machine
# knows (EXP-20261222-jthe4q). Prints counts only: a notebook's own problems are not this
# repo's to publish. The notebooks are read, never written; the index goes to a cache here.
#   run.sh [<rev before> <rev after>]
set -euo pipefail
before=${1:-4ba8d98} after=${2:-HEAD}
out=${YAJNA_RUN_DIR:-$(dirname "$0")}
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
build() { nix build --no-link --print-out-paths "git+file://$PWD?rev=$(git rev-parse "$1")#yajna"; }
build "$before" > "$tmp/before" & build "$after" > "$tmp/after" & wait
yajna repos | awk '$2 != "missing" {print $1, $3}' > "$tmp/repos"
while read -r name path; do
  for side in before after; do
    YAJNA_CACHE="$tmp/cache-$name-$side" "$(cat "$tmp/$side")/bin/yajna" --root "$path" validate \
      > "$tmp/$name.$side.out" 2> "$tmp/$name.$side.err" || true &
  done
done < "$tmp/repos"
wait
python3 - "$tmp" > "$out/counts.tsv" <<'PY'
import re, sys
from pathlib import Path
tmp = Path(sys.argv[1])
kinds = {"phase placement": "is not under its directory", "reference date": '"date"',
         "record without a row": "no row in", "row disagrees": "its row in README.md says",
         "row without a record": "which does not exist", "record without a status": "no `Status:`"}
notes = {"phase to close": "every item is ticked", "review of a done phase": "is done and its review",
         "quiet experiment": "its last run was"}
print("notebook", "problems before", "after", "new", "gone", *kinds, *notes, sep="\t")
for line in (tmp / "repos").read_text().splitlines():
    name = line.split()[0]
    read = lambda side, s: (tmp / f"{name}.{side}.{s}").read_text().splitlines()
    ok = re.compile(r"^ok: ")
    old, new = ({l for l in read(side, "out") if not ok.match(l)} for side in ("before", "after"))
    added, err = new - old, read("after", "err")
    print(name, len(old), len(new), len(added), len(old - new),
          *(sum(k in l for l in added) for k in kinds.values()),
          *(sum(l.startswith("note:") and k in l for l in err) for k in notes.values()), sep="\t")
PY
column -t -s $'\t' "$out/counts.tsv"
