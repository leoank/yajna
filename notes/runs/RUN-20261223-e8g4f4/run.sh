#!/usr/bin/env bash
# Re-creates RUN-20261223-e8g4f4 for EXP-20261223-e8g2m9: what saarthi's hub says of a session whose turn failed, and when. About a
# minute, five small sessions of which two reach a model. From the repo root, in the dev shell:
#   APP_TOKEN_FILE=<yajna's client token> nix develop -c notes/runs/RUN-20261223-e8g4f4/run.sh
# It needs a hub at SAARTHI_HUB and its node on this machine (SAARTHI_NODE) with WORK under one of its spawn roots. WORK is removed
# and the run's sessions are ended. LIMITED names the two sessions that met the limit; elsewhere there are none.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
out="${YAJNA_RUN_DIR:-$here}/out"; mkdir -p "$out"
export SAARTHI_HUB="${SAARTHI_HUB:-http://ghost001:7700}" SAARTHI_NODE="${SAARTHI_NODE:-rogue}"
export APP_TOKEN_FILE="${APP_TOKEN_FILE:?set it to the file with the client token of the app}"
export LIMITED="${LIMITED-b6d8b01f-60a2-4361-81da-d6e57a8cfddd 957deab5-a128-4a64-9d50-1ff3c69a9c35}"
export WORK="${WORK:-$HOME/workspace/.yj-why-$$}"
target="${CARGO_TARGET_DIR:-$here/probe/target}"
cargo build -q --manifest-path "$here/probe/Cargo.toml" --target-dir "$target"
mkdir -p "$WORK"; trap 'rm -rf "$WORK"' EXIT
"$target/debug/why-probe" | tee "$out/heard.jsonl"
