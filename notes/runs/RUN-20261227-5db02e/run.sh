#!/usr/bin/env bash
# Re-creates RUN-20261227-5db02e for EXP-20261225-rpfj9c: whole lessons whose teachers yajna starts and wakes itself, with the real claude, on
# the machine's own saarthi node. It is RUN-20261223-21xy9x's on saarthi 0.30, and the check of tools/yajna/src/learn/driver/saarthi.rs with
# a model, run again when that or the pinned commit of saarthi changes. From the repo root, some fifteen minutes, ten of them an absence:
#   nix develop -c notes/runs/RUN-20261227-5db02e/run.sh
# It needs what a lesson needs here, LEARN_TOML (~/.config/yajna/learn.toml), whose node is this machine and has WORK under one of its spawn
# roots, and `saarthi ctl` for the learners' sessions and to end a teacher's. WORK is removed at the end and every session of the run is
# ended. ONLY names one or two of the lessons (ended away told), and with STOP_AFTER_FIFTH a lesson ends at the block after what happens
# to it, in some five minutes. It allows no permission request and prints no token.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$PWD"
out="${YAJNA_RUN_DIR:-$here}/${OUT:-out}"
rm -rf "$out"; mkdir -p "$out"
config="${LEARN_TOML:-$HOME/.config/yajna/learn.toml}"
export SAARTHI_NODE="$(sed -n 's/^node *= *"\(.*\)".*/\1/p' "$config")"
work="${WORK:-$HOME/workspace/.yj-learn-$$}"
if [ -z "${YAJNA_BIN:-}" ]; then
  cargo build -q --manifest-path "$root/tools/Cargo.toml" -p yajna
  YAJNA_BIN="$root/tools/target/debug/yajna"
fi
# a copy: the lessons go on while the checkout is built again
mkdir -p "$work/bin" "$work/config/yajna"; cp "$YAJNA_BIN" "$work/bin/yajna"; export YAJNA_BIN="$work/bin/yajna"
cp "$config" "$work/config/yajna/learn.toml"
# the teachers run in the owner's environment, whose list of notebooks then names these
trap 'python3 "$here/drive.py" kill "$out" || true; for n in ended away told; do yajna repos forget "$n" > /dev/null 2>&1 || true; done; rm -rf "$work"' EXIT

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
