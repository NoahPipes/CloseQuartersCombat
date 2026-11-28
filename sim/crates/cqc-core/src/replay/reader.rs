//! Replay reader (round-trip tests, `replay-info`, `replay-to-json`). Unknown event types are
//! skipped using their payload length (forward compatibility).

use super::format::*;
use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SoldierRecord {
    pub x: f32,
    pub y: f32,
    pub heading: f32,
    pub hp: u8,
    pub mag: u8,
    pub reserve: u8,
    pub flags: u8,
    pub reload_progress: u8,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type")]
pub enum ReplayEvent {
    ShotFired {
        shooter: u8,
        bullet: u16,
        x: f32,
        y: f32,
        angle: f32,
    },
    BulletHitWall {
        bullet: u16,
        x: f32,
        y: f32,
        face: u8,
    },
    BulletHitSoldier {
        bullet: u16,
        target: u8,
        x: f32,
        y: f32,
        damage: u8,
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
        duration_ms: u16,
    },
    ReloadEnd {
        soldier: u8,
        mag: u8,
    },
    DryFire {
        soldier: u8,
    },
    Command {
        soldier: u8,
        command: u8,
        /// Ids of the teammates who heard the command.
        heard_by: Vec<u8>,
    },
    MatchEnd {
        winner: u8,
        reason: u8,
    },
    Unknown {
        code: u8,
        len: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DebugRecord {
    pub soldier: u8,
    pub inputs: Vec<u8>,
    pub outputs: Vec<i8>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Frame {
    pub tick: u32,
    pub soldiers: Vec<SoldierRecord>,
    pub events: Vec<ReplayEvent>,
    pub debug: Vec<DebugRecord>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Replay {
    pub format_version: u16,
    pub header: Value,
    pub frames: Vec<Frame>,
}

struct Cur<'a> {
    b: &'a [u8],
    i: usize,
}

impl<'a> Cur<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8], String> {
        if self.i + n > self.b.len() {
            return Err(format!("unexpected end of replay at byte {}", self.i));
        }
        let s = &self.b[self.i..self.i + n];
        self.i += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn u16(&mut self) -> Result<u16, String> {
        let s = self.take(2)?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    }
    fn u32(&mut self) -> Result<u32, String> {
        let s = self.take(4)?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    }
}

fn le16(p: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([p[i], p[i + 1]])
}

fn decode_event(code: u8, p: &[u8], unit: f32) -> ReplayEvent {
    let pos = |i: usize| (le16(p, i) as f32 * unit, le16(p, i + 2) as f32 * unit);
    let known = (code as usize) < PAYLOAD_BYTES.len()
        && code > 0
        && p.len() >= PAYLOAD_BYTES[code as usize] as usize;
    if !known {
        return ReplayEvent::Unknown {
            code,
            len: p.len() as u8,
        };
    }
    match code {
        codes::SHOT_FIRED => {
            let (x, y) = pos(3);
            ReplayEvent::ShotFired {
                shooter: p[0],
                bullet: le16(p, 1),
                x,
                y,
                angle: decode_angle(le16(p, 7)),
            }
        }
        codes::BULLET_HIT_WALL => {
            let (x, y) = pos(2);
            ReplayEvent::BulletHitWall {
                bullet: le16(p, 0),
                x,
                y,
                face: p[6],
            }
        }
        codes::BULLET_HIT_SOLDIER => {
            let (x, y) = pos(3);
            ReplayEvent::BulletHitSoldier {
                bullet: le16(p, 0),
                target: p[2],
                x,
                y,
                damage: p[7],
                quality: p[8] as f32 / 255.0,
                critical: p[9] != 0,
            }
        }
        codes::BULLET_EXPIRED => ReplayEvent::BulletExpired { bullet: le16(p, 0) },
        codes::KILL => ReplayEvent::Kill {
            killer: p[0],
            victim: p[1],
            friendly: p[2] != 0,
        },
        codes::RELOAD_START => ReplayEvent::ReloadStart {
            soldier: p[0],
            duration_ms: le16(p, 1),
        },
        codes::RELOAD_END => ReplayEvent::ReloadEnd {
            soldier: p[0],
            mag: p[1],
        },
        codes::DRY_FIRE => ReplayEvent::DryFire { soldier: p[0] },
        codes::COMMAND => ReplayEvent::Command {
            soldier: p[0],
            command: p[1],
            heard_by: (2..p.len())
                .flat_map(|i| {
                    (0..8)
                        .filter(move |k| p[i] >> k & 1 != 0)
                        .map(move |k| ((i - 2) * 8 + k) as u8)
                })
                .collect(),
        },
        codes::MATCH_END => ReplayEvent::MatchEnd {
            winner: p[0],
            reason: p[1],
        },
        _ => ReplayEvent::Unknown {
            code,
            len: p.len() as u8,
        },
    }
}

/// Parse an uncompressed or gzip-compressed replay.
pub fn parse(bytes: &[u8]) -> Result<Replay, String> {
    let raw = super::writer::maybe_gunzip(bytes)?;
    let mut c = Cur { b: &raw, i: 0 };
    if c.take(4)? != MAGIC {
        return Err("not a CQC replay (bad magic)".into());
    }
    let version = c.u16()?;
    if version != FORMAT_VERSION {
        return Err(format!(
            "unsupported replay format version {version} (this build reads {FORMAT_VERSION})"
        ));
    }
    let hlen = c.u32()? as usize;
    let header: Value =
        serde_json::from_slice(c.take(hlen)?).map_err(|e| format!("bad header JSON: {e}"))?;
    let n = header["soldiers_per_team"]
        .as_u64()
        .ok_or("header lacks soldiers_per_team")? as usize
        * 2;
    let unit = header["position_unit_m"].as_f64().unwrap_or(0.001) as f32;
    let dbg = &header["debug_channel"];
    let n_in = dbg["inputs"].as_u64().unwrap_or(0) as usize;
    let n_out = dbg["outputs"].as_u64().unwrap_or(0) as usize;
    let count = c.u32()? as usize;
    let mut frames = Vec::with_capacity(count);
    for _ in 0..count {
        let tick = c.u32()?;
        let mut soldiers = Vec::with_capacity(n);
        for _ in 0..n {
            let x = c.u16()? as f32 * unit;
            let y = c.u16()? as f32 * unit;
            let heading = decode_angle(c.u16()?);
            let rec = c.take(6)?;
            soldiers.push(SoldierRecord {
                x,
                y,
                heading,
                hp: rec[0],
                mag: rec[1],
                reserve: rec[2],
                flags: rec[3],
                reload_progress: rec[4],
            });
        }
        let ne = c.u16()? as usize;
        let mut events = Vec::with_capacity(ne);
        for _ in 0..ne {
            let code = c.u8()?;
            let len = c.u8()? as usize;
            let payload = c.take(len)?;
            events.push(decode_event(code, payload, unit));
        }
        let nd = c.u8()? as usize;
        let mut debug = Vec::with_capacity(nd);
        for _ in 0..nd {
            let soldier = c.u8()?;
            let inputs = c.take(n_in)?.to_vec();
            let outputs = c.take(n_out)?.iter().map(|&b| b as i8).collect();
            debug.push(DebugRecord {
                soldier,
                inputs,
                outputs,
            });
        }
        frames.push(Frame {
            tick,
            soldiers,
            events,
            debug,
        });
    }
    if c.i != raw.len() {
        return Err(format!(
            "{} trailing bytes after the last frame",
            raw.len() - c.i
        ));
    }
    Ok(Replay {
        format_version: version,
        header,
        frames,
    })
}
