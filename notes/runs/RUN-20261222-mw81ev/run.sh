#!/usr/bin/env bash
# what opening the app through a hub costs, before and after its files are kept (EXP-20261222-mw81y7)
#   run.sh [<before> <after>]
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); out=${YAJNA_RUN_DIR:-$here}
at() { echo "git+file://$PWD?rev=$(git rev-parse "$1")"; }
before=${1:-82da89b} after=${2:-b305e25}
build() { nix build --no-link --print-out-paths "$1"; }
build "$(at "$before")#yajna" > "$out/.before" & a=$!; build "$(at "$after")#yajna" > "$out/.after" & b=$!
screens=$(build "$(at "$after")#screens"); wait $a; wait $b
# the check's own Python and browser
python=$(grep -oE '/nix/store/[^ :"]*python3[^ :"]*-env/bin' "$screens/bin/yajna-screens" | head -1)
export PLAYWRIGHT_SKIP_VALIDATE_HOST_REQUIREMENTS=1 PYTHONDONTWRITEBYTECODE=1
export PLAYWRIGHT_BROWSERS_PATH=$(grep -oE '/nix/store/[^ "]*playwright-browsers[^ "]*' "$screens/bin/yajna-screens" | head -1)
{
  echo $'side\tvisit\tbytes\trequests\tms'
  for side in before after; do
    PATH=$(cat "$out/.$side")/bin:$python:$PATH "$python/python3" "$here/load.py" "$PWD" 2> /dev/null \
      | "$python/python3" -c "import json,sys
for l in sys.stdin: v=json.loads(l); print('$side', v['visit'], v['bytes'], v['requests'], v['ms'], sep='\t')"
  done
} > "$out/visits.tsv"
rm "$out/.before" "$out/.after"
column -t -s $'\t' "$out/visits.tsv"
