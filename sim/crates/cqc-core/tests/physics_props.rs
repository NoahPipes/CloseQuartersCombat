//! SPEC 20.1 Physics: random actions for 10,000 ticks never leave a soldier inside a wall or
//! outside the arena; circles never overlap by more than a tolerance after resolution (SOL-04).

use cqc_core::config::Config;
use cqc_core::controller::Controller;
use cqc_core::geom::Vec2;
use cqc_core::map::gen::generate;
use cqc_core::map::Map;
use cqc_core::match_runner::Match;
use cqc_core::rng::Rng;
use proptest::prelude::*;

const OVERLAP_TOLERANCE: f32 = 0.05;

fn check_invariants(m: &Match, map: &Map, tick: u32) {
    let r = m.p.radius;
    let w = map.arena_size();
    let t = map.tile_size;
    for s in m.soldiers.iter().filter(|s| s.alive) {
        let p = s.pos;
        assert!(
            !map.is_wall_at(p),
            "tick {tick}: soldier {} centre in wall at {p:?}",
            s.id
        );
        assert!(
            p.x >= t + r - 1e-4
                && p.x <= w - t - r + 1e-4
                && p.y >= t + r - 1e-4
                && p.y <= w - t - r + 1e-4
        );
        // Circle must not overlap any wall tile (beyond float noise).
        let (tx, ty) = ((p.x / t).floor() as i32, (p.y / t).floor() as i32);
        for yy in ty - 1..=ty + 1 {
            for xx in tx - 1..=tx + 1 {
                if map.is_wall_i(xx, yy) {
                    let cx = p.x.clamp(xx as f32 * t, (xx + 1) as f32 * t);
                    let cy = p.y.clamp(yy as f32 * t, (yy + 1) as f32 * t);
                    let d = (p - Vec2::new(cx, cy)).length();
                    assert!(
                        d >= r - 1e-3,
                        "tick {tick}: soldier {} overlaps wall ({xx},{yy}) by {}",
                        s.id,
                        r - d
                    );
                }
            }
        }
    }
    let alive: Vec<_> = m.soldiers.iter().filter(|s| s.alive).collect();
    for i in 0..alive.len() {
        for j in i + 1..alive.len() {
            let d = (alive[i].pos - alive[j].pos).length();
            assert!(
                d >= 2.0 * r - OVERLAP_TOLERANCE,
                "tick {tick}: soldiers {} and {} overlap by {}",
                alive[i].id,
                alive[j].id,
                2.0 * r - d
            );
        }
    }
}

fn run_random(grid: usize, seed: u64, ticks: u32) {
    let mut cfg = Config::default();
    cfg.map.grid_size = grid;
    cfg.match_.max_duration_s = 100_000.0;
    let map = generate(&cfg, seed);
    let mut m = Match::new(
        &cfg,
        &map,
        seed ^ 0x55,
        [
            Controller::Random(Rng::new(seed)),
            Controller::Random(Rng::new(seed + 1)),
        ],
    );
    for tick in 0..ticks {
        m.step();
        check_invariants(&m, &map, tick);
    }
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 12, .. ProptestConfig::default() })]

    #[test]
    fn random_actions_small_arena(seed in any::<u64>()) {
        run_random(30, seed, 10_000);
    }

    #[test]
    fn random_actions_default_arena(seed in any::<u64>()) {
        run_random(100, seed, 10_000);
    }
}

#[test]
fn crowded_corridor_stays_valid() {
    // All 20 soldiers packed into a narrow map pushing into each other.
    let mut cfg = Config::default();
    cfg.match_.max_duration_s = 1000.0;
    cfg.map.spawn_depth = 1;
    let txt = "\
############
#B........R#
#B.######.R#
#B........R#
#B.######.R#
#B........R#
#B.######.R#
#B........R#
#B.######.R#
#B........R#
#B........R#
############
";
    let map = Map::from_text(txt, 1.0).unwrap();
    let mut m = Match::new(
        &cfg,
        &map,
        1,
        [
            Controller::Random(Rng::new(5)),
            Controller::Random(Rng::new(6)),
        ],
    );
    for tick in 0..5_000 {
        m.step();
        check_invariants(&m, &map, tick);
    }
}
