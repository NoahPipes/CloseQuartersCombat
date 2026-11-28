#!/usr/bin/env bash
# Regenerate the golden sample replay and its summary (DATA-02, TST-02).
# Only run this when the replay format or simulation behaviour changes intentionally.
set -euo pipefail
cd "$(dirname "$0")/../sim"
cargo build --release -q
./target/release/cqc-sim match --a random-genome:5 --b baseline --seed 5 \
  --config configs/sample.toml --replay ../schemas/sample.cqr \
  --created-utc 2026-11-26T00:00:00Z --run-name sample
./target/release/cqc-sim replay-to-json ../schemas/sample.cqr --summary --out ../schemas/sample.summary.json
# Large-army sample (80 soldiers): exercises heard-by lists beyond id 31 and the compact team panels.
./target/release/cqc-sim match --a random-genome:5 --b baseline --seed 5 \
  --config configs/sample_large.toml --replay ../schemas/sample_large.cqr \
  --created-utc 2026-11-26T00:00:00Z --run-name sample_large
./target/release/cqc-sim replay-to-json ../schemas/sample_large.cqr --summary --out ../schemas/sample_large.summary.json
mkdir -p ../viz/public/replays
cp ../schemas/sample.cqr ../viz/public/replays/sample.cqr
cp ../schemas/sample_large.cqr ../viz/public/replays/sample_large.cqr
