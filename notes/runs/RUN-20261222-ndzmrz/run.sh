#!/usr/bin/env bash
# Twelve headless Claude Code sessions, three tasks under two skills, judged by x3.py. Costs tokens.
# From the repo root, with claude logged in: notes/runs/RUN-20261222-ndzmrz/run.sh
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); out="${YAJNA_RUN_DIR:-$here}"
work=$(mktemp -d); old=$(mktemp -d)
git show 2e9c717:plugins/yajna/skills/yajna/SKILL.md > "$old/SKILL.md"   # the skill before it was cut
new=$PWD/plugins/yajna/skills/yajna                                       # the core and its references
cd "$out" && python3 "$here/x3.py" "$old" "$new" "$work" "$@"
