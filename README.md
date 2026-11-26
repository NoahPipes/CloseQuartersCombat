# CloseQuartersCombat

Two squads of ten Glock-armed AI soldiers fight in a procedurally generated, point-symmetric arena.
Every soldier on a team shares one small neural-network brain, and the brains improve over
generations through a mutation-only genetic algorithm.

* **`sim/`**: Rust workspace. `cqc-core` is the pure simulation library; `cqc-sim` is the CLI trainer.
* **`viz/`**: TypeScript + Vite + PixiJS web app that plays `.cqr` replay files at 60 fps.
* **`docs/SPEC.md`**: the full specification (requirement IDs referenced throughout the code).
* **`docs/DECISIONS.md`**: how open questions and spec gaps were resolved.

## Visualizer features

* **Replay player**: PixiJS arena with hatched walls, soldiers with right-side guns, dashed tracers,
  muzzle flashes, casings, sparks, hit puffs, speech bubbles for voice commands, vision cones,
  health and reload rings, kill feed, team panels, a soldier inspector showing the brain's live
  inputs and outputs, debug sensor rays, and a timeline with kill markers. Synthesized sound.
* **Training dashboard**: charts from `generations.jsonl` (fitness, win rates, accuracy, friendly
  fire, commands, sigma); click a generation to watch its replays.
* **Human play**: play a match yourself against an evolved brain. The browser runs the real
  simulator compiled to WebAssembly, so the rules are identical to training.

Open a training run's folder (or drag in `.cqr` files) from the library screen. A demo run is bundled.

## Quick start

Simulator:

```bash
cd sim
cargo build --release
./target/release/cqc-sim validate-config configs/baseline.toml
```

Visualizer:

```bash
cd viz
npm ci
npm run dev
```

## Tests

```bash
cd sim && cargo test --release
```

```bash
cd viz && npm test && npm run e2e
```

## Learning sanity checks (SPEC 20.3, TST-04)

Recorded on 2026-11-26 on a 4-core 2.1 GHz Xeon VM.

| Check | Result |
|---|---|
| Scripted baseline vs stand-still dummies | wins 98–99% (100x100 sector mode), 99–100% (30x30), 98% (30x30 ray mode); test threshold 95% (`sensors_brain.rs`) |
| Short training run, `configs/quick_test.toml` (population 20, 30x30 arena) | Mean win rate of the best genome vs the scripted baseline (20 matches every 5 generations, draws count 0.5): **0.00** in generations 0–99, 0.06 (100–199), 0.08 (200–299), 0.25 (300–399), 0.28 (400–499), 0.25 (500–599). 200 generations take about 4 minutes; the 600-generation log is in `viz/public/runs/quick_test/generations.jsonl`. |
| Ablation: generation-598 champion vs baseline, 400 matches | all inputs 0.395; enemy inputs zeroed 0.000; wall inputs zeroed 0.000; memory inputs zeroed 0.001 (`cqc-sim ablate`) |

Note: with the spec's default schedule (brain-vs-brain rounds and Hall of Fame only), 200 generations
of `quick_test` improved fitness (mean -93 to +141), accuracy (2% to 30%) and Hall of Fame win rate
(0.66–0.75) but did not yet beat the deliberately strong scripted bot. `quick_test.toml` therefore
enables the optional curriculum `ga.baseline_matches = 4` (each genome also plays the scripted bot
for fitness); `baseline.toml` keeps the default of 0. See `docs/DECISIONS.md`.
