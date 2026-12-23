#!/usr/bin/env bash
# Re-creates RUN-20261222-q646wh for EXP-20261222-q5wbnn: one lesson on why a phase is a set of
# commits, taught by a Claude Code session that saarthi spawns on this machine, through a mock of
# the lesson CLI (`learn`, beside this script), to a simulated learner. Run from the repo root,
# inside the dev shell, at the commit recorded on the run page:
#   nix develop -c notes/runs/RUN-20261222-q646wh/run.sh
# It needs `saarthi ctl` set up for a hub, a node of that hub on this machine (SAARTHI_NODE) with
# the repo under one of its spawn roots, and python3. It reads the repo and writes only under its
# own directory; the two sessions it starts are killed when it ends.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
out="${YAJNA_RUN_DIR:-$here}/out"
rm -rf "$out"
mkdir -p "$out/teacher/.claude" "$out/learner/.claude"

# 1. Inputs. The teacher and the learner are model aliases, so the models behind them are whatever
#    Claude Code serves on the day: versions.txt records what ran.
export LEARN_DIR="$out"
export LEARN_ROOT="$PWD"
export LEARN_WAIT_S="${LEARN_WAIT_S:-45}"     # the teacher's wait, shortened from minutes so a gap fits in a run
export AWAY_S="${AWAY_S:-100}"                # each of the learner's absences, longer than the wait
export AWAY_AT="${AWAY_AT:-2,4}"              # on the second and fourth questions of the teaching stage
export TEACHER_MODEL="${TEACHER_MODEL:-opus}"
export LEARNER_MODEL="${LEARNER_MODEL:-haiku}"
export SAARTHI_NODE="${SAARTHI_NODE:-$(hostname -s)}"

cat > "$out/meta.json" <<'JSON'
{"goal": "Why is a phase's work a set of commits, and not everything from its start to its end? I want to understand what `yajna phase claim` is for.",
 "sources": ["docs/decisions/ADR-0047-a-phase-is-its-commits.md", "docs/rules/phases.md", "tools/yajna/src/phase.rs"]}
JSON

# The teacher's directory: the command by a name a rule can allow, and the rule. A session saarthi
# spawns has the node's environment, not this script's, so what `learn` needs is written into it.
cat > "$out/teacher/learn" <<SH
#!/bin/sh
LEARN_DIR="$out" LEARN_ROOT="$PWD" LEARN_WAIT_S="$LEARN_WAIT_S" LEARN_CMD=./learn exec "$(command -v python3)" "$here/learn" "\$@"
SH
chmod +x "$out/teacher/learn"
echo '{"permissions": {"allow": ["Bash(./learn:*)", "Read", "Grep", "Glob"]}}' > "$out/teacher/.claude/settings.json"
echo '{"permissions": {"deny": ["Bash", "Read", "Edit", "Write", "Glob", "Grep", "WebFetch", "WebSearch", "Agent", "Skill"]}}' > "$out/learner/.claude/settings.json"

{ claude --version; saarthi --version; } > "$out/versions.txt" 2>&1 || true

# 2. The lesson, and its numbers as one ===RESULT=== line.
python3 "$here/drive.py" | tee "$out/run.log"

rm -rf "$out/teacher/.claude" "$out/learner/.claude"
