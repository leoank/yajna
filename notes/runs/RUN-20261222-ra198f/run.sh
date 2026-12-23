#!/usr/bin/env bash
# Re-creates RUN-20261222-ra198f for EXP-20261222-r9v5yp: the calls the learn plan's driver needs,
# made to saarthi's hub as an app with tokens of its own, on a saarthi node the app embeds, by the
# small program in app/. Run from the repo root:
#   APP_TOKEN_FILE=<the app's client token> APP_NODE_TOKEN_FILE=<its node's token> \
#     notes/runs/RUN-20261222-ra198f/run.sh
# It needs cargo and protoc to build app/ (saarthi's dev shell has both; yajna's has no protoc), or
# APP_BIN naming the built binary; a hub that answers at SAARTHI_HUB, which knows the node's token
# as embedded in the client's app; and a Claude account of the hub's by name (CLAUDE_ACCOUNT). It
# writes under its own directory, and the node's state in a short directory under $TMPDIR (a
# socket's path is at most 103 bytes), removed at the end. The node is stopped and its sessions
# with it when the script ends. No token is printed.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
out="${YAJNA_RUN_DIR:-$here}/out"
rm -rf "$out"
mkdir -p "$out/one" "$out/two" "$out/three"

export SAARTHI_HUB="${SAARTHI_HUB:-http://ghost001:7700}"
export APP_TOKEN_FILE="${APP_TOKEN_FILE:?set it to the file with the client token of the app}"
export APP_NODE_TOKEN_FILE="${APP_NODE_TOKEN_FILE:?set it to the file with the token of the node of the app}"
node="@mine"
model="${MODEL:-haiku}"
account="${CLAUDE_ACCOUNT:-mrclmb}"
state="${TMPDIR:-/tmp/}yj-spike-$$"
lesson="LSN-00000000-sp$$"   # of this run alone: the hub keeps the sessions of earlier ones

if [ -z "${APP_BIN:-}" ]; then
  cargo build --release --manifest-path "$here/app/Cargo.toml" --target-dir "$here/app/target"
  APP_BIN="$here/app/target/release/yajna-app-spike"
fi
app() { "$APP_BIN" "$@"; }
field() { python3 -c 'import json,sys; print(json.loads(sys.stdin.readline() or "{}").get(sys.argv[1], ""))' "$1"; }
now() { python3 -c 'import time; print(int(time.time()*1000))'; }
say() { echo "== $*" | tee -a "$out/run.log"; }

say "the embedded node"
"$APP_BIN" node "$state" "$out" > "$out/node.jsonl" 2> "$out/node.log" &
node_pid=$!
trap 'kill -TERM $node_pid 2>/dev/null || true; wait $node_pid 2>/dev/null || true; rm -rf "$state"' EXIT
for _ in $(seq 1 200); do [ -s "$out/node.jsonl" ] && break; kill -0 $node_pid 2>/dev/null || break; sleep 0.1; done
[ -s "$out/node.jsonl" ] || { say "the node did not start"; tail -5 "$out/node.log"; exit 1; }
tee -a "$out/run.log" < "$out/node.jsonl"
ls -A "$state/claude" | tr '\n' ' ' | tee -a "$out/run.log"; echo

say "whoami"
app whoami | tee "$out/whoami.json" | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d["you"], [n["name"] for n in d["nodes"] if n["connected"]])' | tee -a "$out/run.log"

say "1. spawn, and its first turn"
app spawn "$node" "$out/one" "Reply with the single word: ready" --model "$model" --claude-token "$account" \
  --label "yajna.lesson=$lesson" --label experiment=EXP-20261222-r9v5yp | tee "$out/spawn.json"
sid="$(field session_id < "$out/spawn.json")"
[ -n "$sid" ] || { say "the spawn gave no session"; exit 1; }
app await "$node" "$sid" 0 120 | tee "$out/await-1.json"
seq="$(field seq < "$out/await-1.json")"
app sessions --mine --label "yajna.lesson=$lesson" | tee "$out/sessions-1.jsonl"

say "2. watch, a prompt, and a second prompt held while the first is worked on"
app watch 60 --mine > "$out/watch.jsonl" &
watcher=$!
sleep 3
echo "{\"prompt_ms\": $(now)}" > "$out/times.json"
app prompt "$node" "$sid" "Use no tools. First list, one a line, every instruction file (CLAUDE.md, AGENTS.md, with its path) and every skill and plugin you have in context. Then write a story of about 400 words about a lighthouse keeper." | tee "$out/prompt-2.json"
sleep 2
app prompt "$node" "$sid" "Now reply with the single word: second" --queue | tee "$out/prompt-3-queued.json"
app await "$node" "$sid" "$seq" 180 | python3 -c 'import json,sys; d=json.loads(sys.stdin.readline()); d["reply"]=d["reply"][:1500]; print(json.dumps(d))' | tee "$out/await-2.json"
echo "{\"await_2_ms\": $(now)}" >> "$out/times.json"
seq="$(field seq < "$out/await-2.json")"
app await "$node" "$sid" "$seq" 180 | tee "$out/await-3.json"
echo "{\"await_3_ms\": $(now)}" >> "$out/times.json"
seq="$(field seq < "$out/await-3.json")"
wait "$watcher" || true

say "3. kill, then resume with a prompt"
app kill "$node" "$sid" | tee "$out/kill.json"
sleep 3
app sessions --mine --all --label "yajna.lesson=$lesson" | tee "$out/sessions-killed.jsonl"
app prompt "$node" "$sid" "Reply with the single word: gone" | tee "$out/prompt-ended.json" || true
app resume "$node" "$sid" "Reply with the single word: back" --model "$model" | tee "$out/resume.json"
app await "$node" "$sid" "$seq" 180 | tee "$out/await-4.json"
seq2="$(field seq < "$out/await-4.json")"
if [ "$(field end < "$out/await-4.json")" != "stopped" ]; then   # that was the kill's own end
  app await "$node" "$sid" "$seq2" 180 | tee "$out/await-5.json"
  seq2="$(field seq < "$out/await-5.json")"
fi
app sessions --mine --all --label "yajna.lesson=$lesson" | tee "$out/sessions-resumed.jsonl"

say "4. a session in manual mode that asks for a tool"
app spawn "$node" "$out/two" 'Run the shell command `python3 -c "print(6*7)"` with the Bash tool and reply with what it printed.' \
  --model "$model" --claude-token "$account" --mode manual --label "yajna.lesson=$lesson-two" --label experiment=EXP-20261222-r9v5yp | tee "$out/spawn-two.json"
two="$(field session_id < "$out/spawn-two.json")"
held=""
for _ in $(seq 1 30); do
  app pending > "$out/pending.jsonl"
  held="$(python3 -c 'import json,sys; [print(q["id"]) for q in map(json.loads, open(sys.argv[1])) if q["session_id"] == sys.argv[2]]' "$out/pending.jsonl" "$two" | head -1)"
  [ -n "$held" ] && break
  app sessions --mine --label "yajna.lesson=$lesson-two" > "$out/sessions-two.jsonl"
  grep -q '"status":"Idle"' "$out/sessions-two.jsonl" && break
  sleep 1
done
if [ -n "$held" ]; then
  say "a request is held: $held; the app allows it"
  cat "$out/pending.jsonl" | tee -a "$out/run.log"
  app resolve "$node" "$held" allow | tee "$out/resolve.json"
else
  say "no request was held"
fi
app await "$node" "$two" 0 120 | tee "$out/await-two.json"
app sessions --mine --all --label "yajna.lesson=$lesson-two" | tee "$out/sessions-two.jsonl"

say "4b. the same in the mode a spawn gets unasked"
app spawn "$node" "$out/three" 'Run the shell command `python3 -c "print(6*7)"` with the Bash tool and reply with what it printed.' \
  --model "$model" --claude-token "$account" --label "yajna.lesson=$lesson-three" --label experiment=EXP-20261222-r9v5yp | tee "$out/spawn-three.json"
three="$(field session_id < "$out/spawn-three.json")"
( for _ in $(seq 1 40); do app pending; sleep 0.5; done ) > "$out/pending-three.jsonl" &
poller=$!
app await "$node" "$three" 0 120 | tee "$out/await-three.json"
kill $poller 2>/dev/null || true; wait $poller 2>/dev/null || true
echo "requests held for it: $(grep -c "$three" "$out/pending-three.jsonl" || true)" | tee -a "$out/run.log"
app sessions --mine --all --label "yajna.lesson=$lesson-three" | tee "$out/sessions-three.jsonl"

say "5. the node stops, and its sessions with it"
kill -TERM $node_pid; wait $node_pid 2>/dev/null || true
sleep 8
app whoami | python3 -c 'import json,sys; d=json.load(sys.stdin); print([(n["name"], n["connected"]) for n in d["nodes"] if n.get("app")])' | tee -a "$out/run.log"
app sessions --all --label experiment=EXP-20261222-r9v5yp | tee "$out/sessions-end.jsonl"

say "6. the node started again on its directory, and the first session resumed"
"$APP_BIN" node "$state" "$out" > "$out/node-2.jsonl" 2> "$out/node-2.log" &
node_pid=$!
for _ in $(seq 1 200); do [ -s "$out/node-2.jsonl" ] && break; kill -0 $node_pid 2>/dev/null || break; sleep 0.1; done
tee -a "$out/run.log" < "$out/node-2.jsonl"
sleep 1
app sessions --mine --all --label "yajna.lesson=$lesson" | tee "$out/sessions-restarted.jsonl"
app resume "$node" "$sid" "Which single word did you reply to my very first message? Reply with that word only." --model "$model" | tee "$out/resume-2.json"
app await "$node" "$sid" "$seq2" 180 | tee "$out/await-6.json"
if [ "$(field end < "$out/await-6.json")" != "stopped" ]; then   # that was the end the node's stop gave it
  app await "$node" "$sid" "$(field seq < "$out/await-6.json")" 180 | tee "$out/await-7.json"
fi
app sessions --mine --all --label "yajna.lesson=$lesson" | tee "$out/sessions-restarted-2.jsonl"
kill -TERM $node_pid; wait $node_pid 2>/dev/null || true
rmdir "$out/one" "$out/two" "$out/three" 2>/dev/null || true
