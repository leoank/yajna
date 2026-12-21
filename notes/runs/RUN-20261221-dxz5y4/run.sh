#!/usr/bin/env bash
# EXP-20261221-dxqex6: which signal marks where an agent session ended.
# Reads the session pages, git history and logs of the notebooks checked out on this machine
# (read-only), and the Claude Code transcripts under ~/.claude/projects. NOW pins "today".
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
W=$HOME/workspace
roots=(
  "$W/chaos/yajna/main"
  "$W/chaos/manthan/main"
  "$W/chaos/manthan/cusf-propulsion-intro/main"
  "$W/chaos/manthan/g2a/main"
  "$W/chaos/manthan/rc2s2-a-remote-command-and-control-session-server/main"
  "$W/chaos/manthan/vesicle-protrusions-and-imaging/main"
  "$W/hub/leoank/neusis/main"
  "$W/repos/leoank/saarthi/main"
  "$W/repos/leoank/nitya/main"
  "$W/repos/leoank/anvesana/main"
  "$W/repos/leoank/sandhi/main"
  "$W/repos/leoank/neelpankh/main"
)
NOW=${NOW:-2026-12-21T13:00+00:00} python3 -I "$here/signals.py" "${roots[@]}"
