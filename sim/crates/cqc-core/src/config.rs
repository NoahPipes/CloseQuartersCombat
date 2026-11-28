//! Configuration (SPEC 15.2). Every tunable number in the simulation lives here.
//!
//! * Unknown keys are an error (`deny_unknown_fields`), catching typos.
//! * Missing keys fall back to the defaults below, which follow the specification
//!   (with the owner's answers from SPEC Section 23 applied; see docs/DECISIONS.md).
//! * Angles are degrees in the file and converted to radians where used.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields, default)]
pub struct Config {
    pub run: RunConfig,
    pub map: MapConfig,
    #[serde(rename = "match")]
    pub match_: MatchConfig,
    pub soldier: SoldierConfig,
    pub weapon: WeaponConfig,
    pub bullets: BulletConfig,
    pub sensors: SensorConfig,
    pub comms: CommsConfig,
    pub sound: SoundConfig,
    pub actions: ActionConfig,
    pub physics: PhysicsConfig,
    pub network: NetworkConfig,
    pub ga: GaConfig,
    pub mutation: MutationConfig,
    pub fitness: FitnessConfig,
    pub baseline: BaselineConfig,
    pub replay: ReplayConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct RunConfig {
    pub name: String,
    pub seed: u64,
    /// 0 = auto (SLURM_CPUS_PER_TASK, else all available cores).
    pub threads: usize,
    /// Wall-clock budget, e.g. "4h45m". Training stops cleanly before it expires.
    pub time_budget: String,
    pub checkpoint_every_minutes: f64,
    pub keep_checkpoints: usize,
    /// Safety margin multiplier on the estimated time of the next generation when
    /// deciding whether another generation still fits in the budget.
    pub budget_safety_factor: f64,
}

impl Default for RunConfig {
    fn default() -> Self {
        Self {
            name: "baseline_01".into(),
            seed: 20261125,
            threads: 0,
            time_budget: "4h45m".into(),
            checkpoint_every_minutes: 10.0,
            keep_checkpoints: 3,
            budget_safety_factor: 1.5,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Symmetry {
    Rotate180,
    MirrorX,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct StampWeights {
    pub bar2: f64,
    pub bar3_4: f64,
    pub long_bar5_6: f64,
    pub square2: f64,
    pub square3_rect3x2: f64,
    pub l_shape: f64,
    pub t_plus: f64,
}

impl Default for StampWeights {
    fn default() -> Self {
        Self {
            bar2: 15.0,
            bar3_4: 25.0,
            long_bar5_6: 10.0,
            square2: 15.0,
            square3_rect3x2: 15.0,
            l_shape: 15.0,
            t_plus: 5.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct MapConfig {
    /// Tiles per side, including the boundary ring. Owner answer (SPEC 23 Q1): 100 x 100.
    pub grid_size: usize,
    pub tile_size_m: f64,
    pub wall_density_min: f64,
    pub wall_density_max: f64,
    /// Minimum number of empty tiles between distinct wall blocks.
    pub block_gap: usize,
    /// Spawn zone depth in tiles (Blue: columns 1..=depth, Red mirrored).
    pub spawn_depth: usize,
    /// Wall-free buffer in front of each spawn zone, in tiles.
    pub spawn_buffer: usize,
    /// Vertical spawn jitter, +/- metres (mirrored for the other team).
    pub spawn_jitter_m: f64,
    pub symmetry: Symmetry,
    /// Reject maps where a straight line connects any Blue spawn point to any Red spawn point.
    pub forbid_spawn_los: bool,
    /// Failed stamp placements before the generator stops adding walls.
    pub max_attempts: usize,
    /// Whole-map regenerations before falling back to the fixed known-good map.
    pub max_regenerations: usize,
    pub stamp_weights: StampWeights,
}

impl Default for MapConfig {
    fn default() -> Self {
        Self {
            grid_size: 100,
            tile_size_m: 1.0,
            wall_density_min: 0.12,
            wall_density_max: 0.20,
            block_gap: 1,
            spawn_depth: 3,
            spawn_buffer: 1,
            spawn_jitter_m: 0.3,
            symmetry: Symmetry::Rotate180,
            forbid_spawn_los: true,
            max_attempts: 2000,
            max_regenerations: 50,
            stamp_weights: StampWeights::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct MatchConfig {
    pub soldiers_per_team: usize,
    pub tick_rate_hz: u32,
    pub brain_interval_ticks: u32,
    /// Maximum match length in seconds. 0 = derive from arena size:
    /// `duration_s_per_arena_m * grid_size * tile_size_m` (90 s for the original 30 m arena).
    pub max_duration_s: f64,
    pub duration_s_per_arena_m: f64,
    /// Two teams' HP totals closer than this are a draw at timeout (SPEC 12.3).
    pub timeout_hp_draw_margin: f64,
}

impl Default for MatchConfig {
    fn default() -> Self {
        Self {
            soldiers_per_team: 10,
            tick_rate_hz: 60,
            brain_interval_ticks: 4,
            max_duration_s: 0.0,
            duration_s_per_arena_m: 3.0,
            timeout_hp_draw_margin: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct SoldierConfig {
    pub radius_m: f64,
    pub max_hp: f64,
    pub walk_speed: f64,
    pub backpedal_speed: f64,
    pub strafe_speed: f64,
    pub sprint_speed: f64,
    pub turn_rate_dps: f64,
    pub sprint_turn_rate_dps: f64,
    pub wounded_slowdown: bool,
    pub wounded_threshold_hp: f64,
    pub wounded_speed_factor: f64,
    /// Stamina limits sprinting: it drains while sprinting and refills otherwise. Off by default.
    pub stamina: bool,
    /// Seconds of continuous sprinting from a full bar to empty.
    pub stamina_sprint_s: f64,
    /// Seconds to refill an empty bar while not sprinting.
    pub stamina_regen_s: f64,
    /// After running dry, sprinting is blocked until the bar has refilled to this fraction.
    pub stamina_resume: f64,
}

impl Default for SoldierConfig {
    fn default() -> Self {
        Self {
            radius_m: 0.25,
            max_hp: 100.0,
            walk_speed: 1.6,
            backpedal_speed: 1.0,
            strafe_speed: 1.3,
            sprint_speed: 5.0,
            turn_rate_dps: 360.0,
            sprint_turn_rate_dps: 180.0,
            wounded_slowdown: false,
            wounded_threshold_hp: 30.0,
            wounded_speed_factor: 0.7,
            stamina: false,
            stamina_sprint_s: 4.0,
            stamina_regen_s: 12.0,
            stamina_resume: 0.25,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct WeaponConfig {
    pub mag_capacity: u32,
    pub chamber_plus_one: bool,
    pub reserve_rounds: u32,
    pub min_shot_interval_s: f64,
    pub reload_time_s: f64,
    pub reload_empty_time_s: f64,
    pub muzzle_velocity_mps: f64,
    pub max_range_m: f64,
    pub spread_still_deg: f64,
    pub spread_moving_deg: f64,
    pub recoil_per_shot_deg: f64,
    pub recoil_recovery_dps: f64,
    pub recoil_max_deg: f64,
    /// [right, forward] offset of the muzzle from the soldier centre, metres.
    pub muzzle_offset_m: [f64; 2],
    /// A soldier counts as "moving" for spread purposes above this speed.
    pub moving_speed_threshold_mps: f64,
    /// Minimum interval between recorded dry-fire clicks.
    pub dry_fire_interval_s: f64,
}

impl Default for WeaponConfig {
    fn default() -> Self {
        Self {
            mag_capacity: 15,
            chamber_plus_one: false,
            reserve_rounds: 45,
            min_shot_interval_s: 0.20,
            reload_time_s: 1.8,
            reload_empty_time_s: 2.2,
            muzzle_velocity_mps: 360.0,
            max_range_m: 60.0,
            spread_still_deg: 0.8,
            spread_moving_deg: 2.0,
            recoil_per_shot_deg: 1.5,
            recoil_recovery_dps: 6.0,
            recoil_max_deg: 6.0,
            muzzle_offset_m: [0.15, 0.35],
            moving_speed_threshold_mps: 0.2,
            dry_fire_interval_s: 0.5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct BulletConfig {
    pub friendly_fire: bool,
    pub dmg_center: f64,
    pub dmg_edge: f64,
    pub dmg_jitter: f64,
    pub crit_zone: f64,
    pub crit_chance: f64,
    pub crit_damage: f64,
    pub min_damage: f64,
    pub max_damage: f64,
}

impl Default for BulletConfig {
    fn default() -> Self {
        Self {
            friendly_fire: true,
            dmg_center: 70.0,
            dmg_edge: 20.0,
            dmg_jitter: 0.25,
            crit_zone: 0.2,
            crit_chance: 0.15,
            crit_damage: 100.0,
            min_damage: 1.0,
            max_damage: 100.0,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SensorMode {
    Rays,
    Sectors,
    /// Sectors (no blind gaps) plus a few thin enemy/friend rays around the centre for precise
    /// aiming (`sensors.thin_rays`, `sensors.thin_spacing_deg`).
    Hybrid,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum TeamHealthMode {
    All,
    AliveOnly,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct SensorExtra {
    pub reloading: bool,
    pub reserve_ammo: bool,
    pub enemies_alive: bool,
    pub time_left: bool,
    pub damage_taken: bool,
    pub damage_taken_decay_s: f64,
    /// Bearing inputs: signed angle and closeness of the nearest visible enemy and friend
    /// (4 inputs; bearing is encoded as 0.5 + angle / fov, so 0.5 = straight ahead).
    pub bearing: bool,
    /// How many of the closest visible enemies, and how many of the closest friends, get bearing
    /// inputs (1..=4). Inputs per target: bearing and closeness, enemies first, then friends.
    pub bearing_count: usize,
    /// Gunshot hearing: direction (full circle, 0.5 = straight ahead) and loudness of the
    /// `sound_slots` loudest recent shots (2 inputs each). See `[sound]`.
    pub sounds: bool,
    pub sound_slots: usize,
    /// Direction (same encoding) and strength of the last bullet that hit this soldier (2 inputs).
    pub hit_direction: bool,
    /// Static "which slot in the line am I" (0..1), so identical brains can specialise by role (1 input).
    pub role: bool,
    /// Navigation compass: direction along the shortest walkable route to the enemy side, and the
    /// remaining distance (2 inputs). Uses the map layout, which soldiers are assumed to know.
    pub nav: bool,
    /// For the nearest visible enemy: is it facing me, and its sideways speed (2 inputs).
    pub enemy_motion: bool,
    /// Direction to where an enemy was last seen, how far, and how recently (3 inputs).
    pub last_seen: bool,
    /// Direction to, and closeness of, whoever sent the last command this soldier heard (2 inputs).
    pub command_source: bool,
    /// Score margin: surviving soldiers and total HP, mine minus theirs (2 inputs). Global information.
    pub margin: bool,
    /// Wall distances at `sensors.rear_wall_angles_deg` (side and rear, one input each).
    pub rear_walls: bool,
    /// Own speed and current recoil spread (2 inputs).
    pub own_state: bool,
    /// Remaining stamina (0 to 1). Only meaningful with `soldier.stamina = true`.
    pub stamina: bool,
    /// Number of recurrent (Elman) memory units (SPEC 11.4). Owner answer Q7: enabled.
    pub memory: usize,
}

impl Default for SensorExtra {
    fn default() -> Self {
        Self {
            reloading: false,
            reserve_ammo: false,
            enemies_alive: false,
            time_left: false,
            damage_taken: false,
            damage_taken_decay_s: 0.5,
            bearing: false,
            bearing_count: 1,
            sounds: false,
            sound_slots: 2,
            hit_direction: false,
            role: false,
            nav: false,
            enemy_motion: false,
            last_seen: false,
            command_source: false,
            margin: false,
            rear_walls: false,
            own_state: false,
            stamina: false,
            memory: 4,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct SensorConfig {
    /// Owner answer Q6: sector mode is the default.
    pub mode: SensorMode,
    pub rays_per_set: usize,
    pub fov_deg: f64,
    pub max_range_m: f64,
    /// Hybrid mode: number of thin enemy and friend rays around the centre.
    pub thin_rays: usize,
    /// Hybrid mode: angle between adjacent thin rays, degrees.
    pub thin_spacing_deg: f64,
    /// `extra.rear_walls`: angles (degrees, 0 = straight ahead, positive = clockwise/right) of the
    /// extra wall rays, 1 to 8 of them.
    pub rear_wall_angles_deg: Vec<f64>,
    /// `extra.nav`: the compass looks this many tiles ahead along the route (smoother bends).
    pub nav_lookahead_tiles: usize,
    /// `extra.last_seen`: the "how recently" input fades from 1 to 0 over this long.
    pub last_seen_decay_s: f64,
    pub team_health_mode: TeamHealthMode,
    pub extra: SensorExtra,
}

impl Default for SensorConfig {
    fn default() -> Self {
        Self {
            mode: SensorMode::Sectors,
            rays_per_set: 5,
            fov_deg: 120.0,
            max_range_m: 40.0,
            thin_rays: 3,
            thin_spacing_deg: 4.0,
            rear_wall_angles_deg: vec![-160.0, -100.0, 100.0, 160.0],
            nav_lookahead_tiles: 4,
            last_seen_decay_s: 8.0,
            team_health_mode: TeamHealthMode::All,
            extra: SensorExtra::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct CommsConfig {
    pub hearing_radius_m: f64,
    pub require_los: bool,
    pub decay_s: f64,
    pub threshold: f64,
    pub cooldown_s: f64,
}

impl Default for CommsConfig {
    fn default() -> Self {
        Self {
            hearing_radius_m: 10.0,
            require_los: false,
            decay_s: 1.0,
            threshold: 0.5,
            cooldown_s: 1.0,
        }
    }
}

/// Gunshot hearing (optional sensor inputs `sensors.extra.sounds` / `hit_direction`).
/// Sound travels in a straight line; each wall tile on the line cuts the loudness and blurs the
/// direction (real sound would bend around obstacles, which this does not model).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct SoundConfig {
    /// Shots farther than this are inaudible; loudness falls linearly from 1 (adjacent) to 0.
    pub hearing_range_m: f64,
    /// A remembered shot fades linearly to nothing over this long.
    pub decay_s: f64,
    /// Loudness multiplier per wall tile between shooter and listener.
    pub wall_loudness_factor: f64,
    /// Standard deviation of the direction error per wall tile crossed, degrees.
    pub wall_direction_noise_deg: f64,
    /// Shots whose directions differ by less than this share one memory slot, degrees.
    pub merge_angle_deg: f64,
    /// Whether soldiers hear their teammates' shots (a soldier cannot tell friend from foe by ear).
    pub hear_friendly: bool,
    /// Shots quieter than this are ignored.
    pub min_audible: f64,
    /// The hit-direction signal fades over this long.
    pub hit_decay_s: f64,
    /// A sprinting soldier makes footstep noise heard like a gunshot: source loudness relative to a
    /// gunshot (1.0), 0 = silent running.
    pub sprint_loudness: f64,
    /// Footsteps are inaudible beyond this distance (loudness falls linearly to 0 at this range).
    pub sprint_range_m: f64,
    /// Time between footstep sounds while sprinting.
    pub sprint_step_interval_s: f64,
}

impl Default for SoundConfig {
    fn default() -> Self {
        Self {
            hearing_range_m: 60.0,
            decay_s: 1.5,
            wall_loudness_factor: 0.5,
            wall_direction_noise_deg: 10.0,
            merge_angle_deg: 20.0,
            hear_friendly: true,
            min_audible: 0.02,
            hit_decay_s: 1.0,
            sprint_loudness: 0.6,
            sprint_range_m: 30.0,
            sprint_step_interval_s: 0.3,
        }
    }
}

/// Output interpretation thresholds (SPEC 10, ACT-02).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct ActionConfig {
    pub move_dead_zone: f64,
    pub strafe_dead_zone: f64,
    pub sprint_threshold: f64,
    /// Sprint also requires move_forward above this.
    pub sprint_min_forward: f64,
    pub shoot_threshold: f64,
    pub reload_threshold: f64,
}

impl Default for ActionConfig {
    fn default() -> Self {
        Self {
            move_dead_zone: 0.1,
            strafe_dead_zone: 0.1,
            sprint_threshold: 0.0,
            sprint_min_forward: 0.1,
            shoot_threshold: 0.0,
            reload_threshold: 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct PhysicsConfig {
    pub max_substep_m: f64,
    pub collision_iterations: usize,
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            max_substep_m: 0.2,
            collision_iterations: 3,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Activation {
    Tanh,
    Relu,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct NetworkConfig {
    pub hidden: Vec<usize>,
    pub hidden_activation: Activation,
    /// Deterministic rational tanh approximation (NN-07). Off by default.
    pub fast_tanh: bool,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            hidden: vec![16],
            hidden_activation: Activation::Tanh,
            fast_tanh: false,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum EliteFitness {
    Fresh,
    Ema,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct GaConfig {
    pub population: usize,
    pub elite_fraction: f64,
    pub parent_pool_fraction: f64,
    pub tournament_size: usize,
    pub rounds: usize,
    pub hof_matches: usize,
    /// Curriculum option: fitness-bearing matches per genome against the scripted baseline bot
    /// (0 = off, the SPEC 13.2 schedule). Separate from the measurement-only benchmark.
    pub baseline_matches: usize,
    pub hof_every: u64,
    pub hof_size: usize,
    pub benchmark_every: u64,
    pub benchmark_matches: usize,
    pub elite_fitness: EliteFitness,
    pub ema_factor: f64,
    /// 0 = unlimited.
    pub max_generations: u64,
    /// Save champions/gNNNNNN_best.json every this many generations.
    pub champion_every: u64,
}

impl Default for GaConfig {
    fn default() -> Self {
        Self {
            population: 100,
            elite_fraction: 0.10,
            parent_pool_fraction: 0.50,
            tournament_size: 3,
            rounds: 5,
            hof_matches: 2,
            baseline_matches: 0,
            hof_every: 10,
            hof_size: 50,
            benchmark_every: 5,
            benchmark_matches: 20,
            elite_fitness: EliteFitness::Fresh,
            ema_factor: 0.5,
            max_generations: 0,
            champion_every: 25,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct MutationConfig {
    pub rate: f64,
    pub sigma: f64,
    pub self_adaptive: bool,
    pub tau: f64,
    pub sigma_min: f64,
    pub sigma_max: f64,
    pub reset_rate: f64,
    pub weight_clamp: f64,
    /// Guaranteed change: at least this many weights are mutated per child.
    pub min_changes: usize,
}

impl Default for MutationConfig {
    fn default() -> Self {
        Self {
            rate: 0.10,
            sigma: 0.10,
            self_adaptive: true,
            tau: 0.2,
            sigma_min: 0.005,
            sigma_max: 0.5,
            reset_rate: 0.002,
            weight_clamp: 8.0,
            min_changes: 1,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct FitnessConfig {
    pub win: f64,
    pub draw: f64,
    pub loss: f64,
    pub kill: f64,
    pub damage_dealt: f64,
    pub damage_taken: f64,
    pub friendly_damage: f64,
    pub friendly_kill: f64,
    pub survivor_on_win: f64,
    pub win_speed_bonus: f64,
    pub no_target_shot: f64,
    /// Per second spent pressed against a wall (use a negative number).
    pub wall_contact: f64,
}

impl Default for FitnessConfig {
    fn default() -> Self {
        Self {
            win: 100.0,
            draw: 30.0,
            loss: 0.0,
            kill: 15.0,
            damage_dealt: 0.10,
            damage_taken: -0.05,
            friendly_damage: -0.20,
            friendly_kill: -20.0,
            survivor_on_win: 5.0,
            win_speed_bonus: 20.0,
            no_target_shot: 0.0,
            wall_contact: 0.0,
        }
    }
}

/// Scripted baseline bot tuning (SPEC 13.7).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct BaselineConfig {
    pub wall_avoid_distance_m: f64,
    pub reload_below: u32,
    pub turn_gain: f64,
    pub walk_forward: f64,
    pub wander_turn: f64,
    pub wander_change_s: f64,
    /// After losing sight of an enemy, keep turning toward its last side for this long.
    pub search_memory_s: f64,
    /// Sector mode: small aiming step (degrees) used to find the edge of the centre sector.
    pub fine_step_deg: f64,
    /// Walk toward enemies farther than this; stop and shoot inside it.
    pub engage_distance_m: f64,
    /// After this many shots at a target that is still visible, advance toward it while firing.
    pub advance_after_shots: u32,
}

impl Default for BaselineConfig {
    fn default() -> Self {
        Self {
            wall_avoid_distance_m: 2.0,
            reload_below: 5,
            turn_gain: 1.0,
            walk_forward: 1.0,
            wander_turn: 0.15,
            wander_change_s: 1.0,
            search_memory_s: 0.5,
            fine_step_deg: 3.0,
            engage_distance_m: 15.0,
            advance_after_shots: 10,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct ReplayConfig {
    /// Record sample replays every this many generations (0 = never).
    pub every: u64,
    /// Include sensor inputs and brain outputs in replays.
    pub debug_channel: bool,
    pub record_end_of_session: bool,
}

impl Default for ReplayConfig {
    fn default() -> Self {
        Self {
            every: 25,
            debug_channel: true,
            record_end_of_session: true,
        }
    }
}

// ---------------------------------------------------------------------------

#[derive(Debug)]
pub enum ConfigError {
    Parse(String),
    Invalid(Vec<String>),
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Parse(e) => write!(f, "config parse error: {e}"),
            ConfigError::Invalid(v) => {
                writeln!(f, "invalid config:")?;
                for e in v {
                    writeln!(f, "  - {e}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for ConfigError {}

impl Config {
    /// Parse a TOML string. Missing keys take defaults; unknown keys are rejected.
    pub fn from_toml_str(s: &str) -> Result<Self, ConfigError> {
        let cfg: Config = toml::from_str(s).map_err(|e| ConfigError::Parse(e.to_string()))?;
        cfg.validate().map_err(ConfigError::Invalid)?;
        Ok(cfg)
    }

    /// The effective configuration (all defaults filled in) as TOML.
    pub fn to_toml_string(&self) -> String {
        toml::to_string_pretty(self).expect("config serializes")
    }

    /// Stable 64-bit hash of the effective configuration (FNV-1a over canonical JSON).
    pub fn hash(&self) -> u64 {
        let json = serde_json::to_string(self).expect("config serializes");
        fnv1a64(json.as_bytes())
    }

    pub fn arena_size_m(&self) -> f64 {
        self.map.grid_size as f64 * self.map.tile_size_m
    }

    pub fn dt(&self) -> f64 {
        1.0 / self.match_.tick_rate_hz as f64
    }

    pub fn max_duration_s(&self) -> f64 {
        if self.match_.max_duration_s > 0.0 {
            self.match_.max_duration_s
        } else {
            self.match_.duration_s_per_arena_m * self.arena_size_m()
        }
    }

    pub fn max_ticks(&self) -> u32 {
        (self.max_duration_s() * self.match_.tick_rate_hz as f64).round() as u32
    }

    pub fn total_soldiers(&self) -> usize {
        self.match_.soldiers_per_team * 2
    }

    pub fn time_budget_secs(&self) -> Result<f64, String> {
        parse_duration(&self.run.time_budget)
    }

    /// Check value ranges and cross-field consistency.
    pub fn validate(&self) -> Result<(), Vec<String>> {
        let mut e = Vec::new();
        let m = &self.map;
        if m.grid_size < 8 {
            e.push("map.grid_size must be at least 8".into());
        }
        if m.grid_size > 4096 {
            e.push("map.grid_size must be at most 4096".into());
        }
        if m.tile_size_m <= 0.0 {
            e.push("map.tile_size_m must be positive".into());
        }
        if !(0.0..1.0).contains(&m.wall_density_min)
            || !(0.0..1.0).contains(&m.wall_density_max)
            || m.wall_density_min > m.wall_density_max
        {
            e.push("map.wall_density_min/max must satisfy 0 <= min <= max < 1".into());
        }
        if m.spawn_depth == 0 || 2 * (m.spawn_depth + m.spawn_buffer) + 2 >= m.grid_size {
            e.push("map.spawn_depth/spawn_buffer leave no room between spawn zones".into());
        }
        let s = &self.soldier;
        if s.radius_m <= 0.0 {
            e.push("soldier.radius_m must be positive".into());
        }
        if 2.0 * s.radius_m > m.tile_size_m {
            e.push(
                "soldier diameter must fit through a 1-tile gap (2*radius_m <= tile_size_m)".into(),
            );
        }
        if s.max_hp <= 0.0 {
            e.push("soldier.max_hp must be positive".into());
        }
        if s.stamina_sprint_s <= 0.0 || s.stamina_regen_s <= 0.0 {
            e.push("soldier.stamina_sprint_s and stamina_regen_s must be positive".into());
        }
        if !(0.0..=1.0).contains(&s.stamina_resume) {
            e.push("soldier.stamina_resume must be between 0 and 1".into());
        }
        let n = self.match_.soldiers_per_team;
        if n == 0 {
            e.push("match.soldiers_per_team must be at least 1".into());
        }
        if 2 * n > crate::event::MAX_SOLDIERS {
            e.push(format!(
                "match.soldiers_per_team must be <= {} (soldier ids are one byte in replays)",
                crate::event::MAX_SOLDIERS / 2
            ));
        }
        if self.match_.tick_rate_hz == 0 || self.match_.brain_interval_ticks == 0 {
            e.push("match.tick_rate_hz and brain_interval_ticks must be positive".into());
        }
        if self.max_duration_s() <= 0.0 {
            e.push("match duration must be positive".into());
        }
        let w = &self.weapon;
        if w.mag_capacity == 0 || w.mag_capacity > 254 {
            e.push("weapon.mag_capacity must be in 1..=254".into());
        }
        if w.muzzle_velocity_mps <= 0.0 || w.max_range_m <= 0.0 {
            e.push("weapon.muzzle_velocity_mps and max_range_m must be positive".into());
        }
        if w.min_shot_interval_s < 0.0 || w.reload_time_s < 0.0 || w.reload_empty_time_s < 0.0 {
            e.push("weapon times must be non-negative".into());
        }
        let b = &self.bullets;
        if b.min_damage > b.max_damage {
            e.push("bullets.min_damage must be <= max_damage".into());
        }
        let se = &self.sensors;
        if se.rays_per_set > 63 {
            e.push("sensors.rays_per_set must be at most 63".into());
        }
        if se.rays_per_set == 0 || se.rays_per_set % 2 == 0 {
            e.push("sensors.rays_per_set must be odd (there must be a centre ray)".into());
        }
        if se.fov_deg <= 0.0 || se.fov_deg > 360.0 {
            e.push("sensors.fov_deg must be in (0, 360]".into());
        }
        if se.rear_wall_angles_deg.is_empty()
            || se.rear_wall_angles_deg.len() > 8
            || se.nav_lookahead_tiles == 0
            || se.nav_lookahead_tiles > 50
            || se.last_seen_decay_s <= 0.0
        {
            e.push("sensors.rear_wall_angles_deg needs 1 to 8 angles, nav_lookahead_tiles 1..=50 and last_seen_decay_s > 0".into());
        }
        if se.thin_rays == 0 || se.thin_rays > 15 || se.thin_spacing_deg <= 0.0 {
            e.push("sensors.thin_rays must be in 1..=15 and thin_spacing_deg positive".into());
        }
        if se.extra.sound_slots == 0 || se.extra.sound_slots > 4 {
            e.push("sensors.extra.sound_slots must be in 1..=4".into());
        }
        let so = &self.sound;
        if so.hearing_range_m <= 0.0 || so.decay_s <= 0.0 || so.hit_decay_s <= 0.0 {
            e.push("sound.hearing_range_m, decay_s and hit_decay_s must be positive".into());
        }
        if so.sprint_loudness < 0.0 || so.sprint_range_m <= 0.0 || so.sprint_step_interval_s <= 0.0
        {
            e.push("sound.sprint_loudness >= 0, sprint_range_m and sprint_step_interval_s must be positive".into());
        }
        if !(0.0..=1.0).contains(&so.wall_loudness_factor) || so.wall_direction_noise_deg < 0.0 {
            e.push(
                "sound.wall_loudness_factor must be in [0, 1] and wall_direction_noise_deg >= 0"
                    .into(),
            );
        }
        if se.extra.bearing_count == 0 || se.extra.bearing_count > 4 {
            e.push("sensors.extra.bearing_count must be in 1..=4".into());
        }
        if se.max_range_m <= 0.0 {
            e.push("sensors.max_range_m must be positive".into());
        }
        if self.comms.decay_s <= 0.0 {
            e.push("comms.decay_s must be positive".into());
        }
        if self.network.hidden.contains(&0) {
            e.push("network.hidden layer sizes must be positive".into());
        }
        let g = &self.ga;
        if g.population < 2 {
            e.push("ga.population must be at least 2".into());
        }
        if !(0.0..1.0).contains(&g.elite_fraction) {
            e.push("ga.elite_fraction must be in [0, 1)".into());
        }
        if !(0.0..=1.0).contains(&g.parent_pool_fraction) || g.parent_pool_fraction == 0.0 {
            e.push("ga.parent_pool_fraction must be in (0, 1]".into());
        }
        if g.tournament_size == 0 {
            e.push("ga.tournament_size must be at least 1".into());
        }
        if g.hof_size == 0 {
            e.push("ga.hof_size must be at least 1".into());
        }
        let mu = &self.mutation;
        if mu.sigma_min > mu.sigma_max || mu.sigma_min < 0.0 {
            e.push("mutation.sigma_min/max must satisfy 0 <= min <= max".into());
        }
        if !(0.0..=1.0).contains(&mu.rate) || !(0.0..=1.0).contains(&mu.reset_rate) {
            e.push("mutation.rate and reset_rate must be probabilities".into());
        }
        if let Err(msg) = parse_duration(&self.run.time_budget) {
            e.push(format!("run.time_budget: {msg}"));
        }
        if e.is_empty() {
            Ok(())
        } else {
            Err(e)
        }
    }
}

/// Parse durations like "4h45m", "90m", "30s", "1h", "1.5h" into seconds.
pub fn parse_duration(s: &str) -> Result<f64, String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("empty duration".into());
    }
    let mut total = 0.0;
    let mut num = String::new();
    let mut any = false;
    for c in s.chars() {
        if c.is_ascii_digit() || c == '.' {
            num.push(c);
        } else {
            let v: f64 = num
                .parse()
                .map_err(|_| format!("bad number in duration '{s}'"))?;
            num.clear();
            total += v * match c {
                'h' => 3600.0,
                'm' => 60.0,
                's' => 1.0,
                'd' => 86400.0,
                _ => return Err(format!("bad unit '{c}' in duration '{s}' (use h, m, s)")),
            };
            any = true;
        }
    }
    if !num.is_empty() {
        // Bare trailing number = seconds.
        total += num
            .parse::<f64>()
            .map_err(|_| format!("bad number in duration '{s}'"))?;
        any = true;
    }
    if !any {
        return Err(format!("bad duration '{s}'"));
    }
    Ok(total)
}

pub fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

/// List the dotted keys whose values differ between two configurations.
pub fn diff_keys(a: &Config, b: &Config) -> Vec<String> {
    fn walk(prefix: &str, a: &serde_json::Value, b: &serde_json::Value, out: &mut Vec<String>) {
        match (a, b) {
            (serde_json::Value::Object(ma), serde_json::Value::Object(mb)) => {
                let mut keys: Vec<&String> = ma.keys().chain(mb.keys()).collect();
                keys.sort();
                keys.dedup();
                for k in keys {
                    let p = if prefix.is_empty() {
                        k.clone()
                    } else {
                        format!("{prefix}.{k}")
                    };
                    let null = serde_json::Value::Null;
                    walk(
                        &p,
                        ma.get(k).unwrap_or(&null),
                        mb.get(k).unwrap_or(&null),
                        out,
                    );
                }
            }
            _ => {
                if a != b {
                    out.push(format!("{prefix}: {a} -> {b}"));
                }
            }
        }
    }
    let ja = serde_json::to_value(a).unwrap();
    let jb = serde_json::to_value(b).unwrap();
    let mut out = Vec::new();
    walk("", &ja, &jb, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid() {
        Config::default().validate().unwrap();
    }

    #[test]
    fn empty_file_gives_defaults() {
        let c = Config::from_toml_str("").unwrap();
        assert_eq!(c, Config::default());
    }

    #[test]
    fn partial_file_overrides_only_given_keys() {
        let c =
            Config::from_toml_str("[map]\ngrid_size = 30\n[weapon]\nmag_capacity = 17\n").unwrap();
        assert_eq!(c.map.grid_size, 30);
        assert_eq!(c.weapon.mag_capacity, 17);
        assert_eq!(c.weapon.reserve_rounds, 45);
        assert_eq!(c.soldier.walk_speed, 1.6);
    }

    #[test]
    fn unknown_keys_are_rejected() {
        assert!(Config::from_toml_str("[map]\ngrid_sise = 30\n").is_err());
        assert!(Config::from_toml_str("[mapp]\ngrid_size = 30\n").is_err());
        assert!(Config::from_toml_str("[sensors.extra]\nmemmory = 2\n").is_err());
    }

    #[test]
    fn effective_config_round_trips() {
        let c = Config::default();
        let s = c.to_toml_string();
        let back = Config::from_toml_str(&s).unwrap();
        assert_eq!(c, back);
        assert_eq!(c.hash(), back.hash());
    }

    #[test]
    fn hash_changes_with_values() {
        let a = Config::default();
        let mut b = a.clone();
        b.weapon.reload_time_s = 1.9;
        assert_ne!(a.hash(), b.hash());
        let d = diff_keys(&a, &b);
        assert_eq!(d.len(), 1);
        assert!(d[0].starts_with("weapon.reload_time_s"));
    }

    #[test]
    fn invalid_values_are_reported() {
        assert!(Config::from_toml_str("[sensors]\nrays_per_set = 4\n").is_err());
        assert!(Config::from_toml_str("[match]\nsoldiers_per_team = 20\n").is_ok());
        assert!(Config::from_toml_str("[match]\nsoldiers_per_team = 100\n").is_ok());
        assert!(Config::from_toml_str("[match]\nsoldiers_per_team = 128\n").is_err());
        assert!(Config::from_toml_str("[soldier]\nradius_m = 0.6\n").is_err());
    }

    #[test]
    fn durations_parse() {
        assert_eq!(parse_duration("4h45m").unwrap(), 4.0 * 3600.0 + 45.0 * 60.0);
        assert_eq!(parse_duration("90s").unwrap(), 90.0);
        assert_eq!(parse_duration("10m").unwrap(), 600.0);
        assert_eq!(parse_duration("1.5h").unwrap(), 5400.0);
        assert_eq!(parse_duration("120").unwrap(), 120.0);
        assert!(parse_duration("4x").is_err());
        assert!(parse_duration("").is_err());
    }

    #[test]
    fn match_duration_scales_with_arena() {
        let mut c = Config::default();
        c.map.grid_size = 30;
        assert!((c.max_duration_s() - 90.0).abs() < 1e-9);
        assert_eq!(c.max_ticks(), 5400);
        c.map.grid_size = 100;
        assert!((c.max_duration_s() - 300.0).abs() < 1e-9);
        c.match_.max_duration_s = 45.0;
        assert_eq!(c.max_ticks(), 2700);
    }
}
