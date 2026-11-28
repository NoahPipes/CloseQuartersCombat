//! Movement and collision (SPEC 6.3, 6.4; SOL-02, SOL-03, SOL-04).

use crate::action::Action;
use crate::geom::{wrap_angle, Vec2};
use crate::map::Map;
use crate::params::Params;
use crate::soldier::Soldier;

/// Desired velocity from an action in the soldier's local frame (SPEC 6.3).
pub fn desired_velocity(s: &Soldier, a: &Action, p: &Params) -> Vec2 {
    let sprint = a.sprint && a.forward > 0.0 && !(p.stamina && s.winded);
    let (vf, max_f) = if a.forward > 0.0 {
        let sp = if sprint { p.sprint_speed } else { p.walk_speed };
        (a.forward * sp, sp)
    } else {
        (a.forward * p.backpedal_speed, p.backpedal_speed)
    };
    let vs = a.strafe * p.strafe_speed;
    // Diagonal handling: never exceed the max speed of the dominant component.
    let limit = if vf.abs() >= vs.abs() {
        max_f
    } else {
        p.strafe_speed
    };
    let mut local = Vec2::new(vf, vs);
    let len = local.length();
    if len > limit && len > 0.0 {
        local = local * (limit / len);
    }
    let mut factor = 1.0;
    if p.wounded_slowdown && s.hp < p.wounded_threshold {
        factor = p.wounded_factor;
    }
    let fwd = s.forward();
    (fwd * local.x + fwd.perp_right() * local.y) * factor
}

/// Apply the turn action (SPEC 12.2 step 4).
pub fn apply_turn(s: &mut Soldier, a: &Action, p: &Params) {
    let rate = if s.sprinting {
        p.sprint_turn_rate
    } else {
        p.turn_rate
    };
    s.heading = wrap_angle(s.heading + a.turn.clamp(-1.0, 1.0) * rate * p.dt);
    s.fwd = Vec2::from_angle(s.heading);
}

/// Overlaps smaller than this (metres) are ignored, so float rounding after a push does not
/// trigger endless re-resolution.
pub const COLLISION_EPS: f32 = 1e-4;

/// Push a circle out of every overlapping wall tile. Returns true if it moved.
pub fn resolve_walls(pos: &mut Vec2, r: f32, map: &Map) -> bool {
    let t = map.tile_size;
    let inv = 1.0 / t;
    let mut moved = false;
    for _ in 0..4 {
        let mut any = false;
        let x0 = ((pos.x - r) * inv).floor() as i32;
        let x1 = ((pos.x + r) * inv).floor() as i32;
        let y0 = ((pos.y - r) * inv).floor() as i32;
        let y1 = ((pos.y + r) * inv).floor() as i32;
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                if !map.is_wall_i(tx, ty) {
                    continue;
                }
                let (bx0, by0) = (tx as f32 * t, ty as f32 * t);
                let (bx1, by1) = (bx0 + t, by0 + t);
                let cx = pos.x.clamp(bx0, bx1);
                let cy = pos.y.clamp(by0, by1);
                let d = Vec2::new(pos.x - cx, pos.y - cy);
                let d2 = d.length_sq();
                let rr = r - COLLISION_EPS;
                if d2 >= rr * rr {
                    continue;
                }
                if d2 > 1e-12 {
                    let dist = d2.sqrt();
                    *pos += d * ((r - dist) / dist);
                } else {
                    // Centre inside the tile: leave along the axis of least penetration.
                    let pen = [pos.x - bx0, bx1 - pos.x, pos.y - by0, by1 - pos.y];
                    let mut k = 0;
                    for i in 1..4 {
                        if pen[i] < pen[k] {
                            k = i;
                        }
                    }
                    match k {
                        0 => pos.x = bx0 - r,
                        1 => pos.x = bx1 + r,
                        2 => pos.y = by0 - r,
                        _ => pos.y = by1 + r,
                    }
                }
                any = true;
            }
        }
        if !any {
            break;
        }
        moved = true;
    }
    moved
}

/// Separate overlapping living soldiers by half the overlap each. Marks moved soldiers in
/// `moved` and returns true if any moved.
pub fn resolve_soldiers(soldiers: &mut [Soldier], r: f32, moved: &mut [bool]) -> bool {
    let n = soldiers.len();
    let min_d = 2.0 * r;
    let mut any = false;
    for i in 0..n {
        if !soldiers[i].alive {
            continue;
        }
        for j in i + 1..n {
            if !soldiers[j].alive {
                continue;
            }
            let d = soldiers[j].pos - soldiers[i].pos;
            if d.x.abs() >= min_d || d.y.abs() >= min_d {
                continue;
            }
            let d2 = d.length_sq();
            let md = min_d - COLLISION_EPS;
            if d2 >= md * md {
                continue;
            }
            let (dir, dist) = if d2 > 1e-12 {
                let dist = d2.sqrt();
                (d * (1.0 / dist), dist)
            } else {
                // Coincident centres: separate deterministically along +x by id order.
                (Vec2::new(1.0, 0.0), 0.0)
            };
            let push = dir * ((min_d - dist) * 0.5);
            soldiers[i].pos -= push;
            soldiers[j].pos += push;
            moved[i] = true;
            moved[j] = true;
            any = true;
        }
    }
    any
}

/// Clamp a centre so the circle stays inside the arena interior.
#[inline]
pub fn clamp_to_interior(pos: &mut Vec2, r: f32, map: &Map) {
    let t = map.tile_size;
    let w = map.arena_size();
    pos.x = pos.x.clamp(t + r, w - t - r);
    pos.y = pos.y.clamp(t + r, w - t - r);
}

/// Move all living soldiers by their desired velocities with sub-stepping and collision
/// resolution (SPEC 6.4). `desired[i]` is the desired velocity of soldier i.
/// `start` and `moved` are scratch buffers with one entry per soldier (no allocation per tick).
pub fn move_soldiers(
    soldiers: &mut [Soldier],
    desired: &[Vec2],
    map: &Map,
    p: &Params,
    start: &mut [Vec2],
    moved: &mut [bool],
) {
    let dt = p.dt;
    let mut max_d = 0.0f32;
    for s in soldiers.iter_mut() {
        s.wall_touch = false;
    }
    for (s, v) in soldiers.iter().zip(desired) {
        if s.alive {
            max_d = max_d.max(v.length() * dt);
        }
    }
    let steps = ((max_d / p.max_substep).ceil() as usize).max(1);
    let inv_steps = 1.0 / steps as f32;
    let n = soldiers.len();
    for i in 0..n {
        start[i] = soldiers[i].pos;
    }
    for _ in 0..steps {
        for (s, v) in soldiers.iter_mut().zip(desired) {
            if s.alive {
                s.pos += *v * (dt * inv_steps);
                if resolve_walls(&mut s.pos, p.radius, map) {
                    s.wall_touch = true;
                }
            }
        }
        // Soldier pushes, then walls again for the soldiers that were pushed: walls always win.
        for _ in 0..p.collision_iterations {
            moved[..n].fill(false);
            if !resolve_soldiers(soldiers, p.radius, &mut moved[..n]) {
                break;
            }
            for i in 0..n {
                if moved[i] {
                    resolve_walls(&mut soldiers[i].pos, p.radius, map);
                }
            }
        }
        for s in soldiers.iter_mut() {
            if s.alive {
                clamp_to_interior(&mut s.pos, p.radius, map);
            }
        }
    }
    for i in 0..n {
        let s = &mut soldiers[i];
        s.vel = if s.alive {
            (s.pos - start[i]) * (1.0 / dt)
        } else {
            Vec2::ZERO
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{Config, Symmetry};
    use crate::map::WALL;

    fn setup() -> (Params, Map) {
        let cfg = Config::default();
        (Params::new(&cfg), Map::empty(20, 1.0, Symmetry::Rotate180))
    }

    fn soldier(pos: Vec2, heading: f32) -> Soldier {
        Soldier::new(0, 0, pos, heading, 100.0, 15, 45)
    }

    fn act(forward: f32, strafe: f32, sprint: bool) -> Action {
        Action {
            forward,
            strafe,
            sprint,
            ..Action::IDLE
        }
    }

    #[test]
    fn speeds_follow_table() {
        let (p, _) = setup();
        let s = soldier(Vec2::new(5.0, 5.0), 0.0);
        let v = desired_velocity(&s, &act(1.0, 0.0, false), &p);
        assert!((v.x - 1.6).abs() < 1e-5 && v.y.abs() < 1e-6);
        let v = desired_velocity(&s, &act(-1.0, 0.0, false), &p);
        assert!((v.x + 1.0).abs() < 1e-5);
        let v = desired_velocity(&s, &act(0.0, 1.0, false), &p);
        assert!(
            (v.y - 1.3).abs() < 1e-5,
            "strafe right is +y when facing east"
        );
        let v = desired_velocity(&s, &act(1.0, 0.0, true), &p);
        assert!((v.x - 5.0).abs() < 1e-5);
        // Sprint only works forward.
        let v = desired_velocity(&s, &act(-1.0, 0.0, true), &p);
        assert!((v.x + 1.0).abs() < 1e-5);
    }

    #[test]
    fn diagonal_is_normalized() {
        let (p, _) = setup();
        let s = soldier(Vec2::new(5.0, 5.0), 0.0);
        let v = desired_velocity(&s, &act(1.0, 1.0, false), &p);
        assert!((v.length() - 1.6).abs() < 1e-5);
        let v = desired_velocity(&s, &act(0.2, 1.0, false), &p);
        assert!(v.length() <= 1.3 + 1e-5);
    }

    #[test]
    fn wounded_slowdown_optional() {
        let mut cfg = Config::default();
        cfg.soldier.wounded_slowdown = true;
        let p = Params::new(&cfg);
        let mut s = soldier(Vec2::new(5.0, 5.0), 0.0);
        s.hp = 20.0;
        let v = desired_velocity(&s, &act(1.0, 0.0, false), &p);
        assert!((v.x - 1.6 * 0.7).abs() < 1e-5);
    }

    #[test]
    fn turn_rates() {
        let (p, _) = setup();
        let mut s = soldier(Vec2::new(5.0, 5.0), 0.0);
        let a = Action {
            turn: 1.0,
            ..Action::IDLE
        };
        for _ in 0..15 {
            apply_turn(&mut s, &a, &p);
        }
        assert!(
            (s.heading.to_degrees() - 90.0).abs() < 1e-3,
            "{}",
            s.heading.to_degrees()
        );
        s.heading = 0.0;
        s.sprinting = true;
        for _ in 0..15 {
            apply_turn(&mut s, &a, &p);
        }
        assert!((s.heading.to_degrees() - 45.0).abs() < 1e-3);
    }

    #[test]
    fn slides_along_wall() {
        let (p, mut m) = setup();
        for y in 1..19 {
            m.set(10, y, WALL);
        }
        // Walk diagonally into the wall at x = 10: x stops at 10 - r, y keeps moving.
        let mut ss = vec![soldier(Vec2::new(9.5, 5.0), std::f32::consts::FRAC_PI_4)];
        for _ in 0..120 {
            let v = desired_velocity(&ss[0], &act(1.0, 0.0, false), &p);
            move_soldiers(&mut ss, &[v], &m, &p, &mut [Vec2::ZERO; 1], &mut [false; 1]);
        }
        assert!((ss[0].pos.x - 9.75).abs() < 1e-4, "{:?}", ss[0].pos);
        assert!(ss[0].pos.y > 6.0);
    }

    #[test]
    fn pushes_out_of_tile_when_inside() {
        let (_, mut m) = setup();
        m.set(5, 5, WALL);
        let mut pos = Vec2::new(5.9, 5.5);
        resolve_walls(&mut pos, 0.25, &m);
        assert!((pos.x - 6.25).abs() < 1e-5);
    }

    #[test]
    fn circles_separate() {
        let (p, m) = setup();
        let mut ss = vec![
            soldier(Vec2::new(5.0, 5.0), 0.0),
            soldier(Vec2::new(5.2, 5.0), 0.0),
        ];
        ss[1].id = 1;
        move_soldiers(
            &mut ss,
            &[Vec2::ZERO, Vec2::ZERO],
            &m,
            &p,
            &mut [Vec2::ZERO; 2],
            &mut [false; 2],
        );
        assert!(((ss[1].pos - ss[0].pos).length() - 0.5).abs() < 1e-4);
        // Dead soldiers do not collide.
        let mut ss = vec![
            soldier(Vec2::new(5.0, 5.0), 0.0),
            soldier(Vec2::new(5.2, 5.0), 0.0),
        ];
        ss[1].alive = false;
        move_soldiers(
            &mut ss,
            &[Vec2::ZERO, Vec2::ZERO],
            &m,
            &p,
            &mut [Vec2::ZERO; 2],
            &mut [false; 2],
        );
        assert_eq!(ss[1].pos, Vec2::new(5.2, 5.0));
    }
}
