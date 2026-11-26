//! Quick experiment: baseline bot vs stand-still dummies on generated maps.
//! cargo run --release --example baseline_vs_dummy -- [matches] [grid]
use cqc_core::config::Config;
use cqc_core::controller::ControllerSpec;
use cqc_core::map::gen::generate;
use cqc_core::match_runner::Match;
use cqc_core::params::Params;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let n: u64 = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(40);
    let mut cfg = Config::default();
    if let Some(g) = args.get(2).and_then(|s| s.parse().ok()) {
        cfg.map.grid_size = g;
    }
    let p = Params::new(&cfg);
    let (mut wins, mut ticks, mut kills) = (0, 0u64, 0);
    let t0 = std::time::Instant::now();
    for seed in 0..n {
        let map = generate(&cfg, seed + 1000);
        let side = seed % 2;
        let specs = if side == 0 {
            [ControllerSpec::Baseline, ControllerSpec::Dummy]
        } else {
            [ControllerSpec::Dummy, ControllerSpec::Baseline]
        };
        let ctl = [
            specs[0].build(&cfg, &p, seed, 0),
            specs[1].build(&cfg, &p, seed, 1),
        ];
        let mut m = Match::new(&cfg, &map, seed, ctl);
        let r = m.run();
        ticks += r.end_tick as u64;
        kills += m.team_stats(side as u8).kills;
        if r.winner == Some(side as u8) {
            wins += 1;
        }
        println!(
            "seed {seed} side {side} winner {:?} {:?} tick {} kills {} ff {} shots {} hits {}",
            r.winner,
            r.reason,
            r.end_tick,
            m.team_stats(side as u8).kills,
            m.team_stats(side as u8).friendly_kills,
            m.team_stats(side as u8).shots,
            m.team_stats(side as u8).hits
        );
    }
    let el = t0.elapsed().as_secs_f64();
    println!(
        "win rate {}/{} kills/match {:.1} avg ticks {} ticks/s {:.0}",
        wins,
        n,
        kills as f64 / n as f64,
        ticks / n,
        ticks as f64 / el
    );
}
