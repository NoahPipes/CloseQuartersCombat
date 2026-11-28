//! PERF-03: the tick loop must not allocate on the heap in steady state (counting allocator).

use cqc_core::brain::Genome;
use cqc_core::config::Config;
use cqc_core::controller::ControllerSpec;
use cqc_core::map::gen::generate;
use cqc_core::match_runner::Match;
use cqc_core::params::Params;
use cqc_core::rng::Rng;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

struct Counting;
static ALLOCS: AtomicUsize = AtomicUsize::new(0);
static ACTIVE: AtomicBool = AtomicBool::new(false);

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        if ACTIVE.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.alloc(l) }
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        unsafe { System.dealloc(p, l) }
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        if ACTIVE.load(Ordering::Relaxed) {
            ALLOCS.fetch_add(1, Ordering::Relaxed);
        }
        unsafe { System.realloc(p, l, n) }
    }
}

#[global_allocator]
static GLOBAL: Counting = Counting;

fn count_steady_state(specs: [ControllerSpec; 2], cfg: &Config, seed: u64) -> usize {
    let map = generate(cfg, seed);
    let p = Params::new(cfg);
    let ctl = [
        specs[0].build(cfg, &p, seed, 0),
        specs[1].build(cfg, &p, seed, 1),
    ];
    let mut m = Match::with_params(p, &map, seed, ctl);
    for _ in 0..600 {
        m.step();
    }
    ALLOCS.store(0, Ordering::SeqCst);
    ACTIVE.store(true, Ordering::SeqCst);
    for _ in 0..3000 {
        if m.step() {
            break;
        }
    }
    ACTIVE.store(false, Ordering::SeqCst);
    ALLOCS.load(Ordering::SeqCst)
}

#[test]
fn no_heap_allocation_per_tick() {
    let mut cfg = Config::default();
    cfg.map.grid_size = 40;
    let g0 = Genome::random(&cfg, "a".into(), 0, &mut Rng::new(1));
    let g1 = Genome::random(&cfg, "b".into(), 0, &mut Rng::new(2));
    assert_eq!(
        count_steady_state(
            [ControllerSpec::Brain(&g0), ControllerSpec::Brain(&g1)],
            &cfg,
            3
        ),
        0,
        "brain vs brain"
    );
    assert_eq!(
        count_steady_state(
            [ControllerSpec::Baseline, ControllerSpec::Brain(&g1)],
            &cfg,
            4
        ),
        0,
        "baseline vs brain"
    );
    assert_eq!(
        count_steady_state(
            [ControllerSpec::Baseline, ControllerSpec::Baseline],
            &cfg,
            5
        ),
        0,
        "baseline vs baseline (combat)"
    );
}

#[test]
fn no_heap_allocation_with_all_inputs_and_a_big_network() {
    use cqc_core::config::SensorMode;
    let mut cfg = Config::default();
    cfg.map.grid_size = 40;
    cfg.sensors.mode = SensorMode::Hybrid;
    let e = &mut cfg.sensors.extra;
    e.bearing = true;
    e.sounds = true;
    e.hit_direction = true;
    e.time_left = true;
    e.role = true;
    e.nav = true;
    e.enemy_motion = true;
    e.last_seen = true;
    e.command_source = true;
    e.margin = true;
    e.rear_walls = true;
    e.own_state = true;
    e.memory = 10;
    cfg.network.hidden = vec![32, 32];
    let g0 = Genome::random(&cfg, "a".into(), 0, &mut Rng::new(1));
    let g1 = Genome::random(&cfg, "b".into(), 0, &mut Rng::new(2));
    assert_eq!(
        count_steady_state(
            [ControllerSpec::Brain(&g0), ControllerSpec::Brain(&g1)],
            &cfg,
            3
        ),
        0
    );
}
