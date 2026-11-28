//! Sensors: the neural network input vector (SPEC 9; SEN-01..SEN-07).
//!
//! Layout (SPEC 9.6): wall rays, enemy rays, friend rays (each `rays_per_set`, from the most
//! counterclockwise to the most clockwise), own health, team average health, magazine,
//! heard commands 1..3, then enabled optional inputs (9.7) and recurrent memory (11.4).

use crate::config::{SensorMode, TeamHealthMode};
use crate::geom::{ray_circle, wrap_angle, Vec2};
use crate::map::Map;
use crate::match_runner::Match;
use crate::nav::{NavField, UNREACHABLE};
use crate::params::Params;
use crate::soldier::Soldier;

/// Closeness encoding (SPEC 9.3): 0 = nothing / max range, 1 = touching.
#[inline]
pub fn closeness(d: Option<f32>, range: f32) -> f32 {
    match d {
        None => 0.0,
        Some(d) => 1.0 - d.min(range).max(0.0) / range,
    }
}

/// Compute input vectors for all living soldiers (dead rows are zeroed).
pub fn sense_all(m: &mut Match) {
    let ni = m.p.n_inputs;
    let tick = m.tick;
    for i in 0..m.soldiers.len() {
        let row = &mut m.inputs[i * ni..(i + 1) * ni];
        if !m.soldiers[i].alive {
            row.fill(0.0);
            continue;
        }
        let mem = &m.memory[i * m.p.memory..(i + 1) * m.p.memory];
        let nav = m.nav.as_ref().map(|n| &n[m.soldiers[i].team as usize]);
        let (seen, nearest) = sense_one(&m.p, m.map, &m.soldiers, i, tick, mem, nav, row);
        m.soldiers[i].enemy_in_view = seen;
        if let Some(pos) = nearest {
            m.soldiers[i].last_seen = pos;
            m.soldiers[i].last_seen_tick = tick;
        }
    }
}

/// Fill `row` for soldier `i`. Returns whether any enemy is visible, and the position of the
/// nearest visible enemy when it was computed (for the last-seen memory).
#[allow(clippy::too_many_arguments)]
pub fn sense_one(
    p: &Params,
    map: &Map,
    soldiers: &[Soldier],
    i: usize,
    tick: u32,
    memory: &[f32],
    nav: Option<&NavField>,
    row: &mut [f32],
) -> (bool, Option<Vec2>) {
    let me = &soldiers[i];
    let r = p.rays;
    let range = p.sensor_range;
    let (sh, ch) = crate::math::sin_cos(me.heading);
    // Wall rays (both modes).
    let mut wall_t = [0.0f32; 64];
    for k in 0..r {
        let (rc, rs) = (p.ray_cos[k], p.ray_sin[k]);
        let dir = Vec2::new(ch * rc - sh * rs, sh * rc + ch * rs);
        let hit = map.raycast(me.pos, dir, range);
        wall_t[k] = hit.map_or(range, |h| h.t);
        row[k] = closeness(hit.map(|h| h.t), range);
    }
    let mut enemy = [f32::INFINITY; 64];
    let mut friend = [f32::INFINITY; 64];
    match p.sensor_mode {
        SensorMode::Rays => {
            for k in 0..r {
                let (rc, rs) = (p.ray_cos[k], p.ray_sin[k]);
                let dir = Vec2::new(ch * rc - sh * rs, sh * rc + ch * rs);
                for (j, o) in soldiers.iter().enumerate() {
                    if j == i || !o.alive {
                        continue;
                    }
                    if let Some(t) = ray_circle(me.pos, dir, o.pos, p.radius) {
                        if t < wall_t[k] && t <= range {
                            let slot = if o.team == me.team {
                                &mut friend[k]
                            } else {
                                &mut enemy[k]
                            };
                            if t < *slot {
                                *slot = t;
                            }
                        }
                    }
                }
            }
        }
        SensorMode::Sectors | SensorMode::Hybrid => {
            // Sectors tile the field of view: sector k lies between boundary k and k + 1.
            // Classified with cross products in the soldier's frame (no atan2).
            let b = &p.sector_bounds;
            for (j, o) in soldiers.iter().enumerate() {
                if j == i || !o.alive {
                    continue;
                }
                let rel = o.pos - me.pos;
                let dist2 = rel.length_sq();
                let reach = range + p.radius;
                if dist2 > reach * reach {
                    continue;
                }
                // Local frame: lx along the heading, ly to the right.
                let lx = rel.x * ch + rel.y * sh;
                let ly = -rel.x * sh + rel.y * ch;
                let k = if p.sector_wide_fov {
                    // Field of view over 180°: classify by angle.
                    let w = 2.0 * p.sector_half_width;
                    let f = (crate::math::atan2(ly, lx) + r as f32 * p.sector_half_width) / w;
                    if !(0.0..=r as f32).contains(&f) {
                        continue;
                    }
                    (f as usize).min(r - 1)
                } else {
                    // side(k) >= 0: on or clockwise of boundary k (valid within ±180°).
                    let side = |k: usize| b[k].0 * ly - b[k].1 * lx;
                    if side(0) < 0.0 || side(r) > 0.0 {
                        continue;
                    }
                    let mut k = 0;
                    while k + 1 < r && side(k + 1) >= 0.0 {
                        k += 1;
                    }
                    k
                };
                let dist = dist2.sqrt();
                let surface = (dist - p.radius).max(0.0);
                if surface > range {
                    continue;
                }
                let slot = if o.team == me.team {
                    &mut friend[k]
                } else {
                    &mut enemy[k]
                };
                if surface >= *slot {
                    continue;
                }
                // Line of sight to the entity's centre.
                if dist > 0.0 && map.raycast(me.pos, rel * (1.0 / dist), dist).is_some() {
                    continue;
                }
                *slot = surface;
            }
        }
    }
    let mut seen = false;
    for k in 0..r {
        let e = if enemy[k].is_finite() {
            Some(enemy[k])
        } else {
            None
        };
        let f = if friend[k].is_finite() {
            Some(friend[k])
        } else {
            None
        };
        row[r + k] = closeness(e, range);
        row[2 * r + k] = closeness(f, range);
        seen |= e.is_some();
    }
    // Scalars (SPEC 9.4).
    let mut b = 3 * r;
    row[b] = (me.hp / p.max_hp).clamp(0.0, 1.0);
    let (mut sum, mut alive) = (0.0f32, 0usize);
    let mut enemies_alive = 0usize;
    let mut enemy_hp = 0.0f32;
    for o in soldiers {
        if o.team == me.team {
            if o.alive {
                sum += o.hp.max(0.0);
                alive += 1;
            }
        } else if o.alive {
            enemies_alive += 1;
            enemy_hp += o.hp.max(0.0);
        }
    }
    row[b + 1] = match p.team_health_mode {
        TeamHealthMode::All => sum / (p.max_hp * p.n_team as f32),
        TeamHealthMode::AliveOnly => {
            if alive > 0 {
                sum / (p.max_hp * alive as f32)
            } else {
                0.0
            }
        }
    }
    .clamp(0.0, 1.0);
    row[b + 2] = (me.mag as f32 / p.mag_capacity as f32).min(1.0);
    row[b + 3] = me.heard[0];
    row[b + 4] = me.heard[1];
    row[b + 5] = me.heard[2];
    b += 6;
    // Optional inputs (SPEC 9.7), in a fixed order.
    if p.extra_reloading {
        row[b] = if me.reloading() { 1.0 } else { 0.0 };
        b += 1;
    }
    if p.extra_reserve {
        row[b] = if p.reserve_rounds > 0 {
            (me.reserve as f32 / p.reserve_rounds as f32).min(1.0)
        } else {
            0.0
        };
        b += 1;
    }
    if p.extra_enemies_alive {
        row[b] = enemies_alive as f32 / p.n_team as f32;
        b += 1;
    }
    if p.extra_time_left {
        row[b] = (1.0 - tick as f32 / p.max_ticks as f32).clamp(0.0, 1.0);
        b += 1;
    }
    if p.extra_damage_taken {
        row[b] = me.damage_signal;
        b += 1;
    }
    // Closest visible enemies (shared by the bearing, enemy-motion and last-seen inputs).
    let want_en = if p.bearing {
        p.bearing_count
    } else if p.enemy_motion || p.last_seen {
        1
    } else {
        0
    };
    let mut en = [(0.0f32, 0.0f32, 0usize); MAX_BEARING];
    let en_found = if want_en > 0 {
        nearest_visible(p, map, soldiers, i, true, sh, ch, &mut en[..want_en])
    } else {
        0
    };
    // Hybrid thin rays: nearest enemy and friend along a few narrow rays around the centre.
    if !p.thin.is_empty() {
        let nt = p.thin.len();
        for (k, &(rc, rs)) in p.thin.iter().enumerate() {
            let dir = Vec2::new(ch * rc - sh * rs, sh * rc + ch * rs);
            let wall = map.raycast(me.pos, dir, range).map_or(range, |h| h.t);
            let (mut e, mut f) = (f32::INFINITY, f32::INFINITY);
            for (j, o) in soldiers.iter().enumerate() {
                if j == i || !o.alive {
                    continue;
                }
                if let Some(t) = ray_circle(me.pos, dir, o.pos, p.radius) {
                    if t < wall && t <= range {
                        let slot = if o.team == me.team { &mut f } else { &mut e };
                        if t < *slot {
                            *slot = t;
                        }
                    }
                }
            }
            row[b + k] = closeness(e.is_finite().then_some(e), range);
            row[b + nt + k] = closeness(f.is_finite().then_some(f), range);
        }
        b += 2 * nt;
    }
    // Bearing inputs: where the closest visible enemies / friends are, and how close.
    if p.bearing {
        let n = p.bearing_count;
        for want_enemy in [true, false] {
            let mut friends = [(0.0f32, 0.0f32, 0usize); MAX_BEARING];
            let (top, found) = if want_enemy {
                (&en, en_found)
            } else {
                let f = nearest_visible(p, map, soldiers, i, false, sh, ch, &mut friends[..n]);
                (&friends, f)
            };
            for k in 0..n {
                let (bear, near) = if k < found {
                    let (surface, angle, _) = top[k];
                    (
                        (0.5 + 0.5 * angle / p.fov_half).clamp(0.0, 1.0),
                        closeness(Some(surface), range),
                    )
                } else {
                    (0.5, 0.0)
                };
                row[b + 2 * k] = bear;
                row[b + 2 * k + 1] = near;
            }
            b += 2 * n;
        }
    }
    // Gunshot hearing: direction (full circle) and loudness of the loudest remembered shots.
    if p.sounds {
        let n = p.sound_slots;
        let mut slots = me.shots;
        slots[..n].sort_by(|a, c| {
            c.loud
                .partial_cmp(&a.loud)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for (k, sm) in slots[..n].iter().enumerate() {
            let (bear, loud) = if sm.loud > 0.0 {
                (
                    (0.5 + wrap_angle(sm.angle - me.heading) / std::f32::consts::TAU)
                        .clamp(0.0, 1.0),
                    sm.loud.min(1.0),
                )
            } else {
                (0.5, 0.0)
            };
            row[b + 2 * k] = bear;
            row[b + 2 * k + 1] = loud;
        }
        b += 2 * n;
    }
    if p.hit_direction {
        if me.hit_strength > 0.0 {
            row[b] = (0.5 + wrap_angle(me.hit_angle - me.heading) / std::f32::consts::TAU)
                .clamp(0.0, 1.0);
            row[b + 1] = me.hit_strength.min(1.0);
        } else {
            row[b] = 0.5;
            row[b + 1] = 0.0;
        }
        b += 2;
    }
    // ---- tactical inputs (all optional, see SensorExtra) ----
    let tau = std::f32::consts::TAU;
    let full_circle =
        |world_angle: f32| (0.5 + wrap_angle(world_angle - me.heading) / tau).clamp(0.0, 1.0);
    if p.role {
        // Static slot in the team's line, 0 (first) to 1 (last).
        row[b] = if p.n_team > 1 {
            (i % p.n_team) as f32 / (p.n_team - 1) as f32
        } else {
            0.5
        };
        b += 1;
    }
    if p.nav {
        let fallback = Vec2::new(if me.team == 0 { 1.0 } else { -1.0 }, 0.0);
        let (bear, dist) = match nav {
            Some(f) => {
                let (dir, d) = f.direction(me.pos, p.nav_lookahead, fallback);
                let remaining = if d == UNREACHABLE {
                    1.0
                } else {
                    (d as f32 / (2.0 * map.n as f32)).min(1.0)
                };
                (full_circle(crate::math::atan2(dir.y, dir.x)), remaining)
            }
            None => (0.5, 0.0),
        };
        row[b] = bear;
        row[b + 1] = dist;
        b += 2;
    }
    if p.enemy_motion {
        let (facing, sideways) = if en_found > 0 {
            let e = &soldiers[en[0].2];
            let to_me = (me.pos - e.pos).normalized();
            let line = (e.pos - me.pos).normalized();
            (
                0.5 * (1.0 + e.fwd.dot(to_me)),
                0.5 + 0.5 * (line.cross(e.vel) / p.sprint_speed).clamp(-1.0, 1.0),
            )
        } else {
            (0.5, 0.5)
        };
        row[b] = facing;
        row[b + 1] = sideways;
        b += 2;
    }
    if p.last_seen {
        let known = if en_found > 0 {
            Some((soldiers[en[0].2].pos, 0.0f32))
        } else if me.last_seen_tick != u32::MAX {
            Some((me.last_seen, tick.saturating_sub(me.last_seen_tick) as f32))
        } else {
            None
        };
        let (bear, near, recent) = match known {
            Some((pos, age)) => {
                let rel = pos - me.pos;
                (
                    full_circle(crate::math::atan2(rel.y, rel.x)),
                    closeness(Some(rel.length()), range),
                    (1.0 - age / p.last_seen_decay_ticks).clamp(0.0, 1.0),
                )
            }
            None => (0.5, 0.0, 0.0),
        };
        row[b] = bear;
        row[b + 1] = near;
        row[b + 2] = recent;
        b += 3;
    }
    if p.command_source {
        let strength = me.heard[0].max(me.heard[1]).max(me.heard[2]);
        let (bear, near) = if strength > 0.0 {
            let rel = me.command_src - me.pos;
            (
                full_circle(crate::math::atan2(rel.y, rel.x)),
                (1.0 - rel.length() / p.hearing_radius).clamp(0.0, 1.0) * strength,
            )
        } else {
            (0.5, 0.0)
        };
        row[b] = bear;
        row[b + 1] = near;
        b += 2;
    }
    if p.margin {
        let team = p.n_team as f32;
        row[b] = (0.5 + 0.5 * (alive as f32 - enemies_alive as f32) / team).clamp(0.0, 1.0);
        row[b + 1] = (0.5 + 0.5 * (sum - enemy_hp) / (p.max_hp * team)).clamp(0.0, 1.0);
        b += 2;
    }
    for (k, &(rc, rs)) in p.rear_rays.iter().enumerate() {
        let dir = Vec2::new(ch * rc - sh * rs, sh * rc + ch * rs);
        row[b + k] = closeness(map.raycast(me.pos, dir, range).map(|h| h.t), range);
    }
    b += p.rear_rays.len();
    if p.own_state {
        row[b] = (me.vel.length() / p.sprint_speed).clamp(0.0, 1.0);
        row[b + 1] = if p.recoil_max > 0.0 {
            (me.recoil_bloom / p.recoil_max).clamp(0.0, 1.0)
        } else {
            0.0
        };
        b += 2;
    }
    if p.stamina_input {
        row[b] = me.stamina.clamp(0.0, 1.0);
        b += 1;
    }
    row[b..b + p.memory].copy_from_slice(memory);
    (seen, (en_found > 0).then(|| soldiers[en[0].2].pos))
}

/// Most targets a bearing block can hold (`sensors.extra.bearing_count` is validated to 1..=4).
const MAX_BEARING: usize = 4;

/// The closest enemies (or friends) inside the field of view and range with a clear line of
/// sight, nearest first. Fills `out` with (surface distance, signed bearing in radians, positive
/// = clockwise/right, soldier index) and returns how many were found (at most `out.len()`).
#[allow(clippy::too_many_arguments)]
fn nearest_visible(
    p: &Params,
    map: &Map,
    soldiers: &[Soldier],
    i: usize,
    enemy: bool,
    sh: f32,
    ch: f32,
    out: &mut [(f32, f32, usize)],
) -> usize {
    let me = &soldiers[i];
    let cap = out.len();
    let mut len = 0;
    for (j, o) in soldiers.iter().enumerate() {
        if j == i || !o.alive || (o.team != me.team) != enemy {
            continue;
        }
        let rel = o.pos - me.pos;
        let dist = rel.length();
        let surface = (dist - p.radius).max(0.0);
        // Skip candidates that cannot make the list (cheap checks before the ray cast).
        if surface > p.sensor_range || (len == cap && surface >= out[cap - 1].0) {
            continue;
        }
        let lx = rel.x * ch + rel.y * sh;
        let ly = -rel.x * sh + rel.y * ch;
        let angle = crate::math::atan2(ly, lx);
        if angle.abs() > p.fov_half {
            continue;
        }
        if dist > 0.0 && map.raycast(me.pos, rel * (1.0 / dist), dist).is_some() {
            continue;
        }
        // Insert keeping the list sorted by distance.
        let mut pos = len.min(cap - 1);
        if len < cap {
            len += 1;
        }
        while pos > 0 && out[pos - 1].0 > surface {
            out[pos] = out[pos - 1];
            pos -= 1;
        }
        out[pos] = (surface, angle, j);
    }
    len
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    #[test]
    fn closeness_encoding() {
        assert_eq!(closeness(None, 40.0), 0.0);
        assert_eq!(closeness(Some(0.0), 40.0), 1.0);
        assert_eq!(closeness(Some(10.0), 40.0), 0.75);
        assert_eq!(closeness(Some(50.0), 40.0), 0.0);
    }

    #[test]
    fn param_angles() {
        let p = Params::new(&Config::default());
        assert_eq!(p.rays, 5);
    }
}
