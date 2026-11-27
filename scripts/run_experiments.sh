#!/usr/bin/env bash
# Run comparison experiments (docs/EXPERIMENTS.md): 300-generation quick_test variants.
#
# Usage:  scripts/run_experiments.sh [variant ...]
#   variants are file names (without .toml) in sim/configs/experiments/ (default: all of them)
# Environment:
#   SEEDS  space-separated run seeds (default "12345")        e.g. SEEDS="12345 777"
#   OUT    output root (default runs/experiments); results go to $OUT/s<seed>/<variant>
#   DIR    config directory (default sim/configs/experiments; round 1 is in .../round1)
# Finished runs (300 lines in generations.jsonl) are skipped, so the script can be re-run.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=${OUT:-runs/experiments}
DIR=${DIR:-sim/configs/experiments}
SEEDS=${SEEDS:-12345}
if [ "$#" -gt 0 ]; then variants=("$@"); else variants=($(cd "$DIR" && ls *.toml | sed 's/\.toml$//')); fi
tmp=$(mktemp -d)
for seed in $SEEDS; do
  for name in "${variants[@]}"; do
    run="$OUT/s$seed/$name"
    if [ -f "$run/generations.jsonl" ] && [ "$(wc -l < "$run/generations.jsonl")" -ge 300 ]; then
      echo "skip s$seed/$name (done)"; continue
    fi
    sed "s/^seed = .*/seed = $seed/" "$DIR/$name.toml" > "$tmp/$name.toml"
    rm -rf "${run:?}"
    echo "running s$seed/$name"
    ./sim/target/release/cqc-sim train --config "$tmp/$name.toml" --out "$run" --quiet
  done
done
python3 scripts/summarize_experiments.py "$OUT"
