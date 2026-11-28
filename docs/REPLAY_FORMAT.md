# Replay file format (.cqr), version 1

Kept in sync with the code: `sim/crates/cqc-core/src/replay/` (writer and reader) and
`viz/src/replay/parser.ts`. Shared constants live in `schemas/replay_v1.json`.

A replay is one gzip-compressed binary file (browsers decompress it with
`DecompressionStream("gzip")`). All integers are little-endian.

## Container (after decompression)

| Part | Type | Content |
|---|---|---|
| magic | 4 bytes | ASCII `CQCR` |
| format_version | u16 | 1 |
| header_len | u32 | length of the JSON header |
| header | UTF-8 JSON | match metadata (below) |
| frame_count | u32 | number of frames |
| frames | repeated | one per tick, tick 0 to the final tick inclusive |

## Header JSON

Fields: `format`, `format_version`, `sim_version`, `created_utc`, `run`, `match_seed`, `map_seed`,
`tick_rate`, `brain_interval`, `max_ticks`, **`position_unit_m`**, `map` (`grid_size`, `tile_size_m`,
`rows` with `#` wall and `.` empty, `spawn_depth`, `symmetry`), `soldier_radius`, `soldiers_per_team`,
`max_hp`, `weapon` (`mag_capacity`, `reserve_rounds`, `muzzle_velocity_mps`, `max_range_m`,
`reload_time_s`, `reload_empty_time_s`, `muzzle_offset_m` [right, forward]), `sensors` (`mode`,
`rays_per_set`, `fov_deg`, `max_range_m`, `ray_angles_deg`), `comms` (`hearing_radius_m`, `decay_s`),
`teams` (per team: `team`, `name`, `controller`, `genome_id`, `generation`, `fitness`),
`result` (`winner` 0/1/null, `reason`, `end_tick`, `duration_s`), `stats` (per team, keys `"0"`, `"1"`),
`soldier_stats` (per soldier), `debug_channel` (`enabled`, `inputs`, `outputs`, `input_names`,
`output_names`), plus optional extra fields such as `kind` and `generation` for sampled replays.

### Position unit (addition to SPEC 15.3)

Positions are u16 values. The spec's millimetre unit only covers 65.535 m, but the default arena is
100 m, so the header field `position_unit_m` gives the unit: 0.001 for arenas up to 65.5 m, 0.002 up to
131 m, and so on (chosen automatically). Every position in frames and events is `u16 × position_unit_m`.
A reader that does not know the field should assume 0.001.

## Frame

| Field | Type | Notes |
|---|---|---|
| tick | u32 | |
| soldiers[2 × soldiers_per_team] | 12 bytes each | by id (Blue first) |
| · x, y | u16, u16 | position units |
| · heading | u16 | angle × 65536 / 2π, wrapping |
| · hp | u8 | ceil of HP |
| · mag | u8 | rounds in the magazine |
| · reserve | u8 | spare rounds, saturating at 255 |
| · flags | u8 | see `schemas/replay_v1.md` |
| · reload_progress | u8 | 0–255 fraction of the reload complete |
| · reserved | u8 | 0 |
| event_count | u16 | |
| events | repeated | type u8, payload_len u8, payload. Unknown types are skipped using payload_len. |
| debug_count | u8 | records on frames produced by a brain tick (0 otherwise or when disabled) |
| debug records | repeated | soldier u8, inputs u8 × n_in (value × 255, clamped to [0, 1]), outputs i8 × n_out (value × 127) |

The tick-0 frame is the initial state and has no events or debug records. Frame *t* holds the events
of the step from tick *t − 1* to *t*; debug records hold the inputs and outputs of the brain decision
made at the start of that step (for every soldier alive at that moment).

## Bullets

Bullet positions are not stored per frame. A bullet fired in the step that produced frame *f* starts at
the ShotFired origin and has travelled `muzzle_velocity_mps × dt × (τ − (f − 1))` metres at fractional
frame τ, until its BulletHitWall / BulletHitSoldier / BulletExpired event.

## Replay index (replays/index.json)

```json
{ "run": "baseline_01", "replays": [
  { "file": "g000500_best_vs_second.cqr", "generation": 500, "kind": "best_vs_second",
    "teams": ["g500-0007", "g500-0031"], "winner": 0, "duration_s": 45.5, "size_bytes": 612344 } ] }
```

## Large armies (up to 127 soldiers per team)

Soldier ids are one byte, so a match can have up to 254 soldiers (127 per team; id 255 is never a soldier).
The **Command** event's heard-by field grew from a fixed `u32` to a bitmask whose length is
`payload_len - 2` bytes: `max(4, ceil(soldiers / 8))`. Bit `k` of byte `i` is soldier `8 i + k`. For matches
of up to 32 soldiers the payload is the same 6 bytes as before, so existing replays and readers are
unaffected (the golden `sample.cqr` is byte-identical); readers of larger matches must read `payload_len`.
`debug_count` is a `u8`, which holds up to 254 records per frame.

Large matches make large files: each frame carries 12 bytes per soldier, so 100 v 100 is about 2.4 KB per
frame (a 250-second match is about 37 MB raw, 16 MB gzipped). Use `cqc-sim match --no-debug` (or leave
`replay.debug_channel = false`) because the debug channel adds every soldier's sensor inputs and brain
outputs on every decision tick.
