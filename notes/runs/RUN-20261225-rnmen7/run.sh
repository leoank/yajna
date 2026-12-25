#!/usr/bin/env bash
# Re-creates RUN-20261225-rnmen7 for EXP-20261225-rnewsb: what a fork of a teacher knows and may do, made while the teacher is inside a
# command and when it is at rest. About two minutes, four small sessions of the node's own account. From the repo root:
#   APP_TOKEN_FILE=<yajna's client token> nix develop -c notes/runs/RUN-20261225-rnmen7/run.sh
# It needs a hub at SAARTHI_HUB and its node on this machine (SAARTHI_NODE) with WORK under one of its spawn roots. WORK is removed and
# the run's sessions are ended.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="${YAJNA_RUN_DIR:-$here}/out"; mkdir -p "$out"
export SAARTHI_HUB="${SAARTHI_HUB:-http://ghost001:7700}" SAARTHI_NODE="${SAARTHI_NODE:-rogue}"
export APP_TOKEN_FILE="${APP_TOKEN_FILE:?set it to the file with the client token of the app}"
export WORK="${WORK:-$HOME/workspace/.yj-fork-$$}"
target="${CARGO_TARGET_DIR:-$here/probe/target}"
cargo build -q --manifest-path "$here/probe/Cargo.toml" --target-dir "$target"
mkdir -p "$WORK"; trap 'rm -rf "$WORK"' EXIT
cat > "$WORK/second.sh" <<'S'
echo "the second word is osprey"
S
cat > "$WORK/wait.sh" <<'S'
touch waiting; for i in $(seq 45); do sleep 1; done; echo "the third word is dunlin"
S
cat > "$WORK/post.sh" <<'S'
printf '%s\t%s\t%s\n' "$(date +%s)" "$CLAUDE_CODE_SESSION_ID" "$*" >> posts.tsv
S
"$target/debug/fork-probe" | tee "$out/heard.jsonl"
cp "$WORK/posts.tsv" "$out/posts.tsv"; cat "$out/posts.tsv"
