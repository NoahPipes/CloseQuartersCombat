//! Armies of up to 127 soldiers per team (254 total): spawn layout, physics invariants, movement of
//! soldiers beyond the first 64 slots, voice commands heard by soldiers beyond id 32, replay
//! round trip, determinism and brain transfer from smaller training fights.

use cqc_core::action::Action;
use cqc_core::brain::genome::genome_id;
use cqc_core::brain::Genome;
use cqc_core::config::Config;
use cqc_core::controller::{Controller, ControllerSpec};
use cqc_core::event::{mask_ids, Event};
use cqc_core::geom::Vec2;
use cqc_core::map::gen::generate;
use cqc_core::map::{spawn_positions, Map};
use cqc_core::match_runner::Match;
use cqc_core::params::Params;
use cqc_core::replay::reader::{parse, ReplayEvent};
use cqc_core::replay::{gzip, HashRecorder, Recorder, ReplayMeta, ReplayRecorder, TeamInfo};
use cqc_core::rng::Rng;

fn army_cfg(grid: usize, per_team: usize) -> Config {
    let mut c = Config::default();
    c.map.grid_size = grid;
    c.match_.soldiers_per_team = per_team;
    c
}

#[test]
fn config_accepts_up_to_127_per_team() {
    for n in [1, 10, 17, 50, 100, 127] {
        assert!(army_cfg(100, n).validate().is_ok(), "{n}");
    }
    let e = army_cfg(100, 128).validate().unwrap_err();
    assert!(e[0].contains("<= 127"), "{e:?}");
}

#[test]
fn spawns_never_overlap_for_any_army_size_and_the_default_layout_is_unchanged() {
    for grid in [30usize, 60, 100] {
        for n in [1usize, 10, 33, 64, 100, 127] {
            let c = army_cfg(grid, n);
            let map = generate(&c, 5);
            for seed in 0..5u64 {
                let (pos, head) = spawn_positions(&map, &c, &mut Rng::new(seed));
                assert_eq!(pos.len(), 2 * n);
                assert_eq!(head.len(), 2 * n);
                let min_d = 2.0 * c.soldier.radius_m as f32;
                for i in 0..pos.len() {
                    assert!(
                        !map.is_wall_at(pos[i]),
                        "grid {grid} n {n}: soldier {i} spawns in a wall"
                    );
                    for j in i + 1..pos.len() {
                        let d = (pos[i] - pos[j]).length();
                        assert!(
                            d >= min_d - 1e-3,
                            "grid {grid} n {n} seed {seed}: soldiers {i} and {j} overlap ({d})"
                        );
                    }
                }
            }
        }
    }
    // Ten soldiers keep the original single column at x = 2.5, so existing replays are unchanged.
    let c = army_cfg(100, 10);
    let map = generate(&c, 1);
    let (pos, _) = spawn_positions(&map, &c, &mut Rng::new(3));
    assert!(pos[..10].iter().all(|p| (p.x - 2.5).abs() < 1e-6));
}

/// Soldiers inside walls, outside the arena, or overlapping by more than a tolerance.
fn check_invariants(m: &Match, map: &Map, tick: u32) {
    let r = m.p.radius;
    let w = map.arena_size();
    let t = map.tile_size;
    let alive: Vec<_> = m.soldiers.iter().filter(|s| s.alive).collect();
    for s in &alive {
        let p = s.pos;
        assert!(
            !map.is_wall_at(p),
            "tick {tick}: soldier {} centre in a wall",
            s.id
        );
        assert!(
            p.x >= t + r - 1e-3
                && p.x <= w - t - r + 1e-3
                && p.y >= t + r - 1e-3
                && p.y <= w - t - r + 1e-3,
            "tick {tick}: soldier {} outside the arena",
            s.id
        );
        let (tx, ty) = ((p.x / t).floor() as i32, (p.y / t).floor() as i32);
        for yy in ty - 1..=ty + 1 {
            for xx in tx - 1..=tx + 1 {
                if map.is_wall_i(xx, yy) {
                    let cx = p.x.clamp(xx as f32 * t, (xx + 1) as f32 * t);
                    let cy = p.y.clamp(yy as f32 * t, (yy + 1) as f32 * t);
                    assert!(
                        (p - Vec2::new(cx, cy)).length() >= r - 2e-3,
                        "tick {tick}: soldier {} overlaps a wall",
                        s.id
                    );
                }
            }
        }
    }
    for i in 0..alive.len() {
        for j in i + 1..alive.len() {
            let d = (alive[i].pos - alive[j].pos).length();
            // Dense crowds are pushed apart iteratively, so allow a modest residual overlap.
            assert!(
                d >= 2.0 * r - 0.12,
                "tick {tick}: soldiers {} and {} overlap by {}",
                alive[i].id,
                alive[j].id,
                2.0 * r - d
            );
        }
    }
}

#[test]
fn two_hundred_soldiers_keep_the_physics_invariants_and_all_of_them_move() {
    let mut c = army_cfg(100, 100);
    c.match_.max_duration_s = 100_000.0;
    let map = generate(&c, 11);
    let mut m = Match::new(
        &c,
        &map,
        5,
        [
            Controller::Random(Rng::new(1)),
            Controller::Random(Rng::new(2)),
        ],
    );
    let spawn: Vec<Vec2> = m.soldiers.iter().map(|s| s.pos).collect();
    let mut moved = [false; 200];
    let mut had_velocity = [false; 200];
    for tick in 0..1200 {
        m.step();
        if tick % 10 == 0 {
            check_invariants(&m, &map, tick);
        }
        for (i, s) in m.soldiers.iter().enumerate() {
            moved[i] |= (s.pos - spawn[i]).length() > 0.3;
            had_velocity[i] |= s.vel.length() > 0.05;
        }
    }
    check_invariants(&m, &map, 1200);
    // Soldiers beyond slot 64 must be simulated like the rest (they were skipped before).
    let late_moved = (64..200).filter(|&i| moved[i]).count();
    let late_vel = (64..200).filter(|&i| had_velocity[i]).count();
    assert!(late_moved > 100, "{late_moved} of 136 late soldiers moved");
    assert!(
        late_vel > 100,
        "{late_vel} of 136 late soldiers had a velocity"
    );
}

#[test]
fn commands_are_heard_by_teammates_with_ids_beyond_32() {
    let mut c = army_cfg(100, 100);
    c.match_.max_duration_s = 100_000.0;
    let map = generate(&c, 2);
    // Red soldier 150 (ids 100..199) speaks; teammates within 10 m hear it, Blue never does.
    let mut m = Match::new(&c, &map, 1, [Controller::External, Controller::External]);
    m.emit_events = true;
    for o in m.overrides.iter_mut() {
        *o = Some(Action::IDLE);
    }
    m.overrides[150] = Some(Action {
        command: 3,
        ..Action::IDLE
    });
    m.step();
    let heard = m
        .events
        .iter()
        .find_map(|e| match e {
            Event::Command {
                soldier: 150,
                command: 3,
                heard_by,
            } => Some(mask_ids(heard_by)),
            _ => None,
        })
        .expect("command event");
    assert!(heard.len() >= 8, "{heard:?}");
    assert!(
        heard.iter().all(|&i| (100..200).contains(&i) && i != 150),
        "only Red teammates: {heard:?}"
    );
    assert!(heard.iter().any(|&i| i > 150) && heard.iter().any(|&i| i < 150));
    let p0 = m.soldiers[150].pos;
    for (i, s) in m.soldiers.iter().enumerate() {
        let expect = s.team == 1 && i != 150 && (s.pos - p0).length() <= 10.0;
        assert_eq!(heard.contains(&(i as u8)), expect, "soldier {i}");
        assert_eq!(s.heard[2] == 1.0, expect);
    }
}

#[test]
fn large_replay_round_trips_with_wide_heard_by_lists() {
    let mut c = army_cfg(40, 50);
    c.match_.max_duration_s = 6.0;
    c.replay.debug_channel = true;
    let map = generate(&c, 4);
    let g0 = Genome::random(&c, genome_id(0, 0), 0, &mut Rng::new(1));
    let g1 = Genome::random(&c, genome_id(0, 1), 0, &mut Rng::new(2));
    let p = Params::new(&c);
    let mut m = Match::new(
        &c,
        &map,
        7,
        [
            ControllerSpec::Brain(&g0).build(&c, &p, 7, 0),
            ControllerSpec::Brain(&g1).build(&c, &p, 7, 1),
        ],
    );
    let meta = ReplayMeta {
        run: "t".into(),
        created_utc: String::new(),
        match_seed: 7,
        map_seed: 4,
        teams: [TeamInfo::new(0, "brain"), TeamInfo::new(1, "brain")],
        debug_channel: true,
        extra: serde_json::json!({}),
    };
    let mut rec = ReplayRecorder::new(&c, &m, meta);
    m.emit_events = true;
    rec.frame(&m);
    let mut truth: Vec<Vec<u8>> = Vec::new();
    loop {
        let done = m.step();
        rec.frame(&m);
        for e in &m.events {
            if let Event::Command { heard_by, .. } = e {
                truth.push(mask_ids(heard_by));
            }
        }
        if done {
            break;
        }
    }
    let raw = rec.finish(&m);
    let r = parse(&gzip(&raw)).expect("parses");
    assert_eq!(r.header["soldiers_per_team"], 50);
    assert_eq!(r.frames[0].soldiers.len(), 100);
    let got: Vec<Vec<u8>> = r
        .frames
        .iter()
        .flat_map(|f| f.events.iter())
        .filter_map(|e| match e {
            ReplayEvent::Command { heard_by, .. } => Some(heard_by.clone()),
            _ => None,
        })
        .collect();
    assert!(got.len() > 20, "random brains send commands: {}", got.len());
    assert_eq!(got, truth, "decoded heard-by lists equal the simulation's");
    assert!(
        got.iter().any(|h| h.iter().any(|&i| i >= 32)),
        "some listener beyond id 32"
    );
    // Debug records exist for every living soldier on brain ticks, and ids are valid.
    let dbg = r
        .frames
        .iter()
        .find(|f| !f.debug.is_empty())
        .expect("debug records");
    assert!(dbg.debug.len() > 50 && dbg.debug.iter().all(|d| d.soldier < 100));
}

#[test]
fn large_matches_are_deterministic_and_brains_trained_small_transfer() {
    // A genome made for the default 10 v 10 configuration plays 100 v 100 unchanged.
    let small = Config::default();
    let g = Genome::random(&small, genome_id(0, 0), 0, &mut Rng::new(9));
    let mut c = army_cfg(100, 100);
    c.match_.max_duration_s = 12.0;
    let p = Params::new(&c);
    g.check_compatible(&p).expect("same sensors, same network");
    let map = generate(&c, 8);
    let run = || {
        let mut m = Match::new(
            &c,
            &map,
            3,
            [
                ControllerSpec::Brain(&g).build(&c, &p, 3, 0),
                ControllerSpec::Baseline.build(&c, &p, 3, 1),
            ],
        );
        let mut rec = HashRecorder::default();
        let r = m.run_with(&mut rec);
        (rec.frame_hashes, r, m.team_stats(0), m.team_stats(1))
    };
    let (h1, r1, a1, b1) = run();
    let (h2, r2, a2, b2) = run();
    assert_eq!(h1, h2);
    assert_eq!(r1, r2);
    assert_eq!((a1, b1), (a2, b2));
    assert_eq!(h1.len() as u32, r1.end_tick + 1);
    assert_eq!(a1.survivors + a1.deaths, 100);
    assert_eq!(b1.survivors + b1.deaths, 100);
    assert!(a1.shots + b1.shots > 0, "the army fights");
}
