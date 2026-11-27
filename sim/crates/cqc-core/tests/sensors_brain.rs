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
use cqc_core::replay::HashRecorder;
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
            heard_by: 0b10
        }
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
