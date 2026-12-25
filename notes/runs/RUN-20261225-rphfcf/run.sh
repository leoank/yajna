#!/usr/bin/env bash
# Re-creates RUN-20261225-rphfcf for EXP-20261225-rpfj9c: lessons whose teachers yajna's driver starts, on hubs and nodes of saarthi on
# loopback, with a stand-in for claude and no model. It is also the check of tools/yajna/src/learn/driver/saarthi.rs without a real
# hub, run again when that or the pinned commit of saarthi changes. Under a minute once the programs are built. From the repo root:
#   nix develop -c notes/runs/RUN-20261225-rphfcf/run.sh
# SAARTHI is the repository the programs are built from, as a flake; HUB30, NODE30, HUB29, NODE29 and YAJNA_OLD name built ones (their
# store paths) instead, and YAJNA_BIN the yajna that is tried. Everything it starts has its own home and directories under WORK, a
# short path for the sockets, and is gone at the end; its tokens are made up. It reaches no hub but its own.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"; root="$PWD"
out="${YAJNA_RUN_DIR:-$here}/out"; rm -rf "$out"; mkdir -p "$out"
saarthi="${SAARTHI:-git+file:///Users/ank/workspace/repos/leoank/saarthi/.bare}"
new="$saarthi?rev=$(sed -n 's/^saarthi-client = .*rev = "\([0-9a-f]*\)".*/\1/p' tools/yajna/Cargo.toml)" old="$saarthi?ref=refs/tags/v0.29.4"
built() { nix build --no-link --print-out-paths "$1"; }
HUB30="${HUB30:-$(built "$new#saarthi-hub")}" NODE30="${NODE30:-$(built "$new#saarthi")}"
HUB29="${HUB29:-$(built "$old#saarthi-hub")}" NODE29="${NODE29:-$(built "$old#saarthi")}"
# the last yajna with the driver of saarthi 0.29
YAJNA_OLD="${YAJNA_OLD:-$(built "git+file://$root?rev=bef5a1f$(git rev-parse bef5a1f | cut -c8-)#yajna")}"
[ -n "${YAJNA_BIN:-}" ] || { cargo build -q --manifest-path tools/Cargo.toml -p yajna; YAJNA_BIN="$root/tools/target/debug/yajna"; }
export HUB30 NODE30 HUB29 NODE29 YAJNA_OLD YAJNA_BIN
work="${WORK:-/tmp/yj30-$$}"; mkdir "$work"
trap 'rm -rf "$work"' EXIT
python3 "$here/drive.py" "$here" "$work" "$out"
