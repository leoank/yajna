#!/usr/bin/env bash
# The second half of RUN-20261223-e8g4f4: a lesson whose teacher fails at once, since its model does not exist, as an open page of
# the app hears of it from `yajna serve`. Some 20 s, no model is reached. Run as run.sh is, with the same variables; HOLD keeps the
# server up so many seconds more, and prints its address, to look at the lesson.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; root="$PWD"
out="${YAJNA_RUN_DIR:-$here}/out"; mkdir -p "$out"
hub="${SAARTHI_HUB:-http://ghost001:7700}" node="${SAARTHI_NODE:-rogue}"
token="${APP_TOKEN_FILE:?set it to the file with the client token of the app}"
work="${WORK:-$HOME/workspace/.yj-why-$$}"; mkdir -p "$work/nb" "$work/config/yajna"
[ -n "${YAJNA_BIN:-}" ] || { cargo build -q --manifest-path "$root/tools/Cargo.toml" -p yajna; YAJNA_BIN="$root/tools/target/debug/yajna"; }
printf 'teacher = "saarthi"\nhub = "%s"\ntoken_file = "%s"\nnode = "%s"\nmodel = "claude-no-such-model-1"\n' "$hub" "$token" "$node" > "$work/config/yajna/learn.toml"
# as a person at a terminal of their own
for v in $(env | grep -oE '^(CLAUDE|YAJNA_)[A-Za-z0-9_]*' || true); do [ "$v" = YAJNA_BIN ] || unset "$v"; done
export XDG_CONFIG_HOME="$work/config" XDG_STATE_HOME="$work/state"
cd "$work/nb"; git init -q
"$YAJNA_BIN" init project --root . --author ada "A small tool" > /dev/null 2>&1
server=
finish() {
  kill $server 2>/dev/null || true
  # the teacher's session is this lesson's alone
  local session; session="$(sed -n 's/^session_id: *\([0-9a-f-]*\).*/\1/p' notes/lessons/LSN-*.md)"
  [ -z "$session" ] || saarthi ctl --direct --hub "$hub" --token-file "$token" kill "$node" "$session" > /dev/null || echo "session $session was not ended" >&2
  rm -rf "$work"
}
trap finish EXIT
"$YAJNA_BIN" serve --review --port 0 > "$work/serve.log" 2>&1 & server=$!
until grep -q '^reviews, writable: ' "$work/serve.log"; do sleep 0.2; done
url="$(sed -n 's/^reviews, writable: //p' "$work/serve.log")"; at="${url%%/\?*}"
page="$("$YAJNA_BIN" learn start "Why does the tool exist?" 2> "$work/start.log" | tail -1)"
id="$(basename "$page" | grep -oE 'LSN-[0-9]+-[a-z0-9]{6}')"
[ -z "${HOLD:-}" ] || echo "open $url and the lesson $id"
# the events a page that shows the lesson gets
curl -sN --max-time 15 -H "x-yajna-token: ${url#*token=}" "$at/api/events?lesson=$id" | sed -un 's/^data: *//p' | grep --line-buffered '"teacher"' | tee "$out/lesson.jsonl" || true
sleep "${HOLD:-0}"
