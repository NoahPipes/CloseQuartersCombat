//! Match simulation (SPEC 12): fixed timestep, ordered phases, end conditions, statistics.

use crate::action::Action;
use crate::bullet::{hit_quality, roll_damage, Bullet};
use crate::config::Config;
use crate::controller::Controller;
use crate::event::Event;
use crate::geom::ray_circle;
use crate::geom::Vec2;
use crate::map::{spawn_positions_spec, Map};
use crate::params::Params;
use crate::physics;
use crate::replay::{NoRecorder, Recorder};
use crate::rng::Rng;
use crate::soldier::Soldier;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndReason {
    Elimination,
    TimeoutCount,
    TimeoutHp,
    Draw,
}

impl EndReason {
    pub fn code(self) -> u8 {
        match self {
            EndReason::Elimination => 0,
            EndReason::TimeoutCount => 1,
            EndReason::TimeoutHp => 2,
            EndReason::Draw => 3,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            EndReason::Elimination => "elimination",
            EndReason::TimeoutCount => "timeout_count",
            EndReason::TimeoutHp => "timeout_hp",
            EndReason::Draw => "draw",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatchResult {
    /// 0 Blue, 1 Red, None = draw.
    pub winner: Option<u8>,
    pub reason: EndReason,
    pub end_tick: u32,
}

pub struct Match<'a> {
    pub p: Params,
    /// Navigation fields toward the enemy side, per team (built when `sensors.extra.nav` is on).
    pub nav: Option<[crate::nav::NavField; 2]>,
    pub map: &'a Map,
    pub soldiers: Vec<Soldier>,
    /// Current tick (0 = initial state after spawning).
    pub tick: u32,
    pub rng: Rng,
    pub controllers: [Controller<'a>; 2],
    /// Actions currently held by each soldier.
    pub actions: Vec<Action>,
    /// External per-soldier action overrides (human play, tests). Applied every tick.
    pub overrides: Vec<Option<Action>>,
    pub inputs: Vec<f32>,
    pub raw_outputs: Vec<f32>,
    /// Recurrent memory per soldier (`p.memory` values each), fed back as inputs (SPEC 11.4).
    pub memory: Vec<f32>,
    desired: Vec<Vec2>,
    move_start: Vec<Vec2>,
    move_flags: Vec<bool>,
    /// Bullets in flight, in creation order (pre-allocated pool, BUL-06).
    pub bullets: Vec<Bullet>,
    next_bullet_id: u16,
    /// Events of the current tick (only filled when `emit_events` is set).
    pub events: Vec<Event>,
    pub emit_events: bool,
    pub team_extra: [TeamExtra; 2],
    /// Whether the most recent step ran the sense/think phases.
    pub last_step_was_brain: bool,
    /// Which soldiers were alive when the last brain tick sensed (debug channel rows).
    pub sensed_alive: Vec<bool>,
    pub result: Option<MatchResult>,
    /// Per-phase timing, collected when set to `Some` (requires the `timing` feature).
    pub timing: Option<PhaseTimes>,
}

/// Accumulated wall time per tick phase (only with the `timing` feature).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PhaseTimes {
    pub sense_ns: u64,
    pub think_ns: u64,
    pub move_ns: u64,
    pub fire_ns: u64,
    pub bullets_ns: u64,
    pub other_ns: u64,
}

/// Team statistics not derivable from per-soldier stats.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TeamExtra {
    pub first_kill_tick: Option<u32>,
    pub nearest_teammate_sum: f64,
    pub nearest_teammate_samples: u32,
}

/// Per-team match statistics (SPEC 12.5, SIM-05).
#[derive(Debug, Clone, Copy, Default, PartialEq, serde::Serialize)]
pub struct TeamStats {
    pub kills: u32,
    pub deaths: u32,
    pub damage_dealt: f32,
    pub damage_taken: f32,
    pub friendly_damage: f32,
    pub friendly_kills: u32,
    pub shots: u32,
    pub shots_no_target: u32,
    pub hits: u32,
    /// Seconds soldiers of the team spent pressed against walls (summed over soldiers).
    pub wall_contact_s: f32,
    pub accuracy: f32,
    pub survivors: u32,
    pub remaining_hp: f32,
    pub commands: [u32; 3],
    pub reloads: u32,
    pub avg_nearest_teammate_m: f32,
    pub first_kill_s: Option<f32>,
    pub duration_s: f32,
}

impl<'a> Match<'a> {
    pub fn new(
        cfg: &Config,
        map: &'a Map,
        match_seed: u64,
        controllers: [Controller<'a>; 2],
    ) -> Self {
        let p = Params::new(cfg);
        Self::with_params(p, map, match_seed, controllers)
    }

    pub fn with_params(
        p: Params,
        map: &'a Map,
        match_seed: u64,
        controllers: [Controller<'a>; 2],
    ) -> Self {
        let mut rng = Rng::new(match_seed);
        let (pos, head) = spawn_positions_spec(map, &p.spawn, &mut rng);
        let n = p.n_total;
        let mag = if p.chamber_plus_one {
            p.mag_capacity + 1
        } else {
            p.mag_capacity
        };
        let soldiers = (0..n)
            .map(|i| {
                let team = (i >= p.n_team) as u8;
                Soldier::new(
                    i as u8,
                    team,
                    pos[i],
                    head[i],
                    p.max_hp,
                    mag,
                    p.reserve_rounds,
                )
            })
            .collect();
        // Upper bound on bullets in flight: each soldier fires at most one bullet per shot interval
        // and a bullet lives at most range / speed seconds.
        let life = p.bullet_range / p.bullet_speed;
        let per_soldier = (life / p.shot_interval.max(p.dt)).ceil() as usize + 2;
        let nav = if p.nav {
            let depth = p.spawn.depth;
            Some([
                crate::nav::NavField::build(map, &crate::nav::enemy_side_goals(map, 0, depth)),
                crate::nav::NavField::build(map, &crate::nav::enemy_side_goals(map, 1, depth)),
            ])
        } else {
            None
        };
        Match {
            bullets: Vec::with_capacity(n * per_soldier),
            next_bullet_id: 0,
            events: Vec::with_capacity(256),
            emit_events: false,
            team_extra: [TeamExtra::default(); 2],
            last_step_was_brain: false,
            sensed_alive: vec![false; n],
            timing: None,
            nav,
            inputs: vec![0.0; n * p.n_inputs],
            raw_outputs: vec![0.0; n * p.n_outputs],
            memory: vec![0.0; n * p.memory],
            actions: vec![Action::IDLE; n],
            overrides: vec![None; n],
            desired: vec![Vec2::ZERO; n],
            move_start: vec![Vec2::ZERO; n],
            move_flags: vec![false; n],
            p,
            map,
            soldiers,
            tick: 0,
            rng,
            controllers,
            result: None,
        }
    }

    #[inline]
    pub fn is_brain_tick(&self) -> bool {
        self.tick % self.p.brain_interval == 0
    }

    pub fn alive_count(&self, team: u8) -> usize {
        self.soldiers
            .iter()
            .filter(|s| s.alive && s.team == team)
            .count()
    }

    pub fn team_hp(&self, team: u8) -> f32 {
        self.soldiers
            .iter()
            .filter(|s| s.alive && s.team == team)
            .map(|s| s.hp.max(0.0))
            .sum()
    }

    /// Advance one tick. Returns true when the match has ended.
    pub fn step(&mut self) -> bool {
        if self.result.is_some() {
            return true;
        }
        if self.emit_events {
            self.events.clear();
        }
        for s in self.soldiers.iter_mut() {
            s.fired = false;
            s.was_hit = false;
            s.sent_command = false;
            s.killer = None;
        }
        let brain_tick = self.is_brain_tick();
        self.last_step_was_brain = brain_tick;
        #[cfg(feature = "timing")]
        let mut clock = self.timing.map(|_| std::time::Instant::now());
        #[cfg(feature = "timing")]
        macro_rules! lap {
            ($field:ident) => {
                if let (Some(c), Some(t)) = (clock.as_mut(), self.timing.as_mut()) {
                    let now = std::time::Instant::now();
                    t.$field += (now - *c).as_nanos() as u64;
                    *c = now;
                }
            };
        }
        #[cfg(not(feature = "timing"))]
        macro_rules! lap {
            ($field:ident) => {};
        }
        if brain_tick {
            for (a, s) in self.sensed_alive.iter_mut().zip(&self.soldiers) {
                *a = s.alive;
            }
            self.sense();
            self.sample_spacing();
            lap!(sense_ns);
            self.think();
            lap!(think_ns);
        }
        self.apply_overrides(brain_tick);
        self.timers();
        lap!(other_ns);
        self.turn();
        self.movement();
        self.footsteps();
        lap!(move_ns);
        self.fire();
        lap!(fire_ns);
        self.advance_bullets();
        lap!(bullets_ns);
        for s in self.soldiers.iter_mut() {
            if s.alive {
                s.stats.ticks_alive += 1;
            }
        }
        self.tick += 1;
        self.deaths();
        self.end_check();
        lap!(other_ns);
        self.result.is_some()
    }

    /// Run to completion without recording.
    pub fn run(&mut self) -> MatchResult {
        self.run_with(&mut NoRecorder)
    }

    /// Run to completion, reporting every frame (tick 0 included) to `rec`.
    pub fn run_with<R: Recorder>(&mut self, rec: &mut R) -> MatchResult {
        self.emit_events = R::ENABLED;
        if R::ENABLED && self.tick == 0 {
            rec.frame(self);
        }
        loop {
            let done = self.step();
            if R::ENABLED {
                rec.frame(self);
            }
            if done {
                break;
            }
        }
        self.result.unwrap()
    }

    fn think(&mut self) {
        let (n_team, ni, no) = (self.p.n_team, self.p.n_inputs, self.p.n_outputs);
        for team in 0..2 {
            let r = team * n_team..(team + 1) * n_team;
            let ctl = &mut self.controllers[team];
            ctl.think(
                &self.p,
                &self.soldiers[r.clone()],
                &self.inputs[r.start * ni..r.end * ni],
                &mut self.raw_outputs[r.start * no..r.end * no],
                &mut self.actions[r.clone()],
            );
        }
        for (s, a) in self.soldiers.iter_mut().zip(self.actions.iter_mut()) {
            if !s.alive {
                *a = Action::IDLE;
            }
            s.last_action = *a;
        }
        let k = self.p.memory;
        if k > 0 {
            for i in 0..self.soldiers.len() {
                if self.soldiers[i].alive {
                    let src = &self.raw_outputs[i * no + 9..i * no + 9 + k];
                    self.memory[i * k..(i + 1) * k].copy_from_slice(src);
                }
            }
        }
    }

    fn apply_overrides(&mut self, brain_tick: bool) {
        for i in 0..self.soldiers.len() {
            if let Some(a) = self.overrides[i] {
                self.actions[i] = a;
                self.soldiers[i].last_action = a;
            } else if !brain_tick {
                // Discrete one-shot actions only trigger on decision ticks (SPEC 10.2).
                self.actions[i].reload = false;
                self.actions[i].command = 0;
            }
        }
        let p = &self.p;
        for (s, a) in self.soldiers.iter_mut().zip(self.actions.iter()) {
            s.sprinting = s.alive && a.sprint && a.forward > 0.0 && !(p.stamina && s.winded);
        }
    }

    fn timers(&mut self) {
        let dt = self.p.dt;
        for s in self.soldiers.iter_mut() {
            if !s.alive {
                continue;
            }
            if self.p.stamina {
                if s.sprinting {
                    s.stamina = (s.stamina - self.p.stamina_drain * dt).max(0.0);
                    if s.stamina <= 0.0 {
                        s.winded = true;
                    }
                } else {
                    s.stamina = (s.stamina + self.p.stamina_regen * dt).min(1.0);
                    if s.winded && s.stamina >= self.p.stamina_resume {
                        s.winded = false;
                    }
                }
            }
            s.shot_cooldown = (s.shot_cooldown - dt).max(0.0);
            s.comm_cooldown = (s.comm_cooldown - dt).max(0.0);
            s.dry_fire_cooldown = (s.dry_fire_cooldown - dt).max(0.0);
            s.recoil_bloom = (s.recoil_bloom - self.p.recoil_recovery * dt).max(0.0);
            let decay = self.p.heard_decay_per_s * dt;
            for h in s.heard.iter_mut() {
                *h = (*h - decay).max(0.0);
            }
            s.damage_signal = (s.damage_signal - self.p.damage_signal_decay * dt).max(0.0);
            for m in s.shots.iter_mut() {
                m.loud = (m.loud - self.p.sound_decay_per_s * dt).max(0.0);
            }
            s.hit_strength = (s.hit_strength - self.p.hit_decay_per_s * dt).max(0.0);
            // Reloads advance unless sprinting (sprinting pauses the timer, SPEC 7.5).
            if s.reload_timer > 0.0 && !s.sprinting {
                s.reload_timer -= dt;
                if s.reload_timer <= 1e-6 {
                    s.reload_timer = 0.0;
                    let target = gun_capacity(&self.p, s.mag);
                    let take = target.saturating_sub(s.mag).min(s.reserve);
                    s.mag += take;
                    s.reserve -= take;
                    if self.emit_events {
                        self.events.push(Event::ReloadEnd {
                            soldier: s.id,
                            mag: s.mag,
                        });
                    }
                }
            }
        }
    }

    /// Sense step: compute every living soldier's input vector (SPEC 12.2 step 1).
    fn sense(&mut self) {
        crate::sensors::sense_all(self);
    }

    fn sample_spacing(&mut self) {
        let n = self.soldiers.len();
        for i in 0..n {
            let a = &self.soldiers[i];
            if !a.alive {
                continue;
            }
            let mut best = f32::INFINITY;
            for j in 0..n {
                let b = &self.soldiers[j];
                if j != i && b.alive && b.team == a.team {
                    best = best.min((b.pos - a.pos).length());
                }
            }
            if best.is_finite() {
                let te = &mut self.team_extra[a.team as usize];
                te.nearest_teammate_sum += best as f64;
                te.nearest_teammate_samples += 1;
            }
        }
    }

    /// Fire step (SPEC 12.2 step 6): shots, reload starts, voice commands.
    fn fire(&mut self) {
        let n = self.soldiers.len();
        for i in 0..n {
            if !self.soldiers[i].alive {
                continue;
            }
            let a = self.actions[i];
            if a.shoot {
                self.try_shoot(i);
            }
            if a.reload {
                let p = &self.p;
                let s = &mut self.soldiers[i];
                if !s.reloading() && !s.sprinting && s.mag < gun_capacity(p, s.mag) && s.reserve > 0
                {
                    let d = if s.mag == 0 {
                        p.reload_empty_time
                    } else {
                        p.reload_time
                    };
                    if d > 0.0 {
                        s.reload_timer = d;
                        s.reload_total = d;
                    } else {
                        let take = gun_capacity(p, s.mag).saturating_sub(s.mag).min(s.reserve);
                        s.mag += take;
                        s.reserve -= take;
                    }
                    s.stats.reloads += 1;
                    if self.emit_events {
                        self.events.push(Event::ReloadStart {
                            soldier: s.id,
                            duration: d,
                        });
                        if d <= 0.0 {
                            self.events.push(Event::ReloadEnd {
                                soldier: s.id,
                                mag: s.mag,
                            });
                        }
                    }
                }
            }
            if a.command > 0 && self.soldiers[i].comm_cooldown <= 0.0 {
                self.broadcast(i, a.command);
            }
        }
    }

    fn try_shoot(&mut self, i: usize) {
        let p = &self.p;
        let s = &mut self.soldiers[i];
        if s.sprinting || s.reloading() {
            return;
        }
        if s.mag == 0 {
            if s.dry_fire_cooldown <= 0.0 {
                s.dry_fire_cooldown = p.dry_fire_interval;
                s.stats.dry_fires += 1;
                if self.emit_events {
                    self.events.push(Event::DryFire { soldier: s.id });
                }
            }
            return;
        }
        // Small tolerance so an interval that is a whole number of ticks is not lost to rounding.
        if s.shot_cooldown > 1e-5 {
            return;
        }
        let moving = s.vel.length() > p.moving_threshold;
        let sigma = if moving {
            p.spread_moving
        } else {
            p.spread_still
        } + s.recoil_bloom;
        let angle = s.heading + self.rng.normal_f32(0.0, sigma);
        s.mag -= 1;
        s.shot_cooldown = p.shot_interval;
        s.recoil_bloom = (s.recoil_bloom + p.recoil_per_shot).min(p.recoil_max);
        s.fired = true;
        s.stats.shots += 1;
        if !s.enemy_in_view {
            s.stats.shots_no_target += 1;
        }
        let fwd = s.forward();
        let muzzle = s.pos + fwd * p.muzzle_forward + fwd.perp_right() * p.muzzle_right;
        let dir = crate::geom::Vec2::from_angle(angle);
        let id = self.next_bullet_id;
        self.next_bullet_id = self.next_bullet_id.wrapping_add(1);
        let (shooter, team, center) = (s.id, s.team, s.pos);
        if self.emit_events {
            self.events.push(Event::ShotFired {
                shooter,
                bullet: id,
                origin: muzzle,
                angle,
            });
        }
        self.gunshot(i);
        // Muzzle inside a wall (pressed against it): the bullet impacts that wall immediately.
        let to_muzzle = muzzle - center;
        let reach = to_muzzle.length();
        if let Some(h) = self.map.raycast(center, to_muzzle * (1.0 / reach), reach) {
            if self.emit_events {
                let pos = center + to_muzzle * (h.t / reach);
                self.events.push(Event::BulletHitWall {
                    bullet: id,
                    pos,
                    face: h.face as u8,
                });
            }
            return;
        }
        self.bullets.push(Bullet {
            id,
            shooter,
            team,
            pos: muzzle,
            dir,
            travelled: 0.0,
        });
    }

    /// A gunshot is heard (when sound sensing is on) at full source loudness out to the hearing range.
    fn gunshot(&mut self, shooter: usize) {
        self.emit_sound(shooter, 1.0, self.p.sound_range);
    }

    /// Footsteps of sprinting soldiers: one sound every `sprint_step_interval_s` while sprinting and
    /// actually moving, heard like a gunshot but quieter and with a shorter range.
    fn footsteps(&mut self) {
        if !self.p.sounds || self.p.sprint_loudness <= 0.0 {
            return;
        }
        let dt = self.p.dt;
        for i in 0..self.soldiers.len() {
            let s = &mut self.soldiers[i];
            if !s.alive || !s.sprinting || s.vel.length() <= self.p.moving_threshold {
                s.step_timer = 0.0;
                continue;
            }
            s.step_timer -= dt;
            if s.step_timer <= 0.0 {
                s.step_timer += self.p.sprint_interval;
                self.emit_sound(i, self.p.sprint_loudness, self.p.sprint_range);
            }
        }
    }

    /// Every other living soldier within `range` hears a sound of source loudness `level`:
    /// loudness falls linearly with distance and is cut by each wall tile on the straight line;
    /// the heard direction gets a random error that grows with the number of wall tiles.
    fn emit_sound(&mut self, source: usize, level: f32, range: f32) {
        if !self.p.sounds {
            return;
        }
        let (spos, steam) = (self.soldiers[source].pos, self.soldiers[source].team);
        for j in 0..self.soldiers.len() {
            let l = &self.soldiers[j];
            if j == source || !l.alive || (!self.p.sound_hear_friendly && l.team == steam) {
                continue;
            }
            let d = (spos - l.pos).length();
            if d >= range {
                continue;
            }
            let walls = self.map.wall_tiles_between(spos, l.pos);
            let mut loud = level * (1.0 - d / range);
            for _ in 0..walls {
                loud *= self.p.sound_wall_factor;
            }
            if loud < self.p.sound_min_audible {
                continue;
            }
            let mut angle = crate::math::atan2(spos.y - l.pos.y, spos.x - l.pos.x);
            if walls > 0 && self.p.sound_wall_noise > 0.0 {
                let sigma = (self.p.sound_wall_noise * walls as f32).min(1.5);
                angle = crate::geom::wrap_angle(angle + self.rng.normal_f32(0.0, sigma));
            }
            self.soldiers[j].hear_shot(angle, loud, self.p.sound_merge, self.p.sound_slots);
        }
    }

    fn broadcast(&mut self, speaker: usize, command: u8) {
        let (pos, team, id) = {
            let s = &self.soldiers[speaker];
            (s.pos, s.team, s.id)
        };
        let r2 = self.p.hearing_radius * self.p.hearing_radius;
        let mut mask: crate::event::HeardMask = [0; 4];
        for j in 0..self.soldiers.len() {
            if j == speaker {
                continue;
            }
            let h = &self.soldiers[j];
            if !h.alive || h.team != team || (h.pos - pos).length_sq() > r2 {
                continue;
            }
            if self.p.hearing_require_los && !self.map.line_of_sight(pos, h.pos) {
                continue;
            }
            self.soldiers[j].heard[(command - 1) as usize] = 1.0;
            self.soldiers[j].command_src = pos;
            crate::event::mask_set(&mut mask, j);
        }
        let s = &mut self.soldiers[speaker];
        s.comm_cooldown = self.p.comm_cooldown;
        s.sent_command = true;
        s.stats.commands_sent[(command - 1) as usize] += 1;
        if self.emit_events {
            self.events.push(Event::Command {
                soldier: id,
                command,
                heard_by: mask,
            });
        }
    }

    /// Bullets step (SPEC 12.2 step 7, 8.1): swept segments, earliest hit wins.
    fn advance_bullets(&mut self) {
        let step = self.p.bullet_speed * self.p.dt;
        let r = self.p.radius;
        let mut k = 0;
        while k < self.bullets.len() {
            let b = self.bullets[k];
            let seg = step.min(self.p.bullet_range - b.travelled);
            let wall = self.map.raycast(b.pos, b.dir, seg);
            let mut best_t = wall.map_or(seg, |h| h.t);
            let mut target: Option<usize> = None;
            for (j, s) in self.soldiers.iter().enumerate() {
                if !s.alive || s.id == b.shooter || (!self.p.friendly_fire && s.team == b.team) {
                    continue;
                }
                if let Some(t) = ray_circle(b.pos, b.dir, s.pos, r) {
                    if t < best_t || (t == best_t && wall.is_some() && target.is_none() && t < seg)
                    {
                        best_t = t;
                        target = Some(j);
                    }
                }
            }
            let mut remove = true;
            if let Some(j) = target {
                let hit_pos = b.pos + b.dir * best_t;
                let q = hit_quality(b.pos, b.dir, self.soldiers[j].pos, r);
                let (dmg, crit) = roll_damage(q, &self.p, &mut self.rng);
                let shooter = b.shooter as usize;
                let tgt = &mut self.soldiers[j];
                let effective = dmg.min(tgt.hp.max(0.0));
                let friendly = tgt.team == b.team;
                tgt.hp -= dmg;
                tgt.was_hit = true;
                tgt.damage_signal = 1.0;
                tgt.hit_angle = crate::math::atan2(-b.dir.y, -b.dir.x);
                tgt.hit_strength = 1.0;
                tgt.stats.damage_taken += effective;
                if tgt.hp <= 0.0 && tgt.killer.is_none() && effective > 0.0 {
                    tgt.killer = Some(b.shooter);
                }
                let sh = &mut self.soldiers[shooter];
                if friendly {
                    sh.stats.friendly_hits += 1;
                    sh.stats.friendly_damage_dealt += effective;
                } else {
                    sh.stats.hits += 1;
                    sh.stats.damage_dealt += effective;
                }
                if self.emit_events {
                    self.events.push(Event::BulletHitSoldier {
                        bullet: b.id,
                        target: j as u8,
                        pos: hit_pos,
                        damage: dmg,
                        quality: q,
                        critical: crit,
                    });
                }
            } else if let Some(h) = wall {
                if self.emit_events {
                    self.events.push(Event::BulletHitWall {
                        bullet: b.id,
                        pos: b.pos + b.dir * h.t,
                        face: h.face as u8,
                    });
                }
            } else {
                let nb = &mut self.bullets[k];
                nb.pos += nb.dir * seg;
                nb.travelled += seg;
                if nb.travelled >= self.p.bullet_range - 1e-4 {
                    if self.emit_events {
                        self.events.push(Event::BulletExpired { bullet: b.id });
                    }
                } else {
                    remove = false;
                }
            }
            if remove {
                self.bullets.remove(k);
            } else {
                k += 1;
            }
        }
    }

    /// Deaths step (SPEC 12.2 step 8): resolve after all bullets moved, so simultaneous kills happen.
    fn deaths(&mut self) {
        for i in 0..self.soldiers.len() {
            let s = &mut self.soldiers[i];
            if !s.alive || s.hp > 0.0 {
                continue;
            }
            s.alive = false;
            s.hp = 0.0;
            s.vel = Vec2::ZERO;
            s.reload_timer = 0.0;
            let victim = s.id;
            let vteam = s.team;
            if let Some(k) = s.killer {
                let kteam = self.soldiers[k as usize].team;
                let friendly = kteam == vteam;
                let ks = &mut self.soldiers[k as usize].stats;
                if friendly {
                    ks.friendly_kills += 1;
                } else {
                    ks.kills += 1;
                    let te = &mut self.team_extra[kteam as usize];
                    if te.first_kill_tick.is_none() {
                        te.first_kill_tick = Some(self.tick);
                    }
                }
                if self.emit_events {
                    self.events.push(Event::Kill {
                        killer: k,
                        victim,
                        friendly,
                    });
                }
            }
        }
    }

    /// Per-team statistics (SPEC 12.5).
    pub fn team_stats(&self, team: u8) -> TeamStats {
        let mut t = TeamStats::default();
        for s in self.soldiers.iter() {
            if s.team == team {
                let st = &s.stats;
                t.kills += st.kills;
                t.damage_dealt += st.damage_dealt;
                t.damage_taken += st.damage_taken;
                t.friendly_damage += st.friendly_damage_dealt;
                t.friendly_kills += st.friendly_kills;
                t.shots += st.shots;
                t.shots_no_target += st.shots_no_target;
                t.hits += st.hits;
                t.wall_contact_s += st.wall_ticks as f32 * self.p.dt;
                t.reloads += st.reloads;
                for k in 0..3 {
                    t.commands[k] += st.commands_sent[k];
                }
                if s.alive {
                    t.survivors += 1;
                    t.remaining_hp += s.hp;
                } else {
                    t.deaths += 1;
                }
            }
        }
        t.accuracy = if t.shots > 0 {
            t.hits as f32 / t.shots as f32
        } else {
            0.0
        };
        let te = &self.team_extra[team as usize];
        t.avg_nearest_teammate_m = if te.nearest_teammate_samples > 0 {
            (te.nearest_teammate_sum / te.nearest_teammate_samples as f64) as f32
        } else {
            0.0
        };
        t.first_kill_s = te.first_kill_tick.map(|k| k as f32 * self.p.dt);
        t.duration_s = self.tick as f32 * self.p.dt;
        t
    }

    fn turn(&mut self) {
        for (s, a) in self.soldiers.iter_mut().zip(self.actions.iter()) {
            if s.alive {
                physics::apply_turn(s, a, &self.p);
            }
        }
    }

    fn movement(&mut self) {
        for i in 0..self.soldiers.len() {
            let s = &self.soldiers[i];
            self.desired[i] = if s.alive {
                physics::desired_velocity(s, &self.actions[i], &self.p)
            } else {
                Vec2::ZERO
            };
        }
        physics::move_soldiers(
            &mut self.soldiers,
            &self.desired,
            self.map,
            &self.p,
            &mut self.move_start,
            &mut self.move_flags,
        );
        for s in self.soldiers.iter_mut() {
            if s.alive && s.wall_touch {
                s.stats.wall_ticks += 1;
            }
        }
    }

    fn end_check(&mut self) {
        let a0 = self.alive_count(0);
        let a1 = self.alive_count(1);
        let res = if a0 == 0 || a1 == 0 {
            Some(match (a0, a1) {
                (0, 0) => (None, EndReason::Draw),
                (0, _) => (Some(1), EndReason::Elimination),
                _ => (Some(0), EndReason::Elimination),
            })
        } else if self.tick >= self.p.max_ticks {
            Some(if a0 != a1 {
                (Some(if a0 > a1 { 0 } else { 1 }), EndReason::TimeoutCount)
            } else {
                let (h0, h1) = (self.team_hp(0), self.team_hp(1));
                if (h0 - h1).abs() <= self.p.timeout_hp_margin {
                    (None, EndReason::Draw)
                } else {
                    (Some(if h0 > h1 { 0 } else { 1 }), EndReason::TimeoutHp)
                }
            })
        } else {
            None
        };
        if let Some((winner, reason)) = res {
            self.result = Some(MatchResult {
                winner,
                reason,
                end_tick: self.tick,
            });
            if self.emit_events {
                self.events.push(Event::MatchEnd {
                    winner: winner.unwrap_or(255),
                    reason: reason.code(),
                });
            }
        }
    }
}

/// Rounds the gun can hold after a reload: capacity, plus one in the chamber when enabled and
/// the magazine was not emptied (WPN-06).
#[inline]
pub fn gun_capacity(p: &Params, mag: u32) -> u32 {
    if p.chamber_plus_one && mag > 0 {
        p.mag_capacity + 1
    } else {
        p.mag_capacity
    }
}
