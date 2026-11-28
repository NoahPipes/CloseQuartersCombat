//! SPEC 20.1 Sensors, Neural network and Match determinism; SPEC 20.3 baseline vs dummy (M4).

use cqc_core::action::Action;
use cqc_core::brain::genome::genome_id;
use cqc_core::brain::Genome;
use cqc_core::config::{Config, SensorMode, TeamHealthMode};
use cqc_core::controller::{Controller, ControllerSpec};
use cqc_core::geom::Vec2;
use cqc_core::map::gen::generate;
use cqc_core::map::Map;
use cqc_core::match_runner::Match;
use cqc_core::params::Params;
use cqc_core::replay::{HashRecorder, Recorder};
use cqc_core::rng::Rng;
use cqc_core::sensors::sense_all;

const OPEN: &str = "\
######################
#B..................R#
#....................#
#....................#
#....................#
#....................#
#....................#
#....................#
#....................#
#....................#
#..........#.........#
#..........#.........#
#..........#.........#
#....................#
#....................#
#....................#
#....................#
#....................#
#....................#
#....................#
#B..................R#
######################
";

fn cfg(mode: SensorMode, per_team: usize) -> Config {
    let mut c = Config::default();
    c.sensors.mode = mode;
    c.sensors.extra.memory = 0;
    c.match_.soldiers_per_team = per_team;
    c.map.spawn_jitter_m = 0.0;
    c
}

fn scene<'a>(c: &Config, map: &'a Map, place: &[(f32, f32, f32)]) -> Match<'a> {
    let mut m = Match::new(c, map, 1, [Controller::External, Controller::External]);
    for (i, &(x, y, h)) in place.iter().enumerate() {
        m.soldiers[i].pos = Vec2::new(x, y);
        m.soldiers[i].heading = h.to_radians();
    }
    for o in m.overrides.iter_mut() {
        *o = Some(Action::IDLE);
    }
    m
}

fn row<'a>(m: &'a Match, i: usize) -> &'a [f32] {
    let ni = m.p.n_inputs;
    &m.inputs[i * ni..(i + 1) * ni]
}

fn approx(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

#[test]
fn input_vector_order_and_ranges_rays_mode() {
    let c = cfg(SensorMode::Rays, 2);
    let map = Map::from_text(OPEN, 1.0).unwrap();
    // Blue 0 at (5.5, 5.5) facing east; Red 2 straight ahead at 15.5; Blue 1 at +30° (clockwise).
    let d30 = 4.0f32;
    let place = [
        (5.5, 5.5, 0.0),
        (
            5.5 + d30 * 30f32.to_radians().cos(),
            5.5 + d30 * 30f32.to_radians().sin(),
            0.0,
        ),
        (15.5, 5.5, 180.0),
        (18.5, 18.5, 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    m.soldiers[0].hp = 50.0;
    m.soldiers[0].mag = 6;
    m.soldiers[0].heard = [0.0, 0.7, 0.0];
    sense_all(&mut m);
    let r = row(&m, 0);
    assert_eq!(r.len(), 21);
    assert!(r.iter().all(|v| (0.0..=1.0).contains(v)));
    // Wall ray R3 (straight ahead) hits the east wall at x = 21: distance 15.5.
    assert!(approx(r[2], 1.0 - 15.5 / 40.0), "{}", r[2]);
    // Enemy on R3 at surface distance 9.75.
    assert!(approx(r[5 + 2], 1.0 - 9.75 / 40.0), "{}", r[7]);
    assert_eq!(r[5], 0.0);
    assert_eq!(r[9], 0.0);
    // Friend on R4 (+30°) at 4 - 0.25.
    assert!(approx(r[10 + 3], 1.0 - 3.75 / 40.0), "{}", r[13]);
    assert_eq!(r[10 + 2], 0.0);
    // Scalars.
    assert!(approx(r[15], 0.5));
    assert!(approx(r[16], 150.0 / 200.0));
    assert!(approx(r[17], 6.0 / 15.0));
    assert_eq!(&r[18..21], &[0.0, 0.7, 0.0]);
    assert!(m.soldiers[0].enemy_in_view);
}

#[test]
fn enemy_rays_occluded_by_walls_and_dead_invisible() {
    let c = cfg(SensorMode::Rays, 1);
    let map = Map::from_text(OPEN, 1.0).unwrap();
    // Wall column 11 rows 10..=12 between them.
    let mut m = scene(&c, &map, &[(5.5, 11.5, 0.0), (16.5, 11.5, 180.0)]);
    sense_all(&mut m);
    assert_eq!(row(&m, 0)[7], 0.0, "occluded");
    let mut m = scene(&c, &map, &[(5.5, 5.5, 0.0), (16.5, 5.5, 180.0)]);
    sense_all(&mut m);
    assert!(row(&m, 0)[7] > 0.0);
    m.soldiers[1].alive = false;
    sense_all(&mut m);
    assert_eq!(row(&m, 0)[7], 0.0, "dead soldiers are not detected");
    assert!(!m.soldiers[0].enemy_in_view);
}

#[test]
fn thin_rays_have_gaps_sector_mode_does_not() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    // Enemy at +15° (between R3 and R4), 8 m away.
    let a = 15f32.to_radians();
    let place = [
        (5.5, 5.5, 0.0),
        (5.5 + 8.0 * a.cos(), 5.5 + 8.0 * a.sin(), 180.0),
    ];
    let mut m = scene(&cfg(SensorMode::Rays, 1), &map, &place);
    sense_all(&mut m);
    assert!(
        row(&m, 0)[5..10].iter().all(|&v| v == 0.0),
        "invisible between thin rays"
    );
    let mut m = scene(&cfg(SensorMode::Sectors, 1), &map, &place);
    sense_all(&mut m);
    let r = row(&m, 0);
    // Sectors tile 120°: [-60,-36), [-36,-12), [-12,12), [12,36), [36,60]: +15° is sector 4 (index 3).
    assert!(approx(r[5 + 3], 1.0 - 7.75 / 40.0), "{:?}", &r[5..10]);
    assert_eq!(r[5 + 2], 0.0);
    // Outside the field of view (behind) is never seen.
    let mut m = scene(
        &cfg(SensorMode::Sectors, 1),
        &map,
        &[(5.5, 5.5, 180.0), place[1]],
    );
    sense_all(&mut m);
    assert!(row(&m, 0)[5..10].iter().all(|&v| v == 0.0));
}

#[test]
fn sector_mode_respects_walls_and_range() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let mut m = scene(
        &cfg(SensorMode::Sectors, 1),
        &map,
        &[(5.5, 11.5, 0.0), (16.5, 11.5, 180.0)],
    );
    sense_all(&mut m);
    assert_eq!(row(&m, 0)[7], 0.0);
    let mut c = cfg(SensorMode::Sectors, 1);
    c.sensors.max_range_m = 5.0;
    let mut m = scene(&c, &map, &[(5.5, 5.5, 0.0), (16.5, 5.5, 180.0)]);
    sense_all(&mut m);
    assert_eq!(row(&m, 0)[7], 0.0, "beyond sensor range");
}

#[test]
fn team_health_modes() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let place = [
        (3.5, 3.5, 0.0),
        (3.5, 6.5, 0.0),
        (18.5, 3.5, 180.0),
        (18.5, 6.5, 180.0),
    ];
    let mut c = cfg(SensorMode::Rays, 2);
    let mut m = scene(&c, &map, &place);
    m.soldiers[1].alive = false;
    m.soldiers[1].hp = 0.0;
    sense_all(&mut m);
    assert!(approx(row(&m, 0)[16], 0.5), "dead count as 0");
    c.sensors.team_health_mode = TeamHealthMode::AliveOnly;
    let mut m = scene(&c, &map, &place);
    m.soldiers[1].alive = false;
    sense_all(&mut m);
    assert!(approx(row(&m, 0)[16], 1.0));
}

#[test]
fn optional_inputs_in_order() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let mut c = cfg(SensorMode::Rays, 2);
    c.sensors.extra.reloading = true;
    c.sensors.extra.reserve_ammo = true;
    c.sensors.extra.enemies_alive = true;
    c.sensors.extra.time_left = true;
    c.sensors.extra.damage_taken = true;
    c.sensors.extra.memory = 2;
    let place = [
        (3.5, 3.5, 0.0),
        (3.5, 6.5, 0.0),
        (18.5, 3.5, 180.0),
        (18.5, 6.5, 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    assert_eq!(m.p.n_inputs, 21 + 5 + 2);
    m.soldiers[0].reload_timer = 1.0;
    m.soldiers[0].reserve = 15;
    m.soldiers[0].damage_signal = 0.4;
    m.soldiers[3].alive = false;
    m.tick = m.p.max_ticks / 4;
    m.memory[0] = 0.25;
    m.memory[1] = -0.5;
    sense_all(&mut m);
    let r = row(&m, 0);
    assert_eq!(r[21], 1.0);
    assert!(approx(r[22], 15.0 / 45.0));
    assert!(approx(r[23], 0.5));
    assert!(approx(r[24], 0.75));
    assert!(approx(r[25], 0.4));
    assert_eq!(&r[26..28], &[0.25, -0.5]);
}

#[test]
fn hearing_radius_decay_and_team_filter() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = cfg(SensorMode::Rays, 3);
    // Blue 0 speaks; Blue 1 within 10 m, Blue 2 at 15 m; Red 3 within 3 m.
    let place = [
        (3.5, 3.5, 0.0),
        (3.5, 10.5, 0.0),
        (18.5, 3.5, 0.0),
        (6.5, 3.5, 0.0),
        (18.5, 18.5, 0.0),
        (18.5, 15.5, 0.0),
    ];
    let mut m = scene(&c, &map, &place);
    m.emit_events = true;
    m.overrides[0] = Some(Action {
        command: 2,
        ..Action::IDLE
    });
    m.step();
    assert_eq!(m.soldiers[1].heard, [0.0, 1.0, 0.0]);
    assert_eq!(m.soldiers[2].heard, [0.0; 3], "outside hearing radius");
    assert_eq!(m.soldiers[3].heard, [0.0; 3], "enemies never hear");
    assert_eq!(
        m.soldiers[0].heard, [0.0; 3],
        "speaker does not hear itself"
    );
    assert!(m.events.iter().any(|e| matches!(
        e,
        cqc_core::event::Event::Command {
            soldier: 0,
            command: 2,
            heard_by
        } if cqc_core::event::mask_ids(heard_by) == vec![1u8]
    )));
    // Cooldown: an immediate second command is not sent.
    m.step();
    assert_eq!(m.soldiers[0].stats.commands_sent[1], 1);
    // Linear decay to 0 over 1 s.
    m.overrides[0] = Some(Action::IDLE);
    for _ in 0..29 {
        m.step();
    }
    assert!(
        (m.soldiers[1].heard[1] - 0.5).abs() < 0.02,
        "{}",
        m.soldiers[1].heard[1]
    );
    for _ in 0..40 {
        m.step();
    }
    assert_eq!(m.soldiers[1].heard[1], 0.0);
}

#[test]
fn hearing_blocked_by_walls_only_when_configured() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let place = [
        (9.5, 11.5, 0.0),
        (13.5, 11.5, 0.0),
        (18.5, 2.5, 0.0),
        (18.5, 18.5, 0.0),
    ];
    let mut c = cfg(SensorMode::Rays, 2);
    let mut m = scene(&c, &map, &place);
    m.overrides[0] = Some(Action {
        command: 1,
        ..Action::IDLE
    });
    m.step();
    assert_eq!(m.soldiers[1].heard[0], 1.0, "voices pass walls by default");
    c.comms.require_los = true;
    let mut m = scene(&c, &map, &place);
    m.overrides[0] = Some(Action {
        command: 1,
        ..Action::IDLE
    });
    m.step();
    assert_eq!(m.soldiers[1].heard[0], 0.0);
}

#[test]
fn memory_outputs_feed_back_as_inputs() {
    let mut c = Config::default();
    c.map.grid_size = 30;
    c.sensors.extra.memory = 3;
    let map = generate(&c, 1);
    let g = Genome::random(&c, genome_id(0, 0), 0, &mut Rng::new(4));
    let p = Params::new(&c);
    let ctl = [
        ControllerSpec::Brain(&g).build(&c, &p, 1, 0),
        ControllerSpec::Dummy.build(&c, &p, 1, 1),
    ];
    let mut m = Match::new(&c, &map, 1, ctl);
    m.step(); // brain tick 0: memory inputs 0, outputs stored
    let no = m.p.n_outputs;
    let mem_out: Vec<f32> = m.raw_outputs[9..12].to_vec();
    assert!(mem_out.iter().any(|v| *v != 0.0));
    assert_eq!(&m.memory[0..3], &mem_out[..]);
    for _ in 0..3 {
        m.step();
    }
    m.step(); // next brain tick senses the stored memory
    let mb = m.p.memory_input_base();
    assert_eq!(&m.inputs[mb..mb + 3], &mem_out[..]);
    assert_eq!(no, 12);
}

fn win_rate_vs_dummy(c: &Config, matches: u64) -> f64 {
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1) as u64;
    let wins: u64 = std::thread::scope(|s| {
        (0..threads)
            .map(|t| {
                s.spawn(move || {
                    let p = Params::new(c);
                    let mut w = 0;
                    let mut seed = t;
                    while seed < matches {
                        let map = generate(c, seed + 1000);
                        let side = (seed % 2) as u8;
                        let specs = if side == 0 {
                            [ControllerSpec::Baseline, ControllerSpec::Dummy]
                        } else {
                            [ControllerSpec::Dummy, ControllerSpec::Baseline]
                        };
                        let ctl = [
                            specs[0].build(c, &p, seed, 0),
                            specs[1].build(c, &p, seed, 1),
                        ];
                        let r = Match::new(c, &map, seed, ctl).run();
                        w += (r.winner == Some(side)) as u64;
                        seed += threads;
                    }
                    w
                })
            })
            .collect::<Vec<_>>()
            .into_iter()
            .map(|h| h.join().unwrap())
            .sum()
    });
    wins as f64 / matches as f64
}

#[test]
fn baseline_beats_dummy_default_config() {
    let rate = win_rate_vs_dummy(&Config::default(), 100);
    eprintln!("baseline vs dummy (100x100, sectors): {rate}");
    assert!(rate > 0.95, "win rate {rate}");
}

#[test]
fn baseline_beats_dummy_small_arena_and_rays_mode() {
    let mut c = Config::default();
    c.map.grid_size = 30;
    let rate = win_rate_vs_dummy(&c, 100);
    eprintln!("baseline vs dummy (30x30, sectors): {rate}");
    assert!(rate > 0.95, "win rate {rate}");
    c.sensors.mode = SensorMode::Rays;
    let rate = win_rate_vs_dummy(&c, 100);
    eprintln!("baseline vs dummy (30x30, rays): {rate}");
    assert!(rate > 0.95, "win rate {rate}");
}

#[test]
fn same_seeds_give_identical_frame_hashes() {
    let mut c = Config::default();
    c.map.grid_size = 40;
    let g0 = Genome::random(&c, genome_id(0, 0), 0, &mut Rng::new(10));
    let g1 = Genome::random(&c, genome_id(0, 1), 0, &mut Rng::new(11));
    let p = Params::new(&c);
    let run = |a: ControllerSpec, b: ControllerSpec| {
        let map = generate(&c, 77);
        let ctl = [a.build(&c, &p, 5, 0), b.build(&c, &p, 5, 1)];
        let mut m = Match::new(&c, &map, 5, ctl);
        let mut rec = HashRecorder::default();
        let r = m.run_with(&mut rec);
        (rec.frame_hashes, r)
    };
    for (a, b) in [
        (ControllerSpec::Brain(&g0), ControllerSpec::Brain(&g1)),
        (ControllerSpec::Baseline, ControllerSpec::Brain(&g1)),
        (ControllerSpec::Random, ControllerSpec::Baseline),
    ] {
        let (h1, r1) = run(a, b);
        let (h2, r2) = run(a, b);
        assert_eq!(
            h1.len() as u32,
            r1.end_tick + 1,
            "one frame per tick including tick 0"
        );
        assert_eq!(h1, h2);
        assert_eq!(r1, r2);
    }
    // Different match seed gives a different match.
    let map = generate(&c, 77);
    let mut m = Match::new(
        &c,
        &map,
        6,
        [
            ControllerSpec::Brain(&g0).build(&c, &p, 6, 0),
            ControllerSpec::Brain(&g1).build(&c, &p, 6, 1),
        ],
    );
    let mut rec = HashRecorder::default();
    m.run_with(&mut rec);
    let (h1, _) = run(ControllerSpec::Brain(&g0), ControllerSpec::Brain(&g1));
    assert_ne!(rec.frame_hashes, h1);
}

#[test]
fn recording_does_not_change_the_match() {
    let mut c = Config::default();
    c.map.grid_size = 40;
    let g0 = Genome::random(&c, genome_id(0, 0), 0, &mut Rng::new(1));
    let p = Params::new(&c);
    let map = generate(&c, 3);
    let mk = || {
        Match::new(
            &c,
            &map,
            9,
            [
                ControllerSpec::Brain(&g0).build(&c, &p, 9, 0),
                ControllerSpec::Baseline.build(&c, &p, 9, 1),
            ],
        )
    };
    let mut a = mk();
    let ra = a.run();
    let mut b = mk();
    let rb = b.run_with(&mut HashRecorder::default());
    assert_eq!(ra, rb);
    assert_eq!(a.team_stats(0), b.team_stats(0));
}

#[test]
fn ablation_changes_brain_inputs() {
    let mut c = Config::default();
    c.map.grid_size = 30;
    let g = Genome::random(&c, genome_id(0, 0), 0, &mut Rng::new(21));
    let p = Params::new(&c);
    let map = generate(&c, 2);
    let run = |spec: ControllerSpec| {
        let mut m = Match::new(
            &c,
            &map,
            3,
            [
                spec.build(&c, &p, 3, 0),
                ControllerSpec::Baseline.build(&c, &p, 3, 1),
            ],
        );
        let mut rec = HashRecorder::default();
        m.run_with(&mut rec);
        rec.frame_hashes
    };
    let full = run(ControllerSpec::Brain(&g));
    let wall = run(ControllerSpec::BrainAblated(&g, 0, 5));
    assert_ne!(full, wall, "zeroing the wall rays must change behaviour");
}

fn hybrid_cfg(per_team: usize, bearing: bool) -> Config {
    let mut c = cfg(SensorMode::Hybrid, per_team);
    c.sensors.extra.bearing = bearing;
    c
}

#[test]
fn hybrid_and_bearing_input_layout() {
    let p = Params::new(&hybrid_cfg(2, false));
    // 15 sector/wall inputs + 6 scalars + 3 thin enemy + 3 thin friend.
    assert_eq!(p.n_inputs, 21 + 6);
    let names = p.input_names();
    assert_eq!(names[21], "thin_enemy_1");
    assert_eq!(names[26], "thin_friend_3");
    let p = Params::new(&hybrid_cfg(2, true));
    assert_eq!(p.n_inputs, 21 + 6 + 4);
    assert_eq!(p.input_names()[27], "enemy1_bearing");
    assert_eq!(p.input_names().len(), p.n_inputs);
    // Bearing works with any sensor mode and does not add thin rays.
    let mut c = cfg(SensorMode::Sectors, 2);
    c.sensors.extra.bearing = true;
    c.sensors.extra.memory = 2;
    let p = Params::new(&c);
    assert_eq!(p.n_inputs, 21 + 4 + 2);
    assert_eq!(p.memory_input_base(), 25);
    // More sectors: 9 sectors give 3 x 9 + 6 inputs.
    let mut c = cfg(SensorMode::Sectors, 2);
    c.sensors.rays_per_set = 9;
    assert_eq!(Params::new(&c).n_inputs, 27 + 6);
}

#[test]
fn hybrid_thin_rays_see_what_the_sectors_report() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = hybrid_cfg(2, false);
    // Thin rays at -4°, 0°, +4°. Enemy straight ahead at 8 m, friend at +4° 6 m, second enemy at +20°.
    let a4 = 4f32.to_radians();
    let a20 = 20f32.to_radians();
    let place = [
        (5.5, 5.5, 0.0),
        (5.5 + 6.0 * a4.cos(), 5.5 + 6.0 * a4.sin(), 0.0),
        (13.5, 5.5, 180.0),
        (5.5 + 9.0 * a20.cos(), 5.5 + 9.0 * a20.sin(), 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    sense_all(&mut m);
    let r = row(&m, 0);
    assert_eq!(r.len(), 27);
    // Sector enemy values: centre sector (index 2) sees the enemy at 7.75 m; the +20° enemy is in sector 4.
    assert!(approx(r[5 + 2], 1.0 - 7.75 / 40.0), "{:?}", &r[5..10]);
    assert!(r[5 + 3] > 0.0);
    // Thin enemy rays: only the centre ray (index 1) sees an enemy.
    assert_eq!(r[21], 0.0);
    assert!(approx(r[22], 1.0 - 7.75 / 40.0), "{}", r[22]);
    assert_eq!(r[23], 0.0);
    // Thin friend rays: the +4° ray (index 2) sees the friend at 5.75 m.
    assert_eq!(&r[24..26], &[0.0, 0.0]);
    assert!(approx(r[26], 1.0 - 5.75 / 40.0), "{}", r[26]);
    // A wall between hides the enemy from the thin rays too.
    let mut m = scene(
        &c,
        &map,
        &[
            (5.5, 11.5, 0.0),
            (16.5, 11.5, 180.0),
            (20.0, 3.0, 0.0),
            (20.0, 18.0, 0.0),
        ],
    );
    sense_all(&mut m);
    assert!(row(&m, 0)[21..24].iter().all(|&v| v == 0.0));
}

#[test]
fn bearing_inputs_encode_angle_and_distance() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = hybrid_cfg(2, true);
    let a20 = 20f32.to_radians();
    let am30 = (-30f32).to_radians();
    // Enemy at +20° (10 m) and a nearer teammate at -30° (4 m); the other Blue and Red are elsewhere.
    let place = [
        (5.5, 5.5, 0.0),
        (5.5 + 4.0 * am30.cos(), 5.5 + 4.0 * am30.sin(), 0.0),
        (5.5 + 10.0 * a20.cos(), 5.5 + 10.0 * a20.sin(), 180.0),
        (19.0, 19.0, 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    sense_all(&mut m);
    let r = row(&m, 0);
    let b = 27;
    assert!(
        approx(r[b], 0.5 + 0.5 * 20.0 / 60.0),
        "enemy bearing {}",
        r[b]
    );
    assert!(
        approx(r[b + 1], 1.0 - 9.75 / 40.0),
        "enemy near {}",
        r[b + 1]
    );
    assert!(
        approx(r[b + 2], 0.5 - 0.5 * 30.0 / 60.0),
        "friend bearing {}",
        r[b + 2]
    );
    assert!(
        approx(r[b + 3], 1.0 - 3.75 / 40.0),
        "friend near {}",
        r[b + 3]
    );
    assert!(r.iter().all(|v| (0.0..=1.0).contains(v)));
    // Nothing visible: dead centre bearing and zero closeness.
    let mut m = scene(
        &c,
        &map,
        &[
            (5.5, 8.5, 180.0),
            (5.5, 14.5, 180.0),
            (19.0, 3.0, 0.0),
            (19.0, 18.0, 0.0),
        ],
    );
    sense_all(&mut m);
    let r = row(&m, 0);
    assert_eq!((r[b], r[b + 1], r[b + 3]), (0.5, 0.0, 0.0));
    // The nearest of several enemies wins; a wall hides the nearer one.
    let place = [
        (5.5, 11.5, 0.0),
        (3.0, 3.0, 0.0),
        (13.5, 11.5, 180.0),
        (9.5, 15.5, 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    sense_all(&mut m);
    // Enemy 2 at (13.5, 11.5) is behind the wall column at x = 11 (rows 10..=12): hidden; enemy 3 is visible.
    let r = row(&m, 0);
    let ang = (15.5f32 - 11.5).atan2(9.5 - 5.5);
    assert!(
        approx(r[b], 0.5 + 0.5 * ang / 60f32.to_radians()),
        "{} vs {}",
        r[b],
        ang
    );
}

#[test]
fn baseline_beats_dummy_in_hybrid_and_bearing_modes() {
    let mut c = Config::default();
    c.map.grid_size = 30;
    c.sensors.mode = SensorMode::Hybrid;
    c.sensors.extra.bearing = true;
    let rate = win_rate_vs_dummy(&c, 60);
    eprintln!("baseline vs dummy (hybrid + bearing): {rate}");
    assert!(rate > 0.95, "win rate {rate}");
}

#[test]
fn new_sensor_modes_are_deterministic() {
    let mut c = Config::default();
    c.map.grid_size = 40;
    c.sensors.mode = SensorMode::Hybrid;
    c.sensors.extra.bearing = true;
    let g = Genome::random(&c, genome_id(0, 0), 0, &mut Rng::new(7));
    let p = Params::new(&c);
    let map = generate(&c, 5);
    let run = || {
        let mut m = Match::new(
            &c,
            &map,
            9,
            [
                ControllerSpec::Brain(&g).build(&c, &p, 9, 0),
                ControllerSpec::Baseline.build(&c, &p, 9, 1),
            ],
        );
        let mut rec = HashRecorder::default();
        m.run_with(&mut rec);
        rec.frame_hashes
    };
    assert_eq!(run(), run());
}

#[test]
fn bearing_reports_the_two_closest_enemies_and_friends() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let mut c = hybrid_cfg(3, true);
    c.sensors.extra.bearing_count = 2;
    let p = Params::new(&c);
    // 21 + 6 thin + 4 x 2 bearing + 4 memory = 35 + ... memory is 0 in these test configs.
    assert_eq!(p.n_inputs, 21 + 6 + 8);
    let names = p.input_names();
    assert_eq!(
        &names[27..35],
        &[
            "enemy1_bearing",
            "enemy1_near",
            "enemy2_bearing",
            "enemy2_near",
            "friend1_bearing",
            "friend1_near",
            "friend2_bearing",
            "friend2_near"
        ]
    );
    let at = |d: f32, deg: f32| {
        let a = deg.to_radians();
        (5.5 + d * a.cos(), 5.5 + d * a.sin())
    };
    // Soldier 0 at (5.5, 5.5) facing east. Blue 1, 2 are friends (far at -10° 12 m and near at 25° 4 m);
    // Red 3, 4, 5 are enemies at +40° 6 m, -15° 9 m and +5° 14 m (the farthest, so it is not reported).
    let (f1x, f1y) = at(12.0, -10.0);
    let (f2x, f2y) = at(4.0, 25.0);
    let (e1x, e1y) = at(6.0, 40.0);
    let (e2x, e2y) = at(9.0, -15.0);
    let (e3x, e3y) = at(14.0, 5.0);
    let place = [
        (5.5, 5.5, 0.0),
        (f1x, f1y, 0.0),
        (f2x, f2y, 0.0),
        (e1x, e1y, 180.0),
        (e2x, e2y, 180.0),
        (e3x, e3y, 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    sense_all(&mut m);
    let r = row(&m, 0);
    let b = 27;
    let bear = |deg: f32| 0.5 + 0.5 * deg / 60.0;
    let near = |surface: f32| 1.0 - surface / 40.0;
    assert!(
        approx(r[b], bear(40.0)) && approx(r[b + 1], near(5.75)),
        "nearest enemy: {:?}",
        &r[b..b + 2]
    );
    assert!(
        approx(r[b + 2], bear(-15.0)) && approx(r[b + 3], near(8.75)),
        "second enemy: {:?}",
        &r[b + 2..b + 4]
    );
    assert!(
        approx(r[b + 4], bear(25.0)) && approx(r[b + 5], near(3.75)),
        "nearest friend: {:?}",
        &r[b + 4..b + 6]
    );
    assert!(
        approx(r[b + 6], bear(-10.0)) && approx(r[b + 7], near(11.75)),
        "second friend: {:?}",
        &r[b + 6..b + 8]
    );
    // Only one enemy visible: the second slot is "nothing" (centre bearing, zero closeness).
    let place = [
        (5.5, 5.5, 0.0),
        (3.0, 3.0, 0.0),
        (3.0, 8.0, 0.0),
        (e1x, e1y, 180.0),
        (19.0, 19.0, 180.0),
        (3.0, 17.0, 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    sense_all(&mut m);
    let r = row(&m, 0);
    assert!(approx(r[b], bear(40.0)));
    assert_eq!((r[b + 2], r[b + 3]), (0.5, 0.0));
    // Enemies behind the field of view are not reported (friends ahead of a west-facing soldier are).
    let place = [
        (5.5, 5.5, 180.0),
        (3.0, 3.0, 0.0),
        (3.0, 8.0, 0.0),
        (e1x, e1y, 180.0),
        (e2x, e2y, 180.0),
        (e3x, e3y, 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    sense_all(&mut m);
    let r = row(&m, 0);
    assert_eq!((r[b], r[b + 1], r[b + 2], r[b + 3]), (0.5, 0.0, 0.5, 0.0));
}

#[test]
fn two_target_bearing_is_deterministic_and_allocation_free_config_is_valid() {
    let mut c = Config::default();
    c.map.grid_size = 40;
    c.sensors.mode = SensorMode::Hybrid;
    c.sensors.extra.bearing = true;
    c.sensors.extra.bearing_count = 2;
    assert!(c.validate().is_ok());
    c.sensors.extra.bearing_count = 5;
    assert!(c.validate().is_err());
    c.sensors.extra.bearing_count = 2;
    let g = Genome::random(&c, genome_id(0, 0), 0, &mut Rng::new(8));
    let p = Params::new(&c);
    let map = generate(&c, 6);
    let run = || {
        let mut m = Match::new(
            &c,
            &map,
            4,
            [
                ControllerSpec::Brain(&g).build(&c, &p, 4, 0),
                ControllerSpec::Baseline.build(&c, &p, 4, 1),
            ],
        );
        let mut rec = HashRecorder::default();
        m.run_with(&mut rec);
        rec.frame_hashes
    };
    assert_eq!(run(), run());
}

// ---- gunshot hearing and hit direction ----------------------------------------------------

fn sound_cfg(per_team: usize) -> Config {
    let mut c = cfg(SensorMode::Sectors, per_team);
    c.sensors.extra.sounds = true;
    c.sensors.extra.sound_slots = 2;
    c.sensors.extra.hit_direction = true;
    c.sound.decay_s = 1000.0; // effectively no fading unless a test sets it
    c.sound.hit_decay_s = 1000.0;
    c.sound.wall_direction_noise_deg = 0.0;
    c.weapon.spread_still_deg = 0.0;
    c.weapon.spread_moving_deg = 0.0;
    c.weapon.recoil_per_shot_deg = 0.0;
    c.weapon.muzzle_offset_m = [0.0, 0.35];
    c
}

fn shoot_action() -> Action {
    Action {
        shoot: true,
        ..Action::IDLE
    }
}

/// Gunshot inputs of soldier 0: slot 1 and slot 2 (bearing, loudness) and the hit input.
fn sound_row(m: &Match) -> ([f32; 2], [f32; 2], [f32; 2]) {
    let r = row(m, 0);
    ([r[21], r[22]], [r[23], r[24]], [r[25], r[26]])
}

fn near(a: f32, b: f32, tol: f32) -> bool {
    (a - b).abs() < tol
}

#[test]
fn sound_input_layout() {
    let p = Params::new(&sound_cfg(2));
    assert_eq!(p.n_inputs, 15 + 6 + 4 + 2);
    let names = p.input_names();
    assert_eq!(
        &names[21..27],
        &[
            "sound1_bearing",
            "sound1_loud",
            "sound2_bearing",
            "sound2_loud",
            "hit_bearing",
            "hit_strength"
        ]
    );
    assert_eq!(names.len(), p.n_inputs);
}

#[test]
fn sounds_give_direction_and_loudness_to_everyone_but_the_shooter() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = sound_cfg(2);
    // Blue 0 listens at (10.5, 15.5) facing east. Red 2 shoots from 10 m north, Blue 1 stands by.
    let place = [
        (10.5, 15.5, 0.0),
        (3.5, 18.5, 0.0),
        (10.5, 5.5, 90.0),
        (19.0, 19.0, 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    m.overrides[2] = Some(shoot_action());
    m.step();
    sense_all(&mut m);
    let (s1, s2, hit) = sound_row(&m);
    assert!(
        near(s1[0], 0.25, 0.01),
        "north of an east-facing soldier is a quarter turn left: {s1:?}"
    );
    assert!(
        near(s1[1], 1.0 - 10.0 / 60.0, 0.01),
        "loudness falls with distance: {s1:?}"
    );
    assert_eq!(s2, [0.5, 0.0], "only one source");
    assert_eq!(hit[1], 0.0, "shot at but not hit... bullet flies south at x = 10.5 and hits Blue 0 only later or not at all in 1 tick");
    // The shooter does not hear itself; a teammate of the listener hears it too (everyone's shots count).
    assert_eq!(row(&m, 2)[22], 0.0);
    assert!(row(&m, 1)[22] > 0.0);
    // The bearing follows the soldier's heading: after turning to face north it is dead ahead.
    m.soldiers[0].heading = -std::f32::consts::FRAC_PI_2;
    sense_all(&mut m);
    assert!(near(sound_row(&m).0[0], 0.5, 0.01));
}

#[test]
fn two_sources_fill_two_slots_loudest_first_and_repeats_merge() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = sound_cfg(2);
    // Red 2 north (10 m), Red 3 west (7 m, louder). Both shoot repeatedly.
    let place = [
        (10.5, 15.5, 0.0),
        (19.0, 19.0, 0.0),
        (10.5, 5.5, -90.0),
        (3.5, 15.5, 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    m.overrides[2] = Some(shoot_action());
    m.overrides[3] = Some(shoot_action());
    for _ in 0..40 {
        m.step(); // four shots each: repeated shots from one place share a slot
    }
    sense_all(&mut m);
    let (s1, s2, _) = sound_row(&m);
    assert!(s1[0] < 0.01 || s1[0] > 0.99, "behind (west): {s1:?}");
    assert!(near(s1[1], 1.0 - 7.0 / 60.0, 0.01), "{s1:?}");
    assert!(
        near(s2[0], 0.25, 0.01) && near(s2[1], 1.0 - 10.0 / 60.0, 0.01),
        "{s2:?}"
    );
}

#[test]
fn heard_shots_fade_and_range_and_options_apply() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    // Fading: decay 1 s.
    let mut c = sound_cfg(2);
    c.sound.decay_s = 1.0;
    let place = [
        (10.5, 15.5, 0.0),
        (19.0, 19.0, 0.0),
        (10.5, 5.5, 90.0),
        (19.0, 3.0, 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    m.overrides[2] = Some(shoot_action());
    m.step();
    m.overrides[2] = Some(Action::IDLE);
    sense_all(&mut m);
    let first = sound_row(&m).0[1];
    for _ in 0..30 {
        m.step();
    }
    sense_all(&mut m);
    let half = sound_row(&m).0[1];
    assert!(
        near(half, first - 0.5, 0.03),
        "linear fade: {first} -> {half}"
    );
    for _ in 0..40 {
        m.step();
    }
    sense_all(&mut m);
    assert_eq!(sound_row(&m).0, [0.5, 0.0]);
    // Range: 10 m away is out of an 8 m hearing range.
    let mut c = sound_cfg(2);
    c.sound.hearing_range_m = 8.0;
    let mut m = scene(&c, &map, &place);
    m.overrides[2] = Some(shoot_action());
    m.step();
    sense_all(&mut m);
    assert_eq!(sound_row(&m).0, [0.5, 0.0]);
    // hear_friendly = false: Blue 1's shot is ignored by Blue 0, Red 2's is heard.
    let mut c = sound_cfg(2);
    c.sound.hear_friendly = false;
    let place = [
        (10.5, 15.5, 0.0),
        (10.5, 5.5, 90.0),
        (19.0, 19.0, 180.0),
        (19.0, 3.0, 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    m.overrides[1] = Some(shoot_action());
    m.step();
    sense_all(&mut m);
    assert_eq!(sound_row(&m).0, [0.5, 0.0]);
    m.overrides[1] = Some(Action::IDLE);
    m.overrides[2] = Some(shoot_action());
    m.step();
    sense_all(&mut m);
    assert!(sound_row(&m).0[1] > 0.0);
    // Dead soldiers hear nothing.
    let mut m = scene(&sound_cfg(2), &map, &place);
    m.soldiers[0].alive = false;
    m.soldiers[0].hp = 0.0;
    m.overrides[2] = Some(shoot_action());
    m.step();
    assert!(m.soldiers[0].shots.iter().all(|s| s.loud == 0.0));
}

#[test]
fn walls_muffle_sounds_and_blur_their_direction() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    // The listener (Blue 0) faces north at (16.5, 11.5); the shooter is 10 m to the west at (6.5, 11.5);
    // the wall column x = 11 (rows 10..=12) lies between them: one wall tile.
    let place = [
        (16.5, 11.5, -90.0),
        (19.0, 19.0, 0.0),
        (6.5, 11.5, 0.0),
        (19.0, 3.0, 180.0),
    ];
    let c = sound_cfg(2);
    let mut m = scene(&c, &map, &place);
    m.overrides[2] = Some(shoot_action());
    m.step();
    sense_all(&mut m);
    let (s1, _, _) = sound_row(&m);
    assert!(
        near(s1[1], (1.0 - 10.0 / 60.0) * 0.5, 0.01),
        "one wall tile halves the loudness: {s1:?}"
    );
    assert!(
        near(s1[0], 0.25, 0.01),
        "no noise configured: exact direction {s1:?}"
    );
    // Same distance without a wall (shooter 10 m west on an open row) is twice as loud.
    let place_open = [
        (16.5, 5.5, -90.0),
        (19.0, 19.0, 0.0),
        (6.5, 5.5, 0.0),
        (19.0, 3.0, 180.0),
    ];
    let mut m = scene(&c, &map, &place_open);
    m.overrides[2] = Some(shoot_action());
    m.step();
    sense_all(&mut m);
    assert!(near(sound_row(&m).0[1], 1.0 - 10.0 / 60.0, 0.01));
    // With direction noise the muffled bearing varies between matches (different seeds); open-air
    // bearings stay exact.
    let mut noisy = sound_cfg(2);
    noisy.sound.wall_direction_noise_deg = 15.0;
    let (mut muffled, mut clear) = (Vec::new(), Vec::new());
    for seed in 0..40u64 {
        for (places, out) in [(&place, &mut muffled), (&place_open, &mut clear)] {
            let mut m = Match::new(
                &noisy,
                &map,
                seed,
                [Controller::External, Controller::External],
            );
            for (i, &(x, y, h)) in places.iter().enumerate() {
                m.soldiers[i].pos = Vec2::new(x, y);
                m.soldiers[i].heading = h.to_radians();
            }
            for o in m.overrides.iter_mut() {
                *o = Some(Action::IDLE);
            }
            m.overrides[2] = Some(shoot_action());
            m.step();
            sense_all(&mut m);
            out.push(sound_row(&m).0[0]);
        }
    }
    assert!(clear.iter().all(|&b| near(b, 0.25, 0.005)), "{clear:?}");
    let mean = muffled.iter().sum::<f32>() / 40.0;
    let sd = (muffled.iter().map(|b| (b - mean).powi(2)).sum::<f32>() / 40.0).sqrt();
    assert!(near(mean, 0.25, 0.03), "unbiased: {mean}");
    assert!(
        near(sd, 15.0 / 360.0, 0.015),
        "sd {sd} should be about 15° / 360° = 0.042"
    );
}

#[test]
fn hit_direction_points_back_at_the_shooter() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = sound_cfg(2);
    // Red 2 shoots south from 10 m north of Blue 0, who faces east.
    let place = [
        (10.5, 15.5, 0.0),
        (3.5, 18.5, 0.0),
        (10.5, 5.5, 90.0),
        (19.0, 3.0, 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    m.overrides[2] = Some(shoot_action());
    let mut hit = false;
    for _ in 0..4 {
        m.step();
        hit |= m.soldiers[0].was_hit;
        if hit {
            break;
        }
    }
    assert!(hit, "the bullet reaches Blue 0");
    sense_all(&mut m);
    let (_, _, h) = sound_row(&m);
    assert!(
        near(h[0], 0.25, 0.01),
        "the shot came from the north: {h:?}"
    );
    assert!(near(h[1], 1.0, 0.01));
    // Not hit: centre bearing and zero strength.
    let mut m = scene(&c, &map, &place);
    sense_all(&mut m);
    assert_eq!(sound_row(&m).2, [0.5, 0.0]);
}

#[test]
fn sound_inputs_are_deterministic_and_off_by_default() {
    let mut c = Config::default();
    c.map.grid_size = 40;
    c.sensors.mode = SensorMode::Hybrid;
    c.sensors.extra.bearing = true;
    c.sensors.extra.bearing_count = 2;
    c.sensors.extra.sounds = true;
    c.sensors.extra.hit_direction = true;
    assert_eq!(Params::new(&c).n_inputs, 15 + 6 + 6 + 8 + 4 + 2 + 4);
    assert!(
        Params::new(&Config::default()).n_inputs == 25 && !Params::new(&Config::default()).sounds
    );
    let g = Genome::random(&c, genome_id(0, 0), 0, &mut Rng::new(12));
    let p = Params::new(&c);
    let map = generate(&c, 8);
    let run = || {
        let mut m = Match::new(
            &c,
            &map,
            2,
            [
                ControllerSpec::Brain(&g).build(&c, &p, 2, 0),
                ControllerSpec::Baseline.build(&c, &p, 2, 1),
            ],
        );
        let mut rec = HashRecorder::default();
        m.run_with(&mut rec);
        rec.frame_hashes
    };
    assert_eq!(run(), run());
    c.sound.hearing_range_m = -1.0;
    assert!(c.validate().is_err());
}

fn sprint_action() -> Action {
    Action {
        forward: 1.0,
        sprint: true,
        ..Action::IDLE
    }
}

#[test]
fn sprinting_makes_footstep_noise_and_walking_does_not() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    // Blue 0 listens at (10.5, 15.5) facing east; Red 2 starts 10 m north and moves north (away).
    let place = [
        (10.5, 15.5, 0.0),
        (19.0, 19.0, 0.0),
        (10.5, 5.5, -90.0),
        (19.0, 3.0, 180.0),
    ];
    let c = sound_cfg(2);
    // Walking is silent.
    let mut m = scene(&c, &map, &place);
    m.overrides[2] = Some(Action {
        forward: 1.0,
        ..Action::IDLE
    });
    for _ in 0..30 {
        m.step();
    }
    sense_all(&mut m);
    assert_eq!(sound_row(&m).0, [0.5, 0.0]);
    // Sprinting is heard: loudness = 0.6 x (1 - d / 30), direction toward the sprinter.
    let mut m = scene(&c, &map, &place);
    m.overrides[2] = Some(sprint_action());
    for _ in 0..20 {
        m.step();
    }
    sense_all(&mut m);
    let (s1, _, _) = sound_row(&m);
    assert!(near(s1[1], 0.6 * (1.0 - 10.1 / 30.0), 0.02), "{s1:?}");
    assert!(near(s1[0], 0.25, 0.02), "{s1:?}");
    // Silent running and a short footstep range both make it inaudible.
    let mut quiet = sound_cfg(2);
    quiet.sound.sprint_loudness = 0.0;
    let mut m = scene(&quiet, &map, &place);
    m.overrides[2] = Some(sprint_action());
    for _ in 0..20 {
        m.step();
    }
    sense_all(&mut m);
    assert_eq!(sound_row(&m).0, [0.5, 0.0]);
    let mut short = sound_cfg(2);
    short.sound.sprint_range_m = 8.0;
    let mut m = scene(&short, &map, &place);
    m.overrides[2] = Some(sprint_action());
    for _ in 0..20 {
        m.step();
    }
    sense_all(&mut m);
    assert_eq!(sound_row(&m).0, [0.5, 0.0]);
}

#[test]
fn continuous_sprinting_keeps_refreshing_the_sound() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let mut c = sound_cfg(2);
    c.sound.decay_s = 1.0;
    // Red 2 sprints south toward Blue 0 (louder each step), shooting nothing.
    let place = [
        (10.5, 17.5, 0.0),
        (19.0, 19.0, 0.0),
        (10.5, 5.5, 90.0),
        (19.0, 3.0, 180.0),
    ];
    let mut m = scene(&c, &map, &place);
    m.overrides[2] = Some(sprint_action());
    for _ in 0..55 {
        m.step();
    }
    sense_all(&mut m);
    let still_heard = sound_row(&m).0[1];
    assert!(
        still_heard > 0.4,
        "footsteps every 0.3 s keep the memory fresh past the 1 s fade: {still_heard}"
    );
    // Once it stops, the sound fades out.
    m.overrides[2] = Some(Action::IDLE);
    for _ in 0..80 {
        m.step();
    }
    sense_all(&mut m);
    assert_eq!(sound_row(&m).0, [0.5, 0.0]);
}

// ---- tactical inputs: role, compass, enemy motion, last seen, command source, margin, rear walls,
// own state --------------------------------------------------------------------------------------

fn tactical_cfg(per_team: usize) -> Config {
    let mut c = cfg(SensorMode::Sectors, per_team);
    let e = &mut c.sensors.extra;
    e.role = true;
    e.nav = true;
    e.enemy_motion = true;
    e.last_seen = true;
    e.command_source = true;
    e.margin = true;
    e.rear_walls = true;
    e.own_state = true;
    c
}

fn input_index(c: &Config, name: &str) -> usize {
    Params::new(c)
        .input_names()
        .iter()
        .position(|n| n == name)
        .unwrap_or_else(|| panic!("no input {name}"))
}

/// `scene`, then make the cached heading vectors match the headings set by the scene.
fn scene_fwd<'a>(c: &Config, map: &'a Map, place: &[(f32, f32, f32)]) -> Match<'a> {
    let mut m = scene(c, map, place);
    for s in m.soldiers.iter_mut() {
        s.fwd = Vec2::from_angle(s.heading);
    }
    m
}

#[test]
fn tactical_input_layout_and_big_network_size() {
    let c = tactical_cfg(2);
    let p = Params::new(&c);
    // 15 + 6 (sector, scalars) + role 1 + nav 2 + motion 2 + last seen 3 + command 2 + margin 2 + rear 4 + own 2.
    assert_eq!(p.n_inputs, 21 + 1 + 2 + 2 + 3 + 2 + 2 + 4 + 2);
    let names = p.input_names();
    assert_eq!(names.len(), p.n_inputs);
    let order = [
        "role_slot",
        "nav_bearing",
        "nav_distance",
        "enemy_facing_me",
        "enemy_sideways_speed",
        "last_seen_bearing",
        "last_seen_near",
        "last_seen_recent",
        "command_bearing",
        "command_near",
        "margin_alive",
        "margin_hp",
        "rear_wall_1",
        "rear_wall_2",
        "rear_wall_3",
        "rear_wall_4",
        "own_speed",
        "recoil_bloom",
    ];
    assert_eq!(&names[21..39], &order);
    // A 32 x 32 hidden network over these inputs.
    let mut big = c.clone();
    big.network.hidden = vec![32, 32];
    let p = Params::new(&big);
    let arch = cqc_core::brain::Arch::from_params(&p);
    assert_eq!(
        arch.param_count(),
        p.n_inputs * 32 + 32 + 32 * 32 + 32 + 32 * p.n_outputs + p.n_outputs
    );
    let g = Genome::random(&big, genome_id(0, 0), 0, &mut Rng::new(1));
    assert_eq!(g.weights.len(), arch.param_count());
    g.check_compatible(&p).unwrap();
    // Fewer or more rear rays follow the configured angles.
    let mut c2 = tactical_cfg(2);
    c2.sensors.rear_wall_angles_deg = vec![180.0];
    assert_eq!(Params::new(&c2).n_inputs, p.n_inputs - 3);
    c2.sensors.rear_wall_angles_deg = vec![];
    assert!(c2.validate().is_err());
}

#[test]
fn role_slot_is_the_static_position_in_the_team_line() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = tactical_cfg(4);
    let place: Vec<(f32, f32, f32)> = (0..8)
        .map(|i| (3.0 + i as f32, 3.0 + (i % 4) as f32 * 4.0, 0.0))
        .collect();
    let mut m = scene_fwd(&c, &map, &place);
    sense_all(&mut m);
    let k = input_index(&c, "role_slot");
    for i in 0..8 {
        let expect = (i % 4) as f32 / 3.0;
        assert!(
            approx(row(&m, i)[k], expect),
            "soldier {i}: {} vs {expect}",
            row(&m, i)[k]
        );
    }
    let one = tactical_cfg(1);
    let mut m = scene_fwd(&one, &map, &[(3.5, 3.5, 0.0), (15.5, 15.5, 180.0)]);
    sense_all(&mut m);
    assert_eq!(row(&m, 0)[input_index(&one, "role_slot")], 0.5);
}

/// 20 x 20 map: a wall across column x = 10 from row 3 to row 18 leaves a gap at rows 1 and 2.
const DETOUR: &str = "\
####################
#..................#
#..................#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
####################
";

#[test]
fn compass_follows_the_walkable_route_around_walls() {
    let map = Map::from_text(DETOUR, 1.0).unwrap();
    let c = tactical_cfg(2);
    let (kb, kd) = (
        input_index(&c, "nav_bearing"),
        input_index(&c, "nav_distance"),
    );
    // Blue 0 on the left, far below the gap, facing east. The enemy side is on the right, but the wall
    // is in the way: the compass points up and to the right (counterclockwise of east).
    let mut m = scene_fwd(
        &c,
        &map,
        &[
            (5.5, 15.5, 0.0),
            (3.0, 3.0, 0.0),
            (17.0, 10.0, 180.0),
            (17.0, 14.0, 180.0),
        ],
    );
    sense_all(&mut m);
    let r = row(&m, 0);
    assert!(
        r[kb] > 0.25 && r[kb] < 0.48,
        "bearing {} should be between north and east",
        r[kb]
    );
    // Longer than the straight 11 tiles because of the detour via the gap.
    assert!(r[kd] > 25.0 / 40.0 * 0.5, "remaining distance {}", r[kd]);
    // Heading north, the same route is dead ahead-right; at the goal the compass falls back to the enemy direction.
    let mut m = scene_fwd(
        &c,
        &map,
        &[
            (17.5, 10.5, 0.0),
            (3.0, 3.0, 0.0),
            (17.0, 14.0, 180.0),
            (17.0, 15.0, 180.0),
        ],
    );
    sense_all(&mut m);
    let r = row(&m, 0);
    assert!(
        approx(r[kb], 0.5) && r[kd] == 0.0,
        "blue already in the red zone: {} {}",
        r[kb],
        r[kd]
    );
    // Red heads west (its enemy side is the left): facing west, the fallback is dead ahead.
    let mut m = scene_fwd(
        &c,
        &map,
        &[
            (3.0, 3.0, 0.0),
            (3.0, 9.0, 0.0),
            (2.5, 10.5, 180.0),
            (17.0, 14.0, 180.0),
        ],
    );
    sense_all(&mut m);
    let r = row(&m, 2);
    assert!(
        approx(r[kb], 0.5) && r[kd] == 0.0,
        "red already in the blue zone: {} {}",
        r[kb],
        r[kd]
    );
}

#[test]
fn enemy_motion_reports_facing_and_sideways_speed() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = tactical_cfg(2);
    let (kf, ks) = (
        input_index(&c, "enemy_facing_me"),
        input_index(&c, "enemy_sideways_speed"),
    );
    let place = [
        (5.5, 5.5, 0.0),
        (3.0, 18.0, 0.0),
        (13.5, 5.5, 180.0),
        (19.0, 18.0, 180.0),
    ];
    // The enemy faces me and runs sideways (+y, clockwise from my point of view) at half sprint speed.
    let mut m = scene_fwd(&c, &map, &place);
    m.soldiers[2].vel = Vec2::new(0.0, 2.5);
    sense_all(&mut m);
    assert!(approx(row(&m, 0)[kf], 1.0), "facing {}", row(&m, 0)[kf]);
    assert!(approx(row(&m, 0)[ks], 0.75), "sideways {}", row(&m, 0)[ks]);
    // Facing away and standing still; running the other way is below the neutral 0.5.
    let mut place2 = place;
    place2[2].2 = 0.0;
    let mut m = scene_fwd(&c, &map, &place2);
    sense_all(&mut m);
    assert!(approx(row(&m, 0)[kf], 0.0) && approx(row(&m, 0)[ks], 0.5));
    m.soldiers[2].vel = Vec2::new(0.0, -5.0);
    sense_all(&mut m);
    assert!(approx(row(&m, 0)[ks], 0.0));
    // Running straight at me is no sideways motion; nobody visible gives neutral values.
    m.soldiers[2].vel = Vec2::new(-5.0, 0.0);
    sense_all(&mut m);
    assert!(approx(row(&m, 0)[ks], 0.5));
    m.soldiers[2].alive = false;
    sense_all(&mut m);
    assert_eq!((row(&m, 0)[kf], row(&m, 0)[ks]), (0.5, 0.5));
}

#[test]
fn last_seen_memory_points_at_the_sighting_and_fades() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = tactical_cfg(2);
    let (kb, kn, kr) = (
        input_index(&c, "last_seen_bearing"),
        input_index(&c, "last_seen_near"),
        input_index(&c, "last_seen_recent"),
    );
    let mut m = scene_fwd(
        &c,
        &map,
        &[
            (5.5, 5.5, 0.0),
            (3.0, 18.0, 0.0),
            (13.5, 5.5, 180.0),
            (19.0, 18.0, 180.0),
        ],
    );
    // Before any sighting: nothing.
    m.soldiers[2].alive = false;
    sense_all(&mut m);
    assert_eq!(
        (row(&m, 0)[kb], row(&m, 0)[kn], row(&m, 0)[kr]),
        (0.5, 0.0, 0.0)
    );
    // Seeing the enemy 8 m ahead: dead ahead, close 0.8, recent 1.
    m.soldiers[2].alive = true;
    sense_all(&mut m);
    let r = row(&m, 0);
    assert!(
        approx(r[kb], 0.5) && approx(r[kn], 0.8) && approx(r[kr], 1.0),
        "{} {} {}",
        r[kb],
        r[kn],
        r[kr]
    );
    // The enemy disappears (dies) and two seconds pass: the memory remains, fading over 8 s.
    m.soldiers[2].alive = false;
    for o in m.overrides.iter_mut() {
        *o = Some(Action::IDLE);
    }
    for _ in 0..120 {
        m.step();
    }
    sense_all(&mut m);
    let r = row(&m, 0);
    assert!(
        approx(r[kb], 0.5) && approx(r[kn], 0.8),
        "still points at the sighting: {} {}",
        r[kb],
        r[kn]
    );
    assert!(near(r[kr], 1.0 - 120.0 / 480.0, 0.01), "recent {}", r[kr]);
    // The bearing is in the world frame: turning to face south puts the sighting on the left.
    m.soldiers[0].heading = std::f32::consts::FRAC_PI_2;
    sense_all(&mut m);
    assert!(approx(row(&m, 0)[kb], 0.25), "{}", row(&m, 0)[kb]);
    // After the decay time it is no longer recent.
    for _ in 0..400 {
        m.step();
    }
    sense_all(&mut m);
    assert_eq!(row(&m, 0)[kr], 0.0);
}

#[test]
fn command_source_points_at_the_speaker() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = tactical_cfg(2);
    let (kb, kn) = (
        input_index(&c, "command_bearing"),
        input_index(&c, "command_near"),
    );
    // Blue 1 speaks from 6 m north of Blue 0, who faces east.
    let mut m = scene_fwd(
        &c,
        &map,
        &[
            (10.5, 15.5, 0.0),
            (10.5, 9.5, 0.0),
            (19.0, 3.0, 180.0),
            (19.0, 18.0, 180.0),
        ],
    );
    sense_all(&mut m);
    assert_eq!(
        (row(&m, 0)[kb], row(&m, 0)[kn]),
        (0.5, 0.0),
        "nothing heard yet"
    );
    m.overrides[1] = Some(Action {
        command: 2,
        ..Action::IDLE
    });
    m.step();
    m.overrides[1] = Some(Action::IDLE);
    sense_all(&mut m);
    let r = row(&m, 0);
    assert!(
        near(r[kb], 0.25, 0.01),
        "north is a quarter turn to the left: {}",
        r[kb]
    );
    assert!(
        near(r[kn], 0.4, 0.02),
        "closeness (1 - 6/10) times the fading strength: {}",
        r[kn]
    );
    // It fades with the heard-command strength (1 s).
    for _ in 0..70 {
        m.step();
    }
    sense_all(&mut m);
    assert_eq!((row(&m, 0)[kb], row(&m, 0)[kn]), (0.5, 0.0));
}

#[test]
fn score_margin_is_seen_from_each_teams_point_of_view() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = tactical_cfg(2);
    let (ka, kh) = (
        input_index(&c, "margin_alive"),
        input_index(&c, "margin_hp"),
    );
    let mut m = scene_fwd(
        &c,
        &map,
        &[
            (3.0, 3.0, 0.0),
            (3.0, 8.0, 0.0),
            (18.0, 3.0, 180.0),
            (18.0, 8.0, 180.0),
        ],
    );
    m.soldiers[2].alive = false;
    m.soldiers[2].hp = 0.0;
    m.soldiers[3].hp = 50.0;
    sense_all(&mut m);
    // Blue: 2 alive vs 1 (+0.5 of the team size), HP 200 vs 50 (+0.75): encoded (x + 1) / 2.
    assert!(
        approx(row(&m, 0)[ka], 0.75) && approx(row(&m, 0)[kh], 0.875),
        "{} {}",
        row(&m, 0)[ka],
        row(&m, 0)[kh]
    );
    // Red's view is the mirror image.
    assert!(
        approx(row(&m, 3)[ka], 0.25) && approx(row(&m, 3)[kh], 0.125),
        "{} {}",
        row(&m, 3)[ka],
        row(&m, 3)[kh]
    );
    // Even teams read the neutral 0.5.
    m.soldiers[2].alive = true;
    m.soldiers[2].hp = 100.0;
    m.soldiers[3].hp = 100.0;
    sense_all(&mut m);
    assert!(approx(row(&m, 0)[ka], 0.5) && approx(row(&m, 0)[kh], 0.5));
}

#[test]
fn rear_walls_measure_the_configured_angles_relative_to_the_heading() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = tactical_cfg(2);
    let k0 = input_index(&c, "rear_wall_1");
    let heading = 35f32.to_radians();
    let pos = Vec2::new(8.5, 12.5);
    let mut m = scene_fwd(
        &c,
        &map,
        &[
            (pos.x, pos.y, 35.0),
            (3.0, 3.0, 0.0),
            (18.0, 3.0, 180.0),
            (18.0, 18.0, 180.0),
        ],
    );
    sense_all(&mut m);
    for (k, deg) in [-160.0f32, -100.0, 100.0, 160.0].iter().enumerate() {
        let dir = Vec2::from_angle(heading + deg.to_radians());
        let t = map.raycast(pos, dir, 40.0).map(|h| h.t);
        let expect = 1.0 - t.unwrap_or(40.0).min(40.0) / 40.0;
        assert!(
            near(row(&m, 0)[k0 + k], expect, 0.002),
            "ray {k} ({deg} deg): {} vs {expect}",
            row(&m, 0)[k0 + k]
        );
    }
    assert!(row(&m, 0)[k0..k0 + 4]
        .iter()
        .all(|v| (0.0..=1.0).contains(v) && *v > 0.0));
}

#[test]
fn own_state_reports_speed_and_recoil_spread() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = tactical_cfg(2);
    let (ks, kr) = (
        input_index(&c, "own_speed"),
        input_index(&c, "recoil_bloom"),
    );
    let mut m = scene_fwd(
        &c,
        &map,
        &[
            (5.5, 5.5, 0.0),
            (3.0, 18.0, 0.0),
            (19.0, 3.0, 180.0),
            (19.0, 18.0, 180.0),
        ],
    );
    sense_all(&mut m);
    assert_eq!((row(&m, 0)[ks], row(&m, 0)[kr]), (0.0, 0.0));
    m.soldiers[0].vel = Vec2::new(2.5, 0.0);
    m.soldiers[0].recoil_bloom = 3f32.to_radians();
    sense_all(&mut m);
    assert!(approx(row(&m, 0)[ks], 0.5) && approx(row(&m, 0)[kr], 0.5));
    m.soldiers[0].vel = Vec2::new(9.0, 0.0);
    m.soldiers[0].recoil_bloom = 99.0;
    sense_all(&mut m);
    assert!(
        row(&m, 0)[ks] == 1.0 && row(&m, 0)[kr] == 1.0,
        "clamped to 1"
    );
}

#[test]
fn all_tactical_inputs_with_a_32_by_32_brain_are_deterministic_and_in_range() {
    let mut c = Config::default();
    c.map.grid_size = 40;
    c.sensors.mode = SensorMode::Hybrid;
    {
        let e = &mut c.sensors.extra;
        e.bearing = true;
        e.bearing_count = 2;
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
    }
    c.network.hidden = vec![32, 32];
    let p = Params::new(&c);
    let g = Genome::random(&c, genome_id(0, 0), 0, &mut Rng::new(31));
    let map = generate(&c, 9);
    let run = || {
        let mut m = Match::new(
            &c,
            &map,
            5,
            [
                ControllerSpec::Brain(&g).build(&c, &p, 5, 0),
                ControllerSpec::Baseline.build(&c, &p, 5, 1),
            ],
        );
        let mut rec = HashRecorder::default();
        for _ in 0..900 {
            if m.step() {
                break;
            }
            if m.is_brain_tick() {
                for r in m.inputs.chunks(p.n_inputs) {
                    assert!(
                        r[..p.n_inputs - 10]
                            .iter()
                            .all(|v| v.is_finite() && (0.0..=1.0).contains(v)),
                        "input out of range: {r:?}"
                    );
                }
            }
            rec.frame(&m);
        }
        rec.frame_hashes
    };
    assert_eq!(run(), run());
}

// ---- stamina and wall contact -------------------------------------------------------------------

fn run_ticks(m: &mut Match, n: usize) {
    for _ in 0..n {
        m.step();
    }
}

fn big_open() -> Map {
    Map::empty(120, 1.0, cqc_core::config::Symmetry::Rotate180)
}

#[test]
fn stamina_is_off_by_default_and_sprinting_never_runs_out() {
    let map = big_open();
    let c = cfg(SensorMode::Sectors, 1);
    let mut m = scene(&c, &map, &[(5.0, 60.0, 0.0), (110.0, 60.0, 180.0)]);
    m.overrides[0] = Some(Action {
        forward: 1.0,
        sprint: true,
        ..Action::IDLE
    });
    run_ticks(&mut m, 600);
    assert!(m.soldiers[0].sprinting && m.soldiers[0].stamina == 1.0 && !m.soldiers[0].winded);
}

#[test]
fn stamina_drains_blocks_sprinting_and_refills() {
    let map = big_open();
    let mut c = cfg(SensorMode::Sectors, 1);
    c.soldier.stamina = true; // 4 s of sprint, 12 s to refill, resume at 25 %
    c.sensors.extra.stamina = true;
    let k = input_index(&c, "stamina");
    let mut m = scene(&c, &map, &[(5.0, 60.0, 0.0), (110.0, 90.0, 180.0)]);
    m.overrides[0] = Some(Action {
        forward: 1.0,
        sprint: true,
        ..Action::IDLE
    });
    run_ticks(&mut m, 120);
    assert!(
        near(m.soldiers[0].stamina, 0.5, 0.01),
        "2 s of sprint: {}",
        m.soldiers[0].stamina
    );
    sense_all(&mut m);
    assert!(near(row(&m, 0)[k], 0.5, 0.01));
    run_ticks(&mut m, 125);
    assert!(
        m.soldiers[0].winded && !m.soldiers[0].sprinting,
        "ran dry after 4 s"
    );
    // Out of breath: still holding sprint, but moving at walking pace.
    run_ticks(&mut m, 10);
    assert!(
        m.soldiers[0].vel.length() < c.soldier.walk_speed as f32 + 0.01,
        "{}",
        m.soldiers[0].vel.length()
    );
    // Walking refills; sprinting resumes only once the bar reaches 25 % (3 s from empty).
    run_ticks(&mut m, 120);
    assert!(m.soldiers[0].winded);
    run_ticks(&mut m, 90);
    assert!(m.soldiers[0].sprinting && !m.soldiers[0].winded);
}

#[test]
fn constant_sprint_demand_gives_about_a_quarter_sprint_time() {
    let map = big_open();
    let mut c = cfg(SensorMode::Sectors, 1);
    c.soldier.stamina = true;
    let mut m = scene(&c, &map, &[(5.0, 60.0, 0.0), (110.0, 90.0, 180.0)]);
    m.overrides[0] = Some(Action {
        forward: 1.0,
        sprint: true,
        turn: 0.0,
        ..Action::IDLE
    });
    run_ticks(&mut m, 240); // the first full bar is a one-off
    let (mut sprinting, total) = (0, 60 * 40);
    for _ in 0..total {
        // Keep the soldier inside the arena: turn around when near an edge.
        let x = m.soldiers[0].pos.x;
        m.soldiers[0].heading = if x > 100.0 {
            std::f32::consts::PI
        } else if x < 15.0 {
            0.0
        } else {
            m.soldiers[0].heading
        };
        m.step();
        sprinting += m.soldiers[0].sprinting as usize;
    }
    let share = sprinting as f32 / total as f32;
    assert!((0.2..0.3).contains(&share), "sprint share {share}");
}

#[test]
fn stamina_is_deterministic_and_costs_no_allocation_inputs_stay_in_range() {
    let mut c = cfg(SensorMode::Sectors, 2);
    c.soldier.stamina = true;
    c.sensors.extra.stamina = true;
    let p = Params::new(&c);
    assert_eq!(*Params::new(&c).input_names().last().unwrap(), "stamina");
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let mut m = scene(
        &c,
        &map,
        &[
            (3.0, 3.0, 0.0),
            (3.0, 8.0, 0.0),
            (18.0, 3.0, 180.0),
            (18.0, 8.0, 180.0),
        ],
    );
    m.soldiers[0].stamina = 7.0; // never produced by the sim, but the input is clamped
    sense_all(&mut m);
    assert_eq!(row(&m, 0)[p.n_inputs - 1 - p.memory], 1.0);
}

#[test]
fn wall_contact_counts_only_while_pressed_against_a_wall() {
    let map = Map::from_text(OPEN, 1.0).unwrap();
    let c = cfg(SensorMode::Sectors, 1);
    // Soldier 0 walks into the west wall; soldier 1 stands still in the open.
    let mut m = scene(&c, &map, &[(2.0, 10.0, 180.0), (16.0, 5.0, 0.0)]);
    m.overrides[0] = Some(Action {
        forward: 1.0,
        ..Action::IDLE
    });
    run_ticks(&mut m, 30);
    let early = m.soldiers[0].stats.wall_ticks;
    assert!(early > 0 && early < 30, "{early}");
    run_ticks(&mut m, 60);
    assert!(
        m.soldiers[0].stats.wall_ticks >= early + 59,
        "pushing every tick: {}",
        m.soldiers[0].stats.wall_ticks
    );
    assert_eq!(m.soldiers[1].stats.wall_ticks, 0);
    // Turned away from the wall, the count stops.
    m.soldiers[0].heading = 0.0;
    let before = m.soldiers[0].stats.wall_ticks;
    run_ticks(&mut m, 60);
    // At most the tick of the turn itself still touches.
    assert!(
        m.soldiers[0].stats.wall_ticks <= before + 1,
        "{}",
        m.soldiers[0].stats.wall_ticks
    );
    let before = m.soldiers[0].stats.wall_ticks;
    run_ticks(&mut m, 60);
    assert_eq!(m.soldiers[0].stats.wall_ticks, before);
    let t = m.team_stats(0);
    assert!(near(
        t.wall_contact_s,
        m.soldiers[0].stats.wall_ticks as f32 / 60.0,
        0.02
    ));
}
