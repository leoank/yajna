#!/usr/bin/env bash
# EXP-20261128-qdp45p: do concurrent `yajna new` calls allocate duplicate counter IDs or
# lose counters.yaml? Builds the CLI at the checked-out commit (or uses $YAJNA_BIN), then
# runs $TRIALS trials: a fresh lab, 3 equipment pages, then 8 `new protocol` and 8 `new
# material` started at once; a trial is bad when the IDs repeat or counters.yaml does not
# read PRO: 8, MAT: 8, EQP: 3. Run from the repo root inside `nix develop`.
set -euo pipefail
TRIALS=${TRIALS:-20}
N=${N:-8}
if [[ -z "${YAJNA_BIN:-}" ]]; then
  (cd tools && cargo build -q -p yajna)
  YAJNA_BIN=$PWD/tools/target/debug/yajna
fi
"$YAJNA_BIN" --version
export YAJNA_AUTHOR=agent:claude YAJNA_CACHE
WORK=$(mktemp -d)
trap 'rm -rf "${WORK:?}"' EXIT
YAJNA_CACHE=$WORK/cache
bad=0; dup=0; lost=0
for t in $(seq 1 "$TRIALS"); do
  lab=$WORK/lab$t
  mkdir -p "$lab" && cd "$lab" && git init -q
  "$YAJNA_BIN" init lab >/dev/null
  for e in 1 2 3; do "$YAJNA_BIN" new equipment "Scope $e" >/dev/null; done
  pids=()
  for i in $(seq 1 "$N"); do
    "$YAJNA_BIN" new protocol "Prep $i" >"$WORK/out.$t.p$i" 2>&1 & pids+=($!)
    "$YAJNA_BIN" new material "Strain $i" --kind strain >"$WORK/out.$t.m$i" 2>&1 & pids+=($!)
  done
  fails=0
  for p in "${pids[@]}"; do wait "$p" || fails=$((fails+1)); done
  pro=$(ls notes/protocols | grep -o '^PRO-[0-9]*' | sort | uniq | wc -l | tr -d ' ')
  mat=$(ls notes/materials | grep -o '^MAT-[0-9]*' | sort | uniq | wc -l | tr -d ' ')
  pages=$(( $(ls notes/protocols | grep -c '^PRO-') + $(ls notes/materials | grep -c '^MAT-') ))
  counters=$(grep -E '^(PRO|MAT|EQP):' notes/counters.yaml | sort | tr '\n' ' ')
  want="EQP: 3 MAT: $N PRO: $N "
  d=0; l=0
  [[ $pro -ne $N || $mat -ne $N || $pages -ne $((2*N)) ]] && d=1
  [[ "$counters" != "$want" ]] && l=1
  [[ $d -eq 1 || $l -eq 1 || $fails -gt 0 ]] && bad=$((bad+1))
  dup=$((dup+d)); lost=$((lost+l))
  echo "trial $t: distinct PRO=$pro MAT=$mat pages=$pages failed=$fails counters: $counters"
  cd "$WORK"
done
echo "===RESULT=== {\"trials\": $TRIALS, \"bad\": $bad, \"duplicate_trials\": $dup, \"counter_trials\": $lost}"
