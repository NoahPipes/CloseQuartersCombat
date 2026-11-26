//! Replay recording, writing and reading (SPEC 15.3; SIM-04, DATA-01).

pub mod format;
pub mod reader;
pub mod recorder;
pub mod writer;

pub use recorder::{HashRecorder, NoRecorder, Recorder};
pub use writer::{gzip, maybe_gunzip, ReplayMeta, ReplayRecorder, TeamInfo};

use crate::config::Config;
use crate::controller::ControllerSpec;
use crate::map::Map;
use crate::match_runner::{Match, MatchResult, TeamStats};
use crate::params::Params;

/// Outcome of a single match.
#[derive(Debug, Clone)]
pub struct MatchOutcome {
    pub result: MatchResult,
    pub stats: [TeamStats; 2],
    /// Uncompressed replay bytes when recorded.
    pub replay: Option<Vec<u8>>,
}

/// Play one match between two controllers, optionally recording a replay.
pub fn play_match(
    cfg: &Config,
    map: &Map,
    match_seed: u64,
    specs: [ControllerSpec; 2],
    record: Option<ReplayMeta>,
) -> MatchOutcome {
    let p = Params::new(cfg);
    let ctl = [
        specs[0].build(cfg, &p, match_seed, 0),
        specs[1].build(cfg, &p, match_seed, 1),
    ];
    let mut m = Match::with_params(p, map, match_seed, ctl);
    match record {
        None => {
            let result = m.run();
            MatchOutcome {
                result,
                stats: [m.team_stats(0), m.team_stats(1)],
                replay: None,
            }
        }
        Some(meta) => {
            let mut rec = ReplayRecorder::new(cfg, &m, meta);
            let result = m.run_with(&mut rec);
            let bytes = rec.finish(&m);
            MatchOutcome {
                result,
                stats: [m.team_stats(0), m.team_stats(1)],
                replay: Some(bytes),
            }
        }
    }
}
