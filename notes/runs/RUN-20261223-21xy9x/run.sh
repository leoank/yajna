#!/usr/bin/env bash
# Re-creates RUN-20261223-21xy9x for EXP-20261223-21xxc2: three whole lessons whose teachers yajna starts and wakes itself, on the machine's
# own saarthi node. It is also the check of tools/yajna/src/learn/driver/saarthi.rs, run again when that or the pinned
# commit of saarthi changes. Run from the repo root in the dev shell; it takes some fifteen minutes, ten of them an absence:
#   APP_TOKEN_FILE=<yajna's client token> nix develop -c notes/runs/RUN-20261223-21xy9x/run.sh
# It needs a hub at SAARTHI_HUB, that hub's node on this machine (SAARTHI_NODE) with WORK under one of its spawn roots, and the
# program of RUN-20261222-ra198f (built here, or APP_BIN naming it) for the learners' sessions and to end a teacher's. WORK is
# removed at the end and every session of the run is ended. ONLY names one or two of the lessons (ended away told), and with
# STOP_AFTER_FIFTH a lesson ends at the block after what happens to it. It allows no permission request and prints no token.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$PWD"
out="${YAJNA_RUN_DIR:-$here}/${OUT:-out}"
rm -rf "$out"; mkdir -p "$out"
export SAARTHI_HUB="${SAARTHI_HUB:-http://ghost001:7700}" SAARTHI_NODE="${SAARTHI_NODE:-rogue}"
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
# a copy: the lessons go on while the checkout is built again
mkdir -p "$work/bin" "$work/config/yajna"; cp "$YAJNA_BIN" "$work/bin/yajna"; export YAJNA_BIN="$work/bin/yajna"
cat > "$work/config/yajna/learn.toml" <<TOML
teacher = "saarthi"
hub = "$SAARTHI_HUB"
token_file = "$APP_TOKEN_FILE"
node = "$SAARTHI_NODE"
model = "${TEACHER_MODEL:-opus}"
TOML
trap 'python3 "$here/drive.py" kill "$out" || true; rm -rf "$work"' EXIT

notebook() {   # <name> <the record> <file>…
  local nb="$work/$1" adr="$2"; shift 2
  mkdir -p "$nb"; ( cd "$nb"
    git init -q
    "$YAJNA_BIN" init project --root . --author ada "A small tool" > /dev/null 2>&1
    for f in "$adr" "$@"; do mkdir -p "$(dirname "$f")"; cp "$root/$f" "$f"; done
    grep "$(basename "$adr")" "$root/docs/decisions/README.md" >> docs/decisions/README.md
    cat > AGENTS.md <<'MD'
# Working in this repo

This repo holds a small tool and its own notebook. It is a `project`-shaped yajna repo (`yajna.toml`), so its work
is recorded the way yajna records everyone's: load the `yajna` skill.

- What landed and when goes in the log: `yajna log --author agent:<name> "..."`, one line per change.
- `yajna validate` must pass.
MD
    git add -A
    git -c user.name=run -c user.email=run@example.invalid commit -qm "the notebook before its lesson" )
}
notebook ended docs/decisions/ADR-0047-a-phase-is-its-commits.md docs/rules/phases.md tools/yajna/src/phase.rs
notebook away docs/decisions/ADR-0044-counter-ids-under-a-lock-on-counters-yaml.md tools/yajna/src/vault.rs
notebook told docs/decisions/ADR-0061-a-merge-refuses-what-came-after-the-approval.md docs/rules/reviews.md tools/yajna/src/review/verdict.rs
for name in ${ONLY:-ended away told}; do python3 "$here/drive.py" lesson "$out" "$work" "$name" & done
wait
python3 "$here/drive.py" sum "$out"
