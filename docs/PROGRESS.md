# Milestone progress and requirement status

Each milestone lists the requirement IDs it satisfies and the tests that verify them.
Commands are run from `sim/` unless noted.

## M0 Skeleton

| ID | Status | Evidence |
|----|--------|----------|
| ARC-01 | Done | `sim/` Cargo workspace: `cqc-core` (lib) + `cqc-sim` (bin), Rust 2021 |
| ARC-02 | Done | `cqc-core` depends only on serde/serde_json/toml/flate2; no I/O |
| ARC-03 | Done (skeleton) | `viz/` Vite + strict TypeScript static app |
| TST-03 | Done | `.github/workflows/ci.yml`: fmt, clippy, cargo test, typecheck, lint, vitest, Playwright |
| CLI-02 (validate-config) | Done | `cqc-sim validate-config configs/baseline.toml`; `tests/cli_config.rs` |
| 15.2 config rules | Done | unknown keys rejected, defaults filled, effective config printed (`config.rs` tests) |

## M1 Map

| ID | Status | Evidence |
|----|--------|----------|
| MAP-01 | Done | `Map::empty` builds the grid with a boundary ring; `map/mod.rs` |
| MAP-02 | Done | tiles are `EMPTY`/`WALL` only |
| MAP-03 | Done | `generate(cfg, seed)` is pure; `generation_is_deterministic`, `default_map_is_valid_and_deterministic` |
| MAP-04 | Done | `tests/map_seeds.rs`: 10,000 seeds (100x100) and 2,000 seeds (30x30) all symmetric and valid, 0 fallbacks |
| MAP-05 | Partial (walls block rays/LOS) | `map/raycast.rs` DDA tests; movement/bullets/hearing use it in M2–M4 |
| MAP-06 | Done | stamp library with weights, rotations, `block_gap`; `stamp_sizes_match_table`, `gap_between_blocks_respected` |
| MAP-07 | Done | `cqc-sim mapgen --seed S --png map.png --json map.json`; `tests/cli_mapgen.rs`; see `docs/media/example_map_seed7.png` |
| MAP-08 | Done | `Map::from_text` (`#`, `.`, `B`, `R`), `mapgen --map-file` |
| MAP-09 | Done | `spawn_positions` mirrored jitter; `default_spawns_are_symmetric_and_face_each_other` |
| SEN-03 (DDA part) | Done | exact Amanatides–Woo traversal, hand-computed axis/diagonal/grazing tests |

## M2 Movement

| ID | Status | Evidence |
|----|--------|----------|
| SOL-02 | Done | circle vs wall tile and circle vs circle resolution, dead soldiers excluded; `physics.rs` tests `circles_separate`, `pushes_out_of_tile_when_inside` |
| SOL-03 | Done | forward/backpedal/strafe/sprint speeds, diagonal normalization, 360°/s and 180°/s sprint turn rates; `speeds_follow_table`, `diagonal_is_normalized`, `turn_rates`, `slides_along_wall` |
| SOL-04 | Done | `tests/physics_props.rs`: proptest, 24 random seeds x 10,000 ticks (30x30 and 100x100), plus a crowded corridor; never inside a wall or outside the arena, overlap < 0.05 m |
| SOL-06 | Done | all movement parameters in `[soldier]`/`[physics]`, optional wounded slowdown (`wounded_slowdown_optional`) |
| ACT-01/02 | Done | `Action::from_outputs` dead zones and thresholds from `[actions]`/`[comms]`; `action.rs` tests |
| ACT-04 | Done | single `Action` struct used by every controller and the external/human override |
| ACT-05 | Done | `match.brain_interval_ticks`; discrete actions only on decision ticks (`apply_overrides`) |
| SIM-06 | Partial | Dummy, Random and External controllers (brain and baseline in M4) |
