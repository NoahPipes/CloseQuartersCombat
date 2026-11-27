#!/usr/bin/env bash
# Build the simulator core for the browser (human play, goal G7) and copy the assets the
# visualizer's play mode needs into viz/public/play/.
set -euo pipefail
cd "$(dirname "$0")/.."
(cd sim && rustup target add wasm32-unknown-unknown && cargo build --release --target wasm32-unknown-unknown -p cqc-wasm)
mkdir -p viz/public/play
cp sim/target/wasm32-unknown-unknown/release/cqc_wasm.wasm viz/public/play/cqc.wasm
cp sim/configs/quick_test.toml viz/public/play/config.toml
if [ -f viz/public/play/champion.json ]; then :; else
  echo "note: viz/public/play/champion.json (opponent genome) is missing; export one with cqc-sim export-champion"
fi
ls -la viz/public/play
