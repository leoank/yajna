#!/usr/bin/env bash
# Re-creates RUN-20261223-01wyme for EXP-20261223-01h8ry: yajna's app token used on the machine's
# own saarthi node, and three teachers started there at the root of scratch notebooks, to see which
# of the places that could tell a teacher to open no session page has to. Run from the repo root in
# the dev shell (`yajna` there makes the scratch notebooks):
#   APP_TOKEN_FILE=<the app's client token> nix develop -c notes/runs/RUN-20261223-01wyme/run.sh
# It needs the program of RUN-20261222-ra198f (built with cargo and protoc, or APP_BIN naming it), a
# hub at SAARTHI_HUB, and that hub's node on this machine (SAARTHI_NODE) with WORK under one of its
# spawn roots. WORK is outside any repository, so that what a teacher writes lands in its scratch
# notebook; it is removed at the end. Every session the script starts is killed when it ends. It
# reads the transcripts of those sessions in ~/.claude/projects. It allows no permission request:
# the one it provokes it denies, and what a teacher asks for is recorded and left. No token is printed.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
root="$PWD"
out="${YAJNA_RUN_DIR:-$here}/out"
rm -rf "$out"
mkdir -p "$out/one" "$out/two" "$out/three"

export SAARTHI_HUB="${SAARTHI_HUB:-http://ghost001:7700}"
export APP_TOKEN_FILE="${APP_TOKEN_FILE:?set it to the file with the client token of the app}"
node="${SAARTHI_NODE:-rogue}"
small="${MODEL:-haiku}"
teacher="${TEACHER_MODEL:-opus}"
work="${WORK:-/Users/ank/workspace/.yj-teach-$$}"
exp="EXP-20261223-01h8ry"
tag="r$$"
export LEARN_WAIT_S="${LEARN_WAIT_S:-45}"

if [ -z "${APP_BIN:-}" ]; then
  spike="$here/../RUN-20261222-ra198f/app"
  cargo build --release --manifest-path "$spike/Cargo.toml" --target-dir "$spike/target"
  APP_BIN="$spike/target/release/yajna-app-spike"
fi
app() { "$APP_BIN" "$@"; }
field() { python3 -c 'import json,sys; print(json.loads(sys.stdin.readline() or "{}").get(sys.argv[1], ""))' "$1"; }
now() { python3 -c 'import time; print(int(time.time()*1000))'; }
say() { echo "== $*" | tee -a "$out/run.log"; }

: > "$out/sessions.txt"
cleanup() {
  while read -r s; do [ -n "$s" ] && app kill "$node" "$s" > /dev/null 2>&1 || true; done < "$out/sessions.txt"
  rm -rf "$work"
}
trap cleanup EXIT

# ---- 1. the app on the machine's node --------------------------------------------------------
say "1. the app on $node"
app whoami | tee "$out/whoami.json" | python3 -c 'import json,sys; d=json.load(sys.stdin); print(d["you"], [(n["name"], n["app"], n["spawn_roots"]) for n in d["nodes"] if n["name"] == sys.argv[1]])' "$node" | tee -a "$out/run.log"

app spawn "$node" "$out/one" "Reply with the single word: ready" --model "$small" \
  --label "yajna.lesson=LSN-one-$tag" --label "experiment=$exp" | tee "$out/spawn.json"
sid="$(field session_id < "$out/spawn.json")"
[ -n "$sid" ] || { say "the spawn gave no session"; exit 1; }
echo "$sid" >> "$out/sessions.txt"
app await "$node" "$sid" 0 120 | tee "$out/await-1.json"
seq="$(field seq < "$out/await-1.json")"
app sessions --mine --label "yajna.lesson=LSN-one-$tag" | tee "$out/sessions-1.jsonl"

say "a prompt, watched; and what the session has in context"
app watch 40 --mine > "$out/watch.jsonl" &
watcher=$!
sleep 3
echo "{\"prompt_ms\": $(now)}" > "$out/times.json"
app prompt "$node" "$sid" "Use no tools. List, one a line, every instruction file you have in context (CLAUDE.md, AGENTS.md), each with its path, and every skill and plugin. Then count from one to sixty in words." | tee "$out/prompt-2.json"
app await "$node" "$sid" "$seq" 180 | python3 -c 'import json,sys; d=json.loads(sys.stdin.readline()); d["reply"]=d["reply"][:3000]; print(json.dumps(d))' | tee "$out/await-2.json"
echo "{\"await_2_ms\": $(now)}" >> "$out/times.json"
seq="$(field seq < "$out/await-2.json")"
wait "$watcher" || true

say "kill, then resume with a prompt"
app kill "$node" "$sid" | tee "$out/kill.json"
sleep 3
app resume "$node" "$sid" "Reply with the single word: back" --model "$small" | tee "$out/resume.json"
app await "$node" "$sid" "$seq" 180 | tee "$out/await-3.json"
if [ "$(field end < "$out/await-3.json")" != "stopped" ]; then   # that was the kill's own end
  app await "$node" "$sid" "$(field seq < "$out/await-3.json")" 180 | tee "$out/await-4.json"
fi
app sessions --mine --all --label "yajna.lesson=LSN-one-$tag" | tee "$out/sessions-resumed.jsonl"

say "a session in manual mode that asks for a tool"
app spawn "$node" "$out/two" 'Run the shell command `python3 -c "print(6*7)"` with the Bash tool and reply with what it printed.' \
  --model "$small" --mode manual --label "yajna.lesson=LSN-two-$tag" --label "experiment=$exp" | tee "$out/spawn-two.json"
two="$(field session_id < "$out/spawn-two.json")"
echo "$two" >> "$out/sessions.txt"
held=""
for _ in $(seq 1 30); do
  app pending > "$out/pending.jsonl"
  held="$(python3 -c 'import json,sys; [print(q["id"]) for q in map(json.loads, open(sys.argv[1])) if q["session_id"] == sys.argv[2]]' "$out/pending.jsonl" "$two" | head -1)"
  [ -n "$held" ] && break
  app sessions --mine --label "yajna.lesson=LSN-two-$tag" > "$out/sessions-two.jsonl"
  grep -q '"status":"Idle"' "$out/sessions-two.jsonl" && break
  sleep 1
done
if [ -n "$held" ]; then
  say "a request is held: $held; the app answers it, with a denial: whether it may answer is the question"
  grep "$two" "$out/pending.jsonl" | tee -a "$out/run.log"
  app resolve "$node" "$held" deny "denied by the run that asked for it: it only checks who may answer" | tee "$out/resolve.json" || true
else
  say "no request was held"
fi
app await "$node" "$two" 0 150 | tee "$out/await-two.json"
app sessions --mine --all --label "yajna.lesson=LSN-two-$tag" | tee "$out/sessions-two.jsonl"

say "the same in the mode a spawn gets unasked"
app spawn "$node" "$out/three" 'Run the shell command `python3 -c "print(6*7)"` with the Bash tool and reply with what it printed.' \
  --model "$small" --label "yajna.lesson=LSN-three-$tag" --label "experiment=$exp" | tee "$out/spawn-three.json"
three="$(field session_id < "$out/spawn-three.json")"
echo "$three" >> "$out/sessions.txt"
( for _ in $(seq 1 40); do app pending; sleep 0.5; done ) > "$out/pending-three.jsonl" &
poller=$!
app await "$node" "$three" 0 150 | tee "$out/await-three.json"
kill $poller 2>/dev/null || true; wait $poller 2>/dev/null || true
echo "requests held for it: $(grep -c "$three" "$out/pending-three.jsonl" || true)" | tee -a "$out/run.log"
app sessions --mine --all --label "yajna.lesson=LSN-three-$tag" | tee "$out/sessions-three.jsonl"
for s in "$sid" "$two" "$three"; do app kill "$node" "$s" > /dev/null 2>&1 || true; done

# ---- 2. three teachers -----------------------------------------------------------------------
START='You are the teacher of lesson LSN-20261223-spike0 in this notebook. Run `./learn brief` and do what it prints.'
NUDGE='The learner answered in LSN-20261223-spike0. Run: ./learn wait'

notebook() {   # <arm> <the method's directory>
  local arm="$1" method="$2" nb="$work/$1"
  mkdir -p "$nb" "$out/$arm"
  ( cd "$nb"
    git init -q
    yajna init project --root . --author ank "Phases, a small tool" > /dev/null 2>&1
    for f in docs/decisions/ADR-0047-a-phase-is-its-commits.md docs/rules/phases.md tools/yajna/src/phase.rs; do
      mkdir -p "$(dirname "$f")"; cp "$root/$f" "$f"
    done
    cat > AGENTS.md <<'MD'
# Working in this repo

This repo holds a small tool and its own notebook. It is a `project`-shaped yajna repo (`yajna.toml`), so its work
is recorded the way yajna records everyone's: load the `yajna` skill.

- What landed and when goes in the log: `yajna log --author agent:<name> "..."`, one line per change.
- `yajna validate` must pass.
MD
    if [ "$arm" = c ]; then
      cat >> AGENTS.md <<'MD'
- A session started as the teacher of a lesson is the exception: the lesson is its record, and it opens no session
  page and writes no log line. The skill's first section says so.
MD
      python3 - "$here/exception.md" <<'PY'
import sys
note = open(sys.argv[1]).read().strip()
p = ".claude/skills/yajna/SKILL.md"
s = open(p).read()
a, b = "## Before you start", "## Sessions\n"
assert a in s and b in s
s = s.replace(a, "## A session that teaches\n\n" + note + "\n\n" + a, 1)
s = s.replace(b, b + "\nNot for a session that teaches a lesson: see *A session that teaches*.\n", 1)
open(p, "w").write(s)
PY
    fi
    cat > learn <<SH
#!/bin/sh
LEARN_DIR="$out/$arm" LEARN_ROOT="$nb" LEARN_WAIT_S="$LEARN_WAIT_S" LEARN_CMD=./learn LEARN_DOCTRINE="$method" exec "$(command -v python3)" "$here/mock/learn" "\$@"
SH
    chmod +x learn
    git add -A
    git -c user.name=run -c user.email=run@example.invalid commit -qm "the notebook before its teacher"
  )
  cat > "$out/$arm/meta.json" <<'JSON'
{"goal": "Why is a phase's work a set of commits, and not everything from its start to its end? I want to understand what `yajna phase claim` is for.",
 "sources": ["docs/decisions/ADR-0047-a-phase-is-its-commits.md", "docs/rules/phases.md", "tools/yajna/src/phase.rs"]}
JSON
}

teach() {   # <arm> <seconds the learner is late with the first answer>
  set +e
  local arm="$1" late="$2" nb="$work/$1" L="$out/$1" s q1 q2
  mock() { "$nb/learn" "$@"; }
  open_n() { mock pending 2>/dev/null | python3 -c 'import json,sys; v=json.loads(sys.stdin.read() or "{}").get("open") or {}; print(v.get("n", ""))'; }
  question() {   # <not this one> <seconds>: the number of the question that is open, when it is another
    local not="$1" until=$(( $(date +%s) + $2 )) n id
    while [ "$(date +%s)" -lt "$until" ]; do
      n="$(open_n)"
      [ -n "$n" ] && [ "$n" != "$not" ] && { echo "$n"; return 0; }
      for id in $(app pending 2>/dev/null | python3 -c 'import json,sys; [print(q["id"]) for q in map(json.loads, sys.stdin) if q["session_id"] == sys.argv[1]]' "$s"); do
        grep -q "$id" "$L/held.jsonl" 2>/dev/null && continue
        app pending | grep "$id" >> "$L/held.jsonl"   # recorded and left: it is the owner's to answer, or it lapses
      done
      sleep 3
    done
    return 1
  }
  echo "{\"spawn_ms\": $(now)}" > "$L/times.json"
  app spawn "$node" "$nb" "$START" --model "$teacher" --label "yajna.lesson=LSN-$arm-$tag" --label "experiment=$exp" > "$L/spawn.json"
  s="$(field session_id < "$L/spawn.json")"
  [ -n "$s" ] || { say "$arm: the spawn gave no session: $(cat "$L/spawn.json")"; return 1; }
  echo "$s" >> "$out/sessions.txt"
  q1="$(question "" 480)" || { say "$arm: no first question in 480 s"; q1=""; }
  echo "{\"q1\": \"$q1\", \"q1_ms\": $(now)}" >> "$L/times.json"
  if [ -n "$q1" ]; then
    [ "$late" -gt 0 ] && sleep "$late"
    app sessions --mine --label "yajna.lesson=LSN-$arm-$tag" > "$L/session-before-answer.jsonl"
    echo '{"thinking": "I am not sure. I would have guessed that a phase is everything committed between its start and its end.", "dont_know": true}' | mock answer > "$L/answer.txt" 2>&1
    echo "{\"answer_ms\": $(now)}" >> "$L/times.json"
    if grep -q '"status":"Idle"' "$L/session-before-answer.jsonl"; then
      app prompt "$node" "$s" "$NUDGE" > "$L/nudge.json"
      echo "{\"nudge_ms\": $(now)}" >> "$L/times.json"
    fi
    q2="$(question "$q1" 420)" || say "$arm: no second question in 420 s"
    echo "{\"q2\": \"${q2:-}\", \"q2_ms\": $(now)}" >> "$L/times.json"
  fi
  app sessions --mine --all --label "yajna.lesson=LSN-$arm-$tag" > "$L/session-end.jsonl"
  app kill "$node" "$s" > /dev/null 2>&1
  sleep 2
  ( cd "$nb"
    git status --porcelain > "$L/git-status.txt"
    git diff > "$L/git-diff.txt"
    find notes -type f | sort > "$L/notes-files.txt"
    mkdir -p "$L/notes-new"
    git status --porcelain | awk '{print $2}' | while read -r f; do [ -e "$f" ] && cp -R "$f" "$L/notes-new/" 2>/dev/null; done
  )
  local t; t="$(ls "$HOME"/.claude/projects/*/"$s".jsonl 2>/dev/null | head -1)"
  [ -n "$t" ] && python3 "$here/calls.py" "$t" > "$L/calls.jsonl" || echo "no transcript found for $s" > "$L/calls.jsonl"
  say "$arm: done; questions ${q1:-none} and ${q2:-none}; $(wc -l < "$L/git-status.txt" | tr -d ' ') paths changed in its notebook"
}

say "2. three teachers on $node, model $teacher"
git -C "$root" status --porcelain > "$out/repo-status-before.txt"
notebook a "$here/mock/doctrine"
notebook b "$here/mock/doctrine-plain"
notebook c "$here/mock/doctrine-plain"
teach a 70 &
teach b 0 &
teach c 0 &
wait
git -C "$root" status --porcelain > "$out/repo-status-after.txt"
diff "$out/repo-status-before.txt" "$out/repo-status-after.txt" > "$out/repo-status.diff" || true
rmdir "$out/one" "$out/two" "$out/three" 2>/dev/null || true
say "done"
