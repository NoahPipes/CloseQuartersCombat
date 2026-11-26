//! M6/M7: training run layout, generation log, replay sampling, checkpoints, resume equivalence
//! (HPC-04), signals (HPC-02), time budget (HPC-01).

use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("cqc-train-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

const TINY: &str = r#"
[run]
name = "tiny"
seed = 77
checkpoint_every_minutes = 0
keep_checkpoints = 3

[map]
grid_size = 24

[match]
soldiers_per_team = 4
max_duration_s = 6

[ga]
population = 6
rounds = 1
hof_matches = 2
hof_every = 1
hof_size = 3
benchmark_every = 2
benchmark_matches = 2
champion_every = 2

[replay]
every = 2
"#;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_cqc-sim"))
}

fn run_ok(c: &mut Command) -> String {
    let out = c.output().unwrap();
    assert!(
        out.status.success(),
        "stdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn log_lines(dir: &Path) -> Vec<Value> {
    std::fs::read_to_string(dir.join("generations.jsonl"))
        .unwrap()
        .lines()
        .map(|l| {
            let mut v: Value = serde_json::from_str(l).unwrap();
            v.as_object_mut().unwrap().remove("wall_time_s");
            v
        })
        .collect()
}

fn setup(name: &str) -> (PathBuf, PathBuf) {
    let d = tmp(name);
    let cfg = d.join("tiny.toml");
    std::fs::write(&cfg, TINY).unwrap();
    (d, cfg)
}

#[test]
fn run_layout_and_log_fields() {
    let (d, cfg) = setup("layout");
    let run = d.join("run");
    run_ok(
        bin()
            .args([
                "train",
                "--threads",
                "2",
                "--generations",
                "4",
                "--quiet",
                "--config",
            ])
            .arg(&cfg)
            .arg("--out")
            .arg(&run),
    );
    for p in [
        "config.toml",
        "run.json",
        "generations.jsonl",
        "checkpoints/latest.txt",
        "hof/hof.bin",
        "replays/index.json",
        "champions/g000000_best.json",
        "champions/g000002_best.json",
        "replays/g000002_best_vs_baseline.cqr",
    ] {
        assert!(run.join(p).exists(), "missing {p}");
    }
    assert!(std::fs::read_dir(run.join("logs")).unwrap().count() >= 1);
    let lines = log_lines(&run);
    assert_eq!(lines.len(), 4);
    for (g, l) in lines.iter().enumerate() {
        assert_eq!(l["generation"], g as u64);
        for k in [
            "matches",
            "fitness_best",
            "fitness_mean",
            "fitness_median",
            "fitness_std",
            "terms_mean",
            "terms_best",
            "win_rate_vs_baseline",
            "win_rate_vs_hof",
            "avg_match_duration_s",
            "timeout_fraction",
            "accuracy_mean",
            "friendly_fire_mean",
            "commands_per_match",
            "sigma_mean",
            "elite_turnover",
            "best_genome_id",
            "best_genome_age",
        ] {
            assert!(l.get(k).is_some(), "missing {k}");
        }
        assert_eq!(l["win_rate_vs_baseline"].is_null(), g % 2 == 1);
        assert_eq!(
            l["win_rate_vs_hof"].is_null(),
            g == 0,
            "HoF matches start after the first champion is added"
        );
        // 6 genomes x 1 round = 6 matches (+ HoF 12 + benchmark 2).
        let expect = 6 + if g > 0 { 12 } else { 0 } + if g % 2 == 0 { 2 } else { 0 };
        assert_eq!(l["matches"], expect);
    }
    let idx: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("replays/index.json")).unwrap())
            .unwrap();
    assert_eq!(idx["replays"].as_array().unwrap().len(), 6);
    let rj: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("run.json")).unwrap()).unwrap();
    assert_eq!(rj["master_seed"], 77);
    assert_eq!(rj["sessions"].as_array().unwrap().len(), 1);
    assert_eq!(rj["sessions"][0]["end_generation"], 4);
    // Replays parse.
    run_ok(
        bin()
            .arg("replay-info")
            .arg(run.join("replays/g000002_best_vs_second.cqr")),
    );
    // Refuses to overwrite a run.
    assert!(!bin()
        .args(["train", "--quiet", "--config"])
        .arg(&cfg)
        .arg("--out")
        .arg(&run)
        .output()
        .unwrap()
        .status
        .success());
    // Export and tournament.
    let champ = d.join("champs");
    std::fs::create_dir_all(&champ).unwrap();
    run_ok(
        bin()
            .arg("export-champion")
            .arg(&run)
            .args(["--generation", "latest", "--out"])
            .arg(champ.join("latest.json")),
    );
    run_ok(
        bin()
            .arg("export-champion")
            .arg(&run)
            .args(["--generation", "2", "--out"])
            .arg(champ.join("g2.json")),
    );
    let t = run_ok(
        bin()
            .arg("tournament")
            .arg("--genomes")
            .arg(&champ)
            .args(["--matches", "2", "--baseline", "--config"])
            .arg(&cfg),
    );
    assert!(t.contains("baseline") && t.contains("overall"));
}

#[test]
fn interrupt_and_resume_equals_uninterrupted_run() {
    let (d, cfg) = setup("resume");
    let a = d.join("a");
    let b = d.join("b");
    run_ok(
        bin()
            .args([
                "train",
                "--threads",
                "2",
                "--generations",
                "6",
                "--quiet",
                "--config",
            ])
            .arg(&cfg)
            .arg("--out")
            .arg(&a),
    );
    run_ok(
        bin()
            .args([
                "train",
                "--threads",
                "1",
                "--generations",
                "3",
                "--quiet",
                "--config",
            ])
            .arg(&cfg)
            .arg("--out")
            .arg(&b),
    );
    // Simulate lost work: remove the final checkpoint so resume falls back to an older one and the
    // generation log has lines past the checkpoint that must be recomputed.
    let ck = b.join("checkpoints");
    let latest = std::fs::read_to_string(ck.join("latest.txt")).unwrap();
    std::fs::remove_file(ck.join(latest.trim())).unwrap();
    run_ok(
        bin()
            .arg("resume")
            .arg(&b)
            .args(["--threads", "3", "--generations", "6", "--quiet"]),
    );
    assert_eq!(log_lines(&a), log_lines(&b));
    let rj: Value =
        serde_json::from_str(&std::fs::read_to_string(b.join("run.json")).unwrap()).unwrap();
    assert_eq!(rj["sessions"].as_array().unwrap().len(), 2);
    // Final populations are identical too.
    let pa = std::fs::read(a.join("checkpoints/ckpt_g000006.bin")).unwrap();
    let pb = std::fs::read(b.join("checkpoints/ckpt_g000006.bin")).unwrap();
    let ca = cqc_sim::checkpoint::decode(&pa).unwrap();
    let cb = cqc_sim::checkpoint::decode(&pb).unwrap();
    assert_eq!(ca.state.population, cb.state.population);
    assert_eq!(ca.state.hof.members, cb.state.hof.members);
    // The next resumed session records the end-of-session replay against the previous session's best.
    run_ok(
        bin()
            .arg("resume")
            .arg(&b)
            .args(["--generations", "7", "--quiet"]),
    );
    let idx = std::fs::read_to_string(b.join("replays/index.json")).unwrap();
    assert!(idx.contains("session_best_vs_previous"));
}

#[test]
fn config_change_requires_flag() {
    let (d, cfg) = setup("cfgchange");
    let run = d.join("run");
    run_ok(
        bin()
            .args(["train", "--generations", "1", "--quiet", "--config"])
            .arg(&cfg)
            .arg("--out")
            .arg(&run),
    );
    let changed = d.join("changed.toml");
    std::fs::write(&changed, TINY.replace("rounds = 1", "rounds = 2")).unwrap();
    let out = bin()
        .arg("resume")
        .arg(&run)
        .arg("--config")
        .arg(&changed)
        .args(["--generations", "2", "--quiet"])
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("ga.rounds"));
    run_ok(
        bin()
            .arg("resume")
            .arg(&run)
            .arg("--config")
            .arg(&changed)
            .args(["--generations", "2", "--quiet", "--allow-config-change"]),
    );
    let logs: String = std::fs::read_dir(run.join("logs"))
        .unwrap()
        .map(|e| std::fs::read_to_string(e.unwrap().path()).unwrap())
        .collect();
    assert!(logs.contains("config change: ga.rounds"));
}

#[test]
fn time_budget_stops_cleanly() {
    let (d, cfg) = setup("budget");
    let run = d.join("run");
    let t0 = std::time::Instant::now();
    run_ok(
        bin()
            .args(["train", "--time-budget", "3s", "--quiet", "--config"])
            .arg(&cfg)
            .arg("--out")
            .arg(&run),
    );
    assert!(t0.elapsed().as_secs_f64() < 10.0);
    let rj: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("run.json")).unwrap()).unwrap();
    assert_eq!(rj["sessions"][0]["stop_reason"], "TimeBudget");
    assert!(run.join("checkpoints/latest.txt").exists());
}

#[cfg(unix)]
#[test]
fn sigterm_finishes_generation_checkpoints_and_exits_zero() {
    let (d, cfg) = setup("signal");
    let run = d.join("run");
    let mut child = bin()
        .args(["train", "--threads", "1", "--quiet", "--config"])
        .arg(&cfg)
        .arg("--out")
        .arg(&run)
        .spawn()
        .unwrap();
    // Wait until at least one generation has been logged.
    let t0 = std::time::Instant::now();
    while std::fs::read_to_string(run.join("generations.jsonl"))
        .map(|s| s.lines().count())
        .unwrap_or(0)
        < 1
    {
        assert!(t0.elapsed().as_secs() < 60, "training did not start");
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let pid = child.id().to_string();
    assert!(Command::new("kill")
        .args(["-TERM", &pid])
        .status()
        .unwrap()
        .success());
    let status = child.wait().unwrap();
    assert!(status.success(), "exit status {status:?}");
    let rj: Value =
        serde_json::from_str(&std::fs::read_to_string(run.join("run.json")).unwrap()).unwrap();
    assert_eq!(rj["sessions"][0]["stop_reason"], "Signal");
    let n = log_lines(&run).len() as u64;
    assert_eq!(rj["sessions"][0]["end_generation"], n);
    let latest = std::fs::read_to_string(run.join("checkpoints/latest.txt")).unwrap();
    assert_eq!(latest.trim(), format!("ckpt_g{n:06}.bin"));
}
