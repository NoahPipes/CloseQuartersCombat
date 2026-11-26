//! SPEC 20.1 Map: symmetry and validation hold for 10,000 random seeds; deterministic per seed.
//! Override the count with CQC_MAP_SEEDS=N.

use cqc_core::config::Config;
use cqc_core::map::gen::generate;
use cqc_core::map::validate::validate;

fn seeds() -> u64 {
    std::env::var("CQC_MAP_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(10_000)
}

fn check_many(cfg: &Config, count: u64) -> (u64, u64) {
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1) as u64;
    let results: Vec<(u64, u64)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                let cfg = cfg.clone();
                s.spawn(move || {
                    let (mut fallbacks, mut regens) = (0, 0);
                    let mut seed = t;
                    while seed < count {
                        let m = generate(&cfg, seed.wrapping_mul(0x9E37_79B9) ^ 0xABCDEF);
                        assert!(m.is_symmetric(), "seed {seed} asymmetric");
                        let errs = validate(&m, &cfg);
                        assert!(errs.is_empty(), "seed {seed}: {errs:?}");
                        fallbacks += m.info.fallback as u64;
                        regens += m.info.regenerations as u64;
                        seed += threads;
                    }
                    (fallbacks, regens)
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().unwrap()).collect()
    });
    results.iter().fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1))
}

#[test]
fn ten_thousand_seeds_default_config() {
    let cfg = Config::default();
    let n = seeds();
    let (fallbacks, regens) = check_many(&cfg, n);
    eprintln!("{n} maps: {fallbacks} fallbacks, {regens} regenerations");
    assert_eq!(
        fallbacks, 0,
        "generator should not need the fallback map with default settings"
    );
}

#[test]
fn many_seeds_small_arena() {
    let mut cfg = Config::default();
    cfg.map.grid_size = 30;
    let n = seeds() / 5;
    let (fallbacks, regens) = check_many(&cfg, n);
    eprintln!("{n} small maps: {fallbacks} fallbacks, {regens} regenerations");
    assert!(fallbacks * 100 <= n, "too many fallbacks: {fallbacks}");
}

#[test]
fn generation_is_deterministic() {
    let cfg = Config::default();
    for seed in [0u64, 1, 2, 12345, u64::MAX] {
        assert_eq!(generate(&cfg, seed), generate(&cfg, seed));
    }
}
