#!/usr/bin/env bash
# Re-creates RUN-20261222-ffcmc8 for EXP-20261222-fdfkad: the drift script of
# RUN-20261222-fdqk04 with the three rules its false alarms asked for (DRIFT_RULES=2):
# `yajna` after `/` is a path, only shell-like fenced blocks hold commands (up to a
# comment), and clap's two-line option help counts as help.
#   nix develop -c notes/runs/RUN-20261222-ffcmc8/run.sh
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
export YAJNA_RUN_DIR="${YAJNA_RUN_DIR:-$here}"
DRIFT_RULES=2 exec "$here/../RUN-20261222-fdqk04/run.sh"
