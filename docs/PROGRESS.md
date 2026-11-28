# Milestone progress and requirement status

## Summary

All milestones M0–M10 are implemented, plus the owner-requested human-play mode. Every MUST and
SHOULD requirement is implemented and covered by tests, with these exceptions and notes:

| Item | Status |
|---|---|
| PERF-01 single-thread target (160k ticks/s) | Measured about 145–165k ticks/s on a shared 2.1 GHz VM core with the default config (documented per PERF-01's "or document the measured figure and the bottleneck"); bottleneck: sensing, then network and movement |
| VIZ-01 60 fps on a mid-range laptop | Implemented; cannot be measured in headless CI (software WebGL). Needs a manual check in a browser |
| M7 "a real 5-hour session completes and resumes on Hellbender" | Not run (needs the cluster). Time budget, signals, checkpoints and resume are tested locally; Slurm scripts and `docs/HELLBENDER.md` are provided |
| BUL-07 (COULD) ricochets and wall penetration | Not implemented (deferred, as the spec allows) |
| WPN-06, NN-07, VIZ-10, DATA-06 (COULD) | Implemented |
| TST-04 learning sanity checks | Recorded in the README; the quick check uses the optional baseline curriculum (`ga.baseline_matches`), see `docs/DECISIONS.md` |

Requirement IDs by milestone, with evidence, follow.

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

## M3 Combat

| ID | Status | Evidence (`sim/crates/cqc-core/tests/combat.rs` unless noted) |
|----|--------|----------|
| SOL-05 | Done | death at HP <= 0 resolved after all bullets; kill credit to shooter; friendly kills separate (`kill_attribution_and_elimination`, `friendly_kill_recorded`, `simultaneous_kill_is_a_draw`) |
| SOL-07 | Done | per-soldier shots/hits/damage/kills/time alive/commands; `random_matches_have_consistent_statistics` |
| WPN-01 | Done | Glock 19 defaults in `[weapon]` |
| WPN-02 | Done | `fire_rate_is_capped`, `no_fire_while_sprinting_or_reloading_and_no_auto_reload`, `muzzle_inside_wall_impacts_immediately` |
| WPN-03 | Done | `spread_statistics` (mean ~0, sd 0.8° still / 2.0° moving), `recoil_bloom_grows_and_recovers` |
| WPN-04 | Done | `reload_arithmetic_and_timing`, `sprinting_pauses_reload`; ReloadStart/ReloadEnd events |
| WPN-05 | Done | `dry_fire_clicks_at_most_every_half_second` |
| WPN-06 | Done | `chamber_plus_one_mode` |
| BUL-01 | Done | swept segment vs DDA walls and ray-circle soldiers, earliest hit (`bullets_cannot_tunnel_through_one_tile_wall`, `bullets_cannot_tunnel_through_soldier`, `earliest_hit_wins_and_friendly_fire_toggle`) |
| BUL-02 | Done | walls stop bullets, impact point and face recorded (`wall_in_front_of_soldier_blocks`) |
| BUL-03 | Done | `bullet.rs`: `mean_damage_matches_table_15`, `damage_distribution_by_quality` |
| BUL-04 | Done | `earliest_hit_wins_and_friendly_fire_toggle`, `shooter_never_hits_self` |
| BUL-05 | Done (events) | ShotFired/BulletHitWall/BulletHitSoldier/BulletExpired with exact positions; encoded into replays in M5 |
| BUL-06 | Done | bullet pool `Vec::with_capacity` sized from config; in-place removal |
| SIM-01 | Done | fixed timestep; phases in SPEC 12.2 order (`Match::step`) |
| SIM-02 | Done | `timeout_results`, `simultaneous_kill_is_a_draw`, elimination |
| SIM-05 | Done | `Match::team_stats` (kills, deaths, damage, friendly fire, shots, hits, accuracy, survivors, HP, commands, nearest-teammate spacing, first kill time, duration) |

## M4 Sensors, brain, baseline

| ID | Status | Evidence (`sim/crates/cqc-core/tests/sensors_brain.rs` unless noted) |
|----|--------|----------|
| SEN-01 | Done | `input_vector_order_and_ranges_rays_mode` (21-value order, closeness, scalars) |
| SEN-02 | Done | rays at -60..60° (`params.rs` `baseline_vector_sizes`), wall occlusion (`enemy_rays_occluded_by_walls_and_dead_invisible`) |
| SEN-03 | Done | DDA walls + exact ray–circle tests (`geom.rs`, `raycast.rs`) |
| SEN-04 | Done | `hearing_radius_decay_and_team_filter`, `hearing_blocked_by_walls_only_when_configured` |
| SEN-05 | Done | `optional_inputs_in_order`; input size derived from flags (`params.rs` `input_size_follows_flags`) |
| SEN-06 | Done | sector mode, default per owner answer (`thin_rays_have_gaps_sector_mode_does_not`, `sector_mode_respects_walls_and_range`) |
| SEN-07 | Done | dead soldiers invisible to every ray set |
| ACT-03 | Done | command emission with threshold and cooldown (`action.rs` tests, hearing test cooldown) |
| NN-01 | Done | flat `Vec<f32>` per genome, no ML framework (`brain/nn.rs`) |
| NN-02 | Done | pre-allocated `Scratch`, deterministic; allocation test in M6 (PERF-03) |
| NN-03 | Done | `[network] hidden`, `hidden_activation`; sizes from `Params` (`relu_hidden`) |
| NN-04 | Done | team batched inference; `batched_equals_unbatched` |
| NN-05 | Done | Elman memory, default 4 units (`memory_outputs_feed_back_as_inputs`) |
| NN-06 | Done | genome JSON with architecture (`brain/genome.rs` `json_round_trip`) |
| NN-07 | Done | optional deterministic `fast_tanh` (`fast_tanh_close_and_odd`) |
| SIM-03 | Done | `same_seeds_give_identical_frame_hashes` (frame hash of every tick) |
| SIM-04 | Done | generic `Recorder` with `NoRecorder` (`ENABLED = false` skips event collection); `recording_does_not_change_the_match` |
| SIM-06 | Done | `ControllerSpec`: brain, baseline, dummy, random, external |
| 20.3 Scripted vs dummy | Done | baseline beats dummy 98% (100x100 sectors), 99% (30x30 sectors), 98% (30x30 rays); threshold 95% |

## M5 Replays + minimal viewer

| ID | Status | Evidence |
|----|--------|----------|
| DATA-01 | Done | `replay/writer.rs` writes .cqr exactly per `docs/REPLAY_FORMAT.md`; `viz/src/replay/parser.ts` reads it; `writer_output_parses_back_to_the_same_data` |
| DATA-02 | Done | `schemas/sample.cqr` + `schemas/sample.summary.json`; Rust `golden_sample_is_byte_for_byte_stable`, `golden_summary_matches_sample`; TS `sample.cqr parser (DATA-02)` |
| DATA-05 | Done | `cqc-sim replay-info FILE` (`match_command_and_replay_info`) |
| DATA-06 | Done | `cqc-sim replay-to-json FILE [--summary] [--out]` |
| ARC-04 | Done | the viewer only reads files; bullets reconstructed from events |
| ARC-05 | Done | `schemas/replay_v1.json` checked by `constants_match_shared_schema` (Rust) and `shared schema constants` (TS) |
| TST-02 | Done | the golden sample is generated by `cqc-sim match` (`scripts/make_sample_replay.sh`) and consumed by viz unit and e2e tests |
| VIZ-02 | Done | parser rejects unknown versions with a clear message; unknown events skipped (`parser robustness`) |
| VIZ-04 | Partial | play/pause, speed, frame step, scrub, instant seek (`playback.test.ts`); full controls in M8 |
| CLI-01 (match, replay-info) | Done | `cqc-sim match --a ... --b ... --replay out.cqr` |
| 20.2 Playwright smoke | Done | `viz/tests/e2e/smoke.spec.ts`: loads the sample, plays 3 s, frame counter advances, no console errors |
| Cross-machine determinism (12.4 SHOULD) | Done | all transcendental math goes through pure-Rust `libm` (`cqc-core/src/math.rs`) |

## M6 Training

| ID | Status | Evidence (`sim/crates/cqc-sim/`) |
|----|--------|----------|
| GA-01 | Done | mutation only (`ga.rs`), no crossover anywhere |
| GA-02 | Done | `elites_copied_unchanged_and_children_differ`; elites re-evaluated each generation (fresh or EMA) |
| GA-03 | Done | `every_genome_gets_expected_matches_with_side_swaps` (paired maps, side swaps) |
| GA-04 | Done | `hof.rs` `keeps_first_and_replaces_oldest`; HoF matches in the schedule and fitness |
| GA-05 | Done | `benchmark_jobs`, `win_rate_vs_baseline` logged every `ga.benchmark_every` |
| GA-06 | Done | `fitness.rs` `terms_follow_table_24`; `terms_mean` / `terms_best` per generation |
| GA-07 | Done | `guaranteed_change_even_with_zero_rates`, `self_adaptive_sigma_bounded_and_weights_clamped`, `mutation_rate_statistics` |
| GA-08 | Done | all GA randomness from `Rng::from_parts([run seed, generation, purpose])`; `schedule_is_reproducible` |
| GA-09 | Done | parent id, birth generation, elite age in genomes and checkpoints |
| PERF-01 | Measured | `cqc-sim bench`: about 145–165k ticks/s single-thread on a 2.1 GHz Xeon VM core with the default 100 m arena (target 160k), about 120k on the denser 30 m arena. Remaining cost: sensing (LOS ray casts), network, movement. See the bench output in docs/PROGRESS.md notes below. |
| PERF-02 | Done | rayon, one match per task; `--threads`, `run.threads`, `SLURM_CPUS_PER_TASK`; 88% efficiency at 4 threads here |
| PERF-03 | Done | `cqc-core/tests/alloc.rs`: counting allocator, 0 allocations over 3,000 steady-state ticks |
| PERF-04 | Done | `cqc-sim bench` reports ticks/s, matches/s, per-phase timing (sense, think, move, fire, bullets) |
| DATA-04 | Done | `train_resume.rs` `run_layout_and_log_fields` (config.toml, run.json, generations.jsonl, checkpoints, champions, hof, replays/index.json, logs) |
| 13.8 replay sampling | Done | best vs second (both sides) and best vs baseline every `replay.every`; end-of-session replay vs the previous session's best |
| CLI-01 (train, bench) | Done | |

## M7 HPC hardening

| ID | Status | Evidence |
|----|--------|----------|
| HPC-01 | Done | `time_budget_stops_cleanly`; budget check uses the slowest recent generation x `run.budget_safety_factor` |
| HPC-02 | Done | `sigterm_finishes_generation_checkpoints_and_exits_zero` (SIGTERM, SIGINT, SIGUSR1) |
| HPC-03 | Done | checkpoint every `run.checkpoint_every_minutes` and at shutdown |
| HPC-04 | Done | `interrupt_and_resume_equals_uninterrupted_run`: train 3 + resume (from an older checkpoint) to 6 gives the same generations.jsonl and final population as 6 uninterrupted |
| HPC-05 | Done | pure Rust, no system packages |
| HPC-06 | Done | `resolve_threads` |
| HPC-07 | Done | `scripts/hellbender/train.sbatch`, `chain.sh`, `docs/HELLBENDER.md` |
| HPC-08 | Done | one progress line per generation with best/mean fitness, win rate vs baseline, s/gen, generations left |
| DATA-03 | Done | `checkpoint.rs`: atomic write + fsync + rename, CRC32 (`corruption_detected_by_crc`, `save_keeps_newest_and_survives_interrupted_write`) |
| CLI-01 (resume), CLI-02 (tournament, export-champion) | Done | `run_layout_and_log_fields`, `config_change_requires_flag` |
| Real 5-hour Hellbender session | Not run | requires the cluster; scripts and guide provided |

## M8 Visual polish

| ID | Status | Evidence (`viz/src/`) |
|----|--------|----------|
| VIZ-01 | Implemented, needs a manual check | PixiJS WebGL renderer, one Graphics redraw per layer per frame, DOM HUD at 15 Hz. Headless software rendering in CI cannot measure GPU frame times; check with the browser performance panel on a laptop. |
| VIZ-04 | Done | play/pause, 0.1–8x speed, frame step, ±5 s, scrub, instant seek with 0.5 s effect rebuild, follow soldier, zoom/pan, fit |
| VIZ-05 | Done | hatched walls with shadow (`render/arena.ts`), circle soldiers with right-side gun, dashed tracers with fading trails, speech bubbles with hearing rings, vision cones, health rings/bars, reload arcs, sprint streaks, hit flash and wobble, dead soldiers at 30% with X (`render/stage.ts`, `render/effects.ts`) |
| VIZ-06 | Done | particle pool, text pool, decals stamped into a render texture |
| VIZ-08 | Done | responsive layout: side panels collapse under 1100 px and stack under 760 px |
| VIZ-09 | Done | settings (cones, rays, labels, colour-blind, gore, numbers, dark mode, health style, shake, volume) in localStorage |
| 17.5 debug rays | Done | selected soldier's rays/sectors from the recorded inputs, end markers by type |
| 17.11 HUD | Done | top bar, team panels, kill feed, inspector with live input/output bars and command history, timeline with kill markers and alive graph, end-of-match summary with MVP |
| 20.3 ablation | Done | `cqc-sim ablate` (see README) |

## M9 Audio + dashboard

| ID | Status | Evidence (`viz/`) |
|----|--------|----------|
| AUD-01 | Done | `src/audio/engine.ts`: category gains (gunfire, impacts, voice, ui) -> master -> compressor; stereo panning by x vs camera; distance falloff when zoomed; 12 gunshot voices with oldest-first stealing; only every Nth gunshot above 2x; muted until the user interacts; mute button and M key. Unit tests `tests/unit/audio.test.ts`, e2e `audio can be unmuted...` |
| AUD-02 | Done | all sounds synthesized (`src/audio/synth.ts`); `public/sounds/CREDITS.md` |
| VIZ-07 | Done | `src/ui/dashboard.ts`: best/mean/median fitness, win rate vs baseline / HoF / population, timeout fraction, accuracy, friendly fire, commands per match, sigma, match duration; click a chart to list and open that generation's replays. Loads a run folder, a `?run=URL`, or the bundled demo run. e2e `training dashboard charts the demo run...` |
| Dashboard loads a real run | Done | `public/runs/quick_test/` is the 600-generation learning run (generations.jsonl + 10 replays) |
| GitHub Pages (owner answer Q12) | Ready | `.github/workflows/pages.yml` (needs Settings -> Pages -> Source: GitHub Actions; runs on pushes to main) |

## Human play (goal G7, owner answer Q13)

| Item | Status | Evidence |
|----|--------|----------|
| G7 Human-playable mode, same behaviour as the simulator | Done | `sim/crates/cqc-wasm` compiles `cqc-core` to WebAssembly (C ABI, no wasm-bindgen); `viz/src/ui/play.ts` runs a live match in the browser. You control Blue soldier 0 (WASD, Shift sprint, mouse aim, click/Space shoot, R reload, 1/2/3 commands) against the evolved champion or the scripted bot. Frames stream in the replay frame format into the same renderer. Rust test `live_game_streams_frames_and_matches_the_simulator`; TS `live.test.ts`; e2e `play.spec.ts` |
| ARC-04 | Kept | the replay player still never re-simulates; human play is a separate live mode |
| Build | Done | `scripts/build_wasm.sh` (also run by the Pages workflow); `viz/public/play/` holds the wasm, config and champion genome |
| VIZ-10 (COULD) | Done | record button exports a WebM clip of the arena with MediaRecorder (`ui/player.ts`) |

## M10 Experiments

| Item | Status | Evidence |
|----|--------|----------|
| Sector mode, memory units, optional inputs | Done (M4) | SEN-05, SEN-06, NN-05 |
| Fitness tuning | Done | all weights in `[fitness]`, including the optional no-target shot penalty |
| Comparison report | Done | `docs/EXPERIMENTS.md` (5 variants x 300 generations); `scripts/run_experiments.sh`, `scripts/summarize_experiments.py` |

## Sensor extensions (owner request)

| Item | Status | Evidence |
|----|--------|----------|
| Hybrid sensor mode | Done | `sensors.mode = "hybrid"`; tests `hybrid_and_bearing_input_layout`, `hybrid_thin_rays_see_what_the_sectors_report` |
| Bearing inputs for the 1–4 closest enemies and friends | Done | `sensors.extra.bearing`, `bearing_count`; tests `bearing_inputs_encode_angle_and_distance`, `bearing_reports_the_two_closest_enemies_and_friends` |
| Scripted bot, determinism, zero allocation with the new inputs | Done | `baseline_beats_dummy_in_hybrid_and_bearing_modes`, `two_target_bearing_is_deterministic...`, `alloc.rs` hybrid + bearing case |
| Used for Hellbender training | Done | `baseline.toml`, `curriculum_stage1/2.toml` |
| Sound inputs: gunshots and sprint footsteps, with wall muffling | Done | `sensors.extra.sounds`, `[sound]`; tests `gunshots_give_direction_and_loudness...`, `two_sources_fill_two_slots...`, `heard_shots_fade...`, `walls_muffle_gunshots_and_blur_their_direction`, `sprinting_makes_footstep_noise...`, `continuous_sprinting_keeps_refreshing_the_sound`, `counts_wall_tiles_between_points` |
| Hit direction input | Done | `sensors.extra.hit_direction`; test `hit_direction_points_back_at_the_shooter` |
| Zero allocation and determinism with sound inputs | Done | `alloc.rs`, `sound_inputs_are_deterministic_and_off_by_default` |

## Large armies (owner request)

| Item | Status | Evidence |
|----|--------|----------|
| Up to 127 soldiers per team | Done | `config_accepts_up_to_127_per_team`; `two_hundred_soldiers_keep_the_physics_invariants_and_all_of_them_move` (the old 64-slot buffers would have skipped soldiers 64+) |
| Spawns never overlap, 10-soldier layout unchanged | Done | `spawns_never_overlap_for_any_army_size...` |
| Voice commands heard by ids beyond 31 | Done | `commands_are_heard_by_teammates_with_ids_beyond_32`; replay round trip `large_replay_round_trips_with_wide_heard_by_lists` |
| Replay format stays version 1, old sample byte-identical | Done | `golden_sample_is_byte_for_byte_stable`; new `schemas/sample_large.cqr` (80 soldiers) with byte-for-byte and summary tests on both sides |
| Determinism and brain transfer at 100 v 100 | Done | `large_matches_are_deterministic_and_brains_trained_small_transfer` |
| Visualizer | Done | compact team panels, cone/ring declutter; unit tests `parser_large.test.ts`, e2e `large.spec.ts`; a 16 MB, 15,224-frame 100 v 100 replay loads in about 0.3 s |
| Performance | Measured | 100 v 100 on 100 x 100: about 2,300 ticks/s per core (18,000-tick match in about 8 s) with nobody dying |

## Tactical inputs and big network (owner request)

| Item | Status | Evidence |
|----|--------|----------|
| Inputs: role, nav compass, enemy facing/sideways speed, last-seen, command source, margin, rear walls, own speed/recoil | Done | tests `tactical_input_layout_and_big_network_size`, `role_slot_...`, `compass_follows_...`, `enemy_motion_...`, `last_seen_memory_...`, `command_source_...`, `score_margin_...`, `rear_walls_...`, `own_state_...`; nav unit tests in `nav.rs` |
| [32, 32] network end to end | Done | same layout test; `all_tactical_inputs_with_a_32_by_32_brain_are_deterministic_and_in_range` |
| Zero allocation per tick with everything on | Done | `no_heap_allocation_with_all_inputs_and_a_big_network` |
| Training configs updated | Done | baseline, curriculum stages, small_map, large_army validate and train |

## Stamina and wall contact (owner request)

| Item | Status | Evidence |
|----|--------|----------|
| Stamina bar (drain, block when empty, refill, resume threshold) | Done | `stamina_drains_blocks_sprinting_and_refills`, `constant_sprint_demand_gives_about_a_quarter_sprint_time`, off by default test |
| Stamina input | Done | `stamina_is_deterministic_and_costs_no_allocation_inputs_stay_in_range` |
| Wall-contact fitness term | Done | `wall_contact_counts_only_while_pressed_against_a_wall`, fitness unit test; term `wall_contact` in the logs |
| Config `sim/configs/stamina.toml` | Done | validates; 2-generation smoke run |
