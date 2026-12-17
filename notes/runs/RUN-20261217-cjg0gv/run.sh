#!/bin/sh
# EXP-20261217-cj6z69, RUN D: RUN A's script at 1 M pages, once (the acceptance's "one run at
# 1 M pages", reported, not gating). YAJNA_BIN names the binary timed.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
SIZES=1000000 exec "$here/../RUN-20261217-cjg0nc/run.sh"
