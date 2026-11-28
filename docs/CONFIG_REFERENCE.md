# Configuration reference

Every number in the simulation is a setting in one TOML file. You only write the settings you want to
change; anything left out takes the default shown here. A misspelled setting name is an error.
Print every effective value for a file with:

```bash
cqc-sim validate-config path/to/config.toml
```

Units: metres, seconds, degrees in the file (radians internally). "Default" is the code default; the
shipped files (`baseline.toml`, `curriculum_stage*.toml`, `quick_test.toml`) override some of these.

## Which changes need a brand-new run

A trained genome (brain) only works with the same network input and output sizes it was trained with.
Changing any of these means starting a new run folder; they cannot be applied with `resume`:

* everything in `[sensors]` and `[sensors.extra]` (including `memory`, `bearing`, `sounds`,
  `sound_slots`, `hit_direction`, `bearing_count`, `rays_per_set`, `thin_rays`, `mode`)
* `[network]` `hidden` and `hidden_activation`

Most other settings can continue a run with `resume RUN --config new.toml --allow-config-change`
(every changed key is logged). Fitness weights, arena size and match length can be changed that way,
but scores before and after are then not comparable.

---

## `[run]`: the run itself

| Setting | Default | Meaning |
|---|---|---|
| `name` | `"baseline_01"` | Label stored in `run.json` and replays. The run folder is whatever you pass to `--out`. |
| `seed` | `20261125` | Master random seed. Population initialisation, match schedules and mutations all derive from it, so the same seed and config reproduce a run exactly. Use different seeds to test whether a result is luck. |
| `threads` | `0` | Worker threads. 0 = automatic. Priority: `--threads` option, then this, then `SLURM_CPUS_PER_TASK`, then all cores. |
| `time_budget` | `"4h45m"` | Wall-clock limit for one session (`train` or `resume`). Training stops cleanly before it runs out. Accepts `4h45m`, `90m`, `30s`, `1.5h`. The `--time-budget` option overrides it. |
| `checkpoint_every_minutes` | `10.0` | Minimum time between checkpoints (written after the first generation that finishes past that time). 0 = after every generation. A checkpoint is also written at the end of every session. |
| `keep_checkpoints` | `3` | How many of the newest checkpoint files to keep. |
| `budget_safety_factor` | `1.5` | Before starting a generation the trainer checks: elapsed + factor x (slowest of the last 5 generations) > budget. If so it stops. Higher = stops earlier and safer. |

## `[map]`: arena generation

Maps are generated from wall "stamps" (bars, squares, L and T shapes) placed on one half and copied to
the other half by the chosen symmetry, then validated (connected, no pinch points, spawn zones clear).

| Setting | Default | Meaning |
|---|---|---|
| `grid_size` | `100` | Tiles per side, including the outer wall ring (8 to 4096). 100 gives a 100 m arena. |
| `tile_size_m` | `1.0` | Side of one tile in metres. The arena side is `grid_size x tile_size_m`. A soldier's diameter must fit through a one-tile gap. |
| `wall_density_min`, `wall_density_max` | `0.12`, `0.20` | The fraction of interior tiles that are wall. The generator picks a target uniformly in this range and validation requires the result to be inside it. |
| `block_gap` | `1` | Minimum empty tiles between separate wall blocks, so blocks stay distinct. |
| `spawn_depth` | `3` | Width in tiles of each team's spawn zone along its edge. Always kept free of walls. Soldiers spawn down the middle of the zone. |
| `spawn_buffer` | `1` | Extra wall-free tiles in front of each spawn zone. |
| `spawn_jitter_m` | `0.3` | Random sideways offset (plus or minus) of each spawn position, mirrored for the other team. |
| `symmetry` | `"rotate180"` | `rotate180` (point symmetry) or `mirror_x` (left-right mirror). Both make the map fair to both teams. |
| `forbid_spawn_los` | `true` | Reject maps where any Blue spawn point has a straight, unobstructed line to any Red spawn point (forces some cover). |
| `max_attempts` | `2000` | How many failed stamp placements before the generator stops adding walls. |
| `max_regenerations` | `50` | How many whole-map retries before falling back to a fixed known-good map. |

`[map.stamp_weights]` sets how likely each wall shape is (relative weights, not percentages):
`bar2` (2x1, 15), `bar3_4` (3x1 or 4x1, 25), `long_bar5_6` (10), `square2` (2x2, 15),
`square3_rect3x2` (3x3 or 3x2, 15), `l_shape` (15), `t_plus` (T or plus shapes, 5).

## `[match]`: timing and teams

| Setting | Default | Meaning |
|---|---|---|
| `soldiers_per_team` | `10` | Soldiers on each team (1 to 127). Trained brains work with any team size as long as the sensor settings match. Large armies spawn in several columns across the spawn zone when one column is too crowded. |
| `tick_rate_hz` | `60` | Physics steps per second. |
| `brain_interval_ticks` | `4` | The brain decides every N ticks (4 = 15 decisions per second). Between decisions the last movement, turn, sprint and shoot actions are held; reload and voice commands only trigger on decision ticks. |
| `max_duration_s` | `0.0` | Match time limit in simulated seconds. 0 = derive from the arena: `duration_s_per_arena_m x arena side`. A positive number fixes it. |
| `duration_s_per_arena_m` | `3.0` | Used when `max_duration_s` is 0: 90 s for a 30 m arena, 300 s for 100 m. |
| `timeout_hp_draw_margin` | `1.0` | At timeout with equal survivors, teams whose total HP is within this many HP draw. Otherwise more survivors wins, then more HP. |

A match ends early when one team is eliminated (both eliminated on the same tick is a draw).

## `[soldier]`: bodies and movement

| Setting | Default | Meaning |
|---|---|---|
| `radius_m` | `0.25` | Body radius. Used for collision and for hits. |
| `max_hp` | `100.0` | Starting health. No regeneration. |
| `walk_speed` | `1.6` | Forward speed at full forward output (m/s). |
| `backpedal_speed` | `1.0` | Backward speed. |
| `strafe_speed` | `1.3` | Sideways speed. |
| `sprint_speed` | `5.0` | Forward speed while sprinting. Sprinting needs a forward output, blocks shooting and starting a reload, and pauses a reload in progress. |
| `turn_rate_dps` | `360.0` | Turn speed (degrees per second) at full turn output. |
| `sprint_turn_rate_dps` | `180.0` | Turn speed while sprinting. |
| `wounded_slowdown` | `false` | If true, soldiers below the threshold move slower. |
| `wounded_threshold_hp` | `30.0` | HP below which the slowdown applies. |
| `wounded_speed_factor` | `0.7` | Speed multiplier when wounded. |
| `stamina` | `false` | Limit sprinting with a stamina bar. It drains while sprinting and refills otherwise. |
| `stamina_sprint_s` | `4.0` | Seconds of continuous sprint from a full bar to empty. |
| `stamina_regen_s` | `12.0` | Seconds to refill an empty bar while not sprinting. |
| `stamina_resume` | `0.25` | After running dry, sprinting stays blocked until the bar is back to this fraction. With the defaults a soldier who always wants to sprint sprints about 25% of the time. |

Combined forward and strafe movement is scaled so it never exceeds the speed of the dominant direction.

## `[weapon]`: the Glock 19 model

| Setting | Default | Meaning |
|---|---|---|
| `mag_capacity` | `15` | Rounds per magazine. |
| `chamber_plus_one` | `false` | If true, the gun starts with one extra round and keeps it after a non-empty reload. |
| `reserve_rounds` | `45` | Spare rounds (three extra magazines). |
| `min_shot_interval_s` | `0.20` | Minimum time between shots (at most 5 per second). |
| `reload_time_s` | `1.8` | Reload duration when rounds are left. |
| `reload_empty_time_s` | `2.2` | Reload duration from an empty magazine. |
| `muzzle_velocity_mps` | `360.0` | Bullet speed. Bullets take real time to arrive (6 m per tick). |
| `max_range_m` | `60.0` | Bullets disappear after this distance. |
| `spread_still_deg` | `0.8` | Aim error (1 standard deviation) when standing still. |
| `spread_moving_deg` | `2.0` | Aim error when moving faster than `moving_speed_threshold_mps`. |
| `recoil_per_shot_deg` | `1.5` | Extra spread added by each shot. |
| `recoil_recovery_dps` | `6.0` | How fast the extra spread fades (degrees per second). |
| `recoil_max_deg` | `6.0` | Cap on the extra spread. |
| `muzzle_offset_m` | `[0.15, 0.35]` | Where bullets start: metres to the right and forward of the soldier's centre. |
| `moving_speed_threshold_mps` | `0.2` | Speed above which a soldier counts as moving (for spread and the replay's moving flag). |
| `dry_fire_interval_s` | `0.5` | Minimum time between recorded dry-fire clicks when pulling the trigger on an empty gun. There is no automatic reload. |

## `[bullets]`: damage

Damage depends on how close to the centre of the body the bullet passes: `q = 0` dead centre, `q = 1`
grazing the edge. Mean damage is `dmg_edge + (dmg_center - dmg_edge) x (1 - q squared)`, multiplied by a
random factor between `1 - dmg_jitter` and `1 + dmg_jitter`.

| Setting | Default | Meaning |
|---|---|---|
| `friendly_fire` | `true` | Bullets hit teammates. A shooter can never hit themselves. |
| `dmg_center` | `70.0` | Mean damage of a dead-centre hit. |
| `dmg_edge` | `20.0` | Mean damage of a grazing hit. |
| `dmg_jitter` | `0.25` | Random plus or minus fraction on every hit. |
| `crit_zone` | `0.2` | Hits with `q` below this can be critical. |
| `crit_chance` | `0.15` | Chance of a critical among those hits. |
| `crit_damage` | `100.0` | Damage of a critical (normally an instant kill). |
| `min_damage`, `max_damage` | `1.0`, `100.0` | Final damage is rounded and clamped to this range. |

## `[sensors]`: what a soldier sees

The input vector order is: wall set, enemy set, friend set (each `rays_per_set` values from the most
counterclockwise to the most clockwise), own health, team average health, magazine, heard commands 1 to
3, then optional inputs, thin rays, bearing, sound, hit direction, and memory. Every value is in [0, 1];
"closeness" is 1 minus distance divided by range (0 = nothing seen).

| Setting | Default | Meaning |
|---|---|---|
| `mode` | `"sectors"` | `rays`: thin rays, enemies between rays are invisible (the original draft). `sectors`: the field of view is split into slices and each reports the nearest entity inside it, so there are no blind gaps. `hybrid`: sectors plus a few thin enemy and friend rays around the centre for precise aiming. |
| `rays_per_set` | `5` | Rays or sectors per set. Must be odd (a centre ray) and at most 63. Also the number of wall rays. Inputs grow as three times this. |
| `fov_deg` | `120.0` | Field of view. |
| `max_range_m` | `40.0` | Sensing range. Beyond it, readings are 0. |
| `thin_rays` | `3` | Hybrid only: number of thin enemy rays (and the same number of friend rays), 1 to 15. |
| `thin_spacing_deg` | `4.0` | Hybrid only: angle between adjacent thin rays. |
| `team_health_mode` | `"all"` | Team average health counts dead teammates as 0 HP (`all`) or ignores them (`alive_only`). |

### `[sensors.extra]`: optional inputs

All default to off except `memory`.

| Setting | Default | Adds | Meaning |
|---|---|---|---|
| `reloading` | `false` | 1 | 1 while reloading, else 0. |
| `reserve_ammo` | `false` | 1 | Spare rounds as a fraction of the starting reserve. |
| `enemies_alive` | `false` | 1 | Living enemies as a fraction of the team size. |
| `time_left` | `false` | 1 | Fraction of the match time remaining. |
| `damage_taken` | `false` | 1 | Jumps to 1 when hit and fades. |
| `damage_taken_decay_s` | `0.5` | | How long that signal takes to fade. |
| `bearing` | `false` | 4 x count | For the closest visible enemies, then friends: the angle to them (0.5 = straight ahead) and closeness. "Visible" means inside the field of view and range with a clear line of sight. |
| `bearing_count` | `1` | | How many enemies and how many friends get bearing inputs (1 to 4). |
| `sounds` | `false` | 2 x slots | Direction (full circle) and loudness of the loudest recent sounds. See `[sound]`. |
| `sound_slots` | `2` | | How many sounds are tracked (1 to 4). |
| `hit_direction` | `false` | 2 | Direction toward whoever fired the last bullet that hit this soldier, and how recent. |
| `role` | `false` | 1 | The soldier's fixed slot in the team line (0 to 1), so one shared brain can behave differently per soldier. |
| `nav` | `false` | 2 | Compass bearing (full circle) and remaining distance along the shortest walkable route to the enemy side, computed around walls. At the goal it falls back to the straight direction. |
| `nav_lookahead_tiles` | `4` | | How many tiles ahead along the route the compass aims (smooths corners). 1 to 50. |
| `enemy_motion` | `false` | 2 | For the nearest visible enemy: how much it faces me (0 to 1) and its sideways speed relative to my line to it (0.5 = none). 0.5 / 0.5 when nobody is visible. |
| `last_seen` | `false` | 3 | Bearing, closeness and recency of the last enemy sighting; persists after the enemy leaves view and fades. |
| `last_seen_decay_s` | `8.0` | | Seconds for the recency to fade to 0. |
| `command_source` | `false` | 2 | Bearing toward, and closeness of, the teammate whose command was heard last (fades with the command). |
| `margin` | `false` | 2 | Alive-count and total-HP difference versus the enemy team from my side (0.5 = even, above = ahead). |
| `rear_walls` | `false` | n | Wall closeness along the extra rays at `rear_wall_angles_deg`, relative to heading. |
| `rear_wall_angles_deg` | `[-160, -100, 100, 160]` | | Angles of those rays (1 to 8 of them). |
| `own_state` | `false` | 2 | Own speed (fraction of sprint speed) and recoil spread (fraction of the maximum). |
| `stamina` | `false` | 1 | Remaining sprint stamina (0 to 1). Only useful with `soldier.stamina = true`. |
| `memory` | `4` | k | Recurrent memory: this many extra network outputs are fed back as inputs on the next decision, per soldier. 0 = a plain feed-forward network. |

## `[comms]`: voice commands

Soldiers can send command 1, 2 or 3, which have no built-in meaning; teammates nearby hear which one.

| Setting | Default | Meaning |
|---|---|---|
| `hearing_radius_m` | `10.0` | Living teammates within this distance hear a command. Enemies never do. |
| `require_los` | `false` | If true, walls block voice. |
| `decay_s` | `1.0` | A heard command's strength fades from 1 to 0 over this time. |
| `threshold` | `0.5` | The strongest of the three command outputs must exceed this to send one. |
| `cooldown_s` | `1.0` | Minimum time between one soldier's commands. |

## `[sound]`: gunshots and footsteps

Only used when `sensors.extra.sounds` or `hit_direction` is on. Sound travels in a straight line; each wall
tile on the line muffles it and blurs its direction.

| Setting | Default | Meaning |
|---|---|---|
| `hearing_range_m` | `60.0` | A gunshot is inaudible beyond this. Loudness falls linearly from 1 next to the shooter to 0 at this range. |
| `decay_s` | `1.5` | A remembered sound fades to nothing over this time. |
| `wall_loudness_factor` | `0.5` | Loudness is multiplied by this for each wall tile between source and listener. |
| `wall_direction_noise_deg` | `10.0` | Standard deviation of the direction error per wall tile (capped near 86 degrees). 0 = exact direction through walls. |
| `merge_angle_deg` | `20.0` | Sounds from within this angle of an existing memory slot update that slot instead of taking a new one. |
| `hear_friendly` | `true` | Soldiers also hear their teammates' sounds (they cannot tell friend from foe by ear). |
| `min_audible` | `0.02` | Sounds quieter than this are ignored. |
| `hit_decay_s` | `1.0` | The hit-direction signal fades over this time. |
| `sprint_loudness` | `0.6` | Footsteps of a sprinting soldier, as a fraction of a gunshot's loudness. 0 = silent running. Walking is silent. |
| `sprint_range_m` | `30.0` | Footsteps are inaudible beyond this. |
| `sprint_step_interval_s` | `0.3` | Time between footstep sounds while sprinting. |

## `[actions]`: how network outputs become actions

Each output goes through tanh, so it lies in [-1, 1].

| Setting | Default | Meaning |
|---|---|---|
| `move_dead_zone` | `0.1` | A forward/back output smaller than this means no movement. |
| `strafe_dead_zone` | `0.1` | Same for sideways. |
| `sprint_threshold` | `0.0` | The sprint output must exceed this to sprint. |
| `sprint_min_forward` | `0.1` | Sprinting also needs the forward output above this. |
| `shoot_threshold` | `0.0` | The shoot output must exceed this to pull the trigger. |
| `reload_threshold` | `0.0` | The reload output must exceed this to start a reload. |

## `[physics]`

| Setting | Default | Meaning |
|---|---|---|
| `max_substep_m` | `0.2` | Movement is split so no sub-step is longer than this (prevents passing through walls). |
| `collision_iterations` | `3` | How many times soldier-against-soldier pushing is repeated per sub-step. |

## `[network]`: the brain

| Setting | Default | Meaning |
|---|---|---|
| `hidden` | `[16]` | Sizes of the hidden layers, for example `[24, 16]`. Input and output sizes come from the sensors and outputs. |
| `hidden_activation` | `"tanh"` | `tanh` or `relu` for hidden layers (outputs are always tanh). |
| `fast_tanh` | `false` | Use a cheaper tanh approximation (slightly less accurate, still deterministic). |

## `[ga]`: the genetic algorithm

One generation: play matches, score every genome, keep the elite, fill the rest with mutated copies.

| Setting | Default | Meaning |
|---|---|---|
| `population` | `100` | Number of brains. |
| `elite_fraction` | `0.10` | Fraction copied unchanged into the next generation. They are re-scored every generation and can be displaced. |
| `parent_pool_fraction` | `0.50` | Children's parents are chosen from this top fraction by rank. |
| `tournament_size` | `3` | To choose a parent, draw this many from the pool and take the best. Higher = stronger selection pressure. |
| `rounds` | `5` | Random pairing rounds per generation. Each pair plays two matches on the same map with sides swapped, so each genome plays 2 x rounds matches. |
| `hof_matches` | `2` | Matches per genome per generation against a random Hall of Fame member (past champions), which prevents forgetting old lessons. |
| `baseline_matches` | `0` | Optional curriculum: matches per genome against the scripted bot that count toward fitness. Gives learning a gradient when brains never meet enemies. |
| `hof_every` | `10` | Add the current best genome to the Hall of Fame every N generations. |
| `hof_size` | `50` | Maximum entries. The oldest is replaced, except the first, which is kept forever. |
| `benchmark_every` | `5` | Every N generations the best genome plays the scripted bot (measurement only, logged as `win_rate_vs_baseline`). |
| `benchmark_matches` | `20` | Matches in that benchmark (half per side). |
| `elite_fitness` | `"fresh"` | `fresh`: an elite's score is only this generation's. `ema`: blend with its previous score to reduce noise. |
| `ema_factor` | `0.5` | For `ema`: new score = factor x current + (1 - factor) x previous. |
| `max_generations` | `0` | Stop after this many generations. 0 = unlimited. `--generations` overrides it. |
| `champion_every` | `25` | Save the best genome as `champions/gNNNNNN_best.json` every N generations. |

## `[mutation]`: how children differ from parents

| Setting | Default | Meaning |
|---|---|---|
| `rate` | `0.10` | Probability that each weight is nudged. |
| `sigma` | `0.10` | Size (standard deviation) of the nudge for the first generation. |
| `self_adaptive` | `true` | Each genome carries its own step size, which changes slightly for each child: `sigma x exp(tau x random)`. Step sizes that work tend to spread. If false, `sigma` stays constant. |
| `tau` | `0.2` | How much the step size changes per generation. |
| `sigma_min`, `sigma_max` | `0.005`, `0.5` | The step size is kept between these. A very low floor can freeze learning. |
| `reset_rate` | `0.002` | Probability that a weight is replaced by a fresh random value instead of nudged (escapes local optima). |
| `weight_clamp` | `8.0` | Weights are clipped to plus or minus this, which prevents saturated neurons. |
| `min_changes` | `1` | Every child changes at least this many weights, so a child never equals its parent. |

## `[fitness]`: the score

Each match gives each team a score from these terms; a genome's fitness is its mean score over its
matches that generation. Every term is logged separately as `terms_mean` and `terms_best`.

| Setting | Default | Meaning |
|---|---|---|
| `win` | `100.0` | For winning the match (elimination or timeout win). |
| `draw` | `30.0` | For a draw. Note a stand-off with equal survivors and HP is a draw, so this rewards passivity if too large. |
| `loss` | `0.0` | For losing. |
| `kill` | `15.0` | Per enemy killed. |
| `damage_dealt` | `0.10` | Per HP of damage to enemies. A smooth signal for early generations that rarely kill. |
| `damage_taken` | `-0.05` | Per HP of damage received. Encourages cover. |
| `friendly_damage` | `-0.20` | Per HP of damage dealt to teammates. |
| `friendly_kill` | `-20.0` | Per teammate killed. |
| `survivor_on_win` | `5.0` | Per surviving soldier, only when the team won. |
| `win_speed_bonus` | `20.0` | When winning, this times (1 - end time / time limit). Rewards decisive wins. |
| `no_target_shot` | `0.0` | Per shot fired while no enemy was visible at the last sensing. Negative values (for example -0.5) discourage spraying. |
| `wall_contact` | `0.0` | Per second a soldier spends pressed against a wall (summed over the team; use a negative value such as -0.1). Logged as the `wall_contact` term. |

## `[baseline]`: the scripted bot

The fixed opponent used for benchmarks and the optional curriculum. It uses only its own sensor inputs.

| Setting | Default | Meaning |
|---|---|---|
| `wall_avoid_distance_m` | `2.0` | When the wall ahead is closer than this, turn toward the more open side. |
| `reload_below` | `5` | Reload when the magazine is below this and no enemy is visible (it also reloads at 0). |
| `turn_gain` | `1.0` | How strongly it turns toward a spotted enemy (thin-ray mode). |
| `walk_forward` | `1.0` | Forward output while advancing (0 to 1). |
| `wander_turn` | `0.15` | Size of its random wander turns when nothing is visible. |
| `wander_change_s` | `1.0` | Seconds between new wander directions. |
| `search_memory_s` | `0.5` | After losing sight of an enemy, keep turning toward where it was for this long. |
| `fine_step_deg` | `3.0` | Sector mode: small aiming step used to find the edge of the centre sector. |
| `engage_distance_m` | `15.0` | Enemies farther than this are approached instead of shot. |
| `advance_after_shots` | `10` | After this many shots at a still-visible target, advance while firing. |

## `[replay]`

| Setting | Default | Meaning |
|---|---|---|
| `every` | `25` | Record sample replays every N generations (best vs second, best vs baseline). 0 = never. |
| `debug_channel` | `true` | Include every soldier's sensor inputs and brain outputs in replays. Makes files larger but enables the viewer's inspector and debug rays. |
| `record_end_of_session` | `true` | At the end of a session, record the best genome against the previous session's best. |

## What to change first

For learning speed and behaviour, the settings with the biggest effect in my experiments were
`[sensors]` (`mode`, `bearing`), `[ga] baseline_matches`, `[map] grid_size` (smaller arenas let soldiers
meet), `[fitness]` weights (especially `draw`, `friendly_damage`, `no_target_shot`), and `[mutation]`
`sigma_min`. See `docs/EXPERIMENTS.md` for the measurements.
