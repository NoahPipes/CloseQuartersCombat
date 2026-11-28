//! Replay recorder and writer (SPEC 15.3, DATA-01). Produces the uncompressed byte stream;
//! [`gzip`] wraps it for files. No file-system access here (ARC-02).

use super::format::*;
use super::recorder::Recorder;
use crate::config::Config;
use crate::event::Event;
use crate::match_runner::{Match, TeamStats};
use serde::Serialize;
use serde_json::{json, Value};
use std::io::Write;

#[derive(Debug, Clone, Serialize)]
pub struct TeamInfo {
    pub team: u8,
    pub name: String,
    pub controller: String,
    pub genome_id: Option<String>,
    pub generation: Option<u64>,
    pub fitness: Option<f64>,
}

impl TeamInfo {
    pub fn new(team: u8, controller: &str) -> Self {
        TeamInfo {
            team,
            name: if team == 0 {
                "Blue".into()
            } else {
                "Red".into()
            },
            controller: controller.into(),
            genome_id: None,
            generation: None,
            fitness: None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ReplayMeta {
    pub run: String,
    /// ISO-8601 UTC timestamp supplied by the caller (the core has no clock).
    pub created_utc: String,
    pub match_seed: u64,
    pub map_seed: u64,
    pub teams: [TeamInfo; 2],
    pub debug_channel: bool,
    /// Free-form extra header fields (e.g. replay kind, generation).
    pub extra: Value,
}

pub struct ReplayRecorder {
    meta: ReplayMeta,
    header_static: Value,
    body: Vec<u8>,
    frames: u32,
    unit_m: f32,
    moving_threshold: f32,
    /// Length of the Command event's heard-by bitmask: ceil(soldiers / 8), at least 4.
    heard_bytes: usize,
}

impl ReplayRecorder {
    pub fn new(cfg: &Config, m: &Match, meta: ReplayMeta) -> Self {
        let p = &m.p;
        let unit_mm = position_unit_mm(m.map.arena_size());
        let unit_m = unit_mm as f32 / 1000.0;
        let header_static = json!({
            "format": "cqc-replay",
            "format_version": FORMAT_VERSION,
            "sim_version": crate::SIM_VERSION,
            "created_utc": meta.created_utc,
            "run": meta.run,
            "match_seed": meta.match_seed,
            "map_seed": meta.map_seed,
            "tick_rate": p.tick_rate,
            "brain_interval": p.brain_interval,
            "max_ticks": p.max_ticks,
            "position_unit_m": unit_m as f64,
            "map": {
                "grid_size": m.map.n,
                "tile_size_m": m.map.tile_size,
                "rows": m.map.rows(),
                "spawn_depth": cfg.map.spawn_depth,
                "symmetry": cfg.map.symmetry,
            },
            "soldier_radius": p.radius,
            "soldier": {
                "walk_speed": p.walk_speed,
                "sprint_speed": p.sprint_speed,
                "turn_rate_dps": p.turn_rate.to_degrees(),
                "sprint_turn_rate_dps": p.sprint_turn_rate.to_degrees(),
            },
            "soldiers_per_team": p.n_team,
            "max_hp": p.max_hp,
            "weapon": {
                "mag_capacity": p.mag_capacity,
                "reserve_rounds": p.reserve_rounds,
                "muzzle_velocity_mps": p.bullet_speed,
                "max_range_m": p.bullet_range,
                "reload_time_s": p.reload_time,
                "reload_empty_time_s": p.reload_empty_time,
                "muzzle_offset_m": [p.muzzle_right, p.muzzle_forward],
            },
            "sensors": {
                "mode": cfg.sensors.mode,
                "rays_per_set": p.rays,
                "fov_deg": cfg.sensors.fov_deg,
                "max_range_m": p.sensor_range,
                "ray_angles_deg": p.ray_angles.iter().map(|a| a.to_degrees()).collect::<Vec<_>>(),
            },
            "comms": { "hearing_radius_m": p.hearing_radius, "decay_s": cfg.comms.decay_s },
            "teams": meta.teams,
            "debug_channel": {
                "enabled": meta.debug_channel,
                "inputs": p.n_inputs,
                "outputs": p.n_outputs,
                "input_names": p.input_names(),
                "output_names": p.output_names(),
            },
        });
        ReplayRecorder {
            meta,
            header_static,
            body: Vec::with_capacity(1 << 20),
            frames: 0,
            unit_m,
            moving_threshold: p.moving_threshold,
            heard_bytes: p.n_total.div_ceil(8).max(4),
        }
    }

    fn pos(&mut self, x: f32, y: f32) {
        self.body
            .extend_from_slice(&encode_pos(x, self.unit_m).to_le_bytes());
        self.body
            .extend_from_slice(&encode_pos(y, self.unit_m).to_le_bytes());
    }

    fn event(&mut self, e: &Event) {
        let code = e.code();
        self.body.push(code);
        let len = if code == codes::COMMAND {
            2 + self.heard_bytes
        } else {
            PAYLOAD_BYTES[code as usize] as usize
        };
        self.body.push(len as u8);
        let start = self.body.len();
        match *e {
            Event::ShotFired {
                shooter,
                bullet,
                origin,
                angle,
            } => {
                self.body.push(shooter);
                self.body.extend_from_slice(&bullet.to_le_bytes());
                self.pos(origin.x, origin.y);
                self.body
                    .extend_from_slice(&encode_angle(angle).to_le_bytes());
            }
            Event::BulletHitWall { bullet, pos, face } => {
                self.body.extend_from_slice(&bullet.to_le_bytes());
                self.pos(pos.x, pos.y);
                self.body.push(face);
            }
            Event::BulletHitSoldier {
                bullet,
                target,
                pos,
                damage,
                quality,
                critical,
            } => {
                self.body.extend_from_slice(&bullet.to_le_bytes());
                self.body.push(target);
                self.pos(pos.x, pos.y);
                self.body.push(damage.round().clamp(0.0, 255.0) as u8);
                self.body
                    .push((quality * 255.0).round().clamp(0.0, 255.0) as u8);
                self.body.push(critical as u8);
            }
            Event::BulletExpired { bullet } => self.body.extend_from_slice(&bullet.to_le_bytes()),
            Event::Kill {
                killer,
                victim,
                friendly,
            } => {
                self.body
                    .extend_from_slice(&[killer, victim, friendly as u8]);
            }
            Event::ReloadStart { soldier, duration } => {
                self.body.push(soldier);
                let ms = (duration * 1000.0).round().clamp(0.0, 65535.0) as u16;
                self.body.extend_from_slice(&ms.to_le_bytes());
            }
            Event::ReloadEnd { soldier, mag } => {
                self.body.extend_from_slice(&[soldier, mag.min(255) as u8])
            }
            Event::DryFire { soldier } => self.body.push(soldier),
            Event::Command {
                soldier,
                command,
                heard_by,
            } => {
                self.body.extend_from_slice(&[soldier, command]);
                for i in 0..self.heard_bytes {
                    // Little-endian bytes of the 256-bit set: bit k of byte i = soldier 8 i + k.
                    self.body.push((heard_by[i / 8] >> (8 * (i % 8))) as u8);
                }
            }
            Event::MatchEnd { winner, reason } => self.body.extend_from_slice(&[winner, reason]),
        }
        debug_assert_eq!(self.body.len() - start, len);
    }

    /// The static header (no result or statistics yet), for live streaming.
    pub fn header_json(&self) -> String {
        serde_json::to_string(&self.header_static).expect("header serializes")
    }

    /// Frame bytes recorded since the last call (live streaming); clears the buffer.
    pub fn take_frames(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.body)
    }

    /// Number of frames recorded so far.
    pub fn frame_count(&self) -> u32 {
        self.frames
    }

    /// Finish the replay: build the header (with result and statistics) and return the
    /// uncompressed file contents.
    pub fn finish(self, m: &Match) -> Vec<u8> {
        let mut header = self.header_static;
        let r = m.result.expect("finish() after the match ended");
        header["result"] = json!({
            "winner": r.winner,
            "reason": r.reason.name(),
            "end_tick": r.end_tick,
            "duration_s": r.end_tick as f32 * m.p.dt,
        });
        header["stats"] =
            json!({ "0": stats_json(&m.team_stats(0)), "1": stats_json(&m.team_stats(1)) });
        header["soldier_stats"] = Value::Array(
            m.soldiers
                .iter()
                .map(|s| {
                    let st = &s.stats;
                    json!({ "id": s.id, "shots": st.shots, "hits": st.hits, "damage_dealt": st.damage_dealt,
                        "damage_taken": st.damage_taken, "kills": st.kills, "friendly_kills": st.friendly_kills,
                        "commands_sent": st.commands_sent, "ticks_alive": st.ticks_alive })
                })
                .collect(),
        );
        if let Value::Object(extra) = &self.meta.extra {
            for (k, v) in extra {
                header[k] = v.clone();
            }
        }
        let header_bytes = serde_json::to_vec(&header).expect("header serializes");
        let mut out = Vec::with_capacity(self.body.len() + header_bytes.len() + 16);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&FORMAT_VERSION.to_le_bytes());
        out.extend_from_slice(&(header_bytes.len() as u32).to_le_bytes());
        out.extend_from_slice(&header_bytes);
        out.extend_from_slice(&self.frames.to_le_bytes());
        out.extend_from_slice(&self.body);
        out
    }
}

pub fn stats_json(t: &TeamStats) -> Value {
    json!({
        "kills": t.kills, "deaths": t.deaths, "damage_dealt": t.damage_dealt, "damage_taken": t.damage_taken,
        "friendly_damage": t.friendly_damage, "friendly_kills": t.friendly_kills, "shots": t.shots,
        "shots_no_target": t.shots_no_target, "hits": t.hits, "accuracy": t.accuracy, "survivors": t.survivors,
        "remaining_hp": t.remaining_hp, "commands": t.commands, "reloads": t.reloads,
        "avg_nearest_teammate_m": t.avg_nearest_teammate_m, "first_kill_s": t.first_kill_s, "duration_s": t.duration_s,
    })
}

impl Recorder for ReplayRecorder {
    const ENABLED: bool = true;

    fn frame(&mut self, m: &Match) {
        self.frames += 1;
        self.body.extend_from_slice(&m.tick.to_le_bytes());
        for s in &m.soldiers {
            self.pos(s.pos.x, s.pos.y);
            self.body
                .extend_from_slice(&encode_angle(s.heading).to_le_bytes());
            self.body.push(s.hp.max(0.0).ceil().min(255.0) as u8);
            self.body.push(s.mag.min(255) as u8);
            self.body.push(s.reserve.min(255) as u8);
            let mut f = 0u8;
            if s.alive {
                f |= flags::ALIVE;
            }
            if s.alive && s.vel.length() > self.moving_threshold {
                f |= flags::MOVING;
            }
            if s.alive && s.sprinting {
                f |= flags::SPRINTING;
            }
            if s.reloading() {
                f |= flags::RELOADING;
            }
            if s.fired {
                f |= flags::FIRED;
            }
            if s.was_hit {
                f |= flags::HIT;
            }
            if s.sent_command {
                f |= flags::SENT_COMMAND;
            }
            self.body.push(f);
            let progress = if s.reloading() && s.reload_total > 0.0 {
                ((1.0 - s.reload_timer / s.reload_total) * 255.0)
                    .round()
                    .clamp(0.0, 255.0) as u8
            } else {
                0
            };
            self.body.push(progress);
            self.body.push(0);
        }
        // The tick-0 frame is written before any step, so it carries no events or debug data.
        let first = self.frames == 1 && m.tick == 0;
        let n_events = if first { 0 } else { m.events.len() };
        self.body
            .extend_from_slice(&(n_events as u16).to_le_bytes());
        if !first {
            for e in &m.events {
                self.event(e);
            }
        }
        // Debug channel: sensor inputs and outputs of living soldiers on brain ticks.
        if self.meta.debug_channel && !first && m.last_step_was_brain {
            let (ni, no) = (m.p.n_inputs, m.p.n_outputs);
            let start = self.body.len();
            self.body.push(0);
            let mut written = 0u8;
            for i in 0..m.soldiers.len() {
                if !m.sensed_alive[i] {
                    continue;
                }
                self.body.push(i as u8);
                for v in &m.inputs[i * ni..(i + 1) * ni] {
                    self.body.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
                }
                for v in &m.raw_outputs[i * no..(i + 1) * no] {
                    self.body
                        .push((v.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8);
                }
                written += 1;
            }
            self.body[start] = written;
        } else {
            self.body.push(0);
        }
    }
}

/// Gzip-compress replay bytes (browsers decompress with DecompressionStream("gzip")).
pub fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut enc = flate2::write::GzEncoder::new(
        Vec::with_capacity(bytes.len() / 3),
        flate2::Compression::default(),
    );
    enc.write_all(bytes).expect("in-memory write");
    enc.finish().expect("in-memory gzip")
}

/// Decompress if the data is gzip, otherwise return it unchanged.
pub fn maybe_gunzip(bytes: &[u8]) -> Result<Vec<u8>, String> {
    if bytes.len() >= 2 && bytes[0] == 0x1f && bytes[1] == 0x8b {
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut flate2::read::GzDecoder::new(bytes), &mut out)
            .map_err(|e| format!("gzip: {e}"))?;
        Ok(out)
    } else {
        Ok(bytes.to_vec())
    }
}
