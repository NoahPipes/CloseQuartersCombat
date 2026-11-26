#!/usr/bin/env bash
# Run the M10 comparison experiments (docs/EXPERIMENTS.md). Each is a 300-generation quick_test
# variant with the same seed; results land in runs/experiments/<name>.
set -euo pipefail
cd "$(dirname "$0")/.."
OUT=${OUT:-runs/experiments}
mkdir -p "$OUT"
for cfg in sim/configs/experiments/*.toml; do
  name=$(basename "$cfg" .toml)
  if [ -f "$OUT/$name/generations.jsonl" ] && [ "$(wc -l < "$OUT/$name/generations.jsonl")" -ge 300 ]; then
    echo "skip $name (done)"; continue
  fi
  rm -rf "${OUT:?}/$name"
  echo "running $name"
  ./sim/target/release/cqc-sim train --config "$cfg" --out "$OUT/$name" --quiet
done
python3 scripts/summarize_experiments.py "$OUT"
