# CloseQuartersCombat

Two squads of ten Glock-armed AI soldiers fight in a procedurally generated, point-symmetric arena.
Every soldier on a team shares one small neural-network brain, and the brains improve over
generations through a mutation-only genetic algorithm.

* **`sim/`**: Rust workspace. `cqc-core` is the pure simulation library; `cqc-sim` is the CLI trainer.
* **`viz/`**: TypeScript + Vite + PixiJS web app that plays `.cqr` replay files at 60 fps.
* **`docs/SPEC.md`**: the full specification (requirement IDs referenced throughout the code).
* **`docs/DECISIONS.md`**: how open questions and spec gaps were resolved.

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
