//! Team controllers (SIM-06): neural brain, scripted baseline bot, dummy, random, external.
//! All produce actions through the shared [`Action`] interface (ACT-04).

use crate::action::Action;
use crate::params::Params;
use crate::rng::Rng;
use crate::soldier::Soldier;

pub enum Controller<'a> {
    /// Stands still and never acts (testing).
    Dummy,
    /// Uniform random raw outputs on every decision tick (testing).
    Random(Rng),
    /// Actions are supplied externally through `Match::overrides` (human play, tests).
    External,
    #[doc(hidden)]
    _Phantom(std::marker::PhantomData<&'a ()>),
}

impl<'a> Controller<'a> {
    pub fn name(&self) -> &'static str {
        match self {
            Controller::Dummy => "dummy",
            Controller::Random(_) => "random",
            Controller::External => "external",
            Controller::_Phantom(_) => "none",
        }
    }

    /// Decide actions for one team on a brain tick.
    /// `soldiers`, `inputs` (rows of `p.n_inputs`), `raw` (rows of `p.n_outputs`) and `actions`
    /// cover only this team's soldiers. Dead soldiers are skipped by the caller's use of the result.
    pub fn think(
        &mut self,
        p: &Params,
        soldiers: &[Soldier],
        _inputs: &[f32],
        raw: &mut [f32],
        actions: &mut [Action],
    ) {
        let no = p.n_outputs;
        match self {
            Controller::Dummy | Controller::External | Controller::_Phantom(_) => {
                for (i, a) in actions.iter_mut().enumerate() {
                    *a = Action::IDLE;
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
