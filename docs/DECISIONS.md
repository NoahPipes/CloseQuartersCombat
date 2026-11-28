# Implementation decisions

This file records how the open questions (SPEC Section 23), the assumptions (Section 24)
and a few gaps or contradictions in the specification were resolved during implementation.
Everything listed here is configurable unless stated otherwise.

## Owner answers applied (SPEC 23)

| Q | Answer | Where applied |
|---|--------|---------------|
| 1 Arena size | 100 x 100 tiles of 1 m | `map.grid_size = 100` default |
| 2 Symmetry | 180° rotation | `map.symmetry = "rotate180"` default |
| 6 Sensing | Sector mode is the default | `sensors.mode = "sectors"` default |
| 7 Memory | Recurrent memory allowed | `sensors.extra.memory = 4` default (SPEC 11.4 default k) |
| 10 Double-ringed soldier | Ignore | Only a normal selection ring is drawn |
| 12 Hosting | GitHub Pages | `.github/workflows/pages.yml` publishes `viz/dist` |
| 13 Human play | Wanted | Human-play mode in the visualizer, running the same Rust core compiled to WebAssembly |

Questions 3, 4, 5, 8, 9, 11 were not answered, so the spec defaults stand
(45 spare rounds, friendly fire on, dead teammates count as 0 HP, hearing through walls,
default fitness weights, red hit puffs with a "reduce gore" toggle).

## Consequences of the 100 x 100 arena

* **Match length.** SPEC 12.1 says the 90 s limit "should be based on arena size (original was 30 m x 30 m)".
  `match.max_duration_s = 0` (default) means `match.duration_s_per_arena_m * arena side` = 3 s/m,
  which gives 90 s for 30 m and 300 s for 100 m. Set `max_duration_s` to a positive number to override.
* **Spawn zones.** Columns 1..=3 (Blue) and 96..=98 (Red); 10 soldiers spread evenly down the zone centre.
* **Replay positions.** The v1 frame stores positions as u16. At 1 mm units that only covers 65.535 m,
  so the header carries `position_unit_m` (1 mm for arenas up to 65 m, 2 mm for 100 m, chosen automatically).
  Every position in frames and events is `u16 * position_unit_m`. Readers that do not know the field use 0.001.
* **Sensor range** stays at 40 m (realistic pistol engagement distance); wall rays beyond 40 m read 0 closeness.
* `configs/quick_test.toml` uses the original 30 x 30 arena so the learning sanity check finishes in minutes.

## Gaps and contradictions resolved

* **RNG.** Xoshiro256++ (the algorithm named in SPEC 4.1) is implemented in `cqc-core/src/rng.rs`
  instead of pulling in `rand_xoshiro`, so the exact state is trivially saved in checkpoints and the
  stream is identical in the WebAssembly build. Verified against the reference vector.
* **Self-hits.** BUL-04 says the shooter can never hit themselves; the shooter is excluded for the
  bullet's whole life (equivalent to "first tick only" because there are no ricochets).
* **Sector mode walls.** Sector mode (9.8) changes how enemy and friend values are found; wall values
  remain thin rays because walls have no gaps between rays.
* **Debug channel inputs** are encoded as u8 (value x 255, clamped to [0, 1]) as specified. Memory
  inputs can be negative; their exact values are the previous tick's memory outputs, which are recorded as i8.
* **Sprint speed** is proportional to the forward output like walking (`forward * sprint_speed`).
* **Hand-made maps** (MAP-08): `#` wall, `.` empty, `B`/`R` spawn tiles. If spawn tiles are present the
  soldiers spawn on them; otherwise default spawning applies.
* **Human play vs ARC-04.** ARC-04 forbids the visualizer re-running a recorded match. Human play is a separate
  mode that runs a new live match through the same `cqc-core` code (compiled to WebAssembly), so the
  behaviour matches the simulator (goal G7) without the replay player ever re-simulating anything.
* **Sector boundaries.** SPEC 9.8 says each 24° sector is "centred on the ray angle" and also that the sectors
  "tile the full 120°". Those conflict for 30°-spaced rays, so sectors tile the field of view exactly:
  [-60°,-36°), [-36°,-12°), [-12°,12°), [12°,36°), [36°,60°]. No blind gaps, which is the point of the mode.
* **Baseline bot refinements** (13.7 lists the behaviour only roughly; all values are in `[baseline]`):
  - In sector mode the bot cannot see where inside the centre sector a target is, so it steps 3° at a time
    until the target crosses a sector edge, then turns half a sector to centre it, and only then fires.
  - In ray mode it turns exactly by the angle of the ray that sees the enemy and fires when the centre ray does.
  - It walks toward enemies farther than `engage_distance_m` (15 m) instead of emptying its magazines at
    40 m targets, then stops to shoot as specified.
  - It still never sprints and never sends commands, and uses only its own sensor inputs.
* **Baseline curriculum (`ga.baseline_matches`).** Not in the spec's schedule; default 0. When set, every
  genome also plays that many fitness-bearing matches against the scripted bot. The quick learning check
  uses 4, because evolving brains from scratch against a strong hand-tuned bot was too slow to show in
  200 generations without it. The measurement-only benchmark (GA-05) is unchanged.
* **Benchmark win rate** counts a draw as half a win.
* **Rational tanh.** The network's tanh is a deterministic Padé approximation (max error 1e-4), faster
  than the portable `libm` tanh. `network.fast_tanh = true` selects an even cheaper approximation (NN-07).
* **Two-stage curriculum (`curriculum_stage1.toml`, `curriculum_stage2.toml`).** Observed on the full
  100 x 100 arena with the spec's schedule: after two generations the population stops shooting
  (friendly fire was the main early penalty), nobody meets, every match times out with zero kills and
  mean fitness stays at about 30 (the draw payoff). Stage 1 trains on 30 x 30 with
  `ga.baseline_matches = 4` (about 1.4 kills per match, 60-70% timeouts); stage 2 resumes the same run
  on 100 x 100 with `--allow-config-change`. Verified for a few generations only; long-run behaviour of
  stage 2 is untested.
* **Hybrid sensor mode and bearing inputs (not in the spec; both optional).** `sensors.mode = "hybrid"` keeps
  the sector wall/enemy/friend inputs and adds `sensors.thin_rays` (default 3, `thin_spacing_deg` 4°) thin
  enemy rays and the same number of thin friend rays around the centre, for precise aiming.
  `sensors.extra.bearing = true` adds, for the `bearing_count` (1..=4) closest visible enemies and then the
  closest visible friends, two inputs each: the bearing (encoded 0.5 + angle / fov, so 0.5 is straight ahead
  and the range stays [0, 1]) and the closeness. Missing targets read bearing 0.5, closeness 0. Visibility
  means inside the field of view and range with a clear line of sight. Input order: wall, enemy and friend
  sector sets, scalars, optional flags, thin enemy, thin friend, bearing blocks (enemies then friends),
  memory. With hybrid, `bearing_count = 2` and 4 memory units the network has 39 inputs.
* **Where the new sensors are on.** The owner asked for hybrid + two-target bearing for enemies and allies,
  so `baseline.toml`, `curriculum_stage1.toml` and `curriculum_stage2.toml` use it. The code defaults, the
  `quick_test` config, the golden replay and the bundled human-play champion stay on the spec's sector
  inputs (the champion's network has a fixed input size). Genomes trained with one sensor setup cannot be
  used with another.
* **Sound inputs (not in the spec; optional, off by default).** `sensors.extra.sounds` gives every soldier the
  direction and loudness of the `sound_slots` (1..=4, default 2) loudest recent sounds, 2 inputs each
  (`soundK_bearing`, `soundK_loud`); `sensors.extra.hit_direction` adds the direction (and a fading
  strength) of the last bullet that hit the soldier (`hit_bearing`, `hit_strength`). Parameters are in `[sound]`.
  - **Sources:** every gunshot (loudness 1 at the shooter, falling linearly to 0 at `hearing_range_m` = 60 m)
    and, while a soldier is sprinting and actually moving, a footstep sound every `sprint_step_interval_s`
    = 0.3 s at `sprint_loudness` = 0.6 of a gunshot out to `sprint_range_m` = 30 m (set it to 0 for silent
    running). Walking is silent. Nobody hears their own sounds.
  - **Teammates are heard too** (`hear_friendly = true`): a soldier cannot tell friend from foe by ear.
  - **Walls:** sound travels in a straight line. Each wall tile on that line multiplies the loudness by
    `wall_loudness_factor` = 0.5 and adds Gaussian direction error with standard deviation
    `wall_direction_noise_deg` = 10° per tile (capped at about 86°). This is a simplification: real sound
    bends around obstacles, so a muffled shot's direction is blurred, not redirected through the gap.
  - **Memory:** a heard sound is stored as a world direction (so the bearing stays right as the soldier turns)
    and fades linearly over `decay_s` = 1.5 s. Sounds from roughly the same direction (within 20°) share a
    slot, keeping the louder; otherwise a sound replaces the quietest slot if it is louder.
  - **Encoding:** bearing covers the full circle, 0.5 + angle / 2π (0.5 is straight ahead, 0 and 1 are
    directly behind). An empty slot reads bearing 0.5, loudness 0.
  - The names were first called "gunshots" in a development version; the config key is `sounds`.
* **Armies of up to 127 soldiers per team (owner request).** The original spec fixed teams at 10 and the code
  limited them to 16. Changes: the replay Command event's heard-by field became a variable-length bitmask
  (format version unchanged; identical bytes for up to 32 soldiers); fixed 64-slot movement buffers (which
  would silently have skipped soldiers beyond slot 64) became per-match scratch buffers; the voice-command
  mask became a 256-bit set; spawns use several columns when one column cannot hold the team 1.25 body
  widths apart, and the spawn jitter shrinks so neighbours never start overlapping. Ten-soldier matches are
  unchanged to the byte. Brains trained on smaller fights run unchanged because no network input depends on
  the team size (team average health is normalized by the team size). Cost: roughly quadratic in the number
  of soldiers; a 300 s match with 100 per team takes about 8 s of one core (nobody dying, the worst case).
  In the visualizer, teams larger than 20 get a compact grid of health cells instead of one row per
  soldier, vision cones default to the selected soldier only, and hearing rings show only for the selected
  soldier.

* **Tactical inputs and a [32, 32] network (owner request).** New optional inputs, all off in code defaults and
  on in the training configs: `role`, `nav`, `enemy_motion`, `last_seen`, `command_source`, `margin`,
  `rear_walls`, `own_state` (plus the existing `time_left`). `nav` uses a breadth-first distance field built
  once per match and per team (goal = the enemy spawn columns, or the enemy spawn tiles on hand-made maps),
  with a downhill pointer per tile and no corner cutting; it is the only input that "knows" the map, so it
  gives the brain a route around walls without it having to learn mazes. Every input is in [0, 1]. The
  training configs use `hidden = [32, 32]`. Changing inputs or hidden sizes changes the genome size, so old
  checkpoints and champions are incompatible: start a fresh run folder. `quick_test.toml` and the code
  defaults keep the old layout so the bundled human-play champion still loads. With larger networks a
  mutation rate near 0.05 may work better than the default.

* **Stamina and wall contact (owner request).** Trained brains sprinted constantly and pushed against walls.
  `soldier.stamina` adds a bar (default off): it drains while sprinting, refills otherwise, and once empty
  sprint is blocked until `stamina_resume`. Holding sprint continuously gives about 25% sprint time with the
  defaults (4 s drain, 12 s refill, resume at 25%); it caps the average, and the brain still decides when
  to use it (optional `sensors.extra.stamina` input). `fitness.wall_contact` charges per second a soldier
  is pushed out of a wall by the movement step, which includes sliding along a wall while pushing into it
  but not standing next to one. Both default to off, so existing configs, replays and checkpoints are
  unchanged. Adding the stamina input changes the genome size, so use a fresh run folder. Not done: an
  absolute x/y or edge-distance input (raw coordinates tie a brain to one map layout).
