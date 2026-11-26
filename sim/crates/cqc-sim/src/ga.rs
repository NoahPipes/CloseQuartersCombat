//! Mutation-only genetic algorithm (SPEC 13.4, 13.5; GA-01, GA-02, GA-07, GA-09).

use cqc_core::brain::genome::genome_id;
use cqc_core::brain::Genome;
use cqc_core::config::{Config, MutationConfig};
use cqc_core::math::exp64;
use cqc_core::rng::Rng;

/// Indices of `fitness` sorted best first; ties broken by index (genome slot) for determinism.
pub fn rank(fitness: &[f64]) -> Vec<usize> {
    let mut idx: Vec<usize> = (0..fitness.len()).collect();
    idx.sort_by(|&a, &b| {
        fitness[b]
            .partial_cmp(&fitness[a])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    idx
}

pub fn elite_count(cfg: &Config) -> usize {
    ((cfg.ga.population as f64 * cfg.ga.elite_fraction).round() as usize).min(cfg.ga.population)
}

pub fn parent_pool(cfg: &Config) -> usize {
    ((cfg.ga.population as f64 * cfg.ga.parent_pool_fraction).round() as usize)
        .clamp(1, cfg.ga.population)
}

/// Tournament selection among the top `pool` ranked genomes: returns a rank position.
pub fn tournament(pool: usize, size: usize, rng: &mut Rng) -> usize {
    let mut best = usize::MAX;
    for _ in 0..size.max(1) {
        best = best.min(rng.below_usize(pool));
    }
    best
}

/// Mutate a copy of `parent`'s weights (SPEC 13.5). Returns (weights, sigma).
/// The child always differs from the parent (guaranteed change).
pub fn mutate(parent: &Genome, m: &MutationConfig, rng: &mut Rng) -> (Vec<f32>, f32) {
    let sigma = if m.self_adaptive {
        ((parent.sigma as f64) * exp64(m.tau * rng.normal())).clamp(m.sigma_min, m.sigma_max) as f32
    } else {
        m.sigma as f32
    };
    let layout = parent.architecture.param_layout();
    let clamp = m.weight_clamp as f32;
    let mut w = parent.weights.clone();
    let mut changed = 0usize;
    for i in 0..w.len() {
        if rng.chance(m.reset_rate) {
            let a = layout[i].0;
            w[i] = rng.range_f32(-a, a);
            changed += 1;
        } else if rng.chance(m.rate) {
            w[i] += sigma * rng.normal() as f32;
            changed += 1;
        }
    }
    let mut guard = 0;
    while (changed < m.min_changes || w == parent.weights) && guard < 1000 {
        let i = rng.below_usize(w.len());
        w[i] += sigma * rng.normal() as f32;
        w[i] = w[i].clamp(-clamp, clamp);
        changed += 1;
        guard += 1;
    }
    for v in w.iter_mut() {
        *v = v.clamp(-clamp, clamp);
    }
    if w == parent.weights {
        // Every candidate weight sat at the clamp boundary; nudge one inward.
        let i = rng.below_usize(w.len());
        w[i] = (w[i] * 0.5).clamp(-clamp, clamp) + if w[i] == 0.0 { sigma } else { 0.0 };
    }
    (w, sigma)
}

/// Build the next generation (SPEC 13.4): elites copied unchanged, the rest are mutated
/// children of tournament-selected parents from the top parent pool.
pub fn next_population(
    cfg: &Config,
    pop: &[Genome],
    fitness: &[f64],
    generation: u64,
    rng: &mut Rng,
) -> Vec<Genome> {
    let order = rank(fitness);
    let e = elite_count(cfg);
    let pool = parent_pool(cfg);
    let mut next = Vec::with_capacity(pop.len());
    for &i in order.iter().take(e) {
        let mut g = pop[i].clone();
        g.elite_age += 1;
        g.fitness = Some(fitness[i]);
        next.push(g);
    }
    let child_gen = generation + 1;
    while next.len() < pop.len() {
        let parent = &pop[order[tournament(pool, cfg.ga.tournament_size, rng)]];
        let (weights, sigma) = mutate(parent, &cfg.mutation, rng);
        next.push(Genome {
            id: genome_id(child_gen, next.len()),
            parent: Some(parent.id.clone()),
            birth_generation: child_gen,
            elite_age: 0,
            architecture: parent.architecture.clone(),
            sensor_config_hash: parent.sensor_config_hash.clone(),
            sigma,
            fitness: None,
            weights,
        });
    }
    next
}

/// Generation-0 population with Xavier-initialized weights from the run seed.
pub fn initial_population(cfg: &Config) -> Vec<Genome> {
    (0..cfg.ga.population)
        .map(|i| {
            let mut rng = Rng::from_parts(&[cfg.run.seed, 0, 0x1417, i as u64]);
            Genome::random(cfg, genome_id(0, i), 0, &mut rng)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> Config {
        let mut c = Config::default();
        c.ga.population = 20;
        c
    }

    #[test]
    fn ranking_is_stable() {
        assert_eq!(rank(&[1.0, 3.0, 3.0, 2.0]), vec![1, 2, 3, 0]);
    }

    #[test]
    fn elites_copied_unchanged_and_children_differ() {
        let c = cfg();
        let pop = initial_population(&c);
        let fitness: Vec<f64> = (0..20).map(|i| (i * 7 % 20) as f64).collect();
        let mut rng = Rng::new(1);
        let next = next_population(&c, &pop, &fitness, 0, &mut rng);
        assert_eq!(next.len(), 20);
        let order = rank(&fitness);
        let e = elite_count(&c);
        assert_eq!(e, 2);
        for k in 0..e {
            let src = &pop[order[k]];
            assert_eq!(next[k].weights, src.weights);
            assert_eq!(next[k].id, src.id);
            assert_eq!(next[k].elite_age, src.elite_age + 1);
        }
        for child in &next[e..] {
            let parent = pop
                .iter()
                .find(|g| Some(&g.id) == child.parent.as_ref())
                .unwrap();
            assert_ne!(
                child.weights, parent.weights,
                "child {} equals parent",
                child.id
            );
            assert_eq!(child.birth_generation, 1);
            assert!(child.id.starts_with("g1-"));
            // Parents come from the top half.
            let rank_pos = order.iter().position(|&i| pop[i].id == parent.id).unwrap();
            assert!(rank_pos < parent_pool(&c));
        }
    }

    #[test]
    fn guaranteed_change_even_with_zero_rates() {
        let mut c = cfg();
        c.mutation.rate = 0.0;
        c.mutation.reset_rate = 0.0;
        let g = &initial_population(&c)[0];
        let mut rng = Rng::new(5);
        for _ in 0..50 {
            let (w, _) = mutate(g, &c.mutation, &mut rng);
            let diffs = w.iter().zip(&g.weights).filter(|(a, b)| a != b).count();
            assert!(diffs >= 1);
        }
    }

    #[test]
    fn self_adaptive_sigma_bounded_and_weights_clamped() {
        let c = cfg();
        let mut g = initial_population(&c)[0].clone();
        let mut rng = Rng::new(9);
        for _ in 0..300 {
            let (w, s) = mutate(&g, &c.mutation, &mut rng);
            assert!((0.005..=0.5).contains(&s));
            assert!(w.iter().all(|v| v.abs() <= 8.0));
            g.weights = w;
            g.sigma = s;
        }
        let mut c2 = c.clone();
        c2.mutation.self_adaptive = false;
        let (_, s) = mutate(&g, &c2.mutation, &mut rng);
        assert_eq!(s, 0.1);
    }

    #[test]
    fn mutation_rate_statistics() {
        let c = cfg();
        let g = &initial_population(&c)[0];
        let mut rng = Rng::new(3);
        let mut changed = 0;
        let trials = 200;
        for _ in 0..trials {
            let (w, _) = mutate(g, &c.mutation, &mut rng);
            changed += w.iter().zip(&g.weights).filter(|(a, b)| a != b).count();
        }
        let frac = changed as f64 / (trials * g.weights.len()) as f64;
        assert!((frac - 0.102).abs() < 0.01, "changed fraction {frac}");
    }

    #[test]
    fn tournament_prefers_better_ranks() {
        let mut rng = Rng::new(2);
        let mut hist = [0u32; 10];
        for _ in 0..30000 {
            hist[tournament(10, 3, &mut rng)] += 1;
        }
        assert!(hist[0] > hist[4] && hist[4] > hist[9]);
    }
}
