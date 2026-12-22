#!/usr/bin/env bash
# the comparison of RUN-20261222-jvq8yr, now that the date rule fires and the index check is wider
set -euo pipefail
YAJNA_RUN_DIR=${YAJNA_RUN_DIR:-$(dirname "$0")} notes/runs/RUN-20261222-jvq8yr/run.sh 4ba8d98 "${1:-HEAD}"
