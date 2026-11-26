//! Soldier state (SPEC 6.2).

use crate::action::Action;
use crate::geom::Vec2;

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
    pub comm_cooldown: f32,
    pub heard: [f32; 3],
    /// Optional "damage taken" sensor signal (spikes to 1, decays).
    pub damage_signal: f32,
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
            comm_cooldown: 0.0,
            heard: [0.0; 3],
            damage_signal: 0.0,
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
