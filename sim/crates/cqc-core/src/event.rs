//! Simulation events (SPEC Table 30). Collected only when a recorder is attached (SIM-04).

use crate::geom::Vec2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Event {
    ShotFired {
        shooter: u8,
        bullet: u16,
        origin: Vec2,
        angle: f32,
    },
    BulletHitWall {
        bullet: u16,
        pos: Vec2,
        face: u8,
    },
    BulletHitSoldier {
        bullet: u16,
        target: u8,
        pos: Vec2,
        damage: f32,
        quality: f32,
        critical: bool,
    },
    BulletExpired {
        bullet: u16,
    },
    Kill {
        killer: u8,
        victim: u8,
        friendly: bool,
    },
    ReloadStart {
        soldier: u8,
        duration: f32,
    },
    ReloadEnd {
        soldier: u8,
        mag: u32,
    },
    DryFire {
        soldier: u8,
    },
    Command {
        soldier: u8,
        command: u8,
        heard_by: u32,
    },
    /// winner 255 = draw.
    MatchEnd {
        winner: u8,
        reason: u8,
    },
}

impl Event {
    /// Replay event type code (SPEC Table 30).
    pub fn code(&self) -> u8 {
        match self {
            Event::ShotFired { .. } => 1,
            Event::BulletHitWall { .. } => 2,
            Event::BulletHitSoldier { .. } => 3,
            Event::BulletExpired { .. } => 4,
            Event::Kill { .. } => 5,
            Event::ReloadStart { .. } => 6,
            Event::ReloadEnd { .. } => 7,
            Event::DryFire { .. } => 8,
            Event::Command { .. } => 9,
            Event::MatchEnd { .. } => 10,
        }
    }
}
