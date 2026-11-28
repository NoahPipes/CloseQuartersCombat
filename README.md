# CloseQuartersCombat

Two squads of ten Glock-armed AI soldiers fight in a procedurally generated, point-symmetric arena.
Every soldier on a team shares one small neural-network brain, and the brains improve over
generations through a mutation-only genetic algorithm. A fast Rust simulator trains them (on a
laptop or in 5-hour chunks on the Hellbender cluster) and records replays; a web app plays the
replays back at 60 fps with effects and sound, charts training progress, and lets you play
against an evolved brain.

![Generated 100 x 100 map](docs/media/example_map_seed7.png)

| Part | What it is |
|---|---|
| `sim/crates/cqc-core` | Pure simulation library: maps, physics, weapons, sensors, neural network, match runner, replay format. No I/O. |
| `sim/crates/cqc-sim` | `cqc-sim` command-line tool: training, genetic algorithm, checkpoints, benchmarks, replays. |
| `sim/crates/cqc-wasm` | The core compiled to WebAssembly for human play in the browser. |
| `viz/` | TypeScript + Vite + PixiJS visualizer: replay player, training dashboard, human play. |
| `schemas/` | Shared replay constants and the golden sample replay used by tests on both sides. |
| `docs/SPEC.md` | The full specification; requirement IDs are referenced throughout the code. |
| `docs/PROGRESS.md` | Requirement status per milestone, with the tests that verify each. |
| `docs/DECISIONS.md` | How open questions, assumptions and spec gaps were resolved. |
| `docs/HELLBENDER.md` | Running training on the cluster. |
| `docs/REPLAY_FORMAT.md` | The `.cqr` replay format. |
| `docs/EXPERIMENTS.md` | Sensor, memory, input and fitness comparisons. |
| `docs/CONFIG_REFERENCE.md` | Every configuration setting explained, with defaults. |

## Visualizer features

* **Replay player**: PixiJS arena with hatched walls, soldiers with right-side guns, dashed tracers,
  muzzle flashes, casings, sparks, hit puffs, speech bubbles for voice commands, vision cones,
  health and reload rings, kill feed, team panels, a soldier inspector showing the brain's live
  inputs and outputs, debug sensor rays, a timeline with kill markers, and synthesized sound.
  Clips can be exported as WebM.
* **Training dashboard**: charts from `generations.jsonl` (fitness, win rates, accuracy, friendly
  fire, commands, sigma); click a generation to watch its replays.
* **Human play**: play a match yourself against an evolved brain. The browser runs the real
  simulator compiled to WebAssembly, so the rules are identical to training.

Open a training run's folder (or drag in `.cqr` files) from the library screen. A demo run is bundled.
The site deploys to GitHub Pages from `main` once Pages is enabled (Settings → Pages → Source:
GitHub Actions).

## Quick start

Requirements: Rust via [rustup](https://rustup.rs) (the pinned version installs automatically; for development also run `rustup component add rustfmt clippy`) and Node.js 22.

```bash
cd sim && cargo build --release
```

Check a config, generate a map, play one match and look at the replay:

```bash
./target/release/cqc-sim validate-config configs/baseline.toml
```

```bash
./target/release/cqc-sim mapgen --seed 7 --png map.png --json map.json
```

```bash
./target/release/cqc-sim match --a baseline --b random-genome:1 --seed 3 --replay match.cqr
```

```bash
./target/release/cqc-sim replay-info match.cqr
```

Train (stops cleanly at the time budget; run `resume` to continue):

```bash
./target/release/cqc-sim train --config configs/quick_test.toml --out ../runs/quick_test
```

```bash
./target/release/cqc-sim resume ../runs/quick_test --time-budget 30m
```

Visualizer (development server):

```bash
cd viz && npm ci && npm run dev
```

Human play needs the WebAssembly build once (`scripts/build_wasm.sh`); a prebuilt copy is committed
in `viz/public/play/`.

## Command-line reference (`cqc-sim`)

| Command | Purpose |
|---|---|
| `train --config C --out DIR [--time-budget 4h45m] [--threads N] [--generations G]` | Start a new training run |
| `resume DIR [--time-budget ...] [--config NEW --allow-config-change]` | Continue from the latest valid checkpoint |
| `match --a A --b B [--seed S] [--map-seed M] [--config C] [--map-file F] [--replay out.cqr]` | Play one match; A/B are genome JSON files, `random-genome:SEED`, `baseline`, `dummy` or `random` |
| `tournament --genomes DIR --matches N [--baseline]` | Round robin between saved genomes |
| `mapgen --seed S [--png map.png] [--json map.json] [--map-file F]` | Generate and inspect a map |
| `bench [--threads N] [--matches M] [--record]` | Ticks/s, matches/s, per-phase timing, scaling, recording overhead |
| `replay-info FILE` / `replay-to-json FILE [--summary]` | Inspect or export a replay |
| `export-champion DIR --generation G\|latest --out g.json` | Export a genome from a run |
| `ablate --genome g.json --inputs enemy` | Win rate vs the baseline with an input group zeroed |
| `validate-config C` | Check a config and print every effective value |

Sensor options (`sensors.mode` = `rays`, `sectors` or `hybrid`; `sensors.extra.bearing` with `bearing_count`) are described in `docs/DECISIONS.md` and compared in `docs/EXPERIMENTS.md`.

Matches with up to 127 soldiers per team work (see `sim/configs/large_army_example.toml`); brains trained on smaller fights run unchanged.

Every number in the simulation is a config key (`cqc-sim validate-config` prints them all).

## Tests

```bash
cd sim && cargo test --release
```

```bash
cd viz && npm test && npm run e2e
```

CI (`.github/workflows/ci.yml`) runs `cargo fmt --check`, `cargo clippy -D warnings`, the Rust tests,
the TypeScript type check, ESLint, the Vitest unit tests and the Playwright end-to-end tests on every push.

## Performance

`cqc-sim bench` on one core of a 2.1 GHz Xeon VM (shared, noisy): about 145–165k ticks/s with the
default 100 x 100 arena and sector sensors (target 160k), about 120k on the denser 30 x 30 arena;
88% parallel efficiency at 4 threads; recording a replay costs about 1.1x. Sensing (line-of-sight
ray casts) is the largest remaining cost, then the network and movement.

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
