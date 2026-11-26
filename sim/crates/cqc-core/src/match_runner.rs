//! Match simulation (SPEC 12): fixed timestep, ordered phases, end conditions, statistics.

use crate::action::Action;
use crate::config::Config;
use crate::controller::Controller;
use crate::geom::Vec2;
use crate::map::{spawn_positions_spec, Map};
use crate::params::Params;
use crate::physics;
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
    desired: Vec<Vec2>,
    pub result: Option<MatchResult>,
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
        Match {
            inputs: vec![0.0; n * p.n_inputs],
            raw_outputs: vec![0.0; n * p.n_outputs],
            actions: vec![Action::IDLE; n],
            overrides: vec![None; n],
            desired: vec![Vec2::ZERO; n],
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
        for s in self.soldiers.iter_mut() {
            s.fired = false;
            s.was_hit = false;
            s.sent_command = false;
            s.killer = None;
        }
        let brain_tick = self.is_brain_tick();
        if brain_tick {
            self.think();
        }
        self.apply_overrides(brain_tick);
        self.timers();
        self.turn();
        self.movement();
        for s in self.soldiers.iter_mut() {
            if s.alive {
                s.stats.ticks_alive += 1;
            }
        }
        self.tick += 1;
        self.end_check();
        self.result.is_some()
    }

    /// Run to completion.
    pub fn run(&mut self) -> MatchResult {
        while !self.step() {}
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
        for (s, a) in self.soldiers.iter_mut().zip(self.actions.iter()) {
            s.sprinting = s.alive && a.sprint && a.forward > 0.0;
        }
    }

    fn timers(&mut self) {
        let dt = self.p.dt;
        for s in self.soldiers.iter_mut() {
            if !s.alive {
                continue;
            }
            s.shot_cooldown = (s.shot_cooldown - dt).max(0.0);
            s.comm_cooldown = (s.comm_cooldown - dt).max(0.0);
            s.dry_fire_cooldown = (s.dry_fire_cooldown - dt).max(0.0);
        }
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
        physics::move_soldiers(&mut self.soldiers, &self.desired, self.map, &self.p);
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
        }
    }
}
