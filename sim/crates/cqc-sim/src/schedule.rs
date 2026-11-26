//! Evaluation schedule (SPEC 13.2; GA-03, GA-04, GA-05).

use cqc_core::config::Config;
use cqc_core::rng::{derive_seed, Rng};

/// Who plays a side of a match.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Slot {
    Pop(usize),
    Hof(usize),
    Baseline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    /// Random paired rounds (main fitness signal).
    Round,
    /// Against a Hall of Fame member (also counts toward fitness).
    Hof,
    /// Curriculum: against the baseline bot, counting toward fitness (`ga.baseline_matches`).
    BaselineFit,
    /// Best genome vs the scripted baseline (measurement only).
    Benchmark,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatchJob {
    /// [Blue, Red].
    pub sides: [Slot; 2],
    pub map_seed: u64,
    pub match_seed: u64,
    pub purpose: Purpose,
}

fn match_seed(cfg: &Config, generation: u64, index: usize, salt: u64) -> u64 {
    derive_seed(&[cfg.run.seed, generation, index as u64, salt])
}

/// Two side-swapped matches on one map.
fn pair(
    out: &mut Vec<MatchJob>,
    cfg: &Config,
    generation: u64,
    a: Slot,
    b: Slot,
    map_seed: u64,
    purpose: Purpose,
    both: bool,
) {
    let i = out.len();
    out.push(MatchJob {
        sides: [a, b],
        map_seed,
        match_seed: match_seed(cfg, generation, i, 0xA11),
        purpose,
    });
    if both {
        out.push(MatchJob {
            sides: [b, a],
            map_seed,
            match_seed: match_seed(cfg, generation, i + 1, 0xA11),
            purpose,
        });
    }
}

/// Fitness-bearing matches for one generation: `ga.rounds` random paired rounds (side-swapped on a
/// shared map) plus `ga.hof_matches` Hall of Fame matches per genome.
pub fn build_schedule(
    cfg: &Config,
    n: usize,
    hof_len: usize,
    generation: u64,
    rng: &mut Rng,
) -> Vec<MatchJob> {
    let mut jobs = Vec::new();
    for _ in 0..cfg.ga.rounds {
        let mut order: Vec<usize> = (0..n).collect();
        rng.shuffle(&mut order);
        let mut k = 0;
        while k + 1 < n {
            let map = rng.next_u64();
            pair(
                &mut jobs,
                cfg,
                generation,
                Slot::Pop(order[k]),
                Slot::Pop(order[k + 1]),
                map,
                Purpose::Round,
                true,
            );
            k += 2;
        }
        if k < n {
            // Odd population: the last genome plays a Hall of Fame member (or the baseline bot).
            let opp = if hof_len > 0 {
                Slot::Hof(rng.below_usize(hof_len))
            } else {
                Slot::Baseline
            };
            let map = rng.next_u64();
            pair(
                &mut jobs,
                cfg,
                generation,
                Slot::Pop(order[k]),
                opp,
                map,
                Purpose::Round,
                true,
            );
        }
    }
    if hof_len > 0 && cfg.ga.hof_matches > 0 {
        for i in 0..n {
            let mut left = cfg.ga.hof_matches;
            while left > 0 {
                let h = Slot::Hof(rng.below_usize(hof_len));
                let map = rng.next_u64();
                pair(
                    &mut jobs,
                    cfg,
                    generation,
                    Slot::Pop(i),
                    h,
                    map,
                    Purpose::Hof,
                    left >= 2,
                );
                left = left.saturating_sub(2);
            }
        }
    }
    if cfg.ga.baseline_matches > 0 {
        for i in 0..n {
            let mut left = cfg.ga.baseline_matches;
            while left > 0 {
                let map = rng.next_u64();
                pair(
                    &mut jobs,
                    cfg,
                    generation,
                    Slot::Pop(i),
                    Slot::Baseline,
                    map,
                    Purpose::BaselineFit,
                    left >= 2,
                );
                left = left.saturating_sub(2);
            }
        }
    }
    jobs
}

/// Baseline benchmark for the best genome (`best` population slot), half on each side.
pub fn benchmark_jobs(cfg: &Config, best: usize, generation: u64, rng: &mut Rng) -> Vec<MatchJob> {
    let mut jobs = Vec::new();
    let mut left = cfg.ga.benchmark_matches;
    while left > 0 {
        let map = rng.next_u64();
        let i = jobs.len();
        let mut tmp = Vec::new();
        pair(
            &mut tmp,
            cfg,
            generation,
            Slot::Pop(best),
            Slot::Baseline,
            map,
            Purpose::Benchmark,
            left >= 2,
        );
        for (k, mut j) in tmp.into_iter().enumerate() {
            j.match_seed = match_seed(cfg, generation, i + k, 0xBE4C);
            jobs.push(j);
        }
        left = left.saturating_sub(2);
    }
    jobs
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn every_genome_gets_expected_matches_with_side_swaps() {
        let mut cfg = Config::default();
        cfg.ga.rounds = 5;
        cfg.ga.hof_matches = 2;
        let n = 20;
        let jobs = build_schedule(&cfg, n, 3, 7, &mut Rng::new(1));
        let mut count: HashMap<usize, (usize, usize, usize)> = HashMap::new();
        for j in &jobs {
            for (side, s) in j.sides.iter().enumerate() {
                if let Slot::Pop(i) = s {
                    let e = count.entry(*i).or_default();
                    if side == 0 {
                        e.0 += 1;
                    } else {
                        e.1 += 1;
                    }
                    if j.purpose == Purpose::Hof {
                        e.2 += 1;
                    }
                }
            }
        }
        for i in 0..n {
            let (blue, red, hof) = count[&i];
            assert_eq!(blue + red, 2 * 5 + 2, "genome {i}");
            assert_eq!(blue, red, "side balance for genome {i}");
            assert_eq!(hof, 2);
        }
        assert_eq!(jobs.len(), 5 * n + 2 * n);
        // Paired matches share a map and swap sides.
        for w in jobs.chunks(2) {
            assert_eq!(w[0].map_seed, w[1].map_seed);
            assert_eq!(w[0].sides[0], w[1].sides[1]);
            assert_eq!(w[0].sides[1], w[1].sides[0]);
            assert_ne!(w[0].match_seed, w[1].match_seed);
        }
    }

    #[test]
    fn odd_population_uses_hof_or_baseline() {
        let cfg = Config::default();
        let jobs = build_schedule(&cfg, 5, 0, 0, &mut Rng::new(2));
        assert!(jobs.iter().any(|j| j.sides.contains(&Slot::Baseline)));
        assert!(
            jobs.iter().all(|j| j.purpose == Purpose::Round),
            "no HoF matches while the HoF is empty"
        );
        let jobs = build_schedule(&cfg, 5, 2, 0, &mut Rng::new(2));
        assert!(jobs
            .iter()
            .any(|j| j.purpose == Purpose::Round && matches!(j.sides[1], Slot::Hof(_))));
    }

    #[test]
    fn baseline_curriculum_matches() {
        let mut cfg = Config::default();
        cfg.ga.baseline_matches = 2;
        let jobs = build_schedule(&cfg, 4, 0, 0, &mut Rng::new(3));
        assert_eq!(
            jobs.iter()
                .filter(|j| j.purpose == Purpose::BaselineFit)
                .count(),
            8
        );
    }

    #[test]
    fn schedule_is_reproducible() {
        let cfg = Config::default();
        let a = build_schedule(&cfg, 10, 2, 3, &mut Rng::from_parts(&[1, 3]));
        let b = build_schedule(&cfg, 10, 2, 3, &mut Rng::from_parts(&[1, 3]));
        assert_eq!(a, b);
        let bench = benchmark_jobs(&cfg, 4, 3, &mut Rng::new(1));
        assert_eq!(bench.len(), 20);
        assert_eq!(
            bench.iter().filter(|j| j.sides[0] == Slot::Pop(4)).count(),
            10
        );
    }
}
