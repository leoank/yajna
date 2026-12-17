#!/bin/sh
# EXP-20261217-cj6z69: RUN-20261217-cjg0nc's script again at 100 k pages, on the build with
# what that run found fixed (b483e4b, 0.64.2): the inbox, tree and validate. YAJNA_BIN names it.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
SIZES=100000 exec "$here/../RUN-20261217-cjg0nc/run.sh"
