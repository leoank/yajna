#!/usr/bin/env bash
# The lesson this run recorded, validated in a notebook made as run.sh makes one since the decision record's row was added:
# out/validate.txt has the notebook without it, and this prints what is in out/validate-again.txt. From the repo root:
#   YAJNA_BIN=<a yajna> notes/runs/RUN-20261223-1g8ebt/validate-again.sh
set -euo pipefail
unset CLAUDE_CODE_SESSION_ID CLAUDECODE YAJNA_AUTHOR
here="$(cd "$(dirname "$0")" && pwd)"; root="$PWD"; yajna="${YAJNA_BIN:-yajna}"
nb="$(mktemp -d)"; trap 'rm -rf "$nb"' EXIT; cd "$nb"
git init -q
"$yajna" init project --root . --author ada "Phases, a small tool" > /dev/null 2>&1
for f in docs/decisions/ADR-0047-a-phase-is-its-commits.md docs/rules/phases.md tools/yajna/src/phase.rs; do
  mkdir -p "$(dirname "$f")"; cp "$root/$f" "$f"
done
grep "ADR-0047" "$root/docs/decisions/README.md" >> docs/decisions/README.md
mkdir -p notes/lessons; cp -R "$here"/out/lessons/* notes/lessons/
for f in notes/lessons/*.md.txt; do mv "$f" "${f%.txt}"; done
"$yajna" validate
