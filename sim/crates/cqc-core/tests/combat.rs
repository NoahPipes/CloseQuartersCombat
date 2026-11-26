//! SPEC 20.1 Weapons and Bullets/damage tests on hand-built scenes (M3).

use cqc_core::action::Action;
use cqc_core::config::Config;
use cqc_core::controller::Controller;
use cqc_core::event::Event;
use cqc_core::geom::Vec2;
use cqc_core::map::Map;
use cqc_core::match_runner::{EndReason, Match};

/// 20 x 20 open arena; a vertical wall at column 10 rows 2..=6 for wall tests.
const ARENA: &str = "\
####################
#B................R#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#.........#........#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#..................#
#B................R#
####################
";

fn cfg(per_team: usize) -> Config {
    let mut c = Config::default();
    c.match_.soldiers_per_team = per_team;
    c.match_.max_duration_s = 600.0;
    c.map.spawn_jitter_m = 0.0;
    c
}

fn precise(per_team: usize) -> Config {
    let mut c = cfg(per_team);
    c.weapon.spread_still_deg = 0.0;
    c.weapon.spread_moving_deg = 0.0;
    c.weapon.recoil_per_shot_deg = 0.0;
    c.weapon.muzzle_offset_m = [0.0, 0.35];
    c
}

fn scene<'a>(c: &Config, map: &'a Map, place: &[(f32, f32, f32)]) -> Match<'a> {
    let mut m = Match::new(c, map, 7, [Controller::External, Controller::External]);
    m.emit_events = true;
    for (i, &(x, y, h)) in place.iter().enumerate() {
        m.soldiers[i].pos = Vec2::new(x, y);
        m.soldiers[i].heading = h.to_radians();
    }
    for i in 0..m.soldiers.len() {
        m.overrides[i] = Some(Action::IDLE);
    }
    m
}

fn shoot() -> Action {
    Action {
        shoot: true,
        ..Action::IDLE
    }
}

fn run_collect(m: &mut Match, ticks: u32) -> Vec<Event> {
    let mut ev = Vec::new();
    for _ in 0..ticks {
        let done = m.step();
        ev.extend(m.events.iter().copied());
        if done {
            break;
        }
    }
    ev
}

fn map() -> Map {
    Map::from_text(ARENA, 1.0).unwrap()
}

#[test]
fn fire_rate_is_capped() {
    let c = cfg(1);
    let map = map();
    // Shooter faces the north wall from close range so bullets end quickly.
    let mut m = scene(&c, &map, &[(5.5, 12.5, -90.0), (15.5, 15.5, 0.0)]);
    m.overrides[0] = Some(shoot());
    let ev = run_collect(&mut m, 60);
    let shots = ev
        .iter()
        .filter(|e| matches!(e, Event::ShotFired { .. }))
        .count();
    assert_eq!(shots, 5, "0.20 s interval => 5 shots per second");
    assert_eq!(m.soldiers[0].mag, 10);
    assert_eq!(m.soldiers[0].stats.shots, 5);
}

#[test]
fn no_fire_while_sprinting_or_reloading_and_no_auto_reload() {
    let c = cfg(1);
    let map = map();
    let mut m = scene(&c, &map, &[(5.5, 12.5, -90.0), (15.5, 15.5, 0.0)]);
    // Sprinting forward (toward the wall) and shooting: no shots.
    m.overrides[0] = Some(Action {
        shoot: true,
        sprint: true,
        forward: 1.0,
        ..Action::IDLE
    });
    let ev = run_collect(&mut m, 30);
    assert!(!ev.iter().any(|e| matches!(e, Event::ShotFired { .. })));
    // Empty the magazine; it must not reload by itself.
    let mut m = scene(&c, &map, &[(5.5, 12.5, -90.0), (15.5, 15.5, 0.0)]);
    m.overrides[0] = Some(shoot());
    run_collect(&mut m, 60 * 5);
    assert_eq!(m.soldiers[0].mag, 0);
    assert_eq!(m.soldiers[0].reserve, 45);
    assert!(!m.soldiers[0].reloading());
    // Reloading blocks shooting.
    m.overrides[0] = Some(Action {
        reload: true,
        shoot: true,
        ..Action::IDLE
    });
    m.step();
    assert!(m.soldiers[0].reloading());
    m.overrides[0] = Some(shoot());
    let ev = run_collect(&mut m, 60);
    assert!(!ev.iter().any(|e| matches!(e, Event::ShotFired { .. })));
}

#[test]
fn dry_fire_clicks_at_most_every_half_second() {
    let c = cfg(1);
    let map = map();
    let mut m = scene(&c, &map, &[(5.5, 12.5, -90.0), (15.5, 15.5, 0.0)]);
    m.soldiers[0].mag = 0;
    m.overrides[0] = Some(shoot());
    let ev = run_collect(&mut m, 60);
    let clicks = ev
        .iter()
        .filter(|e| matches!(e, Event::DryFire { .. }))
        .count();
    assert_eq!(clicks, 2);
    assert!(!ev.iter().any(|e| matches!(e, Event::ShotFired { .. })));
}

#[test]
fn reload_arithmetic_and_timing() {
    let c = cfg(1);
    let map = map();
    let mut m = scene(&c, &map, &[(5.5, 12.5, 0.0), (15.5, 15.5, 0.0)]);
    m.soldiers[0].mag = 3;
    m.overrides[0] = Some(Action {
        reload: true,
        ..Action::IDLE
    });
    let ev = run_collect(&mut m, 1);
    assert!(ev.iter().any(|e| matches!(e, Event::ReloadStart { soldier: 0, duration } if (*duration - 1.8).abs() < 1e-6)));
    m.overrides[0] = Some(Action::IDLE);
    // 1.8 s = 108 ticks; the timer starts advancing on the tick after the reload starts.
    let ev = run_collect(&mut m, 107);
    assert!(
        !ev.iter().any(|e| matches!(e, Event::ReloadEnd { .. })),
        "too early"
    );
    let ev = run_collect(&mut m, 2);
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::ReloadEnd {
            soldier: 0,
            mag: 15
        }
    )));
    assert_eq!((m.soldiers[0].mag, m.soldiers[0].reserve), (15, 33));
    // Full magazine: reload refused.
    m.overrides[0] = Some(Action {
        reload: true,
        ..Action::IDLE
    });
    m.step();
    assert!(!m.soldiers[0].reloading());
    // Empty reload uses the longer time and is limited by reserve.
    m.soldiers[0].mag = 0;
    m.soldiers[0].reserve = 5;
    let ev = run_collect(&mut m, 1);
    assert!(ev.iter().any(
        |e| matches!(e, Event::ReloadStart { duration, .. } if (*duration - 2.2).abs() < 1e-6)
    ));
    m.overrides[0] = Some(Action::IDLE);
    run_collect(&mut m, 140);
    assert_eq!((m.soldiers[0].mag, m.soldiers[0].reserve), (5, 0));
    // No reserve: cannot reload.
    m.soldiers[0].mag = 2;
    m.overrides[0] = Some(Action {
        reload: true,
        ..Action::IDLE
    });
    m.step();
    assert!(!m.soldiers[0].reloading());
}

#[test]
fn sprinting_pauses_reload() {
    let c = cfg(1);
    let map = map();
    let mut m = scene(&c, &map, &[(3.5, 12.5, 0.0), (15.5, 15.5, 180.0)]);
    m.soldiers[0].mag = 0;
    m.overrides[0] = Some(Action {
        reload: true,
        ..Action::IDLE
    });
    m.step();
    let t0 = m.soldiers[0].reload_timer;
    m.overrides[0] = Some(Action {
        forward: 1.0,
        sprint: true,
        ..Action::IDLE
    });
    run_collect(&mut m, 30);
    assert_eq!(
        m.soldiers[0].reload_timer, t0,
        "timer paused while sprinting"
    );
    // Sprinting cannot start a reload either.
    let mut m = scene(&c, &map, &[(3.5, 12.5, 0.0), (15.5, 15.5, 180.0)]);
    m.soldiers[0].mag = 0;
    m.overrides[0] = Some(Action {
        reload: true,
        forward: 1.0,
        sprint: true,
        ..Action::IDLE
    });
    m.step();
    assert!(!m.soldiers[0].reloading());
}

#[test]
fn chamber_plus_one_mode() {
    let mut c = cfg(1);
    c.weapon.chamber_plus_one = true;
    let map = map();
    let mut m = scene(&c, &map, &[(5.5, 12.5, 0.0), (15.5, 15.5, 0.0)]);
    assert_eq!(m.soldiers[0].mag, 16);
    m.soldiers[0].mag = 4;
    m.overrides[0] = Some(Action {
        reload: true,
        ..Action::IDLE
    });
    run_collect(&mut m, 1);
    m.overrides[0] = Some(Action::IDLE);
    run_collect(&mut m, 120);
    assert_eq!(m.soldiers[0].mag, 16);
}

#[test]
fn spread_statistics() {
    for (moving, expect_deg) in [(false, 0.8f32), (true, 2.0f32)] {
        let mut c = cfg(1);
        c.weapon.recoil_per_shot_deg = 0.0;
        let map = map();
        let mut errs = Vec::new();
        let mut seed = 0;
        while errs.len() < 4000 {
            seed += 1;
            let mut m = Match::new(&c, &map, seed, [Controller::External, Controller::External]);
            m.emit_events = true;
            m.soldiers[0].pos = Vec2::new(5.5, 9.5);
            m.soldiers[0].heading = 0.3;
            m.soldiers[1].pos = Vec2::new(15.5, 17.5);
            m.overrides[0] = Some(if moving {
                Action {
                    shoot: true,
                    strafe: 1.0,
                    ..Action::IDLE
                }
            } else {
                shoot()
            });
            m.overrides[1] = Some(Action::IDLE);
            for _ in 0..36 {
                m.step();
                for e in &m.events {
                    if let Event::ShotFired { angle, .. } = e {
                        errs.push(angle - m.soldiers[0].heading);
                    }
                }
            }
        }
        let n = errs.len() as f32;
        let mean = errs.iter().sum::<f32>() / n;
        let sd = (errs.iter().map(|e| (e - mean).powi(2)).sum::<f32>() / n).sqrt();
        assert!(mean.to_degrees().abs() < 0.1, "mean {}", mean.to_degrees());
        assert!(
            (sd.to_degrees() - expect_deg).abs() < expect_deg * 0.06,
            "moving {moving}: sd {}",
            sd.to_degrees()
        );
    }
}

#[test]
fn recoil_bloom_grows_and_recovers() {
    let map = map();
    // Without recovery, 15 shots x 1.5° would be 22.5°: capped at 6°.
    let mut c0 = cfg(1);
    c0.weapon.recoil_recovery_dps = 0.0;
    let mut m = scene(&c0, &map, &[(5.5, 12.5, -90.0), (15.5, 15.5, 0.0)]);
    m.overrides[0] = Some(shoot());
    run_collect(&mut m, 60 * 3 + 1);
    assert!(
        (m.soldiers[0].recoil_bloom.to_degrees() - 6.0).abs() < 1e-3,
        "capped at 6°"
    );
    // With the default 6°/s recovery: 10 shots in 1.8 s => 15° - 10.8° = 4.2°.
    let c = cfg(1);
    let mut m = scene(&c, &map, &[(5.5, 12.5, -90.0), (15.5, 15.5, 0.0)]);
    m.overrides[0] = Some(shoot());
    run_collect(&mut m, 109);
    assert_eq!(m.soldiers[0].stats.shots, 10);
    assert!(
        (m.soldiers[0].recoil_bloom.to_degrees() - 4.2).abs() < 0.2,
        "{}",
        m.soldiers[0].recoil_bloom.to_degrees()
    );
    m.overrides[0] = Some(Action::IDLE);
    run_collect(&mut m, 60);
    assert!(m.soldiers[0].recoil_bloom.to_degrees() < 0.5);
}

#[test]
fn bullets_cannot_tunnel_through_one_tile_wall() {
    let c = precise(1);
    let map = map();
    // Shooter at x=8.5 left of the wall column 10 (rows 2..=6), target right of it.
    let mut m = scene(&c, &map, &[(8.5, 4.5, 0.0), (11.5, 4.5, 180.0)]);
    m.overrides[0] = Some(shoot());
    let ev = run_collect(&mut m, 120);
    let walls = ev
        .iter()
        .filter(|e| matches!(e, Event::BulletHitWall { .. }))
        .count();
    assert!(walls >= 9);
    assert!(!ev
        .iter()
        .any(|e| matches!(e, Event::BulletHitSoldier { .. })));
    assert_eq!(m.soldiers[1].hp, 100.0);
    for e in &ev {
        if let Event::BulletHitWall { pos, face, .. } = e {
            assert!(
                (pos.x - 10.0).abs() < 1e-3,
                "impact on the west face at x=10, got {pos:?}"
            );
            assert_eq!(*face, 3);
        }
    }
}

#[test]
fn bullets_cannot_tunnel_through_soldier() {
    // Target 2 m away: a bullet moves 6 m per tick, swept test must still hit.
    let c = precise(1);
    let map = map();
    let mut m = scene(&c, &map, &[(4.5, 12.5, 0.0), (6.5, 12.5, 180.0)]);
    m.overrides[0] = Some(shoot());
    let ev = run_collect(&mut m, 1);
    assert!(ev
        .iter()
        .any(|e| matches!(e, Event::BulletHitSoldier { target: 1, .. })));
    assert!(m.soldiers[1].hp < 100.0 || !m.soldiers[1].alive);
}

#[test]
fn earliest_hit_wins_and_friendly_fire_toggle() {
    let map = map();
    // Blue 0 shoots east through Blue 1 (teammate) toward Red 2.
    let place = [
        (4.5, 14.5, 0.0),
        (7.5, 14.5, 0.0),
        (12.5, 14.5, 180.0),
        (12.5, 2.5, 0.0),
    ];
    let c = precise(2);
    let mut m = scene(&c, &map, &place);
    m.overrides[0] = Some(shoot());
    let ev = run_collect(&mut m, 1);
    assert!(
        ev.iter()
            .any(|e| matches!(e, Event::BulletHitSoldier { target: 1, .. })),
        "nearer teammate is hit first"
    );
    assert_eq!(m.soldiers[2].hp, 100.0);
    assert!(
        m.soldiers[0].stats.friendly_hits == 1 && m.soldiers[0].stats.friendly_damage_dealt > 0.0
    );

    let mut c2 = precise(2);
    c2.bullets.friendly_fire = false;
    let mut m = scene(&c2, &map, &place);
    m.overrides[0] = Some(shoot());
    let ev = run_collect(&mut m, 2);
    assert!(
        ev.iter()
            .any(|e| matches!(e, Event::BulletHitSoldier { target: 2, .. })),
        "passes teammate when FF is off"
    );
    assert_eq!(m.soldiers[1].hp, 100.0);
}

#[test]
fn wall_in_front_of_soldier_blocks() {
    let c = precise(1);
    let map = map();
    let mut m = scene(&c, &map, &[(10.5, 9.5, -90.0), (10.5, 1.5, 90.0)]);
    // Wall column 10 rows 2..=6 is between them.
    m.overrides[0] = Some(shoot());
    let ev = run_collect(&mut m, 1);
    assert!(ev
        .iter()
        .any(|e| matches!(e, Event::BulletHitWall { face: 2, .. })));
    assert_eq!(m.soldiers[1].hp, 100.0);
}

#[test]
fn shooter_never_hits_self() {
    let c = cfg(1);
    let map = map();
    for seed in 0..50u64 {
        let mut m = Match::new(&c, &map, seed, [Controller::External, Controller::External]);
        m.soldiers[0].pos = Vec2::new(1.3, 1.3); // pressed into a corner
        m.soldiers[0].heading = (seed as f32) * 0.7;
        m.soldiers[1].pos = Vec2::new(17.5, 17.5);
        m.overrides[0] = Some(Action {
            shoot: true,
            turn: 1.0,
            ..Action::IDLE
        });
        m.overrides[1] = Some(Action::IDLE);
        for _ in 0..240 {
            m.step();
        }
        assert_eq!(m.soldiers[0].hp, 100.0);
        assert_eq!(m.soldiers[0].stats.damage_taken, 0.0);
    }
}

#[test]
fn muzzle_inside_wall_impacts_immediately() {
    let c = precise(1);
    let map = map();
    // Facing the wall column 10 from x = 9.75 (touching): muzzle at 10.1 is inside the wall.
    let mut m = scene(&c, &map, &[(9.75, 4.5, 0.0), (15.5, 15.5, 0.0)]);
    m.overrides[0] = Some(shoot());
    let ev = run_collect(&mut m, 1);
    assert!(ev.iter().any(|e| matches!(e, Event::ShotFired { .. })));
    assert!(ev
        .iter()
        .any(|e| matches!(e, Event::BulletHitWall { pos, .. } if (pos.x - 10.0).abs() < 1e-3)));
    assert!(m.bullets.is_empty());
}

#[test]
fn kill_attribution_and_elimination() {
    let c = precise(1);
    let map = map();
    let mut m = scene(&c, &map, &[(4.5, 12.5, 0.0), (9.5, 12.5, 180.0)]);
    m.overrides[0] = Some(shoot());
    let ev = run_collect(&mut m, 600);
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::Kill {
            killer: 0,
            victim: 1,
            friendly: false
        }
    )));
    let r = m.result.unwrap();
    assert_eq!(r.winner, Some(0));
    assert_eq!(r.reason, EndReason::Elimination);
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::MatchEnd {
            winner: 0,
            reason: 0
        }
    )));
    let st = m.team_stats(0);
    assert_eq!(st.kills, 1);
    assert_eq!(st.survivors, 1);
    assert!(st.hits >= 1 && st.shots >= st.hits);
    assert!((st.accuracy - st.hits as f32 / st.shots as f32).abs() < 1e-6);
    assert!(
        st.damage_dealt <= 100.0 + 1e-3,
        "damage is capped at remaining HP"
    );
    assert!(st.first_kill_s.is_some());
    assert_eq!(m.team_stats(1).deaths, 1);
    assert!(!m.soldiers[1].alive);
}

#[test]
fn simultaneous_kill_is_a_draw() {
    let c = precise(1);
    let map = map();
    let mut m = scene(&c, &map, &[(4.5, 12.5, 0.0), (9.5, 12.5, 180.0)]);
    m.soldiers[0].hp = 1.0;
    m.soldiers[1].hp = 1.0;
    m.overrides[0] = Some(shoot());
    m.overrides[1] = Some(shoot());
    run_collect(&mut m, 1);
    assert!(!m.soldiers[0].alive && !m.soldiers[1].alive);
    let r = m.result.unwrap();
    assert_eq!(r.winner, None);
    assert_eq!(r.reason, EndReason::Draw);
    assert_eq!(m.soldiers[0].stats.kills, 1);
    assert_eq!(m.soldiers[1].stats.kills, 1);
}

#[test]
fn friendly_kill_recorded() {
    let c = precise(2);
    let map = map();
    let mut m = scene(
        &c,
        &map,
        &[
            (4.5, 14.5, 0.0),
            (7.5, 14.5, 0.0),
            (15.5, 3.5, 180.0),
            (15.5, 2.5, 180.0),
        ],
    );
    m.soldiers[1].hp = 1.0;
    m.overrides[0] = Some(shoot());
    let ev = run_collect(&mut m, 1);
    assert!(ev.iter().any(|e| matches!(
        e,
        Event::Kill {
            killer: 0,
            victim: 1,
            friendly: true
        }
    )));
    assert_eq!(m.soldiers[0].stats.friendly_kills, 1);
    assert_eq!(m.team_stats(0).friendly_kills, 1);
}

#[test]
fn timeout_results() {
    let mut c = cfg(2);
    c.match_.max_duration_s = 1.0;
    let map = map();
    let place = [
        (3.5, 3.5, 0.0),
        (3.5, 6.5, 0.0),
        (16.5, 3.5, 180.0),
        (16.5, 15.5, 180.0),
    ];
    // Equal counts and HP: draw.
    let mut m = scene(&c, &map, &place);
    let r = m.run();
    assert_eq!(
        (r.winner, r.reason, r.end_tick),
        (None, EndReason::Draw, 60)
    );
    // Fewer survivors loses.
    let mut m = scene(&c, &map, &place);
    m.soldiers[3].alive = false;
    let r = m.run();
    assert_eq!((r.winner, r.reason), (Some(0), EndReason::TimeoutCount));
    // Equal counts, more HP wins; within 1 HP is a draw.
    let mut m = scene(&c, &map, &place);
    m.soldiers[0].hp = 50.0;
    let r = m.run();
    assert_eq!((r.winner, r.reason), (Some(1), EndReason::TimeoutHp));
    let mut m = scene(&c, &map, &place);
    m.soldiers[0].hp = 99.5;
    assert_eq!(m.run().reason, EndReason::Draw);
}

#[test]
fn random_matches_have_consistent_statistics() {
    use cqc_core::map::gen::generate;
    use cqc_core::rng::Rng;
    let mut c = Config::default();
    c.map.grid_size = 30;
    for seed in 0..20u64 {
        let map = generate(&c, seed);
        let mut m = Match::new(
            &c,
            &map,
            seed,
            [
                Controller::Random(Rng::new(seed)),
                Controller::Random(Rng::new(!seed)),
            ],
        );
        let r = m.run();
        assert!(r.end_tick <= m.p.max_ticks);
        let (a, b) = (m.team_stats(0), m.team_stats(1));
        assert_eq!(
            a.kills + a.friendly_kills + b.kills + b.friendly_kills,
            a.deaths + b.deaths
        );
        assert!(a.hits <= a.shots && b.hits <= b.shots);
        assert!(
            (a.damage_taken + b.damage_taken
                - (a.damage_dealt + b.damage_dealt + a.friendly_damage + b.friendly_damage))
                .abs()
                < 1e-2
        );
        assert_eq!(a.survivors as usize, m.alive_count(0));
        if let Some(w) = r.winner {
            assert!(m.alive_count(w) >= m.alive_count(1 - w));
        }
    }
}
