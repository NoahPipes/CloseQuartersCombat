//! Hot-loop constants derived once from [`Config`] (radians, f32, precomputed tables).

use crate::config::{Activation, Config, SensorMode, TeamHealthMode};
use crate::map::SpawnSpec;

/// Number of base action outputs (SPEC Table 21).
pub const BASE_OUTPUTS: usize = 9;

#[derive(Debug, Clone)]
pub struct Params {
    pub dt: f32,
    pub tick_rate: u32,
    pub brain_interval: u32,
    pub max_ticks: u32,
    pub n_team: usize,
    pub n_total: usize,
    pub spawn: SpawnSpec,

    // Soldier.
    pub radius: f32,
    pub max_hp: f32,
    pub walk_speed: f32,
    pub backpedal_speed: f32,
    pub strafe_speed: f32,
    pub sprint_speed: f32,
    pub turn_rate: f32,
    pub sprint_turn_rate: f32,
    pub wounded_slowdown: bool,
    pub wounded_threshold: f32,
    pub wounded_factor: f32,
    pub stamina: bool,
    /// Stamina drained per second of sprinting (fraction of a full bar).
    pub stamina_drain: f32,
    pub stamina_regen: f32,
    pub stamina_resume: f32,

    // Physics.
    pub max_substep: f32,
    pub collision_iterations: usize,

    // Weapon.
    pub mag_capacity: u32,
    pub chamber_plus_one: bool,
    pub reserve_rounds: u32,
    pub shot_interval: f32,
    pub reload_time: f32,
    pub reload_empty_time: f32,
    pub bullet_speed: f32,
    pub bullet_range: f32,
    pub spread_still: f32,
    pub spread_moving: f32,
    pub recoil_per_shot: f32,
    pub recoil_recovery: f32,
    pub recoil_max: f32,
    pub muzzle_right: f32,
    pub muzzle_forward: f32,
    pub moving_threshold: f32,
    pub dry_fire_interval: f32,

    // Bullets / damage.
    pub friendly_fire: bool,
    pub dmg_center: f32,
    pub dmg_edge: f32,
    pub dmg_jitter: f32,
    pub crit_zone: f32,
    pub crit_chance: f32,
    pub crit_damage: f32,
    pub min_damage: f32,
    pub max_damage: f32,

    // Sensors.
    pub sensor_mode: SensorMode,
    /// Hybrid mode: (cos, sin) of each thin ray's angle relative to the heading.
    pub thin: Vec<(f32, f32)>,
    /// Bearing inputs enabled.
    pub bearing: bool,
    /// Targets per team type (enemies / friends) that get bearing inputs.
    pub bearing_count: usize,
    /// Gunshot hearing inputs.
    pub sounds: bool,
    pub sound_slots: usize,
    pub hit_direction: bool,
    pub sound_range: f32,
    pub sprint_loudness: f32,
    pub sprint_range: f32,
    pub sprint_interval: f32,
    pub sound_decay_per_s: f32,
    pub sound_wall_factor: f32,
    /// Direction error (radians) per wall tile crossed.
    pub sound_wall_noise: f32,
    pub sound_merge: f32,
    pub sound_hear_friendly: bool,
    pub sound_min_audible: f32,
    pub hit_decay_per_s: f32,
    /// Extra inputs (see `SensorExtra`).
    pub role: bool,
    pub nav: bool,
    pub enemy_motion: bool,
    pub last_seen: bool,
    pub command_source: bool,
    pub margin: bool,
    pub rear_walls: bool,
    pub own_state: bool,
    pub stamina_input: bool,
    /// (cos, sin) of each rear/side wall ray angle relative to the heading.
    pub rear_rays: Vec<(f32, f32)>,
    pub nav_lookahead: usize,
    pub last_seen_decay_ticks: f32,
    /// Half the field of view, radians.
    pub fov_half: f32,
    pub rays: usize,
    /// Relative ray angles (radians), from most counterclockwise to most clockwise.
    pub ray_angles: Vec<f32>,
    pub ray_cos: Vec<f32>,
    pub ray_sin: Vec<f32>,
    pub sector_half_width: f32,
    /// Unit directions (cos, sin) of the sector boundaries, from -fov/2 to +fov/2 (rays + 1 entries).
    pub sector_bounds: Vec<(f32, f32)>,
    /// Field of view wider than 180°: sectors are classified with atan2 instead.
    pub sector_wide_fov: bool,
    pub sensor_range: f32,
    pub team_health_mode: TeamHealthMode,
    pub extra_reloading: bool,
    pub extra_reserve: bool,
    pub extra_enemies_alive: bool,
    pub extra_time_left: bool,
    pub extra_damage_taken: bool,
    pub damage_signal_decay: f32,
    pub memory: usize,
    pub n_inputs: usize,
    pub n_outputs: usize,

    // Comms.
    pub hearing_radius: f32,
    pub hearing_require_los: bool,
    pub heard_decay_per_s: f32,
    pub comm_threshold: f32,
    pub comm_cooldown: f32,

    // Actions.
    pub move_dead_zone: f32,
    pub strafe_dead_zone: f32,
    pub sprint_threshold: f32,
    pub sprint_min_forward: f32,
    pub shoot_threshold: f32,
    pub reload_threshold: f32,

    // Network.
    pub hidden: Vec<usize>,
    pub hidden_activation: Activation,
    pub fast_tanh: bool,

    // End conditions.
    pub timeout_hp_margin: f32,
}

impl Params {
    pub fn new(cfg: &Config) -> Self {
        let d2r = |d: f64| (d as f32).to_radians();
        let s = &cfg.soldier;
        let w = &cfg.weapon;
        let b = &cfg.bullets;
        let se = &cfg.sensors;
        let rays = se.rays_per_set;
        let fov = d2r(se.fov_deg);
        let ray_angles: Vec<f32> = if rays == 1 {
            vec![0.0]
        } else {
            (0..rays)
                .map(|i| -fov / 2.0 + fov * i as f32 / (rays - 1) as f32)
                .collect()
        };
        let ray_cos = ray_angles.iter().map(|a| crate::math::cos(*a)).collect();
        let ray_sin = ray_angles.iter().map(|a| crate::math::sin(*a)).collect();
        let ex = &se.extra;
        let n_extra = ex.reloading as usize
            + ex.reserve_ammo as usize
            + ex.enemies_alive as usize
            + ex.time_left as usize
            + ex.damage_taken as usize;
        let thin: Vec<(f32, f32)> = if se.mode == SensorMode::Hybrid {
            let n = se.thin_rays;
            (0..n)
                .map(|k| {
                    let a = (k as f32 - (n as f32 - 1.0) / 2.0) * d2r(se.thin_spacing_deg);
                    (crate::math::cos(a), crate::math::sin(a))
                })
                .collect()
        } else {
            Vec::new()
        };
        let n_inputs = 3 * rays
            + 6
            + n_extra
            + 2 * thin.len()
            + if ex.bearing { 4 * ex.bearing_count } else { 0 }
            + if ex.sounds { 2 * ex.sound_slots } else { 0 }
            + if ex.hit_direction { 2 } else { 0 }
            + usize::from(ex.role)
            + if ex.nav { 2 } else { 0 }
            + if ex.enemy_motion { 2 } else { 0 }
            + if ex.last_seen { 3 } else { 0 }
            + if ex.command_source { 2 } else { 0 }
            + if ex.margin { 2 } else { 0 }
            + if ex.rear_walls {
                se.rear_wall_angles_deg.len()
            } else {
                0
            }
            + if ex.own_state { 2 } else { 0 }
            + if ex.stamina { 1 } else { 0 }
            + ex.memory;
        let n_outputs = BASE_OUTPUTS + ex.memory;
        Params {
            dt: cfg.dt() as f32,
            tick_rate: cfg.match_.tick_rate_hz,
            brain_interval: cfg.match_.brain_interval_ticks,
            max_ticks: cfg.max_ticks(),
            n_team: cfg.match_.soldiers_per_team,
            n_total: cfg.total_soldiers(),
            spawn: SpawnSpec::from_config(cfg),
            radius: s.radius_m as f32,
            max_hp: s.max_hp as f32,
            walk_speed: s.walk_speed as f32,
            backpedal_speed: s.backpedal_speed as f32,
            strafe_speed: s.strafe_speed as f32,
            sprint_speed: s.sprint_speed as f32,
            turn_rate: d2r(s.turn_rate_dps),
            sprint_turn_rate: d2r(s.sprint_turn_rate_dps),
            wounded_slowdown: s.wounded_slowdown,
            wounded_threshold: s.wounded_threshold_hp as f32,
            wounded_factor: s.wounded_speed_factor as f32,
            stamina: s.stamina,
            stamina_drain: (1.0 / s.stamina_sprint_s) as f32,
            stamina_regen: (1.0 / s.stamina_regen_s) as f32,
            stamina_resume: s.stamina_resume as f32,
            max_substep: cfg.physics.max_substep_m as f32,
            collision_iterations: cfg.physics.collision_iterations.max(1),
            mag_capacity: w.mag_capacity,
            chamber_plus_one: w.chamber_plus_one,
            reserve_rounds: w.reserve_rounds,
            shot_interval: w.min_shot_interval_s as f32,
            reload_time: w.reload_time_s as f32,
            reload_empty_time: w.reload_empty_time_s as f32,
            bullet_speed: w.muzzle_velocity_mps as f32,
            bullet_range: w.max_range_m as f32,
            spread_still: d2r(w.spread_still_deg),
            spread_moving: d2r(w.spread_moving_deg),
            recoil_per_shot: d2r(w.recoil_per_shot_deg),
            recoil_recovery: d2r(w.recoil_recovery_dps),
            recoil_max: d2r(w.recoil_max_deg),
            muzzle_right: w.muzzle_offset_m[0] as f32,
            muzzle_forward: w.muzzle_offset_m[1] as f32,
            moving_threshold: w.moving_speed_threshold_mps as f32,
            dry_fire_interval: w.dry_fire_interval_s as f32,
            friendly_fire: b.friendly_fire,
            dmg_center: b.dmg_center as f32,
            dmg_edge: b.dmg_edge as f32,
            dmg_jitter: b.dmg_jitter as f32,
            crit_zone: b.crit_zone as f32,
            crit_chance: b.crit_chance as f32,
            crit_damage: b.crit_damage as f32,
            min_damage: b.min_damage as f32,
            max_damage: b.max_damage as f32,
            sensor_mode: se.mode,
            thin,
            bearing: ex.bearing,
            bearing_count: ex.bearing_count,
            sounds: ex.sounds,
            sound_slots: ex.sound_slots,
            hit_direction: ex.hit_direction,
            sound_range: cfg.sound.hearing_range_m as f32,
            sprint_loudness: cfg.sound.sprint_loudness as f32,
            sprint_range: cfg.sound.sprint_range_m as f32,
            sprint_interval: cfg.sound.sprint_step_interval_s as f32,
            sound_decay_per_s: 1.0 / cfg.sound.decay_s as f32,
            sound_wall_factor: cfg.sound.wall_loudness_factor as f32,
            sound_wall_noise: d2r(cfg.sound.wall_direction_noise_deg),
            sound_merge: d2r(cfg.sound.merge_angle_deg),
            sound_hear_friendly: cfg.sound.hear_friendly,
            sound_min_audible: cfg.sound.min_audible as f32,
            hit_decay_per_s: 1.0 / cfg.sound.hit_decay_s as f32,
            role: ex.role,
            nav: ex.nav,
            enemy_motion: ex.enemy_motion,
            last_seen: ex.last_seen,
            command_source: ex.command_source,
            margin: ex.margin,
            rear_walls: ex.rear_walls,
            own_state: ex.own_state,
            stamina_input: ex.stamina,
            rear_rays: if ex.rear_walls {
                se.rear_wall_angles_deg
                    .iter()
                    .map(|&a| {
                        let r = d2r(a);
                        (crate::math::cos(r), crate::math::sin(r))
                    })
                    .collect()
            } else {
                Vec::new()
            },
            nav_lookahead: se.nav_lookahead_tiles,
            last_seen_decay_ticks: (se.last_seen_decay_s * cfg.match_.tick_rate_hz as f64) as f32,
            fov_half: fov / 2.0,
            rays,
            ray_angles,
            ray_cos,
            ray_sin,
            sector_half_width: fov / rays as f32 / 2.0,
            sector_bounds: (0..=rays)
                .map(|k| {
                    let a = -fov / 2.0 + fov * k as f32 / rays as f32;
                    (crate::math::cos(a), crate::math::sin(a))
                })
                .collect(),
            sector_wide_fov: se.fov_deg > 180.0,
            sensor_range: se.max_range_m as f32,
            team_health_mode: se.team_health_mode,
            extra_reloading: ex.reloading,
            extra_reserve: ex.reserve_ammo,
            extra_enemies_alive: ex.enemies_alive,
            extra_time_left: ex.time_left,
            extra_damage_taken: ex.damage_taken,
            damage_signal_decay: 1.0 / (ex.damage_taken_decay_s as f32).max(1e-6),
            memory: ex.memory,
            n_inputs,
            n_outputs,
            hearing_radius: cfg.comms.hearing_radius_m as f32,
            hearing_require_los: cfg.comms.require_los,
            heard_decay_per_s: 1.0 / cfg.comms.decay_s as f32,
            comm_threshold: cfg.comms.threshold as f32,
            comm_cooldown: cfg.comms.cooldown_s as f32,
            move_dead_zone: cfg.actions.move_dead_zone as f32,
            strafe_dead_zone: cfg.actions.strafe_dead_zone as f32,
            sprint_threshold: cfg.actions.sprint_threshold as f32,
            sprint_min_forward: cfg.actions.sprint_min_forward as f32,
            shoot_threshold: cfg.actions.shoot_threshold as f32,
            reload_threshold: cfg.actions.reload_threshold as f32,
            hidden: cfg.network.hidden.clone(),
            hidden_activation: cfg.network.hidden_activation,
            fast_tanh: cfg.network.fast_tanh,
            timeout_hp_margin: cfg.match_.timeout_hp_draw_margin as f32,
        }
    }

    /// Index of the first scalar input (after the three ray sets).
    pub fn scalar_base(&self) -> usize {
        3 * self.rays
    }

    /// Index of the first memory input.
    pub fn memory_input_base(&self) -> usize {
        self.n_inputs - self.memory
    }

    /// Names of the inputs in order (replay debug channel, inspector).
    pub fn input_names(&self) -> Vec<String> {
        let mut v = Vec::with_capacity(self.n_inputs);
        for set in ["wall", "enemy", "friend"] {
            for i in 0..self.rays {
                v.push(format!("{set}_r{}", i + 1));
            }
        }
        for n in [
            "own_health",
            "team_avg_health",
            "mag_ammo",
            "heard_cmd_1",
            "heard_cmd_2",
            "heard_cmd_3",
        ] {
            v.push(n.to_string());
        }
        if self.extra_reloading {
            v.push("reloading".into());
        }
        if self.extra_reserve {
            v.push("reserve_ammo".into());
        }
        if self.extra_enemies_alive {
            v.push("enemies_alive".into());
        }
        if self.extra_time_left {
            v.push("time_left".into());
        }
        if self.extra_damage_taken {
            v.push("damage_taken".into());
        }
        for set in ["thin_enemy", "thin_friend"] {
            for i in 0..self.thin.len() {
                v.push(format!("{set}_{}", i + 1));
            }
        }
        if self.bearing {
            for who in ["enemy", "friend"] {
                for k in 1..=self.bearing_count {
                    v.push(format!("{who}{k}_bearing"));
                    v.push(format!("{who}{k}_near"));
                }
            }
        }
        if self.sounds {
            for k in 1..=self.sound_slots {
                v.push(format!("sound{k}_bearing"));
                v.push(format!("sound{k}_loud"));
            }
        }
        if self.hit_direction {
            v.push("hit_bearing".into());
            v.push("hit_strength".into());
        }
        if self.role {
            v.push("role_slot".into());
        }
        if self.nav {
            v.push("nav_bearing".into());
            v.push("nav_distance".into());
        }
        if self.enemy_motion {
            v.push("enemy_facing_me".into());
            v.push("enemy_sideways_speed".into());
        }
        if self.last_seen {
            v.push("last_seen_bearing".into());
            v.push("last_seen_near".into());
            v.push("last_seen_recent".into());
        }
        if self.command_source {
            v.push("command_bearing".into());
            v.push("command_near".into());
        }
        if self.margin {
            v.push("margin_alive".into());
            v.push("margin_hp".into());
        }
        for k in 0..self.rear_rays.len() {
            v.push(format!("rear_wall_{}", k + 1));
        }
        if self.own_state {
            v.push("own_speed".into());
            v.push("recoil_bloom".into());
        }
        if self.stamina_input {
            v.push("stamina".into());
        }
        for i in 0..self.memory {
            v.push(format!("memory_in_{}", i + 1));
        }
        v
    }

    pub fn output_names(&self) -> Vec<String> {
        let mut v: Vec<String> = [
            "move_forward",
            "strafe",
            "turn",
            "sprint",
            "shoot",
            "reload",
            "comm_1",
            "comm_2",
            "comm_3",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        for i in 0..self.memory {
            v.push(format!("memory_out_{}", i + 1));
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baseline_vector_sizes() {
        let mut cfg = Config::default();
        cfg.sensors.extra.memory = 0;
        let p = Params::new(&cfg);
        assert_eq!(p.n_inputs, 21);
        assert_eq!(p.n_outputs, 9);
        assert_eq!(p.input_names().len(), 21);
        let deg: Vec<i32> = p
            .ray_angles
            .iter()
            .map(|a| a.to_degrees().round() as i32)
            .collect();
        assert_eq!(deg, vec![-60, -30, 0, 30, 60]);
        assert!((p.sector_half_width.to_degrees() - 12.0).abs() < 1e-4);
    }

    #[test]
    fn input_size_follows_flags() {
        let mut cfg = Config::default();
        cfg.sensors.extra.memory = 4;
        cfg.sensors.extra.reloading = true;
        cfg.sensors.extra.time_left = true;
        let p = Params::new(&cfg);
        assert_eq!(p.n_inputs, 21 + 2 + 4);
        assert_eq!(p.n_outputs, 13);
        assert_eq!(p.input_names()[21], "reloading");
        assert_eq!(p.input_names()[22], "time_left");
        assert_eq!(p.memory_input_base(), 23);
    }
}
