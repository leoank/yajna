#!/usr/bin/env bash
# the app's screens, a picture of each and what is wrong with them (EXP-20261222-mhw4m8)
#   run.sh [<rev>]: the CLI and the check at that commit, HEAD by default
set -euo pipefail
at="git+file://$PWD?rev=$(git rev-parse "${1:-HEAD}")"
out=${YAJNA_RUN_DIR:-$(dirname "$0")}
cli=$(nix build --no-link --print-out-paths "$at#yajna")
screens=$(nix build --no-link --print-out-paths "$at#screens")
# a screen that is wrong is a finding here, not a failure
PATH=$cli/bin:$PATH "$screens/bin/yajna-screens" --shots "$out/screens" 2> /dev/null > "$out/found.txt" || true
cat "$out/found.txt"
