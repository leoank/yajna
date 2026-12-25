#!/usr/bin/env bash
# Re-creates RUN-20261225-sfcx6a for EXP-20261225-rnewsb: a lesson with a teacher that yajna starts, and a tangent gone off on while its first question
# is open, as the app does it. Some three minutes, two sessions of the machine's own account. From the repo root:
#   APP_TOKEN_FILE=<yajna's client token> nix develop -c notes/runs/RUN-20261225-sfcx6a/run.sh
# It needs a hub at SAARTHI_HUB and its node on this machine (SAARTHI_NODE) with WORK under one of its spawn roots. WORK is removed and the
# run's sessions are ended. YAJNA_BIN is the yajna to try, by default this checkout's.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; root="$PWD"
export OUT="${YAJNA_RUN_DIR:-$here}/out"; mkdir -p "$OUT"
hub="${SAARTHI_HUB:-http://ghost001:7700}" node="${SAARTHI_NODE:-rogue}"
token="${APP_TOKEN_FILE:?set it to the file with the client token of the app}"
work="${WORK:-$HOME/workspace/.yj-tangent-$$}"; mkdir -p "$work/nb" "$work/config/yajna"
[ -n "${YAJNA_BIN:-}" ] || { cargo build -q --manifest-path "$root/tools/Cargo.toml" -p yajna; YAJNA_BIN="$root/tools/target/debug/yajna"; }
printf 'teacher = "saarthi"\nhub = "%s"\ntoken_file = "%s"\nnode = "%s"\nmodel = "%s"\n' "$hub" "$token" "$node" "${MODEL:-opus}" > "$work/config/yajna/learn.toml"
# as a person at a terminal of their own
for v in $(env | grep -oE '^(CLAUDE|YAJNA_)[A-Za-z0-9_]*' || true); do [ "$v" = YAJNA_BIN ] || unset "$v"; done
export YAJNA_BIN XDG_CONFIG_HOME="$work/config" XDG_STATE_HOME="$work/state"
cd "$work/nb"; git init -q
"$YAJNA_BIN" init project --root . --author ada "A small cache" > /dev/null 2>&1
cat > cache.py <<'P'
"""A cache of parsed pages, kept by content."""
import hashlib

KEPT = {}


def parsed(text, parse):
    key = hashlib.sha1(text.encode()).hexdigest()
    if key not in KEPT:
        KEPT[key] = parse(text)
    return KEPT[key]
P
server=
finish() {
  kill $server 2>/dev/null || true
  # the sessions are these lessons' alone
  for s in $(sed -n 's/^session_id: *\([0-9a-f-]\{36\}\).*/\1/p' notes/lessons/LSN-*.md); do
    saarthi ctl --direct --hub "$hub" --token-file "$token" kill "$node" "$s" > /dev/null || echo "session $s was not ended" >&2
  done
  rm -rf "$OUT/lessons"; cp -R notes/lessons "$OUT/lessons"
  # pages of another notebook, not of this one
  for p in "$OUT"/lessons/*.md; do mv "$p" "$p.txt"; done
  rm -rf "$work"
}
trap finish EXIT
"$YAJNA_BIN" serve --review --port 0 > "$work/serve.log" 2>&1 & server=$!
until grep -q '^reviews, writable: ' "$work/serve.log"; do sleep 0.2; done
URL="$(sed -n 's/^reviews, writable: //p' "$work/serve.log")" python3 "$here/learner.py" | tee "$OUT/heard.jsonl"
