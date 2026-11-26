//! `cqc-sim bench` (SPEC 14; PERF-01, PERF-04): ticks/s, matches/s and per-phase timing.

use cqc_core::brain::Genome;
use cqc_core::config::Config;
use cqc_core::controller::ControllerSpec;
use cqc_core::map::gen::generate;
use cqc_core::match_runner::{Match, PhaseTimes};
use cqc_core::params::Params;
use cqc_core::replay::{ReplayMeta, ReplayRecorder, TeamInfo};
use cqc_core::rng::Rng;
use rayon::prelude::*;
use std::time::Instant;

/// Two random brains with damage disabled so every match runs to the time limit.
pub fn bench_config(base: &Config) -> Config {
    let mut c = base.clone();
    c.bullets.dmg_center = 0.0;
    c.bullets.dmg_edge = 0.0;
    c.bullets.crit_damage = 0.0;
    c.bullets.min_damage = 0.0;
    c
}

struct One {
    ticks: u64,
    times: PhaseTimes,
}

fn one(cfg: &Config, genomes: &[Genome; 2], seed: u64, record: bool, timing: bool) -> One {
    let map = generate(cfg, seed);
    let p = Params::new(cfg);
    let ctl = [
        ControllerSpec::Brain(&genomes[0]).build(cfg, &p, seed, 0),
        ControllerSpec::Brain(&genomes[1]).build(cfg, &p, seed, 1),
    ];
    let mut m = Match::with_params(p, &map, seed, ctl);
    if timing {
        m.timing = Some(PhaseTimes::default());
    }
    let r = if record {
        let meta = ReplayMeta {
            run: "bench".into(),
            created_utc: String::new(),
            match_seed: seed,
            map_seed: seed,
            teams: [TeamInfo::new(0, "brain"), TeamInfo::new(1, "brain")],
            debug_channel: cfg.replay.debug_channel,
            extra: serde_json::json!({}),
        };
        let mut rec = ReplayRecorder::new(cfg, &m, meta);
        let r = m.run_with(&mut rec);
        std::hint::black_box(rec.finish(&m));
        r
    } else {
        m.run()
    };
    One {
        ticks: r.end_tick as u64,
        times: m.timing.unwrap_or_default(),
    }
}

pub fn run_bench(base: &Config, threads: usize, matches: usize, record: bool) -> String {
    let cfg = bench_config(base);
    let genomes = [
        Genome::random(&cfg, "bench-a".into(), 0, &mut Rng::new(1)),
        Genome::random(&cfg, "bench-b".into(), 0, &mut Rng::new(2)),
    ];
    let mut out = String::new();
    let max_s = cfg.max_duration_s();
    out += &format!(
        "config: {}x{} arena, {} soldiers/team, {} s matches ({} ticks), sensors {:?}, memory {}\n",
        cfg.map.grid_size,
        cfg.map.grid_size,
        cfg.match_.soldiers_per_team,
        max_s,
        cfg.max_ticks(),
        cfg.sensors.mode,
        cfg.sensors.extra.memory
    );
    // Single thread with per-phase timing.
    let t0 = Instant::now();
    let mut total = PhaseTimes::default();
    let mut ticks = 0;
    for i in 0..matches {
        let r = one(&cfg, &genomes, 1000 + i as u64, false, true);
        ticks += r.ticks;
        let t = r.times;
        total.sense_ns += t.sense_ns;
        total.think_ns += t.think_ns;
        total.move_ns += t.move_ns;
        total.fire_ns += t.fire_ns;
        total.bullets_ns += t.bullets_ns;
        total.other_ns += t.other_ns;
    }
    let el = t0.elapsed().as_secs_f64();
    let single_tps = ticks as f64 / el;
    let single_mps = matches as f64 / el;
    let phase_sum = (total.sense_ns
        + total.think_ns
        + total.move_ns
        + total.fire_ns
        + total.bullets_ns
        + total.other_ns)
        .max(1) as f64;
    out += &format!("single thread: {matches} matches, {ticks} ticks in {el:.2} s => {single_tps:.0} ticks/s, {single_mps:.2} matches/s\n");
    let per = |ns: u64| {
        format!(
            "{:.2} us/tick ({:.0}%)",
            ns as f64 / ticks as f64 / 1000.0,
            100.0 * ns as f64 / phase_sum
        )
    };
    out += &format!(
        "  sense   {}\n  think   {}\n  move    {}\n  fire    {}\n  bullets {}\n  other   {}\n",
        per(total.sense_ns),
        per(total.think_ns),
        per(total.move_ns),
        per(total.fire_ns),
        per(total.bullets_ns),
        per(total.other_ns)
    );
    // Equivalent full-length 90 s matches on a 30 m arena = 5400 ticks.
    out += &format!("  = {:.1} full-length 90 s matches/s per core (5,400 ticks each; target >= 30, i.e. >= 160,000 ticks/s)\n", single_tps / 5400.0);
    // Untimed single-thread run (timing adds overhead).
    let t0 = Instant::now();
    let mut ticks_u = 0;
    for i in 0..matches {
        ticks_u += one(&cfg, &genomes, 1000 + i as u64, false, false).ticks;
    }
    let tps_u = ticks_u as f64 / t0.elapsed().as_secs_f64();
    out += &format!("single thread without phase timing: {tps_u:.0} ticks/s\n");
    if threads > 1 {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .expect("thread pool");
        let n = matches * threads;
        let t0 = Instant::now();
        let ticks: u64 = pool.install(|| {
            (0..n)
                .into_par_iter()
                .map(|i| one(&cfg, &genomes, 5000 + i as u64, false, false).ticks)
                .sum()
        });
        let el = t0.elapsed().as_secs_f64();
        let tps = ticks as f64 / el;
        out += &format!(
            "{threads} threads: {n} matches in {el:.2} s => {tps:.0} ticks/s, {:.2} matches/s, parallel efficiency {:.0}%\n",
            n as f64 / el,
            100.0 * tps / (tps_u * threads as f64)
        );
    }
    if record {
        let t0 = Instant::now();
        let mut ticks = 0;
        for i in 0..matches {
            ticks += one(&cfg, &genomes, 1000 + i as u64, true, false).ticks;
        }
        let tps = ticks as f64 / t0.elapsed().as_secs_f64();
        out += &format!(
            "recording replays: {tps:.0} ticks/s, {:.2}x slower than unrecorded (target <= 2x)\n",
            tps_u / tps
        );
    }
    out
}
