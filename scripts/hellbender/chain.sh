#!/bin/bash
# Submit N chained 5-hour training jobs; each starts after the previous one ends (SPEC 16.2).
# Usage: scripts/hellbender/chain.sh N [extra sbatch args...]
# Environment variables RUN, CONFIG and BUDGET are passed through to train.sbatch.
set -euo pipefail
N=${1:?usage: chain.sh N [sbatch args...]}
shift || true
cd "$(dirname "$0")/../.."
prev=""
for i in $(seq 1 "$N"); do
  if [ -z "$prev" ]; then
    out=$(sbatch --parsable --export=ALL "$@" scripts/hellbender/train.sbatch)
  else
    out=$(sbatch --parsable --export=ALL --dependency=afterany:"$prev" "$@" scripts/hellbender/train.sbatch)
  fi
  prev=${out%%;*}
  echo "submitted job $i/$N: $prev"
done
