#!/bin/sh
# RUN-20261214-cr6kdg: phase ranges, the page rule and combined diffs, measured on
# yajna's own history against hand labels. Run from the repo root in its dev shell:
#   nix develop -c sh notes/runs/RUN-20261214-cr6kdg/run.sh
# Reads git only; the window and the commit the phase pages are read at are pinned.
set -eu
dir=notes/runs/RUN-20261214-cr6kdg
exec python3 -I "$dir/measure.py" --labels "$dir/labels.tsv" --end 9a657c8 --since 2026-11-17
