#!/usr/bin/env bash
# Re-creates RUN-20261223-1g8ebt for EXP-20261223-1g8dz9: one whole lesson taught with `yajna learn` by a session on
# the machine's own saarthi node, at the root of a scratch notebook. Run from the repo root in the dev shell:
#   APP_TOKEN_FILE=<the app's client token> nix develop -c notes/runs/RUN-20261223-1g8ebt/run.sh
# It needs the program of RUN-20261222-ra198f (built here with cargo and protoc, or APP_BIN naming it), a hub at
# SAARTHI_HUB, and that hub's node on this machine (SAARTHI_NODE) with WORK under one of its spawn roots. WORK is
# outside any repository and is removed at the end, and every session the script starts is killed. It allows no
# permission request, and prints no token. It cannot control what the models say.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$PWD"
out="${YAJNA_RUN_DIR:-$here}/${OUT:-out}"
rm -rf "$out"; mkdir -p "$out"
export SAARTHI_HUB="${SAARTHI_HUB:-http://ghost001:7700}"
export APP_TOKEN_FILE="${APP_TOKEN_FILE:?set it to the file with the client token of the app}"
work="${WORK:-$HOME/workspace/.yj-learn-$$}"

if [ -z "${APP_BIN:-}" ]; then
  spike="$here/../RUN-20261222-ra198f/app"
  cargo build --release --manifest-path "$spike/Cargo.toml" --target-dir "$spike/target"
  APP_BIN="$spike/target/release/yajna-app-spike"
fi
export APP_BIN
if [ -z "${YAJNA_BIN:-}" ]; then
  cargo build -q --manifest-path "$root/tools/Cargo.toml" -p yajna
  YAJNA_BIN="$root/tools/target/debug/yajna"
fi
# a copy: the lesson goes on while the checkout is built again
mkdir -p "$work/bin"; cp "$YAJNA_BIN" "$work/bin/yajna"; export YAJNA_BIN="$work/bin/yajna"
trap 'python3 "$here/drive.py" kill "$out" || true; rm -rf "$work"' EXIT

nb="$work/notebook"; mkdir -p "$nb"; cd "$nb"
git init -q
"$YAJNA_BIN" init project --root . --author ada "Phases, a small tool" > /dev/null 2>&1
for f in docs/decisions/ADR-0047-a-phase-is-its-commits.md docs/rules/phases.md tools/yajna/src/phase.rs; do
  mkdir -p "$(dirname "$f")"; cp "$root/$f" "$f"
done
grep "ADR-0047" "$root/docs/decisions/README.md" >> docs/decisions/README.md   # a record has its row
cat > AGENTS.md <<'MD'
# Working in this repo

This repo holds a small tool and its own notebook. It is a `project`-shaped yajna repo (`yajna.toml`), so its work
is recorded the way yajna records everyone's: load the `yajna` skill.

- What landed and when goes in the log: `yajna log --author agent:<name> "..."`, one line per change.
- `yajna validate` must pass.
MD
git add -A
git -c user.name=run -c user.email=run@example.invalid commit -qm "the notebook before its lesson"
python3 "$here/drive.py" lesson "$out" "$nb"
