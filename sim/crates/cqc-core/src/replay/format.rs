//! Replay file format v1 constants and encoding helpers (SPEC 15.3). Mirrors `schemas/replay_v1.json`.

pub const MAGIC: &[u8; 4] = b"CQCR";
pub const FORMAT_VERSION: u16 = 1;
pub const SOLDIER_RECORD_BYTES: usize = 12;

pub mod flags {
    pub const ALIVE: u8 = 1 << 0;
    pub const MOVING: u8 = 1 << 1;
    pub const SPRINTING: u8 = 1 << 2;
    pub const RELOADING: u8 = 1 << 3;
    pub const FIRED: u8 = 1 << 4;
    pub const HIT: u8 = 1 << 5;
    pub const SENT_COMMAND: u8 = 1 << 6;
}

pub mod codes {
    pub const SHOT_FIRED: u8 = 1;
    pub const BULLET_HIT_WALL: u8 = 2;
    pub const BULLET_HIT_SOLDIER: u8 = 3;
    pub const BULLET_EXPIRED: u8 = 4;
    pub const KILL: u8 = 5;
    pub const RELOAD_START: u8 = 6;
    pub const RELOAD_END: u8 = 7;
    pub const DRY_FIRE: u8 = 8;
    pub const COMMAND: u8 = 9;
    pub const MATCH_END: u8 = 10;
}

/// Payload length per event code (index = code). The Command event (code 9) is variable length:
/// soldier u8, command u8, then a heard-by bitmask of `payload_len - 2` bytes (at least 4, so
/// matches of up to 32 soldiers are byte-identical to the original format); bit k of byte i is
/// soldier 8 i + k. The table holds the minimum.
pub const PAYLOAD_BYTES: [u8; 11] = [0, 9, 7, 10, 2, 3, 3, 2, 1, 6, 2];

pub const EVENT_NAMES: [&str; 11] = [
    "",
    "ShotFired",
    "BulletHitWall",
    "BulletHitSoldier",
    "BulletExpired",
    "Kill",
    "ReloadStart",
    "ReloadEnd",
    "DryFire",
    "Command",
    "MatchEnd",
];

/// Position unit in millimetres so the arena fits in a u16 (1 mm up to 65.5 m, 2 mm up to 131 m...).
pub fn position_unit_mm(arena_m: f32) -> u32 {
    ((arena_m as f64 * 1000.0 / 65535.0).ceil() as u32).max(1)
}

#[inline]
pub fn encode_pos(v: f32, unit_m: f32) -> u16 {
    (v / unit_m).round().clamp(0.0, 65535.0) as u16
}

/// Angle to u16 "angle units": angle * 65536 / 2π, wrapping.
#[inline]
pub fn encode_angle(a: f32) -> u16 {
    let u = (a as f64 / std::f64::consts::TAU * 65536.0).round() as i64;
    u.rem_euclid(65536) as u16
}

#[inline]
pub fn decode_angle(u: u16) -> f32 {
    let a = u as f64 / 65536.0 * std::f64::consts::TAU;
    (if a >= std::f64::consts::PI {
        a - std::f64::consts::TAU
    } else {
        a
    }) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn units_and_angles() {
        assert_eq!(position_unit_mm(30.0), 1);
        assert_eq!(position_unit_mm(65.0), 1);
        assert_eq!(position_unit_mm(100.0), 2);
        assert_eq!(encode_angle(0.0), 0);
        assert_eq!(encode_angle(std::f32::consts::FRAC_PI_2), 16384);
        assert_eq!(encode_angle(-std::f32::consts::FRAC_PI_2), 49152);
        assert!((decode_angle(49152) + std::f32::consts::FRAC_PI_2).abs() < 1e-6);
        assert_eq!(encode_pos(12.3456, 0.001), 12346);
        assert_eq!(encode_pos(99.0, 0.002), 49500);
    }

    #[test]
    fn constants_match_shared_schema() {
        let text = include_str!("../../../../../schemas/replay_v1.json");
        let v: serde_json::Value = serde_json::from_str(text).unwrap();
        assert_eq!(v["magic"], "CQCR");
        assert_eq!(v["format_version"], FORMAT_VERSION);
        assert_eq!(v["soldier_record_bytes"], SOLDIER_RECORD_BYTES);
        for (name, bit) in [
            ("alive", flags::ALIVE),
            ("moving", flags::MOVING),
            ("sprinting", flags::SPRINTING),
            ("reloading", flags::RELOADING),
            ("fired", flags::FIRED),
            ("hit", flags::HIT),
            ("sent_command", flags::SENT_COMMAND),
        ] {
            assert_eq!(1u8 << v["flag_bits"][name].as_u64().unwrap(), bit, "{name}");
        }
        for code in 1..=10usize {
            let name = EVENT_NAMES[code];
            assert_eq!(v["event_codes"][name], code, "{name}");
            assert_eq!(
                v["event_payload_bytes"][name], PAYLOAD_BYTES[code],
                "{name}"
            );
        }
    }
}
