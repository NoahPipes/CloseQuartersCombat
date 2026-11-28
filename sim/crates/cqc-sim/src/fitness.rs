//! Fitness function (SPEC 13.3; GA-06). Every term is computed separately so it can be logged.

use cqc_core::config::FitnessConfig;
use cqc_core::match_runner::{MatchResult, TeamStats};
use serde::Serialize;

pub const TERM_NAMES: [&str; 11] = [
    "result",
    "kills",
    "damage_dealt",
    "damage_taken",
    "friendly_damage",
    "friendly_kills",
    "survivors",
    "win_speed",
    "no_target_shots",
    "draw",
    "wall_contact",
];

/// Weighted fitness contributions of one team in one match.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Terms(pub [f64; 11]);

impl Terms {
    pub fn total(&self) -> f64 {
        self.0.iter().sum()
    }
    pub fn add(&mut self, o: &Terms) {
        for i in 0..11 {
            self.0[i] += o.0[i];
        }
    }
    pub fn scale(&mut self, k: f64) {
        for v in self.0.iter_mut() {
            *v *= k;
        }
    }
    pub fn to_json(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        for (i, n) in TERM_NAMES.iter().enumerate() {
            m.insert(n.to_string(), serde_json::json!(self.0[i]));
        }
        serde_json::Value::Object(m)
    }
}

/// Score for `team` (SPEC Table 24). `max_ticks` is t_max for the win speed bonus.
pub fn score(
    f: &FitnessConfig,
    r: &MatchResult,
    team: u8,
    own: &TeamStats,
    max_ticks: u32,
) -> Terms {
    let mut t = [0.0; 11];
    let won = r.winner == Some(team);
    let drew = r.winner.is_none();
    t[0] = if won {
        f.win
    } else if drew {
        0.0
    } else {
        f.loss
    };
    t[9] = if drew { f.draw } else { 0.0 };
    t[1] = f.kill * own.kills as f64;
    t[2] = f.damage_dealt * own.damage_dealt as f64;
    t[3] = f.damage_taken * own.damage_taken as f64;
    t[4] = f.friendly_damage * own.friendly_damage as f64;
    t[5] = f.friendly_kill * own.friendly_kills as f64;
    if won {
        t[6] = f.survivor_on_win * own.survivors as f64;
        t[7] = f.win_speed_bonus * (1.0 - r.end_tick as f64 / max_ticks as f64).max(0.0);
    }
    t[8] = f.no_target_shot * own.shots_no_target as f64;
    t[10] = f.wall_contact * own.wall_contact_s as f64;
    Terms(t)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cqc_core::match_runner::EndReason;

    #[test]
    fn terms_follow_table_24() {
        let f = FitnessConfig::default();
        let r = MatchResult {
            winner: Some(0),
            reason: EndReason::Elimination,
            end_tick: 2700,
        };
        let st = TeamStats {
            kills: 10,
            damage_dealt: 900.0,
            damage_taken: 200.0,
            friendly_damage: 30.0,
            friendly_kills: 1,
            survivors: 6,
            ..Default::default()
        };
        let t = score(&f, &r, 0, &st, 5400);
        assert_eq!(t.0[0], 100.0);
        assert_eq!(t.0[1], 150.0);
        assert!((t.0[2] - 90.0).abs() < 1e-9);
        assert!((t.0[3] + 10.0).abs() < 1e-9);
        assert!((t.0[4] + 6.0).abs() < 1e-9);
        assert_eq!(t.0[5], -20.0);
        assert_eq!(t.0[6], 30.0);
        assert!((t.0[7] - 10.0).abs() < 1e-9);
        assert_eq!(t.0[10], 0.0, "wall contact is off by default");
        let f2 = FitnessConfig {
            wall_contact: -0.5,
            ..FitnessConfig::default()
        };
        let st2 = TeamStats {
            wall_contact_s: 8.0,
            ..Default::default()
        };
        let t2 = score(&f2, &r, 0, &st2, 5400);
        assert!((t2.0[10] + 4.0).abs() < 1e-9);
        let loser = score(&f, &r, 1, &TeamStats::default(), 5400);
        assert_eq!(loser.total(), 0.0);
        let draw = MatchResult { winner: None, ..r };
        assert_eq!(
            score(&f, &draw, 1, &TeamStats::default(), 5400).total(),
            30.0
        );
    }
}
