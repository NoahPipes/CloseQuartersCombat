//! Soldier state (SPEC 6.2).

use crate::action::Action;
use crate::geom::Vec2;

/// A remembered gunshot: world direction toward the source and current loudness.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ShotMem {
    pub angle: f32,
    pub loud: f32,
}

/// Per-soldier statistics (SOL-07).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SoldierStats {
    pub shots: u32,
    /// Shots fired while no enemy was visible in the soldier's last sensor reading.
    pub shots_no_target: u32,
    /// Bullets that hit an enemy.
    pub hits: u32,
    /// Bullets that hit a teammate.
    pub friendly_hits: u32,
    pub damage_dealt: f32,
    pub friendly_damage_dealt: f32,
    pub damage_taken: f32,
    pub kills: u32,
    pub friendly_kills: u32,
    pub ticks_alive: u32,
    pub commands_sent: [u32; 3],
    pub reloads: u32,
    pub dry_fires: u32,
    /// Movement ticks spent pressed against a wall.
    pub wall_ticks: u32,
}

#[derive(Debug, Clone)]
pub struct Soldier {
    pub id: u8,
    pub team: u8,
    pub pos: Vec2,
    /// Radians in [-π, π).
    pub heading: f32,
    /// Unit vector along `heading`, refreshed by the turn step (cached to avoid repeated sin/cos).
    pub fwd: Vec2,
    pub vel: Vec2,
    pub hp: f32,
    pub alive: bool,
    pub mag: u32,
    pub reserve: u32,
    /// Seconds remaining in the current reload (0 = not reloading).
    pub reload_timer: f32,
    /// Total duration of the current reload (for progress display).
    pub reload_total: f32,
    pub shot_cooldown: f32,
    /// Extra spread in radians.
    pub recoil_bloom: f32,
    pub sprinting: bool,
    /// Sprint stamina, 1 = full (only used with `soldier.stamina`).
    pub stamina: f32,
    /// Ran out of stamina and not yet recovered: sprinting is blocked.
    pub winded: bool,
    /// Was pushed out of a wall during the last movement step.
    pub wall_touch: bool,
    pub comm_cooldown: f32,
    pub heard: [f32; 3],
    /// Optional "damage taken" sensor signal (spikes to 1, decays).
    pub damage_signal: f32,
    /// Remembered gunshots (up to 4 slots; `gunshot_slots` of them are sensed).
    pub shots: [ShotMem; 4],
    /// World direction toward whoever fired the last bullet that hit this soldier, and its
    /// fading strength.
    pub hit_angle: f32,
    pub hit_strength: f32,
    /// Where an enemy was last seen (world position) and the tick of that sighting
    /// (`u32::MAX` = never).
    pub last_seen: Vec2,
    pub last_seen_tick: u32,
    /// World position of whoever sent the last voice command this soldier heard.
    pub command_src: Vec2,
    /// Time until the next footstep sound while sprinting.
    pub step_timer: f32,
    pub dry_fire_cooldown: f32,
    /// Action held between brain decisions.
    pub last_action: Action,
    /// Whether an enemy was visible at the last sense step.
    pub enemy_in_view: bool,
    // Per-tick flags (cleared at the start of each tick).
    pub fired: bool,
    pub was_hit: bool,
    pub sent_command: bool,
    /// Shooter of the bullet that first brought HP to <= 0 this tick.
    pub killer: Option<u8>,
    pub stats: SoldierStats,
}

impl Soldier {
    pub fn new(id: u8, team: u8, pos: Vec2, heading: f32, hp: f32, mag: u32, reserve: u32) -> Self {
        Soldier {
            id,
            team,
            pos,
            heading,
            fwd: Vec2::from_angle(heading),
            vel: Vec2::ZERO,
            hp,
            alive: true,
            mag,
            reserve,
            reload_timer: 0.0,
            reload_total: 0.0,
            shot_cooldown: 0.0,
            recoil_bloom: 0.0,
            sprinting: false,
            stamina: 1.0,
            winded: false,
            wall_touch: false,
            comm_cooldown: 0.0,
            heard: [0.0; 3],
            damage_signal: 0.0,
            shots: [ShotMem::default(); 4],
            hit_angle: 0.0,
            hit_strength: 0.0,
            last_seen: Vec2::ZERO,
            last_seen_tick: u32::MAX,
            command_src: Vec2::ZERO,
            step_timer: 0.0,
            dry_fire_cooldown: 0.0,
            last_action: Action::IDLE,
            enemy_in_view: false,
            fired: false,
            was_hit: false,
            sent_command: false,
            killer: None,
            stats: SoldierStats::default(),
        }
    }

    /// Remember a heard gunshot in one of `slots` memory slots: merge with a slot that points the
    /// same way (keeping the louder), otherwise replace the weakest slot if this one is louder.
    pub fn hear_shot(&mut self, angle: f32, loud: f32, merge: f32, slots: usize) {
        for s in self.shots[..slots].iter_mut() {
            if s.loud > 0.0 && crate::geom::wrap_angle(s.angle - angle).abs() < merge {
                if loud >= s.loud {
                    *s = ShotMem { angle, loud };
                }
                return;
            }
        }
        let mut w = 0;
        for k in 1..slots {
            if self.shots[k].loud < self.shots[w].loud {
                w = k;
            }
        }
        if loud > self.shots[w].loud {
            self.shots[w] = ShotMem { angle, loud };
        }
    }

    #[inline]
    pub fn reloading(&self) -> bool {
        self.reload_timer > 0.0
    }

    /// Unit heading vector (valid after the turn step of the current tick).
    #[inline]
    pub fn forward(&self) -> Vec2 {
        self.fwd
    }
}
