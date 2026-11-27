//! Scripted baseline bot (SPEC 13.7). Uses only the soldier's own sensor inputs and the shared
//! Action interface (no global knowledge), so it is a fair yardstick for evolved brains.

use crate::action::Action;
use crate::config::{BaselineConfig, SensorMode};
use crate::params::Params;
use crate::rng::Rng;
use crate::soldier::Soldier;

#[derive(Debug, Clone, Copy, Default)]
struct BotState {
    wander: f32,
    wander_timer: f32,
    /// Remaining time to keep searching toward the side an enemy was last seen on.
    search_timer: f32,
    search_dir: f32,
    /// Turn still to be executed (radians, positive = clockwise).
    pending: f32,
    /// Ray/sector index the closest enemy was in at the previous decision.
    last_k: Option<usize>,
    /// Sector mode: target known to be near the heading (after an edge correction).
    centred: bool,
    sweep: f32,
    /// Shots fired at the current target without it disappearing.
    shots_at_target: u32,
}

/// f32 copy of [`BaselineConfig`].
#[derive(Debug, Clone)]
struct BotCfg {
    wall_avoid_distance_m: f32,
    reload_below: u32,
    turn_gain: f32,
    walk_forward: f32,
    wander_turn: f32,
    wander_change_s: f32,
    search_memory_s: f32,
    fine_step: f32,
    engage_distance_m: f32,
    advance_after_shots: u32,
}

#[derive(Debug, Clone)]
pub struct BaselineBot {
    cfg: BotCfg,
    rng: Rng,
    state: Vec<BotState>,
    /// Angle (relative to heading) each ray/sector points at.
    aim: Vec<f32>,
}

impl BaselineBot {
    pub fn new(cfg: &BaselineConfig, p: &Params, seed: u64) -> Self {
        let aim = match p.sensor_mode {
            SensorMode::Rays => p.ray_angles.clone(),
            SensorMode::Sectors | SensorMode::Hybrid => {
                let w = 2.0 * p.sector_half_width;
                let start = -(p.rays as f32) * p.sector_half_width;
                (0..p.rays).map(|k| start + (k as f32 + 0.5) * w).collect()
            }
        };
        BaselineBot {
            cfg: BotCfg {
                wall_avoid_distance_m: cfg.wall_avoid_distance_m as f32,
                reload_below: cfg.reload_below,
                turn_gain: cfg.turn_gain as f32,
                walk_forward: cfg.walk_forward as f32,
                wander_turn: cfg.wander_turn as f32,
                wander_change_s: cfg.wander_change_s as f32,
                search_memory_s: cfg.search_memory_s as f32,
                fine_step: (cfg.fine_step_deg as f32).to_radians(),
                engage_distance_m: cfg.engage_distance_m as f32,
                advance_after_shots: cfg.advance_after_shots,
            },
            rng: Rng::new(seed),
            state: vec![
                BotState {
                    sweep: 1.0,
                    search_dir: 1.0,
                    ..Default::default()
                };
                p.n_team
            ],
            aim,
        }
    }

    pub fn decide(&mut self, p: &Params, idx: usize, s: &Soldier, row: &[f32]) -> Action {
        let r = p.rays;
        let c = r / 2;
        let wall = &row[0..r];
        let enemy = &row[r..2 * r];
        let friend = &row[2 * r..3 * r];
        let mag = (row[3 * r + 2] * p.mag_capacity as f32).round() as u32;
        let decision_dt = p.dt * p.brain_interval as f32;
        let max_turn = (p.turn_rate * decision_dt).max(1e-6);
        let st = &mut self.state[idx];
        let mut a = Action::IDLE;

        // Closest visible enemy (highest closeness).
        let mut best: Option<usize> = None;
        for k in 0..r {
            if enemy[k] > 0.0 && best.is_none_or(|b| enemy[k] > enemy[b]) {
                best = Some(k);
            }
        }
        let visible = best.is_some();

        if (mag == 0 || (mag < self.cfg.reload_below && !visible))
            && s.reserve > 0
            && !s.reloading()
        {
            a.reload = true;
        }

        if let Some(k) = best {
            a.forward = 0.0;
            st.search_dir = if k > c {
                1.0
            } else if k < c {
                -1.0
            } else {
                st.search_dir
            };
            st.search_timer = self.cfg.search_memory_s;
            let half = p.sector_half_width;
            match p.sensor_mode {
                SensorMode::Rays => {
                    // Thin rays: turn exactly by the ray angle; shoot when the centre ray sees it.
                    if k != c {
                        st.pending = self.aim[k] * self.cfg.turn_gain;
                    } else {
                        st.pending = 0.0;
                        a.shoot = true;
                    }
                }
                SensorMode::Sectors | SensorMode::Hybrid => {
                    let side = if k > c { 1.0 } else { -1.0 };
                    let dist = k.abs_diff(c);
                    if dist >= 2 {
                        // Bring the target into the neighbouring sector quickly.
                        st.pending = side * (dist as f32 - 1.0) * 2.0 * half;
                        st.centred = false;
                    } else if dist == 1 {
                        // Approach the centre sector edge in small steps.
                        st.pending = side * self.cfg.fine_step;
                        st.centred = false;
                    } else if !st.centred {
                        match st.last_k {
                            Some(lk) if lk != c => {
                                // Just crossed the edge: the target is about half a sector off.
                                let from = if lk > c { 1.0 } else { -1.0 };
                                st.pending = from * (half - 0.5 * self.cfg.fine_step);
                                st.centred = true;
                            }
                            _ => {
                                // Appeared inside the centre sector: sweep until it crosses an edge.
                                st.pending = st.sweep * self.cfg.fine_step;
                            }
                        }
                    }
                    if k == c && st.centred && st.pending.abs() < 1e-6 {
                        a.shoot = true;
                    }
                }
            }
            if a.shoot && friend[c] > 0.0 && friend[c] >= enemy[c] {
                a.shoot = false; // a teammate is closer on the line of fire
            }
            if mag == 0 {
                a.shoot = false;
            }
            // Many shots without the target going away (perhaps blocked by cover the centre line
            // misses): keep firing while closing in.
            if a.shoot {
                st.shots_at_target += 1;
                if st.shots_at_target > self.cfg.advance_after_shots {
                    a.forward = self.cfg.walk_forward;
                }
            }
            // Too far for an accurate pistol shot: close the distance instead of wasting ammo.
            let dist = (1.0 - enemy[k]) * p.sensor_range;
            if dist > self.cfg.engage_distance_m {
                a.shoot = false;
                if k == c {
                    a.forward = self.cfg.walk_forward;
                }
            }
        } else if st.search_timer > 0.0 {
            st.shots_at_target = 0;
            st.search_timer -= decision_dt;
            st.centred = false;
            a.turn = st.search_dir * 0.5;
        } else {
            st.centred = false;
            st.pending = 0.0;
            a.forward = self.cfg.walk_forward;
            let ahead = (1.0 - wall[c]) * p.sensor_range;
            if wall[c] > 0.0 && ahead < self.cfg.wall_avoid_distance_m {
                // Turn toward the side whose wall rays are farther (lower closeness).
                let left: f32 = wall[..c].iter().sum();
                let right: f32 = wall[c + 1..].iter().sum();
                a.turn = if left < right { -1.0 } else { 1.0 };
            } else {
                st.wander_timer -= decision_dt;
                if st.wander_timer <= 0.0 {
                    st.wander = self
                        .rng
                        .range_f32(-self.cfg.wander_turn, self.cfg.wander_turn);
                    st.wander_timer = self.cfg.wander_change_s;
                }
                a.turn = st.wander;
            }
        }
        // Execute any pending precise turn (at most one decision's worth of turning).
        if visible && st.pending != 0.0 {
            let t = (st.pending / max_turn).clamp(-1.0, 1.0);
            a.turn = t;
            st.pending -= t * max_turn;
            if st.pending.abs() < 1e-6 {
                st.pending = 0.0;
            }
        }
        st.last_k = best;
        if a.reload {
            a.shoot = false;
        }
        a
    }
}
