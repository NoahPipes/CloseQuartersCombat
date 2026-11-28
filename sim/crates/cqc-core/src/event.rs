//! Simulation events (SPEC Table 30). Collected only when a recorder is attached (SIM-04).

use crate::geom::Vec2;

/// Most soldiers in a match (both teams): soldier ids are one byte in replays and 255 is kept free.
pub const MAX_SOLDIERS: usize = 254;

/// Bit set of soldier ids (bit i = soldier i), enough for [`MAX_SOLDIERS`].
pub type HeardMask = [u64; 4];

#[inline]
pub fn mask_set(m: &mut HeardMask, i: usize) {
    m[i >> 6] |= 1u64 << (i & 63);
}

#[inline]
pub fn mask_has(m: &HeardMask, i: usize) -> bool {
    m[i >> 6] >> (i & 63) & 1 != 0
}

/// Ids in the set, ascending.
pub fn mask_ids(m: &HeardMask) -> Vec<u8> {
    (0..256usize)
        .filter(|&i| mask_has(m, i))
        .map(|i| i as u8)
        .collect()
}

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
        heard_by: HeardMask,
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
