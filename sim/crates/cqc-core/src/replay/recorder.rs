//! The Recorder trait: matches are generic over it so the no-op recorder compiles away (SIM-04).

use crate::event::Event;
use crate::match_runner::Match;

pub trait Recorder {
    /// When false, the match does not even collect events.
    const ENABLED: bool;
    /// Called once with the initial state (tick 0) and after every tick.
    fn frame(&mut self, m: &Match);
}

/// Records nothing. `ENABLED = false`, so no recording work happens.
pub struct NoRecorder;

impl Recorder for NoRecorder {
    const ENABLED: bool = false;
    #[inline(always)]
    fn frame(&mut self, _m: &Match) {}
}

/// Hashes every frame's full soldier state and events (determinism tests, SIM-03).
#[derive(Default)]
pub struct HashRecorder {
    pub frame_hashes: Vec<u64>,
}

struct Fnv(u64);
impl Fnv {
    fn new() -> Self {
        Fnv(0xcbf29ce484222325)
    }
    fn u32(&mut self, v: u32) {
        for b in v.to_le_bytes() {
            self.0 ^= b as u64;
            self.0 = self.0.wrapping_mul(0x100000001b3);
        }
    }
    fn f32(&mut self, v: f32) {
        self.u32(v.to_bits())
    }
}

impl Recorder for HashRecorder {
    const ENABLED: bool = true;
    fn frame(&mut self, m: &Match) {
        let mut h = Fnv::new();
        h.u32(m.tick);
        for s in &m.soldiers {
            h.f32(s.pos.x);
            h.f32(s.pos.y);
            h.f32(s.heading);
            h.f32(s.hp);
            h.u32(s.mag);
            h.u32(s.reserve);
            h.f32(s.reload_timer);
            h.f32(s.recoil_bloom);
            h.u32(
                s.alive as u32
                    | (s.fired as u32) << 1
                    | (s.was_hit as u32) << 2
                    | (s.sent_command as u32) << 3,
            );
            for v in s.heard {
                h.f32(v);
            }
        }
        for v in &m.inputs {
            h.f32(*v);
        }
        for e in &m.events {
            h.u32(e.code() as u32);
            match *e {
                Event::ShotFired { origin, angle, .. } => {
                    h.f32(origin.x);
                    h.f32(origin.y);
                    h.f32(angle);
                }
                Event::BulletHitWall { pos, .. } => {
                    h.f32(pos.x);
                    h.f32(pos.y);
                }
                Event::BulletHitSoldier {
                    pos,
                    damage,
                    target,
                    ..
                } => {
                    h.f32(pos.x);
                    h.f32(damage);
                    h.u32(target as u32);
                }
                _ => {}
            }
        }
        self.frame_hashes.push(h.0);
    }
}
