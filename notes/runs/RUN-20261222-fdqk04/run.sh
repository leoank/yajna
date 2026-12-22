#!/usr/bin/env bash
# Re-creates RUN-20261222-fdqk04 for EXP-20261222-fdfkad: where does the prose, and the help
# text itself, name commands, flags, decisions and versions the binary does not have?
# Run from the repo root, inside the dev shell, at the commit recorded on the run page:
#   nix develop -c notes/runs/RUN-20261222-fdqk04/run.sh
# It only asks the binary for --help and reads tracked files; it writes its tables beside
# itself (or into $YAJNA_RUN_DIR).
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
out="${YAJNA_RUN_DIR:-$here}"
mkdir -p "$out"

# The built binary answers --help in a few ms; the dev shell's `yajna` wrapper (cargo run)
# takes a few hundred. Build once, then call the binary. YAJNA_BIN overrides it.
if [ -z "${YAJNA_BIN:-}" ]; then
  cargo build --quiet --manifest-path tools/Cargo.toml -p yajna
  YAJNA_BIN=$(cargo metadata --manifest-path tools/Cargo.toml --format-version 1 --no-deps |
    python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')/debug/yajna
fi

start=$(date +%s)
python3 -I "$here/drift.py" "$YAJNA_BIN" "$PWD" "$out"
echo "seconds: $(( $(date +%s) - start ))" >&2
