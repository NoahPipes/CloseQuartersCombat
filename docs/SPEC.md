**CloseQuartersCombat**

Software Specification and Requirements

| **Document**        | Full specification for the simulator/trainer and the replay visualizer |
|---------------------|------------------------------------------------------------------------|
| **Version**         | 0.2 (review draft, expanded from Noah’s rough draft v0.1)              |
| **Date**            | November 25, 2026                                                      |
| **Owner**           | Noah                                                                   |
| **Status**          | Draft for owner review. Not yet approved for implementation.           |
| **Intended reader** | Noah (review), then Claude Code (implementation)                       |

**How to review this draft**

Everything in your rough draft has been kept and expanded. Where your
draft did not say something that a programmer would need to know, I made
a reasonable choice and marked it in a yellow box like this:

> **ASSUMPTION A-00** Example. A decision made on your behalf that you
> may want to change.

There are **26** assumptions in total, collected in Section 24 for quick
review, and 13 open questions in Section 23. Quotes from your draft
appear in “quotation marks” so you can see exactly what each section is
built on. Appendix A maps every sentence of your draft to the section
that implements it.

**Contents**

**1. Introduction 5**

> 1.1 Purpose 5
>
> 1.2 How to use this document 5
>
> 1.3 Requirement language and IDs 5
>
> 1.4 Conventions 6
>
> 1.5 Source material 6

**2. Product Overview 7**

> 2.1 Vision 7
>
> 2.2 Goals 7
>
> 2.3 Non-goals for version 1 7
>
> 2.4 System architecture 8

**3. Interpretation of the Map Sketch 10**

**4. Technology Stack and Tooling 12**

> 4.1 Simulator 12
>
> 4.2 Visualizer 12

**5. World and Map 13**

> 5.1 Arena dimensions 13
>
> 5.2 Tile types 13
>
> 5.3 Procedural generation algorithm 13
>
> 5.4 Fairness and symmetry 15
>
> 5.5 Validation rules 15
>
> 5.6 Spawning 16
>
> 5.7 Map requirements 16

**6. Soldiers 17**

> 6.1 Body and appearance 17
>
> 6.2 Soldier state 17
>
> 6.3 Movement model 18
>
> 6.4 Collision 19
>
> 6.5 Health and death 19
>
> 6.6 Soldier requirements 19

**7. Weapon: Glock 19 20**

> 7.1 Real-world reference (approximate) 20
>
> 7.2 Game parameters 20
>
> 7.3 Firing rules 21
>
> 7.4 Accuracy model 21
>
> 7.5 Reloading 22

**8. Bullets and Damage 23**

> 8.1 Ballistics 23
>
> 8.2 Hit quality 23
>
> 8.3 Damage formula 23
>
> 8.4 Bullet requirements 24

**9. Sensors (Neural Network Inputs) 25**

> 9.1 Ray layout 25
>
> 9.2 The three ray sets 26
>
> 9.3 Normalization 26
>
> 9.4 Scalar inputs 26
>
> 9.5 Hearing model for voice commands 27
>
> 9.6 Complete input vector 27
>
> 9.7 Optional extra inputs 28
>
> 9.8 Design concern: gaps between rays 28

**10. Actions (Neural Network Outputs) 30**

> 10.1 Command emission 30
>
> 10.2 Decision rate and action holding 30

**11. Neural Network 32**

> 11.1 Default architecture 32
>
> 11.2 Initialization 32
>
> 11.3 Shared brains 32
>
> 11.4 Optional memory (recurrent units) 32
>
> 11.5 Implementation requirements 33

**12. Match Simulation 34**

> 12.1 Timing 34
>
> 12.2 Order of operations per tick 34
>
> 12.3 End conditions and result 34
>
> 12.4 Determinism 35
>
> 12.5 Match statistics 35

**13. Genetic Algorithm and Training 36**

> 13.1 Generation loop 36
>
> 13.2 Evaluation schedule 36
>
> 13.3 Fitness function 37
>
> 13.4 Selection and elitism 38
>
> 13.5 Mutation operators 38
>
> 13.6 Default hyperparameters 39
>
> 13.7 Scripted baseline bot 39
>
> 13.8 Replay sampling during training 39
>
> 13.9 Requirements 40

**14. Performance Requirements 41**

> 14.1 Targets 41
>
> 14.2 Implementation guidance 41

**15. Data Formats and Files 43**

> 15.1 Run directory layout 43
>
> 15.2 Configuration file (config.toml) 43
>
> 15.3 Replay file format (.cqr) 46
>
> 15.4 Checkpoint format 48
>
> 15.5 Genome JSON 48
>
> 15.6 Generation log (generations.jsonl) 48

**16. Running on Hellbender in 5-Hour Chunks 50**

> 16.1 Session lifecycle 50
>
> 16.2 Batch alternative (recommended when allowed) 50
>
> 16.3 Getting results off the cluster 51
>
> 16.4 Requirements 51

**17. Visualizer 52**

> 17.1 Screens 52
>
> 17.2 Visual style 52
>
> 17.3 Rendering layers (bottom to top) 53
>
> 17.4 Soldiers 53
>
> 17.5 Vision cones and rays 53
>
> 17.6 Voice commands 53
>
> 17.7 Bullets and tracers 54
>
> 17.8 Effects 54
>
> 17.9 Audio 54
>
> 17.10 Playback controls 55
>
> 17.11 HUD and inspector 55
>
> 17.12 Performance and compatibility 56

**18. Command-Line Interface 57**

**19. Repository Structure 58**

**20. Testing and Quality Assurance 59**

> 20.1 Simulator tests 59
>
> 20.2 Visualizer tests 59
>
> 20.3 Learning sanity checks 60
>
> 20.4 Continuous integration 60

**21. Implementation Plan for Claude Code 61**

**22. Risks and Design Notes 62**

**23. Open Questions for Noah 63**

**24. Assumptions Register 64**

**Appendix A. Traceability to the Rough Draft 67**

**Appendix B. Glossary 69**

# 1. Introduction

## 1.1 Purpose

This document is the complete software specification and requirements
set for **CloseQuartersCombat** (CQC), an original top-down, two-team
tactical combat simulation in which AI soldiers armed with Glock 19
pistols learn to fight through a mutation-only genetic algorithm. It
expands Noah’s rough draft (v0.1) and hand-drawn map sketch into a level
of detail that an AI coding agent (Claude Code) can implement end to end
without needing to guess at behaviour.

The system has two deliverable applications that communicate only
through files:

- **The Simulator / Trainer** (cqc-sim): a fast, headless, deterministic
  program that generates maps, runs matches, evolves neural-network
  brains, writes checkpoints and logs, and records replay files. It is
  designed to run in 5-hour chunks on the University of Missouri
  Hellbender cluster through Open OnDemand.

- **The Visualizer** (cqc-viz): a web application that loads replay
  files and plays them back at 60 frames per second with visual effects
  and sound, plus a training dashboard.

## 1.2 How to use this document

This document is written to be handed directly to Claude Code. The
recommended workflow is:

1.  Review the yellow **ASSUMPTION** boxes. Each is a decision that was
    not in the rough draft. Change any you disagree with, then delete
    the box or mark it “Confirmed”.

2.  Answer or delete the items in Section 23 (Open Questions).

3.  Give the whole document to Claude Code and ask it to implement the
    milestones in Section 21 in order, one milestone per session or pull
    request, verifying each milestone’s acceptance criteria before
    moving on.

4.  Keep this document in the repository at docs/SPEC.md (or the .docx)
    so later sessions can refer back to requirement IDs.

## 1.3 Requirement language and IDs

Every testable requirement has an ID (for example SOL-04) and a
priority:

**Table 1. Requirement priorities**

| **Priority** | **Meaning**                                                                         |
|--------------|-------------------------------------------------------------------------------------|
| MUST         | Required for the first complete version. The milestone is not done until it is met. |
| SHOULD       | Strongly expected. Implement unless there is a documented reason not to.            |
| COULD        | Nice to have. Implement after all MUST and SHOULD items in the same area, or defer. |

ID prefixes: ARC architecture, MAP map, SOL soldier, WPN weapon, BUL
bullets and damage, SEN sensors, ACT actions, NN neural network, SIM
match simulation, GA genetic algorithm, PERF performance, DATA file
formats, HPC cluster operation, CLI command line, VIZ visualizer, AUD
audio, TST testing.

All numeric values in this document (speeds, damage, population sizes
and so on) are **defaults**. Every one of them MUST be exposed in the
configuration file (Section 15.2) so they can be tuned without code
changes.

## 1.4 Conventions

- **Units:** SI throughout. Distances in metres (m), time in seconds
  (s), speeds in m/s. Angles are radians internally; the configuration
  file uses degrees for readability.

- **Coordinates:** 2D, origin at the top-left corner of the arena, +x to
  the right, +y downward (screen convention). This matches the
  visualizer canvas and avoids flips.

- **Angles:** 0 points along +x (east). Positive angles rotate
  **clockwise** on screen (because +y is down). A soldier’s “right side”
  is therefore at heading + 90°.

- **Ticks:** the simulation advances in fixed steps called ticks. Tick 0
  is the initial state after spawning.

- **Team colours:** Blue (team 0) and Red (team 1), as suggested in the
  draft.

## 1.5 Source material

This specification is derived from two inputs supplied by Noah:

- **Rough draft** “CloseQuartersCombat specification.docx” (v0.1):
  overview, soldiers, bullets, neural network inputs and outputs, and
  other goals (speed, replay files, 60 fps web visualizer, 5-hour
  OnDemand chunks).

- **Hand-drawn map sketch** (photo of a legal pad), interpreted in
  Section 3.

Appendix A traces every statement in the rough draft to the section of
this document that implements it.

# 2. Product Overview

## 2.1 Vision

CQC trains AI soldiers to get better at one scenario: two squads of ten
pistol-armed soldiers fighting in a small square arena full of wall and
cover blocks. Every soldier on a team shares the same neural-network
“brain”. Each generation, many brains fight many matches against each
other, are scored, and the best survive while the rest are replaced by
mutated copies of good brains. Over thousands of generations, team
behaviour such as taking cover, flanking, reloading safely and using the
three voice commands should emerge without being programmed.

The simulator must be extremely fast so that tens of thousands of
generations fit into a handful of 5-hour cluster sessions, and it must
write replay files detailed enough that a separate web app can play any
recorded match back as an attractive 60 fps animation with effects and
sound.

## 2.2 Goals

**Table 2. Product goals**

| **ID** | **Goal**                                   | **Measured by**                                                                                  |
|--------|--------------------------------------------|--------------------------------------------------------------------------------------------------|
| G1     | Very fast headless simulation              | Throughput targets in Section 14 (matches per second per core).                                  |
| G2     | Brains measurably improve over generations | Rising win rate against a fixed scripted baseline bot and against the Hall of Fame (Section 13). |
| G3     | Rich, compact replay files                 | Replay contains everything the visualizer needs; typical size under 1 MB (Section 15.3).         |
| G4     | Attractive 60 fps web playback with sound  | Visualizer holds 60 fps on a mid-range laptop with all effects on (Section 17).                  |
| G5     | Runs safely in 5-hour HPC chunks           | Training stops cleanly before the time limit and resumes exactly from a checkpoint (Section 16). |
| G6     | Fair, varied maps                          | Every generated map is 180° rotationally symmetric and passes validation (Section 5).            |
| G7     | Human-playable mode in visualizer          | Matches the same behavior as the simulator.                                                      |

## 2.3 Non-goals for version 1

- No crossover/breeding. Reproduction is mutation only, as the draft
  specifies.

- No 3D, elevation, doors, destructible walls, grenades, or weapons
  other than the Glock 19.

- No online multiplayer, accounts or server backend. The visualizer is a
  static website.

- No GPU training. CPU parallelism is sufficient for networks of this
  size and is what Hellbender offers most of.

> **ASSUMPTION A-01** Human play, destructible cover and additional
> weapons are out of scope for v1. The architecture keeps them possible
> (for example, the action interface is shared by brains and a future
> keyboard controller).

## 2.4 System architecture

The two applications are fully decoupled. The simulator writes files;
the visualizer only reads them. This lets each be written in the best
language for its job, as the draft requests.

**Table 3. Components**

| **Component**       | **Language / stack**                | **Runs on**        | **Responsibilities**                                                                                                          |
|---------------------|-------------------------------------|--------------------|-------------------------------------------------------------------------------------------------------------------------------|
| cqc-core (library)  | Rust                                | Anywhere           | Map generation, physics, weapons, sensors, neural network, match runner, replay recorder. No I/O beyond what callers pass in. |
| cqc-sim (CLI)       | Rust                                | Hellbender, laptop | Training loop, GA, parallel scheduling, checkpoints, logs, replay sampling, single-match and benchmark commands.              |
| Replay files (.cqr) | Binary, gzip                        | Disk               | Contract between simulator and visualizer (Section 15.3).                                                                     |
| Run outputs         | JSON, JSONL, binary                 | Disk               | Config snapshot, generation log, checkpoints, champion genomes, replay index.                                                 |
| cqc-viz             | TypeScript, Vite, PixiJS, Web Audio | Browser            | Replay library, 60 fps player with effects and audio, training dashboard charts.                                              |

Data flow: config.toml → cqc-sim train → run folder (checkpoints,
generations.jsonl, replays/\*.cqr, replays/index.json) → copied to a
laptop or web host → cqc-viz loads the files in the browser.

| **ID**     | **Requirement**                                                                                                                                             | **Priority** |
|------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------|--------------|
| **ARC-01** | The simulator MUST be implemented in Rust (stable toolchain, 2021 edition or later) as a Cargo workspace with a core library crate and a CLI binary crate.  | **MUST**     |
| **ARC-02** | The core library MUST NOT depend on rendering, audio or networking crates, and MUST be usable without the file system (pure functions over in-memory data). | **MUST**     |
| **ARC-03** | The visualizer MUST be a static web app (TypeScript) that runs fully in the browser with no backend server.                                                 | **MUST**     |
| **ARC-04** | The only interface between simulator and visualizer MUST be the documented file formats in Section 15. The visualizer MUST NOT re-run the simulation.       | **MUST**     |
| **ARC-05** | Shared constants that both sides need (format version, event type codes, flag bits) SHOULD be defined once in schemas/ and checked by tests on both sides.  | **SHOULD**   |

# 3. Interpretation of the Map Sketch

<img src="./media/image1.jpg"
title="Noah’s hand-drawn sketch (cropped). Top: arena. Bottom: vision-cone detail."
style="width:4.16667in;height:5.55208in"
alt="Noah’s hand-drawn sketch (cropped). Top: arena. Bottom: vision-cone detail." />

*Figure 1. Noah’s hand-drawn sketch (cropped). Top: arena. Bottom:
vision-cone detail.*

The sketch is treated as a style and mechanics reference, not as a fixed
level layout (the draft calls for randomized maps). Each element is
interpreted as follows:

**Table 4. Sketch elements and their meaning**

| **Sketch element**                           | **Interpretation**                                                                                                                               | **Where specified** |
|----------------------------------------------|--------------------------------------------------------------------------------------------------------------------------------------------------|---------------------|
| Large square outline                         | The arena: a square, fully enclosed by boundary walls.                                                                                           | 5.1                 |
| Solid and hatched rectangles, one L-shape    | Wall/cover blocks made of whole grid tiles. Shapes include bars, squares and L-shapes. Hatching is the visual style for walls in the visualizer. | 5.3, 17.3           |
| Filled dots with a short line                | Soldiers: circles with a gun sticking out to indicate aim direction.                                                                             | 6.1, 17.4           |
| Dot with a double ring (bottom left)         | A soldier who is currently selected/highlighted (or speaking). The visualizer draws a selection ring.                                            | 17.4                |
| Speech bubble containing “1”                 | A proximity voice command (command 1 of 3) being broadcast by the soldier below it.                                                              | 9.5, 10, 17.6       |
| Dashed diagonal line (top)                   | A bullet trail/tracer from a shooter toward a target.                                                                                            | 8, 17.7             |
| Circle with arc and “120°” (bottom)          | The soldier’s 120° field of view: sensor rays from −60° to +60° around the facing direction.                                                     | 9.1, 17.5           |
| Dashed lines radiating from the small circle | Sensor rays (and possibly incoming bullet trails) extending to obstacles.                                                                        | 9.2, 17.5           |
| Thick dark stroke near the circle            | The position of the gun relative to the soldier.                                                                                                 | 9.2                 |

# 4. Technology Stack and Tooling

## 4.1 Simulator

**Table 5. Simulator stack**

| **Concern**     | **Choice**                                     | **Notes**                                                                                   |
|-----------------|------------------------------------------------|---------------------------------------------------------------------------------------------|
| Language        | Rust stable (1.80+)                            | Built with cargo build --release. Profile: lto = "fat", codegen-units = 1, panic = "abort". |
| Parallelism     | rayon                                          | Parallel iterator over matches in a generation.                                             |
| Random numbers  | rand + rand*xoshiro (Xoshiro256++) or rand*pcg | Seedable, fast, reproducible. Never use thread_rng in simulation code.                      |
| Config          | serde + toml                                   | Single config.toml file per run.                                                            |
| Logs / metadata | serde_json                                     | JSON and JSON Lines.                                                                        |
| Compression     | flate2 (gzip)                                  | Gzip chosen because browsers can decompress it natively (DecompressionStream).              |
| CLI parsing     | clap (derive)                                  | Subcommands in Section 18.                                                                  |
| Signals         | signal-hook or ctrlc                           | Graceful shutdown on SIGTERM / SIGINT / SIGUSR1.                                            |
| Benchmarks      | criterion                                      | Plus the built-in cqc-sim bench command.                                                    |
| Tests           | cargo test, proptest                           | Unit, property and determinism tests.                                                       |

## 4.2 Visualizer

**Table 6. Visualizer stack**

| **Concern** | **Choice**                                                     | **Notes**                                                                                                 |
|-------------|----------------------------------------------------------------|-----------------------------------------------------------------------------------------------------------|
| Language    | TypeScript (strict)                                            |                                                                                                           |
| Build tool  | Vite                                                           | Produces a static dist/ folder that can be hosted anywhere (GitHub Pages, Netlify, university web space). |
| Rendering   | PixiJS v8 (WebGL, WebGPU fallback)                             | Sprites, Graphics, particle containers, render textures for decals.                                       |
| Audio       | Web Audio API (optionally Howler.js)                           | Positional stereo panning, voice limiting.                                                                |
| UI          | Plain TS + lightweight framework (Preact or Svelte) for panels | Game canvas stays outside the framework for performance.                                                  |
| Charts      | uPlot or Chart.js                                              | Training dashboard.                                                                                       |
| Tests       | Vitest + Playwright                                            | Parser unit tests and a smoke test that loads a sample replay.                                            |

# 5. World and Map

## 5.1 Arena dimensions

The draft describes “a large square divided into hundreds of squares
that are either walls or empty space”. The arena is a square grid of
square tiles.

**Table 7. Arena parameters**

| **Parameter**         | **Default**                        | **Config key**           | **Notes**                                                           |
|-----------------------|------------------------------------|--------------------------|---------------------------------------------------------------------|
| Grid size             | 100 x 100 tiles                    | map.grid_size            | “Hundreds of squares”. Includes the boundary ring.                  |
| Tile size             | 1.0 m                              | map.tile_size_m          | Arena is therefore 30 m × 30 m, with 28 m × 28 m playable interior. |
| Boundary              | 1-tile wall ring                   | fixed                    | Always present. Nothing can leave the arena.                        |
| Interior wall density | 12% to 20% of interior tiles       | map.wall_density_min/max | Enough cover to matter, not a maze.                                 |
| Spawn zones           | Columns 1–3 (Blue) and 26–28 (Red) | map.spawn_depth          | Kept free of walls.                                                 |

> A soldier (0.5 m wide) fits through a 1-tile gap.

## 5.2 Tile types

- **Empty (0):** walkable, bullets and sensor rays pass through.

- **Wall (1):** blocks movement, bullets, sensor rays and line of sight
  completely. Walls are indestructible and impenetrable.

Spawn zones are metadata on top of empty tiles, not a separate tile
type. Wall “blocks” in the sketch (bars, squares, L-shapes, and other
shapes) are simply groups of adjacent wall tiles.

## 5.3 Procedural generation algorithm

Maps are generated from a 64-bit seed so that any map can be recreated
exactly. The generator builds one half of the map and copies it by 180°
rotation, which guarantees fairness (Section 5.4).

1.  Create an N × N grid of Empty tiles and set the outer ring to Wall.

2.  Choose a target wall count uniformly between the configured minimum
    and maximum density.

3.  Repeatedly pick a **stamp** shape from the wall stamp library table
    below with configurable weights, a random rotation (0°, 90°, 180°,
    270°) and a random position whose anchor lies in the left half of
    the interior (x \< N/2), or straddles the centre line.

4.  Reject the stamp if any of its tiles would fall inside either spawn
    zone, or would touch an existing interior wall block (keep at least
    1 empty tile between blocks, so blocks stay distinct like the
    sketch). The 1-tile gap rule is configurable (map.block_gap).

5.  Place the stamp at (x, y) and its mirror at (N−1−x, N−1−y). If a
    stamp overlaps its own mirror near the centre, accept it as long as
    the result is still symmetric.

6.  Stop when the wall count reaches the target or after
    map.max_attempts (default 2,000) failed placements.

7.  Run validation (Section 5.5). If validation fails, discard and
    regenerate using the next sub-seed (seed, attempt index). After 50
    failures, fall back to a fixed known-good map and log a warning.

**Table 8. Wall stamp library**

| **Stamp**             | **Tiles** | **Default weight** | **Sketch reference**                |
|-----------------------|-----------|--------------------|-------------------------------------|
| Bar 2×1               | 2         | 15%                | Short barrier                       |
| Bar 3×1 / 4×1         | 3–4       | 25%                | Solid rectangle, top-left of sketch |
| Long bar 5×1 / 6×1    | 5–6       | 10%                | Top of the L-shape                  |
| Square 2×2            | 4         | 15%                | Small cover box                     |
| Square 3×3 / Rect 3×2 | 6–9       | 15%                | Hatched square, right of sketch     |
| L-shape (5 + 2)       | 7         | 15%                | Hatched L, top-right of sketch      |
| T-shape / plus        | 5–7       | 5%                 | Variety                             |

<img src="./media/image2.png"
title="Example generated 30 × 30 map (illustrative). Blue spawn zone left, Red spawn zone right, 180° rotational symmetry about the centre."
style="width:4.47917in;height:4.47917in"
alt="Example generated 30 × 30 map (illustrative). Blue spawn zone left, Red spawn zone right, 180° rotational symmetry about the centre." />

*Figure 2. Example generated 30 × 30 map (illustrative). Blue spawn zone
left, Red spawn zone right, 180° rotational symmetry about the centre.*

## 5.4 Fairness and symmetry

The draft requires maps that are “symmetrically fair to both” teams.
Mirror symmetry across a vertical line would also be fair, but 180°
rotational symmetry (point symmetry) is preferred because it removes any
left/right handedness bias. Every position, wall and spawn point for
Blue has an exact counterpart for Red at (N−1−x, N−1−y) in tile space,
or (W−x, W−y) in continuous space.

Fairness is further enforced at the scheduling level: every pairing is
played twice on the same map with the teams swapping sides (Section
13.2). Any residual map bias therefore cancels out in fitness.

## 5.5 Validation rules

- **Connectivity:** flood fill from Blue spawn must reach every empty
  tile and Red spawn. No sealed pockets (any unreachable empty tile is
  converted to wall, and density is re-checked).

- **Passability:** every empty region must be reachable by a 0.5 m
  circle, so no diagonal-only gaps. Tiles that touch walls only at
  corners are allowed, but diagonal “pinch points” between two walls
  touching at a corner are rejected.

- **Spawn clearance:** spawn zones and a 1-tile buffer in front of them
  contain no walls.

- **No spawn camping lines:** there must be no unobstructed straight
  line from any Blue spawn point to any Red spawn point (checked with
  tile ray casts). This forces at least some cover between teams.
  Configurable; can be disabled.

- **Density:** final interior wall density within the configured range.

- **Symmetry:** an explicit check that tile\[y\]\[x\] ==
  tile\[N−1−y\]\[N−1−x\] for all tiles.

## 5.6 Spawning

Each team’s 10 soldiers spawn at evenly spaced positions down the centre
of their spawn zone (column 2.5 for Blue, 27.5 for Red), with a small
random vertical jitter (±0.3 m) drawn from the match RNG and mirrored
for the opposite team. Blue soldiers face 0° (east); Red soldiers face
180° (west).

## 5.7 Map requirements

| **ID**     | **Requirement**                                                                                                               | **Priority** |
|------------|-------------------------------------------------------------------------------------------------------------------------------|--------------|
| **MAP-01** | The map MUST be a square grid of grid_size × grid_size tiles of side tile_size_m, enclosed by a wall ring.                    | **MUST**     |
| **MAP-02** | Tiles MUST be exactly one of Empty or Wall.                                                                                   | **MUST**     |
| **MAP-03** | Map generation MUST be a pure function of (seed, map config) and produce identical maps on every machine.                     | **MUST**     |
| **MAP-04** | Every generated map MUST satisfy the configured symmetry exactly and pass all validation rules in 5.5.                        | **MUST**     |
| **MAP-05** | Walls MUST block movement, bullets, sensor rays and voice-command line of sight checks (if enabled).                          | **MUST**     |
| **MAP-06** | The generator SHOULD support a stamp library with weights, rotations and a minimum gap between blocks.                        | **SHOULD**   |
| **MAP-07** | A cqc-sim mapgen --seed S --out map.png command SHOULD render a map to PNG (and JSON) for quick inspection.                   | **SHOULD**   |
| **MAP-08** | The simulator COULD accept hand-made maps from a text file (# wall, . empty, B/R spawn tiles) for testing specific scenarios. | **SHOULD**   |
| **MAP-09** | Spawn positions SHOULD be generated per 5.6 and be symmetric between teams.                                                   | **SHOULD**   |

# 6. Soldiers

## 6.1 Body and appearance

“Soldiers are represented by circles (red and blue teams…). Soldiers
also have a visible gun attached to their right side that sticks out to
indicate the direction of their aim.” (draft)

**Table 9. Soldier body**

| **Property** | **Default**                    | **Notes**                                                                                                       |
|--------------|--------------------------------|-----------------------------------------------------------------------------------------------------------------|
| Shape        | Circle                         | Collision and hit detection use this circle.                                                                    |
| Radius       | 0.25 m                         | Shoulder width of about 0.5 m, viewed from above.                                                               |
| Gun          | Line segment on the right side | Starts 0.15 m to the right of centre and extends 0.35 m forward, parallel to heading. Visual and muzzle origin. |
| Team         | Blue (0) or Red (1)            |                                                                                                                 |
| Count        | 10 per team                    | match.soldiers_per_team                                                                                         |
| Health       | 100 HP                         | No regeneration.                                                                                                |

## 6.2 Soldier state

**Table 10. Per-soldier simulation state**

| **Field**     | **Type** | **Description**                                                    |
|---------------|----------|--------------------------------------------------------------------|
| id            | u8       | 0–9 Blue, 10–19 Red.                                               |
| team          | u8       | 0 Blue, 1 Red.                                                     |
| pos           | Vec2 f32 | Centre position in metres.                                         |
| heading       | f32      | Radians, wrapped to \[−π, π).                                      |
| vel           | Vec2 f32 | Current velocity (for replay flags and accuracy penalty).          |
| hp            | f32      | 0–100. Dead when ≤ 0.                                              |
| alive         | bool     |                                                                    |
| mag           | u8       | Rounds in the magazine (0–15).                                     |
| chambered     | bool     | Optional realism flag; see 7.3.                                    |
| reserve       | u16      | Spare rounds not in the gun.                                       |
| reload_timer  | f32      | Seconds remaining in a reload; 0 if not reloading.                 |
| shot_cooldown | f32      | Seconds until the trigger can fire again.                          |
| recoil_bloom  | f32      | Extra spread (radians) that decays over time.                      |
| sprinting     | bool     | Set from the action this tick.                                     |
| comm_cooldown | f32      | Seconds until another voice command can be sent.                   |
| heard\[3\]    | f32 × 3  | Decaying strength of commands 1, 2, 3 heard recently.              |
| last_action   | Action   | Held between brain decisions.                                      |
| memory\[k\]   | f32 × k  | Optional recurrent memory (Section 11.4).                          |
| stats         | struct   | Shots, hits, damage dealt/taken, kills, time alive, commands sent. |

Implementation note: store soldiers as a struct-of-arrays inside the
match (for example pos_x: \[f32; 20\]) for cache efficiency, or as a
small array of compact structs. With only 20 soldiers either is fast;
choose whichever keeps the code clear and measure.

## 6.3 Movement model

“Soldiers can move around the map, sprint, and turn.” (draft). Movement
is in the soldier’s local frame: forward/backward along the heading and
strafe left/right perpendicular to it. Velocity is set directly from the
action (no momentum), then clipped by collisions.

**Table 11. Movement parameters**

| **Parameter**             | **Default**                                                                                  | **Notes**                                                                                                       |
|---------------------------|----------------------------------------------------------------------------------------------|-----------------------------------------------------------------------------------------------------------------|
| Walk speed (forward)      | 1.6 m/s                                                                                      | Brisk tactical walk.                                                                                            |
| Backpedal speed           | 1.0 m/s                                                                                      | Moving backward is slower.                                                                                      |
| Strafe speed              | 1.3 m/s                                                                                      |                                                                                                                 |
| Sprint speed              | 5.0 m/s                                                                                      | Forward only. Requires the forward output \> 0.                                                                 |
| Diagonal handling         | Normalize                                                                                    | Combined forward + strafe vector is scaled so its length never exceeds the max speed of the dominant component. |
| Max turn rate (normal)    | 360°/s                                                                                       | Turn output in \[−1, 1\] times this rate.                                                                       |
| Max turn rate (sprinting) | 180°/s                                                                                       | Sprinting reduces agility.                                                                                      |
| Sprint restrictions       | Cannot shoot or reload-start while sprinting; a reload in progress is paused while sprinting |                                                                                                                 |
| Wounded slowdown          | Off                                                                                          | Optional: below 30 HP, speeds × 0.7 (soldier.wounded_slowdown).                                                 |

## 6.4 Collision

1.  Compute desired displacement d = vel × dt.

2.  Move in sub-steps so no single sub-step exceeds 0.2 m (at 5 m/s and
    60 Hz, one step is 0.083 m, so one sub-step is normally enough).

3.  Resolve circle-versus-tile collisions: for each wall tile
    overlapping the circle’s bounding box, push the circle out along the
    shortest separation vector (closest point on the tile’s box). This
    produces sliding along walls.

4.  Resolve circle-versus-circle collisions between all living soldiers
    (both teams): if two circles overlap, push each apart by half the
    overlap along the line between centres. Dead soldiers do not
    collide.

5.  Repeat steps 3–4 up to 3 iterations or until no overlaps remain.

6.  Clamp positions to the interior as a final safety net.

## 6.5 Health and death

- Soldiers start with 100 HP. Each bullet hit removes HP according to
  Section 8.3.

- At HP ≤ 0 the soldier dies immediately: removed from collision,
  sensing and hearing; its body remains as a visual-only marker in the
  replay.

- There is no healing, revival or respawn within a match.

- Kills are credited to the shooter’s team (and the shooter individually
  for statistics). Friendly-fire kills are recorded separately and count
  against the shooter’s team in fitness.

## 6.6 Soldier requirements

| **ID**     | **Requirement**                                                                                                                                                  | **Priority** |
|------------|------------------------------------------------------------------------------------------------------------------------------------------------------------------|--------------|
| **SOL-01** | Each team MUST have exactly soldiers_per_team soldiers (default 10). All soldiers on a team MUST use the same brain (identical weights) but keep separate state. | **MUST**     |
| **SOL-02** | Soldiers MUST be circles of configurable radius that collide with walls and with every other living soldier.                                                     | **MUST**     |
| **SOL-03** | Movement MUST support forward/back, strafe, turn and sprint with the speeds and rules in 6.3.                                                                    | **MUST**     |
| **SOL-04** | Collision resolution MUST never leave a soldier inside a wall tile or outside the arena (tested by property tests with random actions).                          | **MUST**     |
| **SOL-05** | Health, death and kill attribution MUST follow 6.5.                                                                                                              | **MUST**     |
| **SOL-06** | All movement parameters SHOULD be configurable, including an optional wounded slowdown.                                                                          | **SHOULD**   |
| **SOL-07** | Soldiers MUST track the per-soldier statistics listed in 6.2 for fitness and replay summaries.                                                                   | **MUST**     |

# 7. Weapon: Glock 19

“Use a Glock 19 ammo as a model for statistics. The gun fire rate and
capacity are also based on a Glock 19.” (draft). The tables below
separate approximate real-world reference figures from the values the
game actually uses.

## 7.1 Real-world reference (approximate)

**Table 12. Glock 19 reference figures (approximate, for modelling
only)**

| **Property**           | **Approximate real value**           | **Notes**                                                              |
|------------------------|--------------------------------------|------------------------------------------------------------------------|
| Cartridge              | 9×19 mm Parabellum                   | Common load: 115 grain (7.45 g) full metal jacket.                     |
| Barrel length          | 102 mm (4.02 in)                     | Compact pistol.                                                        |
| Muzzle velocity        | 340–375 m/s (about 1,120–1,230 ft/s) | Varies by load; 360 m/s is a typical 115 gr figure from a 4 in barrel. |
| Muzzle energy          | About 460–490 J                      |                                                                        |
| Action                 | Semi-automatic, striker-fired        | One shot per trigger pull.                                             |
| Standard magazine      | 15 rounds                            | Plus one in the chamber if topped off.                                 |
| Practical rate of fire | 3–5 aimed shots per second           | Limited by recoil recovery, not mechanics.                             |
| Reload time (trained)  | About 1.5–2.5 s                      | Faster with rounds still chambered.                                    |
| Effective range        | About 50 m                           | Arena maximum is about 40 m.                                           |
| Case ejection          | To the right                         | Used for a visual effect.                                              |

## 7.2 Game parameters

**Table 13. Weapon parameters used by the simulation**

| **Parameter**              | **Default**                   | **Config key**             |
|----------------------------|-------------------------------|----------------------------|
| Magazine capacity          | 15                            | weapon.mag_capacity        |
| Chamber +1 rule            | Off (15 total in gun)         | weapon.chamber_plus_one    |
| Spare ammo (reserve)       | 45 rounds (3 spare magazines) | weapon.reserve_rounds      |
| Minimum time between shots | 0.20 s (max 5 shots/s)        | weapon.min_shot_interval_s |
| Reload time (rounds left)  | 1.8 s                         | weapon.reload_time_s       |
| Reload time (empty)        | 2.2 s                         | weapon.reload_empty_time_s |
| Bullet speed               | 360 m/s                       | weapon.muzzle_velocity_mps |
| Max bullet travel          | 60 m                          | weapon.max_range_m         |
| Base spread (standing, 1σ) | 0.8°                          | weapon.spread_still_deg    |
| Moving spread (1σ)         | 2.0°                          | weapon.spread_moving_deg   |
| Recoil bloom per shot      | +1.5°                         | weapon.recoil_per_shot_deg |
| Recoil recovery            | 6°/s                          | weapon.recoil_recovery_dps |
| Max recoil bloom           | 6°                            | weapon.recoil_max_deg      |
| Muzzle offset              | 0.15 m right, 0.35 m forward  | weapon.muzzle_offset_m     |

## 7.3 Firing rules

1.  The shoot action is a trigger pull. A shot is fired on a tick when
    **all** are true: the shoot output is active, the soldier is alive,
    not sprinting, not reloading, mag \> 0, and shot_cooldown ≤ 0.

2.  If the shoot output is active but mag == 0, a dry-fire “click” event
    is recorded (for sound) at most once per 0.5 s, and no bullet is
    fired. There is **no automatic reload**: the brain must learn to
    reload.

3.  On firing: mag -= 1, shot_cooldown = min_shot_interval, compute the
    shot direction (7.4), spawn a bullet at the muzzle position, add
    recoil bloom, and record a ShotFired event.

4.  Semi-automatic behaviour is approximated by the minimum shot
    interval; the trigger does not need to be released between shots.

5.  If the muzzle position is inside a wall (soldier pressed against a
    wall facing it), the bullet immediately impacts that wall at the
    soldier’s edge.

## 7.4 Accuracy model

Each shot direction is the soldier’s heading plus a random angular error
drawn from a normal distribution:

> sigma = (moving ? spread_moving : spread_still) + recoil_bloom
>
> error = Normal(0, sigma) // from the match RNG
>
> angle = heading + error
>
> recoil_bloom = min(recoil_bloom + recoil_per_shot, recoil_max)
>
> // every tick: recoil_bloom = max(0, recoil_bloom - recoil_recovery \*
> dt)

“Moving” means the soldier’s speed this tick is above 0.2 m/s. At 10 m
with σ = 0.8°, the 1σ error is about 0.14 m, so a stationary first shot
at a 0.5 m wide target hits roughly 90% of the time; rapid fire while
moving is much less accurate. This rewards stopping to shoot and
controlling fire rate.

## 7.5 Reloading

1.  Reload starts when the reload output is active, the soldier is not
    already reloading, not sprinting, mag \< mag_capacity and reserve \>
    0.

2.  Duration is reload_time_s (or reload_empty_time_s if mag == 0). The
    soldier cannot shoot during a reload. Moving and turning are
    allowed.

3.  Sprinting pauses the reload timer (the soldier is running, not
    reloading).

4.  On completion: rounds = min(capacity, mag + reserve); reserve
    decreases accordingly; record ReloadEnd.

5.  A reload cannot be cancelled once started.

| **ID**     | **Requirement**                                                                                                 | **Priority** |
|------------|-----------------------------------------------------------------------------------------------------------------|--------------|
| **WPN-01** | Weapons MUST use the Glock 19-derived defaults in Section 7.2 and expose all of them in configuration.          | **MUST**     |
| **WPN-02** | Firing MUST obey the conditions in 7.3, including no fire while sprinting or reloading and no automatic reload. | **MUST**     |
| **WPN-03** | Shot direction MUST include random spread per 7.4 using the deterministic match RNG.                            | **MUST**     |
| **WPN-04** | Reloading MUST follow 7.5 and emit ReloadStart / ReloadEnd events.                                              | **MUST**     |
| **WPN-05** | Dry-fire clicks SHOULD be recorded as events for the visualizer.                                                | **SHOULD**   |
| **WPN-06** | An optional chamber +1 mode COULD be supported.                                                                 | **COULD**    |

# 8. Bullets and Damage

## 8.1 Ballistics

“They are also realistic in terms of speed.” (draft). Bullets are
simulated as fast-moving points with real travel time rather than
instant hits. At 360 m/s a bullet moves 6 m per 60 Hz tick, so collision
MUST use swept segments.

1.  Each tick, a live bullet travels from its current position p to p +
    v·dt.

2.  Find the **earliest** intersection along that segment among: wall
    tiles (grid DDA traversal), and the circles of all living soldiers
    except the shooter (on the bullet’s first tick only, to avoid
    self-hits from the muzzle offset).

3.  If the earliest hit is a wall: record BulletHitWall with the exact
    impact point and the wall face normal, and remove the bullet.

4.  If the earliest hit is a soldier: apply damage (8.3), record
    BulletHitSoldier, and remove the bullet. Bullets do not pass through
    bodies.

5.  If the bullet has travelled max_range_m, remove it silently (cannot
    happen inside a 30 m arena with walls, but kept as a guard).

6.  Gravity and drag are ignored: over 40 m a 9 mm bullet drops only a
    few centimetres and loses little speed, which is irrelevant in
    top-down 2D.

Friendly fire is **on**: bullets hit any soldier in their path,
including teammates. This is realistic and creates pressure to learn
spacing and fire discipline.

## 8.2 Hit quality

“Damage can be randomized with each successful hit, rewarding hits
towards the center of an enemy soldier.” (draft). Hit quality is
measured by how close the bullet’s path passes to the centre of the
target circle:

> // c = target centre, r = target radius, bullet path with unit
> direction u through point p
>
> offset = \| (c - p) x u \| // perpendicular distance from centre to
> the path
>
> q = offset / r // 0.0 = dead centre, 1.0 = grazing edge

## 8.3 Damage formula

> mean(q) = dmg_edge + (dmg_center - dmg_edge) \* (1 - q\*q)
>
> damage = mean(q) \* Uniform(1 - dmg_jitter, 1 + dmg_jitter)
>
> if q \< crit_zone and Uniform(0,1) \< crit_chance: damage = 100 //
> incapacitating hit
>
> damage = clamp(round(damage), 1, 100)

**Table 14. Damage parameters**

| **Parameter** | **Default** | **Meaning**                                       |
|---------------|-------------|---------------------------------------------------|
| dmg_center    | 70          | Mean damage for a perfectly centred hit.          |
| dmg_edge      | 20          | Mean damage for a grazing hit.                    |
| dmg_jitter    | 0.25        | ±25% uniform randomness on every hit.             |
| crit_zone     | 0.2         | Hits with q below this can be critical.           |
| crit_chance   | 0.15        | Chance a central hit is instantly incapacitating. |

**Table 15. Resulting damage by hit quality**

| **Hit quality q** | **Mean damage** | **Range (±25%)**          | **Hits to kill (typical)** |
|-------------------|-----------------|---------------------------|----------------------------|
| 0.00 (centre)     | 70              | 53–88 (15% chance of 100) | 1–2                        |
| 0.25              | 67              | 50–84                     | 2                          |
| 0.50              | 58              | 43–72                     | 2                          |
| 0.75              | 42              | 31–52                     | 2–3                        |
| 1.00 (graze)      | 20              | 15–25                     | 4–6                        |

This reflects real pistol wounding loosely: 9 mm rounds usually need
several hits to stop someone, centre-mass hits are far more effective
than grazes, and occasionally a single hit ends the fight. It gives the
evolutionary pressure the draft wants: soldiers that aim well and wait
for a clean shot win.

> **ASSUMPTION A-12** The damage model (70 centre, 20 graze, ±25%, 15%
> critical) is a gameplay approximation, not a medical model. It is
> tuned so a typical fight lasts 2–3 hits.

## 8.4 Bullet requirements

| **ID**     | **Requirement**                                                                                                                                   | **Priority** |
|------------|---------------------------------------------------------------------------------------------------------------------------------------------------|--------------|
| **BUL-01** | Bullets MUST travel at muzzle_velocity_mps with swept-segment collision against walls and soldiers each tick, using the earliest hit.             | **MUST**     |
| **BUL-02** | Walls MUST stop bullets completely (no penetration, no ricochet).                                                                                 | **MUST**     |
| **BUL-03** | Damage MUST be computed with the hit-quality formula in 8.2–8.3 using the match RNG.                                                              | **MUST**     |
| **BUL-04** | Friendly fire MUST be supported and configurable; the shooter MUST NOT be able to hit themselves.                                                 | **MUST**     |
| **BUL-05** | Every shot, wall impact and soldier hit MUST produce a replay event with exact positions so the visualizer can draw accurate tracers and impacts. | **MUST**     |
| **BUL-06** | Bullets SHOULD be stored in a pre-allocated pool (no heap allocation per shot).                                                                   | **SHOULD**   |
| **BUL-07** | Ricochets and wall penetration COULD be added later behind config flags.                                                                          | **COULD**    |

# 9. Sensors (Neural Network Inputs)

“Each soldier has certain abilities and sensors. These are mapped out as
outputs and inputs for a neural network respectively.” (draft). This
section defines every input exactly, including its order in the input
vector and how it is normalized.

## 9.1 Ray layout

“Three sets of five distance rays from each soldier evenly spaced along
a 120° angle in the direction they are facing, starting from 60°
counterclockwise to 60° clockwise.” (draft)

<img src="./media/image3.png"
title="Sensor ray layout: five rays per set at −60°, −30°, 0°, +30°, +60° relative to the heading."
style="width:4.89583in;height:4.375in"
alt="Sensor ray layout: five rays per set at −60°, −30°, 0°, +30°, +60° relative to the heading." />

*Figure 3. Sensor ray layout: five rays per set at −60°, −30°, 0°, +30°,
+60° relative to the heading.*

**Table 16. Ray angles**

| **Ray** | **Angle relative to heading** | **Direction**                                    |
|---------|-------------------------------|--------------------------------------------------|
| R1      | −60°                          | Furthest counterclockwise (front-left on screen) |
| R2      | −30°                          | Front-left                                       |
| R3      | 0°                            | Straight ahead (along the gun)                   |
| R4      | +30°                          | Front-right                                      |
| R5      | +60°                          | Furthest clockwise (front-right on screen)       |

All rays originate at the soldier’s centre. The maximum sensing range
R_max is 40 m (just under the arena diagonal), so a ray can see across
the whole arena if nothing blocks it.

## 9.2 The three ray sets

**Table 17. Ray sets**

| **Set**               | **What the ray reports**                                                                                                                                    | **Blocked by walls?**                   |
|-----------------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------|-----------------------------------------|
| Wall rays (R1–R5)     | Distance to the first wall tile along the ray (grid DDA). Always hits something because of the boundary ring.                                               | Yes (that is what it measures).         |
| Enemy rays (R1–R5)    | Distance to the first living enemy soldier whose circle the ray intersects, if that enemy is closer than the wall hit on the same ray. Otherwise “nothing”. | Yes. Soldiers cannot see through walls. |
| Friendly rays (R1–R5) | Distance to the first living teammate whose circle the ray intersects, if closer than the wall hit. Otherwise “nothing”.                                    | Yes.                                    |

Soldiers do not block each other’s rays across sets: an enemy ray can
pass a teammate and report an enemy behind them. (A teammate in the line
of fire is exactly what the friendly ray set is for.)

## 9.3 Normalization

Ray readings are converted to a “closeness” value in \[0, 1\], where 0
means nothing detected (or at maximum range) and values near 1 mean very
close. This encoding is better for a small neural network than raw
distances because “nothing seen” and “far away” both map to 0 and urgent
nearby threats produce strong signals.

> closeness(d) = 0 if nothing hit
>
> = 1 - min(d, R_max) / R_max otherwise

## 9.4 Scalar inputs

**Table 18. Scalar inputs**

| **Input**           | **Source in draft**                                                                 | **Encoding**                                                                                                            |
|---------------------|-------------------------------------------------------------------------------------|-------------------------------------------------------------------------------------------------------------------------|
| Own health          | “Soldiers know their own health level.”                                             | hp / 100, in \[0, 1\].                                                                                                  |
| Team average health | “Soldiers also know about their own team’s average health.”                         | Sum of HP of all 10 teammates (dead count as 0) / (100 × 10). This doubles as a measure of how many teammates are left. |
| Ammo in magazine    | “Soldiers know the remaining ammo in their gun (Glock 19) before having to reload.” | mag / mag_capacity, in \[0, 1\].                                                                                        |
| Heard command 1     | “Soldiers can also hear three basic commands from nearby allies (1, 2, and 3).”     | Decaying signal in \[0, 1\] (9.5).                                                                                      |
| Heard command 2     | as above                                                                            | as above                                                                                                                |
| Heard command 3     | as above                                                                            | as above                                                                                                                |

## 9.5 Hearing model for voice commands

1.  When a soldier emits command k (1, 2 or 3), every **living
    teammate** within hearing_radius (default 10 m) of the speaker hears
    it. Enemies never hear commands.

2.  Hearing is not blocked by walls (it is a voice, not a sightline). An
    option comms.require_los = true makes walls block it.

3.  The hearer’s heard\[k\] input is set to 1.0 on the tick the command
    is heard.

4.  Each tick, every heard\[k\] decays linearly toward 0 over
    comms.decay_s (default 1.0 s), so a command is “remembered” for
    about a second.

5.  If several teammates send the same command, the value is simply
    reset to 1.0 (the maximum).

6.  The speaker does not hear its own command.

7.  Strength does not fall off with distance inside the radius (keeps
    the signal simple and reliable).

## 9.6 Complete input vector

**Table 19. Baseline input vector (21 inputs)**

| **Index** | **Name**             | **Range**                     |
|-----------|----------------------|-------------------------------|
| 0–4       | wall_ray\[R1..R5\]   | \[0, 1\] closeness            |
| 5–9       | enemy_ray\[R1..R5\]  | \[0, 1\] closeness, 0 if none |
| 10–14     | friend_ray\[R1..R5\] | \[0, 1\] closeness, 0 if none |
| 15        | own_health           | \[0, 1\]                      |
| 16        | team*avg*health      | \[0, 1\]                      |
| 17        | mag_ammo             | \[0, 1\]                      |
| 18        | heard*cmd*1          | \[0, 1\]                      |
| 19        | heard*cmd*2          | \[0, 1\]                      |
| 20        | heard*cmd*3          | \[0, 1\]                      |

## 9.7 Optional extra inputs

The draft’s input list is the baseline and MUST be the default. The
following inputs are useful in practice and SHOULD be implemented behind
individual config flags (all off by default) so Noah can experiment:

**Table 20. Optional sensor extensions**

| **Flag**                    | **Input(s)**                               | **Why it may help**                                                                      |
|-----------------------------|--------------------------------------------|------------------------------------------------------------------------------------------|
| sensors.extra.reloading     | 1 if reloading else 0                      | Without it, a soldier cannot tell it is mid-reload and may “pull the trigger” uselessly. |
| sensors.extra.reserve_ammo  | reserve / initial reserve                  | Lets brains conserve ammo late in a match.                                               |
| sensors.extra.enemies_alive | living enemies / 10                        | Knowledge of the score.                                                                  |
| sensors.extra.time_left     | remaining time / max time                  | Lets brains become aggressive before timeout.                                            |
| sensors.extra.damage_taken  | Spike of 1.0 when hit, decays over 0.5 s   | Lets a soldier react to being shot from outside its field of view.                       |
| sensors.extra.memory        | k recurrent values (11.4)                  | Short-term memory.                                                                       |
| sensors.mode = "sectors"    | Changes how the 15 ray values are computed | See 9.8.                                                                                 |

## 9.8 Design concern: gaps between rays

With five rays spaced 30° apart, the gap between adjacent rays at
distance d is about 0.52 × d. At 10 m the gap is about 5 m, so an enemy
standing between two rays is invisible even though it is inside the 120°
field of view. This makes it hard for early brains to track targets, and
evolution may compensate by constantly turning to sweep.

Two mitigations are specified as options. The default remains exactly
what the draft describes.

- **Sector mode** (sensors.mode = "sectors"): each of the 5 values
  reports the nearest entity of that type whose centre lies within a 24°
  sector centred on the ray angle (sectors tile the full 120°), with
  line of sight checked by a ray to that entity. Same input count, no
  blind gaps.

| **ID**     | **Requirement**                                                                                                                                    | **Priority** |
|------------|----------------------------------------------------------------------------------------------------------------------------------------------------|--------------|
| **SEN-01** | Sensors MUST produce the 21-value input vector in the exact order of 9.6, normalized as specified.                                                 | **MUST**     |
| **SEN-02** | Wall, enemy and friendly rays MUST be cast at −60°, −30°, 0°, +30°, +60° relative to heading, with enemy and friendly detection occluded by walls. | **MUST**     |
| **SEN-03** | Ray–wall intersection MUST use exact grid DDA traversal; ray–soldier intersection MUST use exact ray–circle tests.                                 | **MUST**     |
| **SEN-04** | Voice commands MUST be heard only by living teammates within the hearing radius, decaying per 9.5.                                                 | **MUST**     |
| **SEN-05** | The optional inputs in 9.7 **MUST** be implemented behind config flags, with the network input size derived automatically from the enabled flags.  | **MUST**     |
| **SEN-06** | Sector mode (9.8) **MUST** be implemented as an alternative sensor mode.                                                                           | **MUST**     |
| **SEN-07** | Dead soldiers MUST NOT be detected by any ray.                                                                                                     | **MUST**     |

# 10. Actions (Neural Network Outputs)

“Soldiers can move around the map, sprint, and turn. Soldiers can also
shoot and reload. Soldiers can send proximity messages (1, 2, and 3).”
(draft)

**Table 21. Output vector (9 outputs)**

| **Index** | **Output**   | **Raw range (tanh)** | **Interpretation**                                                                                  |
|-----------|--------------|----------------------|-----------------------------------------------------------------------------------------------------|
| 0         | move_forward | \[−1, 1\]            | Positive = forward at up to walk speed; negative = backpedal. Dead zone \|x\| \< 0.1 = no movement. |
| 1         | strafe       | \[−1, 1\]            | Negative = strafe left, positive = strafe right. Dead zone \|x\| \< 0.1.                            |
| 2         | turn         | \[−1, 1\]            | Turn rate = x × max turn rate. Negative = counterclockwise.                                         |
| 3         | sprint       | \[−1, 1\]            | Sprint if x \> 0 and move_forward \> 0.1.                                                           |
| 4         | shoot        | \[−1, 1\]            | Pull trigger if x \> 0 (subject to firing rules 7.3).                                               |
| 5         | reload       | \[−1, 1\]            | Start reload if x \> 0 (subject to 7.5).                                                            |
| 6         | comm_1       | \[−1, 1\]            | Voice command selection; see below.                                                                 |
| 7         | comm_2       | \[−1, 1\]            |                                                                                                     |
| 8         | comm_3       | \[−1, 1\]            |                                                                                                     |

## 10.1 Command emission

1.  Let m be the largest of outputs 6, 7, 8 and k its command number.

2.  If m \> comms.threshold (default 0.5) and the soldier’s
    comm_cooldown ≤ 0, the soldier broadcasts command k this tick and
    comm_cooldown = comms.cooldown_s (default 1.0 s).

3.  Otherwise nothing is sent.

4.  The commands have **no built-in meaning**. As the draft says,
    “through training they may learn to assign these commands to
    specific tasks or operations to build teamwork.”

## 10.2 Decision rate and action holding

Brains are evaluated every sim.brain_interval_ticks ticks (default 4, so
15 decisions per second at 60 Hz, about a human reaction time of 67 ms).
Between decisions, the last continuous actions (move, strafe, turn,
sprint, shoot) are held. Discrete one-shot actions (reload start,
command send) only trigger on the decision tick.

| **ID**     | **Requirement**                                                                                                                                       | **Priority** |
|------------|-------------------------------------------------------------------------------------------------------------------------------------------------------|--------------|
| **ACT-01** | The network MUST have the 9 outputs in the order of the output table, each passed through tanh.                                                       | **MUST**     |
| **ACT-02** | Output interpretation MUST follow the thresholds and dead zones above; all thresholds MUST be configurable.                                           | **MUST**     |
| **ACT-03** | Command emission MUST follow 10.1 including cooldown.                                                                                                 | **MUST**     |
| **ACT-04** | Actions MUST be applied through a single Action struct so brains, the scripted baseline bot and any future human controller share the same interface. | **MUST**     |
| **ACT-05** | The decision interval SHOULD be configurable per 10.2.                                                                                                | **SHOULD**   |

# 11. Neural Network

“The network is efficient in size, optimizing learning potential and
performance simultaneously.” (draft). A small fixed-topology
feed-forward network is used. Topology does not evolve; only weights and
biases do.

## 11.1 Default architecture

**Table 22. Default network**

| **Layer** | **Size** | **Activation** | **Parameters**         |
|-----------|----------|----------------|------------------------|
| Input     | 21       | —              | —                      |
| Hidden 1  | 16       | tanh           | 21 × 16 + 16 = 352     |
| Output    | 9        | tanh           | 16 × 9 + 9 = 153       |
| Total     |          |                | 505 weights and biases |

505 parameters is small enough to evaluate in well under a microsecond
and to evolve efficiently with mutation alone, but large enough to
represent behaviours such as “turn toward the enemy ray that is firing,
shoot when centred, back off when low on health, reload when the
magazine is empty and no enemy is visible”.

The hidden layer configuration MUST be configurable as a list, for
example hidden = \[16\], \[24, 16\] or \[32\]. Activation MUST be
selectable from tanh (default) and ReLU for hidden layers; outputs
always use tanh.

## 11.2 Initialization

Generation 0 weights are drawn with Xavier/Glorot uniform
initialization: U(−a, a) with a = sqrt(6 / (fan*in + fan*out)). Biases
start at 0. The seed for each initial genome comes from the run’s master
seed.

## 11.3 Shared brains

All 10 soldiers on a team use the same weights (one genome). Each
soldier has its own inputs and therefore produces its own outputs. On a
brain tick, the team’s 10 input vectors SHOULD be evaluated as one batch
(a 10 × 21 matrix multiplied by a 21 × 16 matrix and so on), which is
cache-friendly and auto-vectorizes well.

## 11.4 Memory (recurrent units)

A pure feed-forward network has no memory: once an enemy leaves the
field of view it is forgotten instantly. An Elman-style memory MUST be
supported: the network gains k extra outputs (default 4, tanh) whose
values are fed back as k extra inputs on the next brain tick for that
soldier. Memory is per soldier and starts at 0.

## 11.5 Implementation requirements

| **ID**    | **Requirement**                                                                                                                                | **Priority** |
|-----------|------------------------------------------------------------------------------------------------------------------------------------------------|--------------|
| **NN-01** | The network MUST be implemented directly in Rust (no ML framework) with f32 weights stored as one flat contiguous vector per genome.           | **MUST**     |
| **NN-02** | Inference MUST be deterministic and allocation-free in the hot loop (pre-allocated scratch buffers).                                           | **MUST**     |
| **NN-03** | Layer sizes and hidden activation MUST be configurable; input and output sizes MUST be derived from the enabled sensors and outputs.           | **MUST**     |
| **NN-04** | Team inference SHOULD be batched per 11.3.                                                                                                     | **SHOULD**   |
| **NN-05** | Optional recurrent memory SHOULD be implemented per 11.4.                                                                                      | **MUST**     |
| **NN-06** | A genome MUST be exportable to and importable from JSON (Section 15.5) including its architecture, so champions can be inspected and replayed. | **MUST**     |
| **NN-07** | A fast tanh approximation COULD be used if benchmarks show tanh is a bottleneck, provided it is deterministic.                                 | **COULD**    |

# 12. Match Simulation

## 12.1 Timing

**Table 23. Match timing**

| **Parameter**     | **Default**         | **Notes**                                                      |
|-------------------|---------------------|----------------------------------------------------------------|
| Physics tick rate | 60 Hz (dt = 1/60 s) | Matches the visualizer’s 60 fps for 1:1 playback.              |
| Brain interval    | 4 ticks (15 Hz)     | Section 10.2.                                                  |
| Max match length  | 90 s (5,400 ticks)  | Timeout. Should be based on arena size (original was 30mx30m). |
| Sensor refresh    | On brain ticks only | Sensors are only needed when the brain runs.                   |

## 12.2 Order of operations per tick

The order matters for determinism and fairness. Within each step,
soldiers are processed in ascending id order, and all decisions in a
step are based on the state at the start of that step (no soldier gets
an advantage from being processed first).

1.  **Sense** (brain ticks only): compute input vectors for all living
    soldiers from the current state.

2.  **Think** (brain ticks only): run each team’s brain on its soldiers’
    inputs; store the resulting actions.

3.  **Timers**: decrease shot cooldown, comm cooldown, recoil bloom,
    heard-command decay; advance reload timers (complete reloads emit
    ReloadEnd).

4.  **Turn**: apply turn rates to headings.

5.  **Move**: compute velocities, integrate positions, resolve
    collisions (6.4).

6.  **Fire**: for each soldier that can fire, spawn bullets at the
    muzzle; start reloads; send commands. Hearing is applied to
    teammates immediately (they perceive it on their next sense step).

7.  **Bullets**: advance all bullets in creation order with swept
    collision; apply damage. Damage is accumulated and deaths are
    resolved after all bullets have moved, so two soldiers can kill each
    other on the same tick (simultaneous shots).

8.  **Deaths**: mark soldiers with HP ≤ 0 as dead; emit Kill events.

9.  **Record**: if a replay recorder is attached, write the frame and
    events.

10. **End check**: evaluate end conditions (12.3).

## 12.3 End conditions and result

- **Elimination:** a team with no living soldiers loses immediately. If
  both teams are eliminated on the same tick, the result is a draw.

- **Timeout:** at the max match length, the team with more living
  soldiers wins. If equal, the team with higher total remaining HP wins.
  If still equal (within 1 HP), it is a draw.

- The result records winner (0, 1 or draw), reason (elimination,
  timeout*count, timeout*hp, draw), end tick and per-team statistics.

## 12.4 Determinism

Given the same binary, configuration, two genomes, map seed and match
seed, a match MUST produce bit-identical results and replays. This is
essential for debugging, for re-recording interesting matches later, and
for exact resumption from checkpoints.

- Each match has its own RNG seeded from (run seed, generation, match
  index). Matches never share RNG state, so parallel execution order
  does not matter.

- No use of hash-map iteration order, system time, or thread-dependent
  state in simulation code.

- Floating-point results can differ between CPU types or compiler flags.
  Determinism is required on the same binary and machine type;
  cross-machine bit-identity is a SHOULD (avoid -ffast-math-style flags
  and FMA contraction differences by building with a fixed target CPU
  level).

## 12.5 Match statistics

Per team, per match: kills, deaths, damage dealt to enemies, damage
taken, friendly damage dealt, friendly kills, shots fired, shots hit
(enemy), accuracy, survivors, total remaining HP, commands sent per
type, average distance to nearest teammate, time of first kill, and
match duration.

| **ID**     | **Requirement**                                                                                                                                                                                                    | **Priority** |
|------------|--------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|--------------|
| **SIM-01** | The match MUST run at a fixed timestep and follow the order of operations in 12.2.                                                                                                                                 | **MUST**     |
| **SIM-02** | End conditions and results MUST follow 12.3.                                                                                                                                                                       | **MUST**     |
| **SIM-03** | Matches MUST be deterministic per 12.4. A test MUST run the same match twice and compare a hash of every frame.                                                                                                    | **MUST**     |
| **SIM-04** | A match MUST be runnable with or without a replay recorder; when no recorder is attached, no recording work may be done (zero-cost abstraction, for example a generic Recorder trait with a no-op implementation). | **MUST**     |
| **SIM-05** | Matches MUST collect the statistics in 12.5.                                                                                                                                                                       | **MUST**     |
| **SIM-06** | Either team’s controller SHOULD be pluggable: neural brain, scripted baseline bot (13.7), or a fixed “dummy” (stands still) for testing.                                                                           | **SHOULD**   |

# 13. Genetic Algorithm and Training

“It uses the genetic algorithm (with only mutation no breeding) to
slowly develop better and better agents over the generations.” (draft).
A **genome** is one team brain: the flat weight vector plus a few
metadata fields. The **population** is a list of genomes. One
**generation** is: evaluate all genomes by playing matches, rank them by
fitness, then build the next population by elitism plus mutation.

## 13.1 Generation loop

> initialize population P (size N) with random genomes // generation 0
>
> loop until stop requested or generation limit reached:
>
> schedule = build_schedule(P, hall_of_fame, rng) // 13.2
>
> results = run all matches in schedule in parallel (rayon)
>
> fitness\[g\] = mean fitness of genome g over its matches // 13.3
>
> rank P by fitness (ties broken by genome id)
>
> log generation stats; maybe record replays; maybe checkpoint
>
> maybe add champion to hall_of_fame
>
> P = next_population(P, fitness, rng) // 13.4 and 13.5

## 13.2 Evaluation schedule

The draft says “Each generation will have several opportunities to fight
other teams, averaging their fitness score against different competing
brains. I do not know great algorithms to map this out.” The following
schedule is recommended. It is simple, fair, and resistant to the
classic problems of co-evolution.

### Part 1: random round-robin rounds (main fitness signal)

1.  Repeat for ga.rounds rounds (default 5):

2.  Shuffle the population with the generation RNG and pair genomes off:
    (0,1), (2,3), and so on. If N is odd, the last genome plays a
    randomly chosen Hall of Fame member instead.

3.  For each pair, generate a fresh map seed and play **two matches on
    the same map**: A as Blue vs B as Red, then B as Blue vs A as Red.
    Side-swapping cancels any remaining spawn advantage.

4.  Both genomes receive a fitness score from each match.

With 5 rounds, every genome plays 10 matches against 5 different
opponents on 5 different maps per generation.

### Part 2: Hall of Fame matches (prevents forgetting)

Every ga.hof_every generations (default 10), a copy of the current best
genome is added to the Hall of Fame (HoF), up to ga.hof_size entries
(default 50; oldest replaced first, except the first entry which is kept
forever as a reference point). Each generation, every genome also plays
ga.hof_matches matches (default 2, one per side) against a randomly
chosen HoF member. HoF members are opponents only; they are not scored
or evolved.

Why: in co-evolution, a population can “forget” how to beat old
strategies while chasing the newest one, leading to cycles
(rock-paper-scissors). Playing past champions keeps old lessons in the
fitness signal.

### Part 3: baseline benchmark (measurement only)

Every ga.benchmark_every generations (default 5), the current top genome
plays ga.benchmark_matches (default 20) matches against the scripted
baseline bot (13.7). The win rate is logged but **does not** affect
fitness. This gives an absolute progress curve, because average fitness
in co-evolution can stay flat even while everyone improves.

> **ASSUMPTION A-21** Recommended schedule: 5 random paired rounds (10
> matches, side-swapped on shared maps), plus 2 Hall of Fame matches per
> genome, plus a periodic baseline benchmark. With N = 100 this is about
> 700 matches per generation.

## 13.3 Fitness function

Each match gives each team a score. A genome’s generation fitness is the
mean of its scores across all its matches that generation. All weights
are configurable under \[fitness\].

**Table 24. Fitness terms**

| **Term**                          | **Default weight**        | **Notes**                                             |
|-----------------------------------|---------------------------|-------------------------------------------------------|
| Win                               | +100                      | Elimination or timeout win.                           |
| Draw                              | +30                       |                                                       |
| Loss                              | 0                         |                                                       |
| Enemy kill                        | +15 each                  |                                                       |
| Damage dealt to enemies           | +0.10 per HP              | Smooth signal for early generations that rarely kill. |
| Damage taken                      | −0.05 per HP              | Encourages cover use.                                 |
| Friendly damage dealt             | −0.20 per HP              | Friendly fire penalty.                                |
| Friendly kill                     | −20 each                  |                                                       |
| Survivors (on win)                | +5 each                   | Rewards clean wins.                                   |
| Win speed bonus                   | +20 × (1 − t*end / t*max) | Rewards decisive play and discourages stalling.       |
| Shots fired with no enemy in view | −0.02 each                | Optional (default 0). Discourages spraying.           |

> **TUNING** Early generations rarely win or kill. The damage-dealt term
> gives them a gradient to climb. Watch for “fitness hacking”: if most
> matches end in timeouts, the speed bonus or damage weights may need
> raising. If soldiers spray wildly, enable the no-target shot penalty.
>
> **ASSUMPTION A-22** The fitness weights above are starting points.
> They will almost certainly need tuning after the first few runs. Every
> term is logged separately so it is clear which ones drive behaviour.

## 13.4 Selection and elitism

“A top percentage of the generation will always move on to the next
generation (creating an elitist class) that can be usurped by sufficient
mutations.” (draft)

1.  Rank all N genomes by generation fitness.

2.  **Elites:** the top ga.elite_fraction (default 10%, so 10 genomes)
    are copied unchanged into the next generation.

3.  **Children:** the remaining N − E slots are filled with mutated
    copies. Each child picks a parent by tournament selection: draw
    ga.tournament_size (default 3) genomes uniformly from the top
    ga.parent_pool_fraction (default 50%) and pick the one with the
    highest fitness.

4.  **Usurping:** elites are re-evaluated from scratch every generation
    alongside their children. An elite keeps its place only if it ranks
    in the top E again. A mutated child that scores higher replaces it,
    which is exactly the “usurped by sufficient mutations” behaviour.

5.  Each genome records its parent id, generation of birth and age
    (generations survived as an elite) for lineage tracking.

> **WHY** Fitness is noisy (random maps, random opponents, random
> spread). Re-evaluating elites each generation stops a lucky genome
> from staying on top forever. An optional smoothing mode,
> ga.elite_fitness = "ema", blends an elite’s current score with its
> previous score (factor 0.5) to reduce noise.

## 13.5 Mutation operators

**Table 25. Mutation operators**

| **Operator**          | **Default**                  | **Description**                                                                                                                                                                    |
|-----------------------|------------------------------|------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| Gaussian perturbation | Per-weight probability 0.10  | w += Normal(0, σ). Applied to each weight independently.                                                                                                                           |
| Mutation strength σ   | 0.10 (self-adaptive)         | Each genome carries its own σ. On reproduction: σ*child = σ*parent × exp(τ × Normal(0, 1)), τ = 0.2, clamped to \[0.005, 0.5\]. Genomes whose step size works well tend to spread. |
| Weight reset          | Per-weight probability 0.002 | Replace a weight with a fresh Xavier sample. Escapes local optima.                                                                                                                 |
| Guaranteed change     | At least 1 weight            | If no weight was mutated, mutate one at random so every child differs from its parent.                                                                                             |
| Weight clamp          | \[−8, 8\]                    | Prevents runaway weights that saturate tanh.                                                                                                                                       |

No crossover is used, as specified in the draft.

## 13.6 Default hyperparameters

**Table 26. Genetic algorithm defaults**

| **Parameter**                | **Default**    | **Config key**                           |
|------------------------------|----------------|------------------------------------------|
| Population size              | 100            | ga.population                            |
| Elite fraction               | 0.10           | ga.elite_fraction                        |
| Parent pool fraction         | 0.50           | ga.parent_pool_fraction                  |
| Tournament size              | 3              | ga.tournament_size                       |
| Rounds per generation        | 5 (10 matches) | ga.rounds                                |
| HoF matches per genome       | 2              | ga.hof_matches                           |
| HoF add interval / size      | 10 gens / 50   | ga.hof_every, ga.hof_size                |
| Benchmark interval / matches | 5 gens / 20    | ga.benchmark_every, ga.benchmark_matches |
| Mutation probability         | 0.10           | mutation.rate                            |
| Initial σ                    | 0.10           | mutation.sigma                           |
| Self-adaptive σ              | on, τ = 0.2    | mutation.self_adaptive, mutation.tau     |
| Reset probability            | 0.002          | mutation.reset_rate                      |
| Max generations              | unlimited      | ga.max_generations                       |

> **ASSUMPTION A-23** Population 100 with 10% elites. Large enough for
> diversity, small enough that a generation takes about a second on a
> 32-core node (Section 14).

## 13.7 Scripted baseline bot

A simple hand-written controller used as a fixed yardstick and as a
sanity test of the game rules. It uses the same sensors and Action
interface as the brains (no cheating with global knowledge):

1.  If any enemy ray is non-zero: turn toward the closest enemy ray
    (proportional control), stop moving, and shoot when the centre ray
    sees the enemy and no friendly ray is closer on that ray.

2.  If the magazine is empty, or below 5 rounds and no enemy is visible:
    reload.

3.  Otherwise: walk forward; if the centre wall ray is closer than 2 m,
    turn toward the side whose wall ray is farther; add a slow random
    wander.

4.  Never sprint, never send commands.

## 13.8 Replay sampling during training

- Every replay.every generations (default 25): record best genome vs
  second best (same map, both sides) and best vs the baseline bot.

- At the end of each session (time budget reached): record best vs best
  of the previous session’s checkpoint.

- Recording reruns the match deterministically with a recorder attached,
  so training throughput is unaffected.

- The command cqc-sim match can record any pair of genomes on any seed
  later (Section 18).

## 13.9 Requirements

| **ID**    | **Requirement**                                                                                                                                            | **Priority** |
|-----------|------------------------------------------------------------------------------------------------------------------------------------------------------------|--------------|
| **GA-01** | Reproduction MUST be mutation-only; no crossover.                                                                                                          | **MUST**     |
| **GA-02** | Elitism MUST copy the top elite fraction unchanged and re-evaluate elites every generation so they can be usurped.                                         | **MUST**     |
| **GA-03** | The evaluation schedule MUST implement random paired rounds with side-swapped matches on shared maps.                                                      | **MUST**     |
| **GA-04** | Hall of Fame matches SHOULD be implemented per 13.2 Part 2.                                                                                                | **MUST**     |
| **GA-05** | The baseline bot and periodic benchmark MUST be implemented and logged.                                                                                    | **MUST**     |
| **GA-06** | Fitness MUST be computed from configurable weights, and each term MUST be logged separately per generation (mean over population and for the best genome). | **MUST**     |
| **GA-07** | Mutation operators MUST follow 13.5, including self-adaptive σ and guaranteed change.                                                                      | **MUST**     |
| **GA-08** | All GA randomness MUST come from a seeded RNG derived from the run seed and generation number.                                                             | **MUST**     |
| **GA-09** | Genome lineage (parent id, birth generation, elite age) SHOULD be tracked and saved.                                                                       | **MUST**     |

# 14. Performance Requirements

“I want this to be a crazy fast simulation.” (draft). Speed comes from
three places: an efficient single-match loop, zero overhead when not
recording, and running many matches in parallel across all cores.

## 14.1 Targets

**Table 27. Performance targets**

| **Metric**                     | **Target**                                                                                   | **How measured**                                                   |
|--------------------------------|----------------------------------------------------------------------------------------------|--------------------------------------------------------------------|
| Single-thread match throughput | ≥ 30 full-length (90 s) matches per second per core; equivalently ≥ 160,000 ticks per second | cqc-sim bench --threads 1 with two random brains forced to timeout |
| Typical generation time        | \< 2 s for 700 matches on 32 cores                                                           | generations.jsonl timing fields                                    |
| Parallel efficiency            | ≥ 80% of linear scaling up to 32 threads                                                     | bench with 1, 8, 16, 32 threads                                    |
| Memory                         | \< 1 GB resident for default settings                                                        | /usr/bin/time -v                                                   |
| Replay recording overhead      | Only on recorded matches; ≤ 2× slower for those                                              | bench with --record                                                |
| Checkpoint write               | \< 1 s                                                                                       | log timestamp                                                      |

At these rates, a 5-hour session on a 32-core node completes on the
order of 10,000 generations (about 7 million matches).

## 14.2 Implementation guidance

- No heap allocation inside the tick loop. Pre-allocate bullet pools,
  scratch buffers, and event buffers once per worker thread and reuse
  them across matches.

- Store the tile grid as a flat Vec\<u8\> or bitset; use grid DDA
  (Amanatides–Woo) for every ray and bullet segment.

- Brute-force soldier tests are fine (20 soldiers). Skip spatial
  partitioning unless profiling shows a need.

- Precompute sin/cos of the 5 ray offsets; compute soldier heading
  sin/cos once per brain tick.

- Use f32 everywhere in the simulation core.

- One match per rayon task; no locks or shared mutable state inside
  matches. Collect results into a pre-sized Vec.

- Generic recorder (fn run_match\<R: Recorder\>(...)) so the no-op
  recorder compiles away.

- Build with --release, LTO, codegen-units = 1. Choose a fixed CPU
  target that all Hellbender nodes support (for example x86-64-v3); do
  not use target-cpu=native if jobs may land on different node types.

- Profile with perf or cargo flamegraph before micro-optimizing.

| **ID**      | **Requirement**                                                                                                                                  | **Priority** |
|-------------|--------------------------------------------------------------------------------------------------------------------------------------------------|--------------|
| **PERF-01** | The simulator MUST meet the single-thread throughput target on a modern x86-64 core, or document the measured figure and the bottleneck.         | **MUST**     |
| **PERF-02** | Matches within a generation MUST run in parallel across a configurable number of threads (default: all available; respects SLURM_CPUS_PER_TASK). | **MUST**     |
| **PERF-03** | The tick loop MUST NOT allocate on the heap in steady state (verified with a counting allocator in a test).                                      | **MUST**     |
| **PERF-04** | A bench command MUST report ticks/s, matches/s and per-phase timing (sense, think, move, bullets).                                               | **MUST**     |

# 15. Data Formats and Files

“…generate simulation files… detailed enough for the following: These
simulation files can then be ported to another app that displays them in
a visually appealing way.” (draft)

## 15.1 Run directory layout

> runs/\<run_name\>/
>
> config.toml \# exact config used (copied at start; never edited)
>
> run.json \# metadata: run id, master seed, sim version, git hash,
> host, start times per session
>
> generations.jsonl \# one JSON object per generation (15.6)
>
> checkpoints/
>
> ckpt_g000500.bin \# full population + RNG state (15.4)
>
> ckpt_g000510.bin
>
> latest.txt \# name of newest valid checkpoint
>
> champions/
>
> g000500_best.json \# best genome every N generations (15.5)
>
> hof/hof.bin \# hall of fame (also inside checkpoints)
>
> replays/
>
> index.json \# list of replays with metadata for the visualizer
>
> g000500_best_vs_second.cqr
>
> g000500_best_vs_baseline.cqr
>
> logs/
>
> session_2026-11-25T22-00.log

## 15.2 Configuration file (config.toml)

All tunable values live in one TOML file. Unknown keys MUST cause an
error (catches typos). Missing keys fall back to the defaults in this
document. The effective config (defaults filled in) is written to the
run folder.

> \[run\]
>
> name = "baseline_01"
>
> seed = 20261125
>
> threads = 0 \# 0 = auto (SLURM_CPUS_PER_TASK or all cores)
>
> time_budget = "4h45m" \# stop and checkpoint before this much wall
> time
>
> checkpoint_every_minutes = 10
>
> keep_checkpoints = 3
>
> \[map\]
>
> grid_size = 30
>
> tile_size_m = 1.0
>
> wall_density_min = 0.12
>
> wall_density_max = 0.20
>
> block_gap = 1
>
> spawn_depth = 3
>
> symmetry = "rotate180" \# or "mirror_x"
>
> forbid_spawn_los = true
>
> max_attempts = 2000
>
> \[match\]
>
> soldiers_per_team = 10
>
> tick_rate_hz = 60
>
> brain_interval_ticks = 4
>
> max_duration_s = 90
>
> \[soldier\]
>
> radius_m = 0.25
>
> max_hp = 100
>
> walk_speed = 1.6
>
> backpedal_speed = 1.0
>
> strafe_speed = 1.3
>
> sprint_speed = 5.0
>
> turn_rate_dps = 360
>
> sprint_turn_rate_dps = 180
>
> wounded_slowdown = false
>
> \[weapon\]
>
> mag_capacity = 15
>
> chamber_plus_one = false
>
> reserve_rounds = 45
>
> min_shot_interval_s = 0.20
>
> reload_time_s = 1.8
>
> reload_empty_time_s = 2.2
>
> muzzle_velocity_mps = 360
>
> max_range_m = 60
>
> spread_still_deg = 0.8
>
> spread_moving_deg = 2.0
>
> recoil_per_shot_deg = 1.5
>
> recoil_recovery_dps = 6.0
>
> recoil_max_deg = 6.0
>
> \[bullets\]
>
> friendly_fire = true
>
> dmg_center = 70
>
> dmg_edge = 20
>
> dmg_jitter = 0.25
>
> crit_zone = 0.2
>
> crit_chance = 0.15
>
> \[sensors\]
>
> mode = "rays" \# or "sectors"
>
> rays_per_set = 5
>
> fov_deg = 120
>
> max_range_m = 40
>
> team_health_mode = "all" \# or "alive_only"
>
> \[sensors.extra\]
>
> reloading = false
>
> reserve_ammo = false
>
> enemies_alive = false
>
> time_left = false
>
> damage_taken = false
>
> memory = 0 \# number of recurrent memory units
>
> \[comms\]
>
> hearing_radius_m = 10
>
> require_los = false
>
> decay_s = 1.0
>
> threshold = 0.5
>
> cooldown_s = 1.0
>
> \[network\]
>
> hidden = \[16\]
>
> hidden_activation = "tanh" \# or "relu"
>
> \[ga\]
>
> population = 100
>
> elite_fraction = 0.10
>
> parent_pool_fraction = 0.50
>
> tournament_size = 3
>
> rounds = 5
>
> hof_matches = 2
>
> hof_every = 10
>
> hof_size = 50
>
> benchmark_every = 5
>
> benchmark_matches = 20
>
> elite_fitness = "fresh" \# or "ema"
>
> max_generations = 0 \# 0 = unlimited
>
> \[mutation\]
>
> rate = 0.10
>
> sigma = 0.10
>
> self_adaptive = true
>
> tau = 0.2
>
> sigma_min = 0.005
>
> sigma_max = 0.5
>
> reset_rate = 0.002
>
> weight_clamp = 8.0
>
> \[fitness\]
>
> win = 100.0
>
> draw = 30.0
>
> kill = 15.0
>
> damage_dealt = 0.10
>
> damage_taken = -0.05
>
> friendly_damage = -0.20
>
> friendly_kill = -20.0
>
> survivor_on_win = 5.0
>
> win_speed_bonus = 20.0
>
> no_target_shot = 0.0
>
> \[replay\]
>
> every = 25
>
> debug_channel = true \# include sensor inputs and brain outputs

## 15.3 Replay file format (.cqr)

A replay is a single gzip-compressed binary file. Binary is used because
a 90-second match has 5,400 frames × 20 soldiers; JSON would be around
10× larger and slow to parse. Gzip is used because every modern browser
can decompress it natively with DecompressionStream("gzip"). All
integers are **little-endian**.

### Layout (after decompression)

**Table 28. Replay container**

| **Offset / part** | **Type**   | **Content**                                                  |
|-------------------|------------|--------------------------------------------------------------|
| magic             | 4 bytes    | ASCII CQCR                                                   |
| format_version    | u16        | 1\. Bump on any breaking change.                             |
| header_len        | u32        | Length in bytes of the JSON header.                          |
| header            | UTF-8 JSON | Match metadata (below).                                      |
| frame_count       | u32        | Number of frames that follow.                                |
| frames            | repeated   | One frame per tick, from tick 0 to the final tick inclusive. |

### Header JSON

> {
>
> "format": "cqc-replay", "format_version": 1, "sim_version": "0.1.0",
>
> "created_utc": "2026-11-25T22:00:00Z", "run": "baseline_01",
>
> "match_seed": 1234567, "map_seed": 7654321,
>
> "tick_rate": 60, "brain_interval": 4, "max_ticks": 5400,
>
> "map": { "grid_size": 30, "tile_size_m": 1.0,
>
> "rows": \["##############################", "#...#........", "..."\]
> },
>
> "soldier_radius": 0.25, "soldiers_per_team": 10,
>
> "weapon": { "mag_capacity": 15, "reserve_rounds": 45,
> "muzzle_velocity_mps": 360,
>
> "reload_time_s": 1.8, "reload_empty_time_s": 2.2 },
>
> "comms": { "hearing_radius_m": 10 },
>
> "teams": \[
>
> { "team": 0, "name": "Blue", "controller": "brain", "genome_id":
> "g500-0007", "generation": 500, "fitness": 212.4 },
>
> { "team": 1, "name": "Red", "controller": "brain", "genome_id":
> "g500-0031", "generation": 500, "fitness": 198.0 } \],
>
> "result": { "winner": 0, "reason": "elimination", "end_tick": 2731 },
>
> "stats": { "0": { "kills": 10, "shots": 94, "hits": 41, "...": "..."
> }, "1": { "...": "..." } },
>
> "debug_channel": { "enabled": true, "inputs": 21, "outputs": 9,
>
> "input_names": \["wall_r1", "..."\], "output_names": \["move_forward",
> "..."\] }
>
> }

### Frame

**Table 29. Frame layout**

| **Field**       | **Type**      | **Notes**                                                                                                                                      |
|-----------------|---------------|------------------------------------------------------------------------------------------------------------------------------------------------|
| tick            | u32           |                                                                                                                                                |
| soldiers\[20\]  | 12 bytes each | Fixed order by soldier id (Blue 0–9, Red 10–19).                                                                                               |
| x, y            | u16, u16      | Position in millimetres (0–65.535 m).                                                                                                          |
| heading         | u16           | Angle × 65536 / 2π, wrapping.                                                                                                                  |
| hp              | u8            | Ceil of HP (0–100).                                                                                                                            |
| mag             | u8            | Rounds in magazine.                                                                                                                            |
| reserve         | u8            | Spare rounds, saturating at 255.                                                                                                               |
| flags           | u8            | bit0 alive, bit1 moving, bit2 sprinting, bit3 reloading, bit4 fired this tick, bit5 hit this tick, bit6 sent command this tick, bit7 reserved. |
| reload_progress | u8            | 0–255 fraction of reload complete.                                                                                                             |
| reserved        | u8            | Must be 0.                                                                                                                                     |
| event_count     | u16           |                                                                                                                                                |
| events          | repeated      | Each: type u8, payload*len u8, payload. Unknown types are skipped using payload*len (forward compatibility).                                   |
| debug_count     | u8            | Number of debug records this frame (0 except on brain ticks, or always 0 if disabled).                                                         |
| debug records   | repeated      | soldier u8, inputs (u8 × n*in, value × 255), outputs (i8 × n*out, value × 127).                                                                |

### Event types

**Table 30. Replay event types**

| **Code** | **Event**        | **Payload**                                                                                |
|----------|------------------|--------------------------------------------------------------------------------------------|
| 1        | ShotFired        | shooter u8, bullet_id u16, origin x u16 mm, origin y u16 mm, direction u16 (angle units)   |
| 2        | BulletHitWall    | bullet_id u16, x u16 mm, y u16 mm, face u8 (0 N, 1 E, 2 S, 3 W)                            |
| 3        | BulletHitSoldier | bullet_id u16, target u8, x u16 mm, y u16 mm, damage u8, quality u8 (q × 255), critical u8 |
| 4        | BulletExpired    | bullet_id u16                                                                              |
| 5        | Kill             | killer u8, victim u8, friendly u8                                                          |
| 6        | ReloadStart      | soldier u8, duration_ms u16                                                                |
| 7        | ReloadEnd        | soldier u8, mag u8                                                                         |
| 8        | DryFire          | soldier u8                                                                                 |
| 9        | Command          | soldier u8, command u8 (1–3), heard_by u32 bitmask of soldier ids                          |
| 10       | MatchEnd         | winner u8 (0, 1, 255 = draw), reason u8                                                    |

Bullet positions in flight are not stored per frame: the visualizer
reconstructs them exactly from the ShotFired origin, direction, tick and
muzzle velocity until the matching hit or expiry event. This keeps files
small while allowing smooth tracers.

Expected size: about 250 bytes per frame plus about 9 KB per second of
debug data. A full 90-second match is about 2 MB uncompressed and
typically 0.5–1 MB gzipped; most matches end sooner.

### Replay index

> // replays/index.json
>
> { "run": "baseline_01", "replays": \[
>
> { "file": "g000500_best_vs_second.cqr", "generation": 500, "kind":
> "best_vs_second",
>
> "teams": \["g500-0007", "g500-0031"\], "winner": 0, "duration_s":
> 45.5, "size_bytes": 612344 } \] }

## 15.4 Checkpoint format

- Binary file: magic CQCK, format version, config hash, generation
  number, master RNG state, population (for each genome: id, parent id,
  birth generation, elite age, σ, weights), Hall of Fame, benchmark
  history summary, and a CRC32 at the end.

- Written atomically: write to ckpt_gNNNNNN.bin.tmp, flush and fsync,
  then rename. Update latest.txt the same way.

- Keep the newest keep_checkpoints (default 3); delete older ones.

- On resume, the loader verifies the magic, version and CRC, and refuses
  to resume if the config hash differs (unless --allow-config-change is
  passed, which logs every changed key).

## 15.5 Genome JSON

> { "id": "g500-0007", "parent": "g499-0003", "birth_generation": 499,
>
> "architecture": { "inputs": 21, "hidden": \[16\], "outputs": 9,
>
> "hidden_activation": "tanh", "memory": 0 },
>
> "sensor_config_hash": "9f2c...", "sigma": 0.083, "fitness": 212.4,
>
> "weights": \[0.1234, -0.5521, "... 505 values, layer by layer,
> row-major, biases after each layer's weights"\] }

## 15.6 Generation log (generations.jsonl)

One line per generation. Fields: generation, wall_time_s, matches,
fitness_best, fitness_mean, fitness_median, fitness_std, per-term
fitness means (terms_mean) and for the best genome (terms_best),
win_rate_vs_baseline (when benchmarked), win_rate_vs_hof,
avg_match_duration_s, timeout_fraction, accuracy_mean,
friendly_fire_mean, commands_per_match \[3\], sigma_mean, elite_turnover
(how many elites were replaced), best_genome_id, best_genome_age.

| **ID**      | **Requirement**                                                                                                                                        | **Priority** |
|-------------|--------------------------------------------------------------------------------------------------------------------------------------------------------|--------------|
| **DATA-01** | The simulator MUST write replays exactly in the .cqr format above, and the visualizer MUST read it.                                                    | **MUST**     |
| **DATA-02** | A shared sample replay (schemas/sample.cqr) and a format test on both sides MUST exist so that changes to either side cannot silently break the other. | **MUST**     |
| **DATA-03** | Checkpoints MUST be written atomically with CRC validation and allow exact resumption.                                                                 | **MUST**     |
| **DATA-04** | The run directory MUST follow 15.1 and include the effective config and generation log.                                                                | **MUST**     |
| **DATA-05** | A cqc-sim replay-info file.cqr command SHOULD print a replay’s header and summary for debugging.                                                       | **SHOULD**   |
| **DATA-06** | A cqc-sim replay-to-json command COULD export a replay as JSON for debugging or other tools.                                                           | **COULD**    |

# 16. Running on Hellbender in 5-Hour Chunks

“The simulation app can run on a university OnDemand system that allows
for 5 hour simulation chunks.” (draft). Hellbender is the University of
Missouri research computing cluster. Its Open OnDemand portal provides
browser-based desktop sessions and job submission, both with time
limits. Training must therefore be resumable and must stop cleanly
before the limit.

## 16.1 Session lifecycle

1.  Start an OnDemand desktop (or open a shell) and cd to the project
    folder.

2.  First time only: install Rust in the home directory (curl
    https://sh.rustup.rs -sSf \| sh -s -- -y), then cargo build
    --release in sim/.

3.  Start or resume a run: ./target/release/cqc-sim train --config
    configs/baseline.toml --out runs/baseline_01 (or cqc-sim resume
    runs/baseline_01).

4.  The simulator reads its time budget (default 4 h 45 min, leaving
    margin before the 5-hour limit), trains, checkpoints every 10
    minutes, and when the budget is reached finishes the current
    generation, writes a final checkpoint, records the end-of-session
    replays and exits with code 0.

5.  Next session: run resume again. Training continues from the exact
    generation and RNG state.

## 16.2 Batch alternative (recommended when allowed)

Instead of keeping a desktop session open, the same work can be
submitted as a Slurm batch job, which does not require a browser to stay
open. A template script MUST be provided in
scripts/hellbender/train.sbatch:

> \#!/bin/bash
>
> \#SBATCH --job-name=cqc-train
>
> \#SBATCH --time=05:00:00
>
> \#SBATCH --nodes=1
>
> \#SBATCH --ntasks=1
>
> \#SBATCH --cpus-per-task=32 \# adjust to the partition
>
> \#SBATCH --mem=8G
>
> \#SBATCH --signal=B:USR1@600 \# send SIGUSR1 10 minutes before the
> time limit
>
> \#SBATCH --output=runs/%x-%j.out
>
> \#SBATCH --partition=\<check Hellbender docs\>
>
> RUN=runs/baseline_01
>
> BIN=./sim/target/release/cqc-sim
>
> if \[ -f "\$RUN/checkpoints/latest.txt" \]; then
>
> exec \$BIN resume "\$RUN" --time-budget 4h45m
>
> else
>
> exec \$BIN train --config configs/baseline.toml --out "\$RUN"
> --time-budget 4h45m
>
> fi

Chained jobs can continue automatically: sbatch
--dependency=afterany:\<jobid\> scripts/hellbender/train.sbatch. A
helper scripts/hellbender/chain.sh N SHOULD submit N chained jobs.

## 16.3 Getting results off the cluster

- Download the runs/\<name\>/replays/ folder and generations.jsonl with
  the OnDemand file browser, scp, or rsync.

- The visualizer can open local files directly (drag and drop), so no
  server is needed to watch replays.

## 16.4 Requirements

| **ID**     | **Requirement**                                                                                                                                                                                                 | **Priority** |
|------------|-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|--------------|
| **HPC-01** | Training MUST accept a wall-clock time budget and stop cleanly (complete generation, checkpoint, exit 0) before it expires.                                                                                     | **MUST**     |
| **HPC-02** | The simulator MUST handle SIGTERM, SIGINT and SIGUSR1 by finishing the current generation, checkpointing and exiting cleanly.                                                                                   | **MUST**     |
| **HPC-03** | Checkpoints MUST be written every checkpoint_every_minutes and at shutdown; at most 10 minutes of work may be lost on a hard kill.                                                                              | **MUST**     |
| **HPC-04** | resume MUST continue from the latest valid checkpoint and produce exactly the same results as an uninterrupted run (verified by a test that interrupts and resumes a short run, then compares generation logs). | **MUST**     |
| **HPC-05** | The binary MUST build and run without root access and without system packages beyond a standard Linux toolchain.                                                                                                | **MUST**     |
| **HPC-06** | Thread count MUST default to SLURM_CPUS_PER_TASK when set, otherwise the number of available cores.                                                                                                             | **MUST**     |
| **HPC-07** | Template Slurm scripts and a short docs/HELLBENDER.md guide SHOULD be included.                                                                                                                                 | **MUST**     |
| **HPC-08** | Progress SHOULD be printed to stdout once per generation (generation, best fitness, mean fitness, win rate vs baseline, seconds per generation, estimated generations remaining in the budget).                 | **MUST**     |

# 17. Visualizer

“It would be nice to show the simulations in a website at 60fps with
sounds and visual effects. This other visualizer app can be written in a
different language.” (draft)

## 17.1 Screens

**Table 31. Visualizer screens**

| **Screen** | **Purpose**             | **Key contents**                                                                                                                                                                  |
|------------|-------------------------|-----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| Library    | Choose a replay         | Drag-and-drop or file picker for .cqr files; or load a run folder’s replays/index.json (via folder picker or URL) and list replays by generation, kind, winner and duration.      |
| Player     | Watch a match           | Arena canvas, HUD, playback controls, toggles, soldier inspector.                                                                                                                 |
| Dashboard  | Watch training progress | Charts from generations.jsonl: best/mean fitness, win rate vs baseline, timeout fraction, accuracy, friendly fire, commands per match, σ; click a generation to open its replays. |

## 17.2 Visual style

The look follows the sketch: a clean top-down view with a light floor,
dark hatched wall blocks, round soldiers with a gun line, dashed bullet
trails, speech bubbles with command numbers and translucent 120° vision
cones. It should feel like a polished tactical diagram brought to life
rather than a realistic shooter.

**Table 32. Visual style**

| **Element**  | **Style**                                                                                     |
|--------------|-----------------------------------------------------------------------------------------------|
| Floor        | Light grey (#EEF0F2) with a faint 1 m grid. Dark-mode variant: \#1C1F24 with a subtle grid.   |
| Walls        | Dark slate (#4A4F57) with diagonal hatching (as in the sketch) and a soft drop shadow.        |
| Blue team    | \#2F6FD6. Red team: \#D63B2F. Colour-blind option: blue \#2F6FD6 vs orange \#E08A00.          |
| Soldier      | Filled circle with a dark outline; a gun line from the right side pointing along the heading. |
| Dead soldier | Faded to 30% opacity with a small X; drawn under living soldiers.                             |
| Spawn zones  | Very faint team-coloured tint along each edge.                                                |

## 17.3 Rendering layers (bottom to top)

1.  Floor and grid (static, rendered once to a texture).

2.  Decals: bullet impact marks on walls, small marks where soldiers
    fell (render texture, accumulates).

3.  Walls (static texture).

4.  Vision cones (toggle).

5.  Bullet tracers.

6.  Dead soldiers.

7.  Living soldiers, guns, health rings, reload indicators.

8.  Particles: muzzle flash, shell casings, impact sparks and dust, hit
    puffs.

9.  Speech bubbles and labels.

10. HUD overlay (DOM, outside the canvas).

## 17.4 Soldiers

- Position and heading interpolated between frames for smooth playback
  at any speed.

- Thin health ring around each soldier (arc proportional to HP, green to
  yellow to red), or a small bar beneath (setting).

- Reload indicator: a circular progress arc using reload_progress.

- Sprinting: subtle motion streak behind the soldier.

- Getting hit: brief white flash and a small knock-back wobble (visual
  only).

- Soldier id label on hover or when “show labels” is on.

## 17.5 Vision cones and rays

- Translucent 120° wedge in the team colour in front of each living
  soldier (toggle: off, selected only, all). Radius configurable
  (default 6 m for readability, not the full 40 m sensor range).

- Debug ray mode (requires debug channel): draws the 15 rays of the
  selected soldier from the recorded input values, with end markers
  coloured by type (grey wall, team-colour friend, enemy-colour enemy),
  recreating the bottom half of the sketch.

## 17.6 Voice commands

- When a Command event occurs, a speech bubble with the number (1, 2
  or 3) pops above the speaker for 1 second (scale-in animation),
  matching the sketch.

- Each command number has its own bubble colour/icon so patterns are
  easy to spot.

- A faint expanding ring shows the hearing radius; teammates who heard
  it (from the heard_by bitmask) get a small blink.

- The inspector shows a per-soldier history of commands sent and heard.

## 17.7 Bullets and tracers

- For each bullet, draw a moving bright head plus a trail from the
  muzzle to the bullet’s current position, fading over 250 ms after
  impact.

- Because real bullets cross the arena in under 0.1 s, the head is
  visible for only a few frames at 1× speed. The trail lingering is what
  makes shots readable. At slow speeds (0.25×) the bullet head is
  clearly visible.

## 17.8 Effects

**Table 33. Event effects**

| **Event**         | **Visual effect**                                                                                                                                  | **Sound**                                       |
|-------------------|----------------------------------------------------------------------------------------------------------------------------------------------------|-------------------------------------------------|
| ShotFired         | Muzzle flash sprite (2 frames), small light bloom, shell casing ejected to the right that bounces and stays as a decal, optional tiny camera shake | Gunshot                                         |
| BulletHitWall     | Spark and dust puff on the hit face, a bullet-hole decal                                                                                           | Impact ricochet/thud                            |
| BulletHitSoldier  | Hit flash, small red puff (toggle “reduce gore”: white puff), floating damage number (toggle)                                                      | Hit thud                                        |
| Kill              | Soldier fades and drops, kill-feed entry (“Blue 3 ✕ Red 14”), friendly kills marked                                                                | Short down sound                                |
| ReloadStart / End | Progress arc; magazine drop sprite at start                                                                                                        | Magazine out / in clicks                        |
| DryFire           | Small “click” text                                                                                                                                 | Dry click                                       |
| Command           | Speech bubble, hearing ring                                                                                                                        | Short radio chirp (different pitch for 1, 2, 3) |
| MatchEnd          | Banner with winner, reason and key stats                                                                                                           | Round-end sting                                 |

## 17.9 Audio

- Web Audio graph: per-category gain nodes (gunfire, impacts, voice, UI)
  feeding a master gain and a light compressor to avoid clipping when
  many shots overlap.

- Stereo panning by the source’s x position relative to the camera
  centre; volume falls off with distance from the camera centre when
  zoomed in.

- Voice limiting: at most 12 simultaneous gunshot voices; oldest are
  stolen first.

- Playback-speed aware: above 2× speed, only every Nth gunshot is played
  and pitch is not shifted; at 0.25× sounds play at normal pitch.

- Audio starts muted until the user interacts with the page (browser
  autoplay rules). Master volume and mute controls are always visible.

- Sound sources: synthesized with Web Audio (noise bursts and envelopes)
  or CC0-licensed samples with credits in viz/public/sounds/CREDITS.md.
  No copyrighted game audio.

## 17.10 Playback controls

**Table 34. Playback controls**

| **Control**         | **Keyboard**                            | **Behaviour**                                    |
|---------------------|-----------------------------------------|--------------------------------------------------|
| Play / pause        | Space                                   |                                                  |
| Speed               | \[ and \]                               | 0.1×, 0.25×, 0.5×, 1×, 2×, 4×, 8×                |
| Step one frame      | , and .                                 | While paused                                     |
| Jump ±5 s           | ← and →                                 |                                                  |
| Scrub               | Timeline                                | Timeline shows kill markers and team-alive graph |
| Follow soldier      | Click a soldier, or 0–9 (Shift for Red) | Camera follows; Esc releases                     |
| Zoom / pan          | Wheel / drag                            | Double-click to fit arena                        |
| Toggle vision cones | V                                       | Off / selected / all                             |
| Toggle debug rays   | R                                       | Selected soldier                                 |
| Toggle labels       | L                                       |                                                  |
| Mute                | M                                       |                                                  |
| Fullscreen          | F                                       |                                                  |

Seeking must be instant: because every frame stores full soldier state,
the player jumps directly to any frame. Particle effects are rebuilt for
the last 0.5 s before the seek point so the scene does not look empty.

## 17.11 HUD and inspector

- **Top bar:** team names and genome ids, living soldier counts, match
  clock, generation number, playback speed.

- **Side panels:** one per team listing each soldier with HP bar,
  magazine/reserve ammo, status icons (reloading, sprinting, dead).

- **Kill feed** in the top-right corner.

- **Soldier inspector** (when a soldier is selected and the debug
  channel exists): live bar charts of the 21 inputs and 9 outputs,
  labelled with their names, plus shots, hits and accuracy so far. This
  makes the brain’s behaviour explainable.

- **End-of-match summary:** winner, reason, per-team stats table, MVP
  (most damage dealt).

## 17.12 Performance and compatibility

| **ID**     | **Requirement**                                                                                                                                                                       | **Priority** |
|------------|---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|--------------|
| **VIZ-01** | The player MUST render at 60 fps on a mid-range laptop (integrated GPU, recent Chrome, Firefox, Safari or Edge) with all effects enabled and all 20 soldiers alive.                   | **MUST**     |
| **VIZ-02** | The visualizer MUST parse and play .cqr files per Section 15.3, rejecting unknown major versions with a clear message.                                                                | **MUST**     |
| **VIZ-03** | A 1 MB replay MUST load and be ready to play in under 1 second.                                                                                                                       | **MUST**     |
| **VIZ-04** | Playback MUST support play/pause, variable speed, frame stepping, scrubbing and instant seeking.                                                                                      | **MUST**     |
| **VIZ-05** | The visual elements in 17.2–17.8 MUST be implemented: hatched walls, circle soldiers with right-side gun, dashed tracers, speech bubbles, vision cones, health and reload indicators. | **MUST**     |
| **VIZ-06** | Particle, decal and sprite objects SHOULD be pooled to avoid garbage-collection stutter.                                                                                              | **SHOULD**   |
| **VIZ-07** | The training dashboard SHOULD chart generations.jsonl and link to replays.                                                                                                            | **SHOULD**   |
| **VIZ-08** | The layout SHOULD be responsive (works from 1280 px wide laptops to large monitors; usable on tablets for viewing).                                                                   | **SHOULD**   |
| **VIZ-09** | User settings (volume, toggles, colour-blind mode) SHOULD persist in localStorage.                                                                                                    | **SHOULD**   |
| **VIZ-10** | Exporting a clip as WebM video (MediaRecorder on the canvas) COULD be added.                                                                                                          | **COULD**    |
| **AUD-01** | Audio MUST implement the sounds in the effects table with stereo panning, category volumes, voice limiting and a mute control.                                                        | **MUST**     |
| **AUD-02** | All bundled audio MUST be synthesized or CC0-licensed with credits recorded.                                                                                                          | **MUST**     |

# 18. Command-Line Interface

**Table 35. CLI commands**

| **Command**                                                                                      | **Purpose**                                                                               |
|--------------------------------------------------------------------------------------------------|-------------------------------------------------------------------------------------------|
| cqc-sim train --config C --out DIR \[--time-budget 4h45m\] \[--threads N\]                       | Start a new training run.                                                                 |
| cqc-sim resume DIR \[--time-budget ...\] \[--allow-config-change\]                               | Continue a run from its latest checkpoint.                                                |
| cqc-sim match --a GENOME\|baseline\|dummy --b ... \[--seed S\] \[--map-seed M\] --replay out.cqr | Play and record a single match between any two controllers.                               |
| cqc-sim tournament --genomes DIR --matches N                                                     | Round-robin between saved champions; prints a win-rate table (useful for comparing runs). |
| cqc-sim mapgen --seed S \[--png map.png\] \[--json map.json\]                                    | Generate and inspect a map.                                                               |
| cqc-sim bench \[--threads N\] \[--matches M\] \[--record\]                                       | Performance benchmark (Section 14).                                                       |
| cqc-sim replay-info FILE                                                                         | Print replay header and summary.                                                          |
| cqc-sim export-champion DIR --generation G --out g.json                                          | Export a genome from a checkpoint.                                                        |
| cqc-sim validate-config C                                                                        | Check a config file and print the effective values.                                       |

| **ID**     | **Requirement**                                                                                    | **Priority** |
|------------|----------------------------------------------------------------------------------------------------|--------------|
| **CLI-01** | The commands train, resume, match, mapgen, bench and replay-info MUST be implemented.              | **MUST**     |
| **CLI-02** | tournament, export-champion and validate-config SHOULD be implemented.                             | **SHOULD**   |
| **CLI-03** | All commands MUST have --help output and return non-zero exit codes on error with a clear message. | **MUST**     |

# 19. Repository Structure

> closequarterscombat/
>
> README.md \# what it is, quick start for sim and viz
>
> docs/
>
> SPEC.md \# this specification (converted from .docx)
>
> HELLBENDER.md \# cluster how-to
>
> REPLAY_FORMAT.md \# copy of section 15.3 kept in sync with code
>
> schemas/
>
> replay_v1.md \# event codes, flag bits (single source of truth)
>
> sample.cqr \# golden sample replay used by tests on both sides
>
> sim/ \# Rust workspace
>
> Cargo.toml
>
> crates/
>
> cqc-core/src/
>
> lib.rs config.rs rng.rs map/ (gen.rs, validate.rs, raycast.rs)
>
> soldier.rs physics.rs weapon.rs bullet.rs sensors.rs action.rs
>
> brain/ (nn.rs, genome.rs) baseline_bot.rs match_runner.rs
>
> replay/ (recorder.rs, writer.rs, format.rs)
>
> cqc-sim/src/
>
> main.rs cli.rs train.rs schedule.rs ga.rs fitness.rs
>
> checkpoint.rs hof.rs bench.rs signals.rs logging.rs
>
> configs/
>
> baseline.toml quick_test.toml
>
> benches/
>
> viz/ \# TypeScript web app
>
> package.json vite.config.ts index.html
>
> src/
>
> main.ts
>
> replay/ (parser.ts, types.ts, interpolate.ts)
>
> render/ (stage.ts, arena.ts, soldiers.ts, bullets.ts, effects.ts,
> cones.ts, bubbles.ts)
>
> audio/ (engine.ts, synth.ts)
>
> ui/ (library, player controls, hud, inspector, dashboard)
>
> public/sounds/ CREDITS.md
>
> tests/
>
> scripts/
>
> hellbender/ train.sbatch chain.sh
>
> .github/workflows/ ci.yml
>
> **ASSUMPTION A-26** A single monorepo holding both apps, so format
> changes and their tests land together. GitHub is assumed for hosting
> and CI.

# 20. Testing and Quality Assurance

## 20.1 Simulator tests

**Table 36. Simulator test plan**

| **Area**           | **Tests**                                                                                                                                                                                       |
|--------------------|-------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| Map                | Symmetry holds for 10,000 random seeds; validation rules; connectivity; deterministic output per seed; spawn clearance.                                                                         |
| Ray casting        | DDA against hand-computed cases (axis-aligned, diagonal, grazing corners); ray–circle hits and misses; occlusion by walls.                                                                      |
| Physics            | Property test: random actions for 10,000 ticks never leave a soldier inside a wall or outside the arena; circles never overlap by more than a tolerance after resolution.                       |
| Weapons            | Fire rate cap; no fire while reloading/sprinting; reload arithmetic; dry fire; spread distribution statistics (mean ≈ 0, σ as configured).                                                      |
| Bullets and damage | Swept collision cannot tunnel through a 1-tile wall or a soldier at max speed; earliest-hit ordering; damage distribution by hit quality matches the table; friendly fire toggle; no self-hits. |
| Sensors            | Input vector order and ranges on constructed scenes; dead soldiers invisible; command hearing radius, decay and team filtering.                                                                 |
| Neural network     | Known-weights forward pass equals a hand-computed result; JSON round-trip; batched equals unbatched.                                                                                            |
| Match              | Determinism: same seeds give identical frame hashes; end conditions; simultaneous kill draw.                                                                                                    |
| GA                 | Elites copied unchanged; children always differ from parents; schedule gives each genome the expected number of matches with side swaps; RNG reproducibility.                                   |
| Checkpoint         | Interrupt-and-resume equals uninterrupted run; corrupted file detected by CRC; atomic write leaves the previous checkpoint intact if killed mid-write.                                          |
| Replay             | Writer output parses back to the same data; golden sample.cqr byte-for-byte stable for a fixed seed (update intentionally only).                                                                |
| Allocation         | Counting allocator shows zero heap allocations per tick in steady state.                                                                                                                        |

## 20.2 Visualizer tests

- Parser unit tests against schemas/sample.cqr (header fields, frame
  count, event decoding, unknown event skipping).

- Interpolation unit tests (heading wrap-around at ±180°).

- Playwright smoke test: open the app, load the sample replay, play for
  3 seconds, take a screenshot, check no console errors and that the
  frame counter advanced.

- Manual performance check with the browser performance panel: no frames
  over 16.7 ms during a heavy firefight at 1×.

## 20.3 Learning sanity checks

- **Scripted vs dummy:** the baseline bot must beat a stand-still team
  more than 95% of the time (validates weapons and sensors).

- **Short training run** (configs/quick_test.toml, population 20, 200
  generations, a few minutes on a laptop): win rate vs baseline must
  rise above its generation-0 value. This is the first end-to-end proof
  of learning.

- **Ablation:** zeroing the enemy-ray inputs of a trained champion must
  reduce its win rate sharply (proves it uses its sensors).

## 20.4 Continuous integration

A GitHub Actions workflow SHOULD run cargo fmt --check, cargo clippy -D
warnings, cargo test --release, the viz type check, lint, unit tests and
the Playwright smoke test on every push.

| **ID**     | **Requirement**                                                                                                        | **Priority** |
|------------|------------------------------------------------------------------------------------------------------------------------|--------------|
| **TST-01** | All MUST tests in 20.1 that relate to an implemented milestone MUST pass before that milestone is considered complete. | **MUST**     |
| **TST-02** | The golden sample replay MUST be generated by the simulator and consumed by the visualizer tests.                      | **MUST**     |
| **TST-03** | CI SHOULD run on every push per 20.4.                                                                                  | **SHOULD**   |
| **TST-04** | The learning sanity checks in 20.3 MUST be run and their results recorded in the README after Milestone M6.            | **MUST**     |

# 21. Implementation Plan for Claude Code

Build in this order. Each milestone ends with working, tested code and a
short demo command. Ask Claude Code to complete one milestone at a time
and to show the acceptance evidence, continuing automatically until all
milestones are done or usage credits are used up.

**Table 37. Milestones**

| **Milestone**               | **Scope**                                                                                                                          | **Acceptance criteria**                                                                      |
|-----------------------------|------------------------------------------------------------------------------------------------------------------------------------|----------------------------------------------------------------------------------------------|
| M0 Skeleton                 | Monorepo, Cargo workspace, Vite app, config loading with defaults, CI.                                                             | cargo test and npm test pass in CI; cqc-sim validate-config prints effective config.         |
| M1 Map                      | Generator, stamps, symmetry, validation, mapgen command with PNG output.                                                           | MAP tests pass; 10,000 seeds validated; PNGs look like the sketch style.                     |
| M2 Movement                 | Soldier state, actions, movement, collisions, dummy and random controllers.                                                        | Physics property tests pass.                                                                 |
| M3 Combat                   | Weapon, firing, reloading, bullets, damage, deaths, end conditions, statistics.                                                    | Weapon and bullet tests pass; scripted-style hard-coded test scenes behave as expected.      |
| M4 Sensors, brain, baseline | Rays, scalar inputs, hearing, NN, genome JSON, baseline bot, match runner.                                                         | Baseline beats dummy \> 95%; determinism test passes.                                        |
| M5 Replays + minimal viewer | Replay recorder and writer, match command, sample.cqr; viz parser and a plain canvas player (circles, walls, tracers, play/pause). | A recorded match plays correctly in the browser; format tests pass on both sides.            |
| M6 Training                 | GA, schedule, fitness, HoF, benchmark, parallelism, generation log, replay sampling.                                               | quick_test run shows win rate vs baseline rising; bench meets or reports throughput.         |
| M7 HPC hardening            | Time budget, signals, checkpoints, resume, Slurm scripts, HELLBENDER.md.                                                           | Interrupt-and-resume test passes; a real 5-hour session completes and resumes on Hellbender. |
| M8 Visual polish            | PixiJS renderer, hatched walls, effects, cones, bubbles, HUD, inspector, controls.                                                 | All VIZ MUST items; 60 fps check.                                                            |
| M9 Audio + dashboard        | Audio engine and sounds; training dashboard with charts and replay links.                                                          | AUD and VIZ-07 items; dashboard loads a real run.                                            |
| M10 Experiments             | Sector mode, memory units, optional inputs, tuning fitness.                                                                        | Comparison report in docs/EXPERIMENTS.md.                                                    |

> **TIP** Prompt suggestion for the session: “Read this document
> (convert to markdown format if easier; it’s eventually saved as one in
> the repo anyway). Implement milestone $M_{0}$. Follow the requirement
> IDs, keep every numeric value in config, write the tests listed for
> this area, run them, and summarize which requirement IDs are now
> satisfied. Repeat with $\ M_{x + 1}$ with all the milestones with no
> pauses until the project is completely finished. I am going to bed and
> will not be able to approve anything so do the best you can with the
> GitHub repo access.”

# 22. Risks and Design Notes

**Table 38. Risks**

| **Risk**                                      | **Impact**                                        | **Mitigation**                                                                                                                        |
|-----------------------------------------------|---------------------------------------------------|---------------------------------------------------------------------------------------------------------------------------------------|
| Thin rays miss enemies between rays           | Slow learning, jittery sweeping behaviour         | Sector mode or more rays (9.8); compare early.                                                                                        |
| Fitness hacking (camping, timeouts, spraying) | Brains optimise the score, not the fight          | Win-speed bonus, per-term logging, optional no-target shot penalty, watch timeout fraction.                                           |
| Co-evolution cycles / forgetting              | Fitness looks good but skill does not grow        | Hall of Fame matches and the fixed baseline benchmark.                                                                                |
| Noisy fitness                                 | Lucky genomes dominate                            | Many matches per genome, side swaps, re-evaluating elites, optional EMA.                                                              |
| Friendly fire too punishing early             | Brains learn never to shoot                       | Toggle off for early training or start with a lower penalty and ramp up (curriculum).                                                 |
| Communication never emerges                   | Commands unused or random                         | Expected with small networks; memory units and the hearing radius are the main levers. Log command usage and correlate with outcomes. |
| Feed-forward brains have no memory            | Cannot track enemies that leave the view          | Optional recurrent memory (11.4).                                                                                                     |
| Floating-point differences across nodes       | Resume on a different node type diverges slightly | Fixed CPU target level; determinism is required per machine type; log host CPU in run.json.                                           |
| HPC limits change                             | Jobs killed early                                 | Configurable budget, frequent checkpoints, signal handling.                                                                           |
| Replay format drift                           | Visualizer breaks                                 | Versioned format, shared golden sample, tests on both sides.                                                                          |

# 23. Open Questions for Noah

Please answer or strike each of these before handing the document to
Claude Code. Each one has a default already written into the spec, so
leaving it unanswered is safe.

1.  **Arena size:** is 30 × 30 tiles of 1 m right, or did you picture
    something bigger (for example 40 × 40) or smaller?

    1.  100 x 100 tiles.

2.  **Symmetry:** 180° rotation (default) or left-right mirror?

180° rotation.

3.  **Spare ammo:** limited to 45 spare rounds (default) or unlimited?

4.  **Friendly fire:** on (default) or off?

5.  **Team average health:** should dead teammates count as 0 (default)
    or be excluded?

6.  **Sensing:** keep thin rays as the default, or make sector mode the
    default?

    1.  **Sector mode should be the default.**

7.  **Memory:** allow recurrent memory units in the first experiments,
    or keep strictly feed-forward?

**Allow recurrent memory units.**

8.  **Hearing:** 10 m radius through walls (default), or blocked by
    walls?

9.  **Fitness:** are wins, kills and damage the right priorities, or do
    you want to reward specific behaviours (for example teamwork or
    survival)?

10. **Double-ringed soldier in the sketch:** is it just a highlighted
    soldier, or a special role such as a leader?

    1.  **Just ignore that detail.** It was a sloppy drawing.

11. **Gore:** small red hit puffs by default, or neutral white puffs?

12. **Hosting:** where should the visualizer live (GitHub Pages, a
    university site, local only)?

GitHub Pages would be cool.

13. **Human play:** do you want a keyboard-controlled mode later to play
    against your best brain?

Yes, this would be perfect!

# Appendix A. Traceability to the Rough Draft

**Table 39. Draft traceability**

| **Rough draft statement**                                                       | **Where implemented**                      |
|---------------------------------------------------------------------------------|--------------------------------------------|
| Trains AI soldiers to improve in a certain scenario                             | 2.1, 13                                    |
| Genetic algorithm with only mutation, no breeding                               | 13.4, 13.5, GA-01                          |
| Soldiers simulate humans armed with Glock 19 pistols                            | 6, 7                                       |
| Two opposing teams of 10 soldiers                                               | 6.1, SOL-01                                |
| 2D randomized grid map, symmetrically fair to both                              | 5.3, 5.4, 5.5                              |
| Large square divided into hundreds of squares, walls or empty                   | 5.1, 5.2                                   |
| Soldiers on one team share duplicate brains                                     | 11.3, SOL-01                               |
| Result of the simulation determines the brain’s fitness                         | 13.3                                       |
| Several opportunities per generation to fight other teams, averaging fitness    | 13.2                                       |
| “I do not know great algorithms to map this out”                                | 13.2 (recommended schedule with rationale) |
| Top percentage always moves on (elitist class) that can be usurped by mutations | 13.4                                       |
| Soldiers are circles, red and blue teams                                        | 6.1, 17.2                                  |
| Visible gun on the right side indicating aim                                    | 6.1, 7.2 (muzzle offset), 17.4             |
| Realistic randomized damage rewarding central hits                              | 8.2, 8.3                                   |
| Realistic bullet speed (Glock 19 ammo)                                          | 7.1, 7.2, 8.1                              |
| Fire rate and capacity based on a Glock 19                                      | 7.2, 7.3                                   |
| Abilities and sensors as NN outputs and inputs                                  | 9, 10                                      |
| Network efficient in size                                                       | 11.1                                       |
| Three sets of five rays over 120°, −60° to +60°                                 | 9.1, 9.2                                   |
| Rays for boundaries, enemies and friendlies                                     | 9.2                                        |
| Know own team’s average health                                                  | 9.4                                        |
| Hear commands 1, 2, 3 from nearby allies; learn their meaning                   | 9.5, 10.1                                  |
| Know remaining ammo in the gun                                                  | 9.4                                        |
| Know own health                                                                 | 9.4                                        |
| Move, sprint, turn                                                              | 6.3, 10                                    |
| Shoot and reload                                                                | 7.3, 7.5, 10                               |
| Send proximity messages 1, 2, 3                                                 | 10.1                                       |
| Crazy fast simulation in a fast language                                        | 4.1, 14                                    |
| Detailed simulation files for another app                                       | 15.3                                       |
| Website visualizer at 60 fps with sounds and effects, other language allowed    | 17                                         |
| Runs on university OnDemand in 5-hour chunks                                    | 16                                         |

# Appendix B. Glossary

**Table 40. Glossary**

| **Term**           | **Meaning**                                                                              |
|--------------------|------------------------------------------------------------------------------------------|
| Brain              | The neural network controlling every soldier on one team.                                |
| Genome             | A brain’s weights plus metadata (id, parent, σ). The unit of evolution.                  |
| Generation         | One cycle of evaluate, rank and reproduce.                                               |
| Population         | All genomes in a generation (default 100).                                               |
| Elite              | A top-ranked genome copied unchanged into the next generation.                           |
| Fitness            | Score summarising how well a genome performed across its matches.                        |
| Hall of Fame (HoF) | Archive of past champions used as extra opponents.                                       |
| Baseline bot       | Hand-written controller used as a fixed yardstick.                                       |
| Tick               | One fixed simulation step (1/60 s by default).                                           |
| Brain tick         | A tick on which sensors and brains run (every 4 ticks by default).                       |
| Ray                | A straight line from a soldier used to measure distance to walls, enemies or friendlies. |
| Closeness          | Ray encoding: 1 − distance / max range, 0 when nothing is detected.                      |
| Hit quality (q)    | How far from the target’s centre a bullet passed: 0 centre, 1 edge.                      |
| DDA                | Digital differential analyser; an exact, fast method to walk a ray through grid tiles.   |
| Replay (.cqr)      | Binary file recording every frame and event of one match.                                |
| Checkpoint         | Saved training state allowing exact resumption.                                          |
| OnDemand / Slurm   | The web portal and job scheduler used on the Hellbender cluster.                         |
| σ (sigma)          | Mutation step size; self-adaptive per genome.                                            |
