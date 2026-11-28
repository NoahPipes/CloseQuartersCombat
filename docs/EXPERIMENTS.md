# Experiments (milestone M10)

Five 300-generation training runs, identical except for one setting each, on the
`quick_test` setup (30 x 30 arena, population 20, 3 paired rounds + 2 Hall of Fame matches + 4
baseline-curriculum matches per genome per generation, run seed 12345). Configs are in
`sim/configs/experiments/`; reproduce with `scripts/run_experiments.sh` (about 10 minutes per run
on 4 cores) and `scripts/summarize_experiments.py`.

| Variant | Change from `quick_test` |
|---|---|
| default | sector sensors, 4 memory units, baseline inputs (the project defaults) |
| rays | `sensors.mode = "rays"` (thin rays, the draft's original design) |
| no_memory | `sensors.extra.memory = 0` (pure feed-forward) |
| extra_inputs | all five optional inputs on (reloading, reserve ammo, enemies alive, time left, damage taken) |
| spray_penalty | `fitness.no_target_shot = -0.5` (penalize shooting with no enemy in view) |

"Best vs baseline" is the best genome's win rate against the scripted bot (20 matches every 5
generations, draws count 0.5), averaged over each 100-generation window. "Population vs baseline"
is the average over all genomes' curriculum matches.

| Variant | Generations | Best vs baseline, gens 0–99 | 100–199 | 200–299 | Population vs baseline, 200–299 | Accuracy 200–299 | Friendly damage 200–299 | Timeout fraction 200–299 | First gen with rolling population win rate > 0.1 | s/generation |
|---|---|---|---|---|---|---|---|---|---|---|
| default | 300 | 0.001 | 0.058 | 0.081 | 0.088 | 0.294 | 10.0 | 0.63 | 286 | 1.67 |
| extra_inputs | 300 | 0.000 | 0.003 | 0.013 | 0.009 | 0.198 | 20.2 | 0.67 | – | 1.64 |
| no_memory | 300 | 0.020 | 0.045 | 0.048 | 0.044 | 0.253 | 17.5 | 0.78 | – | 1.93 |
| rays | 300 | 0.106 | 0.172 | 0.314 | 0.254 | 0.617 | 30.8 | 0.62 | 80 | 1.38 |
| spray_penalty | 300 | 0.006 | 0.018 | 0.090 | 0.073 | 0.251 | 19.1 | 0.50 | – | 1.18 |

## Findings

* **Thin rays learned fastest by far** (best genome 0.31 vs the scripted bot in generations 200–299,
  accuracy 62%, population crossing 0.1 at generation 80) compared with sector mode (0.08, accuracy
  29%, crossing at generation 286). With rays, an enemy on the centre ray means the gun is aimed
  within a fraction of a degree, so "shoot when the centre input lights up" is an easy rule to
  evolve. In sector mode the centre input only says the enemy is within ±12°, so accurate fire needs
  the edge-finding trick the scripted bot uses, which takes much longer to evolve. Sector mode's
  advantage (no blind gaps) matters more for tracking than for shooting. Thin rays did produce more
  friendly fire (31 vs 10 HP per team-match).
* **Memory helps** in sector mode: without it the best genome reached 0.05 instead of 0.08, with
  lower accuracy and more timeouts (0.78).
* **All optional inputs slowed learning** at this population size and length (0.01): 5 more inputs
  means 80 more weights to tune and early generations ignored them. They may pay off in longer runs.
* **The spray penalty** about matched the default by generations 200–299 (0.09 vs 0.08) and cut
  timeouts (0.50 vs 0.63), but slowed the early generations.

## Caveats and recommendation

Each variant is a single seed, so differences under about 0.05 are within noise. The large effect of
thin rays versus sectors is consistent across every window and metric, though.

Recommendation for the next real (100 x 100) runs on Hellbender: keep sector mode if the goal is
tactical behaviour without blind spots (the owner's choice, Q6), but consider **thin rays** (or more
sectors, e.g. `rays_per_set = 9`) if faster learning of accurate shooting matters more; keep the 4
memory units; leave the optional inputs off at first; try `fitness.no_target_shot` around -0.5 if
timeouts dominate. Run at least two seeds per setting before drawing conclusions.

# Round 2: hybrid sensors, bearing and sound inputs

Same setup as round 1 (30 x 30 arena, population 20, 300 generations, curriculum vs the scripted bot),
two seeds (12345, 777) where finished. **The batch was stopped before it finished**: `hybrid_bearing2`
(158 of 300 generations), `hybrid_bearing2_sounds_only` (60) and the second seed of `hybrid_bearing`
(270) are incomplete, and `sectors9`, `rays` and the sound variants have one seed. Treat single-seed rows
as anecdotes.

| Variant | Seeds | Best vs baseline gen 200-299 | per seed | Population vs baseline | Accuracy | Timeouts |
|---|---|---|---|---|---|---|
| hybrid_bearing | 2 (one partial) | 0.458 | 0.58 / 0.33 | 0.411 | 0.47 | 0.48 |
| rays | 1 | 0.314 | 0.31 | 0.254 | 0.62 | 0.62 |
| bearing | 2 | 0.199 | 0.04 / 0.36 | 0.167 | 0.23 | 0.43 |
| hybrid | 2 | 0.184 | 0.01 / 0.36 | 0.165 | 0.25 | 0.57 |
| default (sectors) | 2 | 0.078 | 0.08 / 0.07 | 0.070 | 0.17 | 0.75 |
| hybrid_bearing2_sound | 1 | 0.000 | 0.00 | 0.001 | 0.19 | 0.79 |
| sectors9 | 1 | 0.000 | 0.00 | 0.000 | 0.01 | 0.66 |

Findings:
* **Hybrid sensors with bearing inputs were the best finished setting** (0.46 vs 0.08 for the default),
  winning on both seeds, but the two seeds differ a lot (0.58 vs 0.33). Bearing or hybrid alone was
  unreliable (one seed near 0, one near 0.36).
* **The sound inputs did not help within 300 generations** (single seed, 0.00). Sound adds 8 inputs
  and slower matches (3.3 s/gen vs 1.4), so it likely needs longer runs; this experiment does not show
  that it hurts or helps. Not enabled in the Hellbender configs.
* More sectors alone (`sectors9`) did not help.

# Round 3 (queued, not run): tactical inputs and network size

`big_net` (all tactical inputs, `[32, 32]`) versus `inputs_only` (same inputs, `[16]`), against
`hybrid_bearing` from round 2. Run with
`DIR=sim/configs/experiments SEEDS="12345 777" scripts/run_experiments.sh big_net inputs_only`.
Round 1 saw extra inputs slow early learning, so check the first 100 generations as well as the end.
