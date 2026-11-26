//! Team controllers (SIM-06): neural brain, scripted baseline bot, dummy, random, external.
//! All produce actions through the shared [`Action`] interface (ACT-04).

use crate::action::Action;
use crate::baseline_bot::BaselineBot;
use crate::brain::nn::{forward_batch, Arch, Scratch};
use crate::brain::Genome;
use crate::config::Config;
use crate::params::Params;
use crate::rng::{derive_seed, Rng};
use crate::soldier::Soldier;

/// A neural brain controlling a whole team (shared weights, batched inference).
pub struct BrainCtl<'a> {
    pub arch: Arch,
    pub weights: &'a [f32],
    scratch: Scratch,
    /// Input indices forced to zero (ablation experiments, SPEC 20.3).
    ablate: Option<(usize, usize)>,
    masked: Vec<f32>,
}

impl<'a> BrainCtl<'a> {
    pub fn new(genome: &'a Genome, batch: usize) -> Self {
        BrainCtl {
            scratch: Scratch::new(&genome.architecture, batch),
            arch: genome.architecture.clone(),
            weights: &genome.weights,
            ablate: None,
            masked: Vec::new(),
        }
    }

    /// Zero inputs `start..end` before every forward pass.
    pub fn with_ablation(mut self, start: usize, end: usize, batch: usize) -> Self {
        self.ablate = Some((start, end));
        self.masked = vec![0.0; batch * self.arch.inputs];
        self
    }
}

/// What should control a team; turned into a [`Controller`] for one match.
#[derive(Clone, Copy)]
pub enum ControllerSpec<'a> {
    Brain(&'a Genome),
    /// A brain with inputs `start..end` zeroed (ablation).
    BrainAblated(&'a Genome, usize, usize),
    Baseline,
    Dummy,
    Random,
    External,
}

impl<'a> ControllerSpec<'a> {
    pub fn name(&self) -> &'static str {
        match self {
            ControllerSpec::Brain(_) | ControllerSpec::BrainAblated(..) => "brain",
            ControllerSpec::Baseline => "baseline",
            ControllerSpec::Dummy => "dummy",
            ControllerSpec::Random => "random",
            ControllerSpec::External => "external",
        }
    }

    /// Build the controller for team `team` of a match with seed `match_seed`.
    pub fn build(&self, cfg: &Config, p: &Params, match_seed: u64, team: u8) -> Controller<'a> {
        let seed = derive_seed(&[match_seed, 0xC0_17A0_11E5, team as u64]);
        match *self {
            ControllerSpec::Brain(g) => Controller::Brain(BrainCtl::new(g, p.n_team)),
            ControllerSpec::BrainAblated(g, a, b) => {
                Controller::Brain(BrainCtl::new(g, p.n_team).with_ablation(a, b, p.n_team))
            }
            ControllerSpec::Baseline => {
                Controller::Baseline(BaselineBot::new(&cfg.baseline, p, seed))
            }
            ControllerSpec::Dummy => Controller::Dummy,
            ControllerSpec::Random => Controller::Random(Rng::new(seed)),
            ControllerSpec::External => Controller::External,
        }
    }
}

pub enum Controller<'a> {
    /// Neural network brain (shared by all soldiers of the team).
    Brain(BrainCtl<'a>),
    /// Scripted baseline bot (SPEC 13.7).
    Baseline(BaselineBot),
    /// Stands still and never acts (testing).
    Dummy,
    /// Uniform random raw outputs on every decision tick (testing).
    Random(Rng),
    /// Actions are supplied externally through `Match::overrides` (human play, tests).
    External,
}

impl<'a> Controller<'a> {
    pub fn name(&self) -> &'static str {
        match self {
            Controller::Dummy => "dummy",
            Controller::Random(_) => "random",
            Controller::External => "external",
            Controller::Brain(_) => "brain",
            Controller::Baseline(_) => "baseline",
        }
    }

    /// Decide actions for one team on a brain tick.
    /// `soldiers`, `inputs` (rows of `p.n_inputs`), `raw` (rows of `p.n_outputs`) and `actions`
    /// cover only this team's soldiers. Dead soldiers are skipped by the caller's use of the result.
    pub fn think(
        &mut self,
        p: &Params,
        soldiers: &[Soldier],
        inputs: &[f32],
        raw: &mut [f32],
        actions: &mut [Action],
    ) {
        let no = p.n_outputs;
        match self {
            Controller::Brain(b) => {
                let x = if let Some((a, e)) = b.ablate {
                    let ni = b.arch.inputs;
                    b.masked[..inputs.len()].copy_from_slice(inputs);
                    for row in 0..soldiers.len() {
                        b.masked[row * ni + a..row * ni + e].fill(0.0);
                    }
                    &b.masked[..inputs.len()]
                } else {
                    inputs
                };
                forward_batch(&b.arch, b.weights, x, soldiers.len(), raw, &mut b.scratch);
                for (i, s) in soldiers.iter().enumerate() {
                    actions[i] = if s.alive {
                        Action::from_outputs(&raw[i * no..(i + 1) * no], p)
                    } else {
                        Action::IDLE
                    };
                }
            }
            Controller::Baseline(bot) => {
                let ni = p.n_inputs;
                for (i, s) in soldiers.iter().enumerate() {
                    let a = if s.alive {
                        bot.decide(p, i, s, &inputs[i * ni..(i + 1) * ni])
                    } else {
                        Action::IDLE
                    };
                    actions[i] = a;
                    let row = &mut raw[i * no..(i + 1) * no];
                    row.fill(0.0);
                    a.to_outputs(&mut row[..9]);
                }
            }
            Controller::Dummy | Controller::External => {
                for (i, a) in actions.iter_mut().enumerate() {
                    *a = Action::IDLE;
                    raw[i * no..(i + 1) * no].fill(0.0);
                    Action::IDLE.to_outputs(&mut raw[i * no..i * no + 9]);
                }
            }
            Controller::Random(rng) => {
                for (i, s) in soldiers.iter().enumerate() {
                    let row = &mut raw[i * no..(i + 1) * no];
                    for v in row.iter_mut() {
                        *v = rng.range_f32(-1.0, 1.0);
                    }
                    actions[i] = if s.alive {
                        Action::from_outputs(row, p)
                    } else {
                        Action::IDLE
                    };
                }
            }
        }
    }
}
