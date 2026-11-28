//! SPEC 20.1 Replay: writer output parses back to the same data; the golden sample is
//! byte-for-byte stable (DATA-01, DATA-02, TST-02).

use cqc_core::config::Config;
use cqc_core::controller::ControllerSpec;
use cqc_core::map::gen::generate;
use cqc_core::match_runner::Match;
use cqc_core::params::Params;
use cqc_core::replay::reader::{parse, ReplayEvent};
use cqc_core::replay::{gzip, ReplayMeta, ReplayRecorder, TeamInfo};
use std::path::Path;
use std::process::Command;

fn root() -> &'static Path {
    Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../.."))
}

#[test]
fn golden_sample_is_byte_for_byte_stable() {
    let tmp = std::env::temp_dir().join(format!("cqc-golden-{}.cqr", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_cqc-sim"))
        .current_dir(root().join("sim"))
        .args([
            "match",
            "--a",
            "random-genome:5",
            "--b",
            "baseline",
            "--seed",
            "5",
            "--config",
            "configs/sample.toml",
            "--replay",
        ])
        .arg(&tmp)
        .args([
            "--created-utc",
            "2026-11-26T00:00:00Z",
            "--run-name",
            "sample",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let fresh = std::fs::read(&tmp).unwrap();
    let golden = std::fs::read(root().join("schemas/sample.cqr")).unwrap();
    assert!(
        fresh == golden,
        "schemas/sample.cqr differs from a fresh recording. If the change is intentional, run scripts/make_sample_replay.sh"
    );
    // The viz copy must match too.
    let viz = std::fs::read(root().join("viz/public/replays/sample.cqr")).unwrap();
    assert!(viz == golden, "viz/public/replays/sample.cqr is stale");
}

#[test]
fn golden_summary_matches_sample() {
    let tmp = std::env::temp_dir().join(format!("cqc-summary-{}.json", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_cqc-sim"))
        .arg("replay-to-json")
        .arg(root().join("schemas/sample.cqr"))
        .arg("--summary")
        .arg("--out")
        .arg(&tmp)
        .output()
        .unwrap();
    assert!(out.status.success());
    let a: serde_json::Value = serde_json::from_slice(&std::fs::read(&tmp).unwrap()).unwrap();
    let b: serde_json::Value =
        serde_json::from_slice(&std::fs::read(root().join("schemas/sample.summary.json")).unwrap())
            .unwrap();
    assert_eq!(a, b);
}

#[test]
fn writer_output_parses_back_to_the_same_data() {
    let mut cfg = Config::default();
    cfg.map.grid_size = 30;
    let map = generate(&cfg, 4);
    let p = Params::new(&cfg);
    let mut m = Match::new(
        &cfg,
        &map,
        4,
        [
            ControllerSpec::Baseline.build(&cfg, &p, 4, 0),
            ControllerSpec::Random.build(&cfg, &p, 4, 1),
        ],
    );
    let meta = ReplayMeta {
        run: "t".into(),
        created_utc: "2026-01-01T00:00:00Z".into(),
        match_seed: 4,
        map_seed: 4,
        teams: [TeamInfo::new(0, "baseline"), TeamInfo::new(1, "random")],
        debug_channel: true,
        extra: serde_json::json!({}),
    };
    let mut rec = ReplayRecorder::new(&cfg, &m, meta);
    // Record while keeping our own copy of the true state for comparison.
    type Pose = (f32, f32, f32, bool);
    let mut truth: Vec<(u32, Vec<Pose>, usize)> = Vec::new();
    use cqc_core::replay::Recorder;
    m.emit_events = true;
    rec.frame(&m);
    truth.push((
        0,
        m.soldiers
            .iter()
            .map(|s| (s.pos.x, s.pos.y, s.heading, s.alive))
            .collect(),
        0,
    ));
    loop {
        let done = m.step();
        rec.frame(&m);
        truth.push((
            m.tick,
            m.soldiers
                .iter()
                .map(|s| (s.pos.x, s.pos.y, s.heading, s.alive))
                .collect(),
            m.events.len(),
        ));
        if done {
            break;
        }
    }
    let raw = rec.finish(&m);
    let r = parse(&gzip(&raw)).unwrap();
    assert_eq!(r.frames.len(), truth.len());
    let unit = r.header["position_unit_m"].as_f64().unwrap() as f32;
    for (f, (tick, sold, ne)) in r.frames.iter().zip(&truth) {
        assert_eq!(f.tick, *tick);
        assert_eq!(f.events.len(), *ne);
        for (rec, (x, y, h, alive)) in f.soldiers.iter().zip(sold) {
            assert!((rec.x - x).abs() <= unit * 0.51 && (rec.y - y).abs() <= unit * 0.51);
            let dh = (rec.heading - h).abs();
            assert!(dh < 1e-3 || (dh - std::f32::consts::TAU).abs() < 1e-3);
            assert_eq!(rec.flags & 1 == 1, *alive);
        }
        if f.tick % 4 == 1 {
            assert!(
                !f.debug.is_empty(),
                "debug records on frames after brain ticks"
            );
        }
    }
    assert_eq!(r.header["result"]["end_tick"], m.result.unwrap().end_tick);
    assert!(matches!(
        r.frames.last().unwrap().events.last(),
        Some(ReplayEvent::MatchEnd { .. })
    ));
    // Every hit/wall event refers to a bullet fired earlier.
    let mut fired = std::collections::HashSet::new();
    for f in &r.frames {
        for e in &f.events {
            match e {
                ReplayEvent::ShotFired { bullet, .. } => {
                    fired.insert(*bullet);
                }
                ReplayEvent::BulletHitWall { bullet, .. }
                | ReplayEvent::BulletHitSoldier { bullet, .. }
                | ReplayEvent::BulletExpired { bullet } => {
                    assert!(fired.contains(bullet));
                }
                _ => {}
            }
        }
    }
}

#[test]
fn reader_skips_unknown_events_and_rejects_bad_files() {
    // Build a minimal replay by hand: 1 frame, 1 unknown event, 0 debug.
    let header = serde_json::json!({"soldiers_per_team": 1, "position_unit_m": 0.001, "debug_channel": {"inputs": 0, "outputs": 0}});
    let hb = serde_json::to_vec(&header).unwrap();
    let mut b = Vec::new();
    b.extend_from_slice(b"CQCR");
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&(hb.len() as u32).to_le_bytes());
    b.extend_from_slice(&hb);
    b.extend_from_slice(&1u32.to_le_bytes());
    b.extend_from_slice(&7u32.to_le_bytes()); // tick
    b.extend_from_slice(&[0u8; 24]); // two soldiers
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&[200, 3, 9, 9, 9]); // unknown type 200 with 3 payload bytes
    b.push(0);
    let r = parse(&b).unwrap();
    assert_eq!(r.frames[0].tick, 7);
    assert_eq!(
        r.frames[0].events,
        vec![ReplayEvent::Unknown { code: 200, len: 3 }]
    );
    let mut bad = b.clone();
    bad[4] = 2;
    assert!(parse(&bad).unwrap_err().contains("version"));
    assert!(parse(b"NOPE").is_err());
    assert!(parse(&b[..b.len() - 3]).is_err());
}

#[test]
fn match_command_and_replay_info() {
    let tmp = std::env::temp_dir().join(format!("cqc-m-{}.cqr", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_cqc-sim"))
        .args([
            "match", "--a", "baseline", "--b", "dummy", "--seed", "9", "--replay",
        ])
        .arg(&tmp)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let info = Command::new(env!("CARGO_BIN_EXE_cqc-sim"))
        .arg("replay-info")
        .arg(&tmp)
        .output()
        .unwrap();
    assert!(info.status.success());
    let s = String::from_utf8_lossy(&info.stdout);
    assert!(s.contains("\"format\": \"cqc-replay\"") && s.contains("frames:"));
    // A 100 m arena uses 2 mm position units.
    assert!(s.contains("\"position_unit_m\": 0.002"));
    let bad = Command::new(env!("CARGO_BIN_EXE_cqc-sim"))
        .args(["match", "--a", "nosuch.json", "--b", "dummy"])
        .output()
        .unwrap();
    assert!(!bad.status.success());
}

#[test]
fn large_army_golden_sample_is_byte_for_byte_stable_and_has_wide_heard_by_lists() {
    let tmp = std::env::temp_dir().join(format!("cqc-golden-large-{}.cqr", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_cqc-sim"))
        .current_dir(root().join("sim"))
        .args([
            "match",
            "--a",
            "random-genome:5",
            "--b",
            "baseline",
            "--seed",
            "5",
            "--config",
            "configs/sample_large.toml",
            "--replay",
        ])
        .arg(&tmp)
        .args([
            "--created-utc",
            "2026-11-26T00:00:00Z",
            "--run-name",
            "sample_large",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let fresh = std::fs::read(&tmp).unwrap();
    let golden = std::fs::read(root().join("schemas/sample_large.cqr")).unwrap();
    assert!(fresh == golden, "schemas/sample_large.cqr differs from a fresh recording; run scripts/make_sample_replay.sh if intended");
    assert!(
        std::fs::read(root().join("viz/public/replays/sample_large.cqr")).unwrap() == golden,
        "viz copy is stale"
    );
    let r = parse(&golden).unwrap();
    assert_eq!(r.header["soldiers_per_team"], 40);
    assert_eq!(r.frames[0].soldiers.len(), 80);
    let widest = r
        .frames
        .iter()
        .flat_map(|f| f.events.iter())
        .filter_map(|e| match e {
            ReplayEvent::Command { heard_by, .. } => heard_by.iter().max().copied(),
            _ => None,
        })
        .max()
        .expect("commands were sent");
    assert!(
        widest >= 32,
        "some listener has an id beyond 31 (max {widest})"
    );
    // Summary matches the checked-in one.
    let sum = std::env::temp_dir().join(format!("cqc-large-summary-{}.json", std::process::id()));
    let out = Command::new(env!("CARGO_BIN_EXE_cqc-sim"))
        .arg("replay-to-json")
        .arg(root().join("schemas/sample_large.cqr"))
        .arg("--summary")
        .arg("--out")
        .arg(&sum)
        .output()
        .unwrap();
    assert!(out.status.success());
    let a: serde_json::Value = serde_json::from_slice(&std::fs::read(&sum).unwrap()).unwrap();
    let b: serde_json::Value = serde_json::from_slice(
        &std::fs::read(root().join("schemas/sample_large.summary.json")).unwrap(),
    )
    .unwrap();
    assert_eq!(a, b);
}
