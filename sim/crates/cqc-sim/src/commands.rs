//! Implementations of the single-match and replay commands (SPEC 18).

use crate::cli::{config_or_default, load_map};
use crate::util::*;
use cqc_core::brain::Genome;
use cqc_core::config::Config;
use cqc_core::controller::ControllerSpec;
use cqc_core::params::Params;
use cqc_core::replay::reader::{parse, Replay, ReplayEvent};
use cqc_core::replay::{gzip, play_match, ReplayMeta, TeamInfo};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::PathBuf;

/// A controller argument: a genome JSON path, `random-genome:SEED`, or `baseline`, `dummy`, `random`.
pub enum CtlArg {
    Genome(Box<Genome>),
    Named(&'static str),
}

pub fn parse_ctl(s: &str, cfg: &Config, p: &Params) -> Result<CtlArg, String> {
    if let Some(seed) = s.strip_prefix("random-genome:") {
        let seed: u64 = seed.parse().map_err(|_| format!("bad seed in '{s}'"))?;
        let mut rng = cqc_core::rng::Rng::new(seed);
        let g = Genome::random(cfg, format!("random-{seed}"), 0, &mut rng);
        return Ok(CtlArg::Genome(Box::new(g)));
    }
    match s {
        "baseline" => Ok(CtlArg::Named("baseline")),
        "dummy" => Ok(CtlArg::Named("dummy")),
        "random" => Ok(CtlArg::Named("random")),
        path => {
            let g = Genome::from_json(&read_string(std::path::Path::new(path))?)?;
            g.check_compatible(p)?;
            Ok(CtlArg::Genome(Box::new(g)))
        }
    }
}

impl CtlArg {
    pub fn spec(&self) -> ControllerSpec<'_> {
        match self {
            CtlArg::Genome(g) => ControllerSpec::Brain(g),
            CtlArg::Named("baseline") => ControllerSpec::Baseline,
            CtlArg::Named("dummy") => ControllerSpec::Dummy,
            CtlArg::Named(_) => ControllerSpec::Random,
        }
    }
    pub fn team_info(&self, team: u8) -> TeamInfo {
        let mut t = TeamInfo::new(team, self.spec().name());
        if let CtlArg::Genome(g) = self {
            t.genome_id = Some(g.id.clone());
            t.generation = Some(g.birth_generation);
            t.fitness = g.fitness;
        }
        t
    }
}

pub struct MatchArgs {
    pub a: String,
    pub b: String,
    pub seed: u64,
    pub map_seed: Option<u64>,
    pub config: Option<PathBuf>,
    pub map_file: Option<PathBuf>,
    pub replay: Option<PathBuf>,
    pub no_debug: bool,
    pub created_utc: Option<String>,
    pub run_name: Option<String>,
}

pub fn cmd_match(a: MatchArgs) -> Result<(), String> {
    let cfg: Config = config_or_default(&a.config)?;
    let map_seed = a.map_seed.unwrap_or(a.seed);
    let map = load_map(&cfg, map_seed, &a.map_file)?;
    let p = Params::new(&cfg);
    let ca = parse_ctl(&a.a, &cfg, &p)?;
    let cb = parse_ctl(&a.b, &cfg, &p)?;
    let meta = a.replay.as_ref().map(|_| ReplayMeta {
        run: a.run_name.clone().unwrap_or_else(|| cfg.run.name.clone()),
        created_utc: a.created_utc.clone().unwrap_or_else(|| utc_iso(unix_now())),
        match_seed: a.seed,
        map_seed,
        teams: [ca.team_info(0), cb.team_info(1)],
        debug_channel: cfg.replay.debug_channel && !a.no_debug,
        extra: json!({ "kind": "match" }),
    });
    let t0 = std::time::Instant::now();
    let out = play_match(&cfg, &map, a.seed, [ca.spec(), cb.spec()], meta);
    let r = out.result;
    println!(
        "result: winner {} reason {} end_tick {} ({:.1} s) in {:.3} s wall",
        r.winner.map_or("draw".to_string(), |w| if w == 0 {
            "Blue".into()
        } else {
            "Red".into()
        }),
        r.reason.name(),
        r.end_tick,
        r.end_tick as f32 / cfg.match_.tick_rate_hz as f32,
        t0.elapsed().as_secs_f64()
    );
    for (t, st) in out.stats.iter().enumerate() {
        println!(
            "  team {t}: kills {} deaths {} shots {} hits {} acc {:.2} dmg {:.0} ff {:.0} survivors {} commands {:?}",
            st.kills, st.deaths, st.shots, st.hits, st.accuracy, st.damage_dealt, st.friendly_damage, st.survivors, st.commands
        );
    }
    if let (Some(path), Some(bytes)) = (&a.replay, &out.replay) {
        let gz = gzip(bytes);
        write_bytes(path, &gz)?;
        println!(
            "wrote {} ({} bytes, {} uncompressed)",
            path.display(),
            gz.len(),
            bytes.len()
        );
    }
    Ok(())
}

pub fn event_counts(r: &Replay) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for f in &r.frames {
        for e in &f.events {
            let name = serde_json::to_value(e).unwrap()["type"]
                .as_str()
                .unwrap_or("?")
                .to_string();
            *m.entry(name).or_insert(0) += 1;
        }
    }
    m
}

pub fn cmd_replay_info(file: PathBuf) -> Result<(), String> {
    let bytes = read_bytes(&file)?;
    let r = parse(&bytes)?;
    let mut h = r.header.clone();
    if let Some(m) = h.get_mut("map") {
        if let Some(rows) = m.get_mut("rows") {
            let n = rows.as_array().map_or(0, |a| a.len());
            *rows = json!(format!("<{n} rows>"));
        }
    }
    for k in ["soldier_stats"] {
        if let Some(obj) = h.as_object_mut() {
            obj.remove(k);
        }
    }
    if let Some(d) = h.get_mut("debug_channel") {
        if let Some(o) = d.as_object_mut() {
            o.remove("input_names");
            o.remove("output_names");
        }
    }
    println!("file: {} ({} bytes)", file.display(), bytes.len());
    println!("format_version: {}", r.format_version);
    println!("header: {}", serde_json::to_string_pretty(&h).unwrap());
    println!(
        "frames: {} (ticks {}..={})",
        r.frames.len(),
        r.frames.first().map_or(0, |f| f.tick),
        r.frames.last().map_or(0, |f| f.tick)
    );
    println!("events: {:?}", event_counts(&r));
    let dbg: usize = r.frames.iter().map(|f| f.debug.len()).sum();
    println!("debug records: {dbg}");
    Ok(())
}

/// Compact summary used by the cross-language format test (DATA-02).
pub fn summary(r: &Replay) -> Value {
    let mut picks: Vec<usize> = vec![0, 1, 2];
    let mut seen = std::collections::BTreeSet::new();
    for (i, f) in r.frames.iter().enumerate() {
        for e in &f.events {
            let name = serde_json::to_value(e).unwrap()["type"]
                .as_str()
                .unwrap_or("?")
                .to_string();
            if seen.insert(name) {
                picks.push(i);
            }
        }
    }
    if let Some(i) = r.frames.iter().position(|f| !f.debug.is_empty()) {
        picks.push(i);
    }
    picks.push(r.frames.len() - 1);
    picks.sort_unstable();
    picks.dedup();
    let kills: Vec<Value> = r
        .frames
        .iter()
        .flat_map(|f| {
            f.events.iter().filter_map(move |e| match e {
                ReplayEvent::Kill { killer, victim, friendly } => Some(json!({"tick": f.tick, "killer": killer, "victim": victim, "friendly": friendly})),
                _ => None,
            })
        })
        .collect();
    json!({
        "header": r.header,
        "frame_count": r.frames.len(),
        "event_counts": event_counts(r),
        "debug_record_count": r.frames.iter().map(|f| f.debug.len()).sum::<usize>(),
        "kills": kills,
        "frames": picks.iter().map(|&i| json!({ "index": i, "frame": r.frames[i] })).collect::<Vec<_>>(),
    })
}

pub fn cmd_replay_to_json(
    file: PathBuf,
    out: Option<PathBuf>,
    summary_only: bool,
) -> Result<(), String> {
    let r = parse(&read_bytes(&file)?)?;
    let v = if summary_only {
        summary(&r)
    } else {
        serde_json::to_value(&r).map_err(|e| e.to_string())?
    };
    let s = serde_json::to_string_pretty(&v).map_err(|e| e.to_string())?;
    match out {
        Some(p) => write_bytes(&p, s.as_bytes()),
        None => {
            println!("{s}");
            Ok(())
        }
    }
}

/// `cqc-sim train` (SPEC 18, 16.1).
pub fn cmd_train(
    config: PathBuf,
    out: PathBuf,
    time_budget: Option<String>,
    threads: Option<usize>,
    generations: Option<u64>,
    quiet: bool,
) -> Result<(), String> {
    use crate::logging::Logger;
    use crate::session::*;
    use crate::train::*;
    let cfg = crate::cli::load_config(&config)?;
    let dir = RunDir::new(&out);
    if dir.generations().exists() || dir.checkpoints().join("latest.txt").exists() {
        return Err(format!(
            "{} already contains a run; use `cqc-sim resume {}`",
            out.display(),
            out.display()
        ));
    }
    dir.create()?;
    write_bytes(&dir.config(), cfg.to_toml_string().as_bytes())?;
    let budget = match &time_budget {
        Some(s) => cqc_core::config::parse_duration(s)?,
        None => cfg.time_budget_secs()?,
    };
    let threads = resolve_threads(threads, &cfg);
    let now = unix_now();
    let sessions =
        vec![json!({ "start_utc": utc_iso(now), "start_generation": 0, "threads": threads })];
    write_run_json(&dir, &cfg, &sessions)?;
    let mut log = Logger::new(Some(
        &dir.logs()
            .join(format!("session_{}.log", utc_file_stamp(now))),
    ));
    log.quiet = quiet;
    log.line(&format!(
        "cqc-sim {} ({}) new training run '{}' in {} with {threads} threads, budget {budget:.0} s",
        cqc_core::SIM_VERSION,
        GIT_HASH,
        cfg.run.name,
        out.display()
    ));
    let stop = crate::signals::StopFlag::install();
    let mut st = TrainState::new(&cfg);
    run_session(
        &cfg,
        &dir,
        &mut st,
        &SessionArgs {
            budget_s: budget,
            threads,
            generations,
            quiet,
        },
        &mut log,
        sessions,
        &stop,
    )?;
    Ok(())
}

/// `cqc-sim resume` (SPEC 16.1; HPC-04): continue from the latest valid checkpoint.
pub fn cmd_resume(
    run: PathBuf,
    time_budget: Option<String>,
    threads: Option<usize>,
    generations: Option<u64>,
    allow_config_change: bool,
    config: Option<PathBuf>,
    quiet: bool,
) -> Result<(), String> {
    use crate::checkpoint;
    use crate::logging::Logger;
    use crate::session::*;
    use crate::train::*;
    let dir = RunDir::new(&run);
    let (ck, path, warnings) = checkpoint::load_latest(&dir.checkpoints())?;
    let ck_cfg =
        Config::from_toml_str(&ck.config_toml).map_err(|e| format!("checkpoint config: {e}"))?;
    let cfg = match &config {
        Some(p) => crate::cli::load_config(p)?,
        None => ck_cfg.clone(),
    };
    let now = unix_now();
    let mut log = Logger::new(Some(
        &dir.logs()
            .join(format!("session_{}.log", utc_file_stamp(now))),
    ));
    log.quiet = quiet;
    for w in &warnings {
        log.line(&format!("warning: {w}"));
    }
    if cfg.hash() != ck.config_hash {
        let changes = cqc_core::config::diff_keys(&ck_cfg, &cfg);
        if !allow_config_change {
            return Err(format!(
                "config differs from the checkpoint ({} keys: {}); pass --allow-config-change to continue anyway",
                changes.len(),
                changes.join(", ")
            ));
        }
        for c in &changes {
            log.line(&format!("config change: {c}"));
        }
        write_bytes(
            &dir.root
                .join(format!("config_from_g{:06}.toml", ck.state.generation)),
            cfg.to_toml_string().as_bytes(),
        )?;
    }
    let dropped = truncate_generation_log(&dir, ck.state.generation)?;
    let budget = match &time_budget {
        Some(s) => cqc_core::config::parse_duration(s)?,
        None => cfg.time_budget_secs()?,
    };
    let threads = resolve_threads(threads, &cfg);
    let mut sessions = read_sessions(&dir);
    sessions.push(json!({ "start_utc": utc_iso(now), "start_generation": ck.state.generation, "threads": threads, "resumed_from": path.file_name().map(|f| f.to_string_lossy().to_string()) }));
    write_run_json(&dir, &cfg, &sessions)?;
    log.line(&format!(
        "cqc-sim {} ({}) resuming '{}' from {} (generation {}), dropped {dropped} stale log lines, {threads} threads, budget {budget:.0} s",
        cqc_core::SIM_VERSION,
        GIT_HASH,
        cfg.run.name,
        path.display(),
        ck.state.generation
    ));
    let stop = crate::signals::StopFlag::install();
    let mut st = ck.state;
    run_session(
        &cfg,
        &dir,
        &mut st,
        &SessionArgs {
            budget_s: budget,
            threads,
            generations,
            quiet,
        },
        &mut log,
        sessions,
        &stop,
    )?;
    Ok(())
}

/// `cqc-sim export-champion DIR --generation G|latest --out g.json`.
pub fn cmd_export_champion(run: PathBuf, generation: String, out: PathBuf) -> Result<(), String> {
    use crate::checkpoint;
    use crate::train::RunDir;
    let dir = RunDir::new(&run);
    let genome = if generation == "latest" {
        let (ck, _, _) = checkpoint::load_latest(&dir.checkpoints())?;
        ck.state
            .last_best
            .ok_or("the latest checkpoint has no evaluated generation yet")?
    } else {
        let g: u64 = generation
            .parse()
            .map_err(|_| format!("bad generation '{generation}' (number or 'latest')"))?;
        let champ = dir.champions().join(format!("g{g:06}_best.json"));
        if champ.exists() {
            Genome::from_json(&read_string(&champ)?)?
        } else {
            let p = dir.checkpoints().join(checkpoint::checkpoint_name(g + 1));
            let ck = checkpoint::decode(&read_bytes(&p).map_err(|_| {
                format!(
                    "no champion file or checkpoint for generation {g} (looked for {} and {})",
                    champ.display(),
                    p.display()
                )
            })?)?;
            ck.state.last_best.ok_or("checkpoint has no best genome")?
        }
    };
    write_bytes(&out, genome.to_json().as_bytes())?;
    println!(
        "exported {} (fitness {:?}) to {}",
        genome.id,
        genome.fitness,
        out.display()
    );
    Ok(())
}

/// `cqc-sim tournament --genomes DIR --matches N`: round robin between saved genomes.
pub fn cmd_tournament(
    genomes: PathBuf,
    matches: usize,
    config: Option<PathBuf>,
    threads: Option<usize>,
    include_baseline: bool,
) -> Result<(), String> {
    use rayon::prelude::*;
    let cfg = config_or_default(&config)?;
    let p = Params::new(&cfg);
    let mut entries: Vec<(String, Option<Genome>)> = Vec::new();
    let mut files: Vec<_> = std::fs::read_dir(&genomes)
        .map_err(|e| format!("cannot read {}: {e}", genomes.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        .collect();
    files.sort();
    for f in files {
        let g = Genome::from_json(&read_string(&f)?)?;
        g.check_compatible(&p)
            .map_err(|e| format!("{}: {e}", f.display()))?;
        entries.push((
            f.file_stem().unwrap().to_string_lossy().to_string(),
            Some(g),
        ));
    }
    if include_baseline {
        entries.push(("baseline".into(), None));
    }
    let n = entries.len();
    if n < 2 {
        return Err("need at least two genomes (or --baseline)".into());
    }
    let mut jobs = Vec::new();
    for i in 0..n {
        for j in i + 1..n {
            for k in 0..matches {
                let map_seed =
                    cqc_core::rng::derive_seed(&[cfg.run.seed, i as u64, j as u64, (k / 2) as u64]);
                let seed = cqc_core::rng::derive_seed(&[map_seed, k as u64]);
                let (a, b) = if k % 2 == 0 { (i, j) } else { (j, i) };
                jobs.push((a, b, map_seed, seed));
            }
        }
    }
    let threads = crate::train::resolve_threads(threads, &cfg);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())?;
    let spec = |i: usize| match &entries[i].1 {
        Some(g) => ControllerSpec::Brain(g),
        None => ControllerSpec::Baseline,
    };
    let results: Vec<Option<u8>> = pool.install(|| {
        jobs.par_iter()
            .map(|&(a, b, ms, s)| {
                let map = cqc_core::map::gen::generate(&cfg, ms);
                play_match(&cfg, &map, s, [spec(a), spec(b)], None)
                    .result
                    .winner
            })
            .collect()
    });
    let mut score = vec![vec![0.0f64; n]; n];
    let mut played = vec![vec![0usize; n]; n];
    for (&(a, b, _, _), w) in jobs.iter().zip(&results) {
        let (sa, sb) = match w {
            Some(0) => (1.0, 0.0),
            Some(_) => (0.0, 1.0),
            None => (0.5, 0.5),
        };
        score[a][b] += sa;
        score[b][a] += sb;
        played[a][b] += 1;
        played[b][a] += 1;
    }
    let width = entries.iter().map(|e| e.0.len()).max().unwrap_or(8).max(8);
    print!("{:width$}", "row vs col");
    for e in &entries {
        print!(" {:>8}", &e.0[..e.0.len().min(8)]);
    }
    println!("  overall");
    for i in 0..n {
        print!("{:width$}", entries[i].0);
        let (mut s, mut c) = (0.0, 0);
        for j in 0..n {
            if i == j {
                print!(" {:>8}", "-");
            } else {
                print!(" {:>8.2}", score[i][j] / played[i][j] as f64);
                s += score[i][j];
                c += played[i][j];
            }
        }
        println!("  {:.3}", s / c as f64);
    }
    println!(
        "(win rate of the row against the column; draws count 0.5; {matches} matches per pair)"
    );
    Ok(())
}

/// `cqc-sim ablate`: win rate vs the baseline with and without one input group zeroed.
pub fn cmd_ablate(
    genome: PathBuf,
    config: Option<PathBuf>,
    inputs: String,
    matches: usize,
    threads: Option<usize>,
) -> Result<(), String> {
    use rayon::prelude::*;
    let cfg = config_or_default(&config)?;
    let p = Params::new(&cfg);
    let g = Genome::from_json(&read_string(&genome)?)?;
    g.check_compatible(&p)?;
    let r = p.rays;
    let (a, b) = match inputs.as_str() {
        "wall" => (0, r),
        "enemy" => (r, 2 * r),
        "friend" => (2 * r, 3 * r),
        "scalars" => (3 * r, p.memory_input_base()),
        "memory" => (p.memory_input_base(), p.n_inputs),
        other => {
            return Err(format!(
                "unknown input group '{other}' (wall, enemy, friend, scalars, memory)"
            ))
        }
    };
    let threads = crate::train::resolve_threads(threads, &cfg);
    let pool = rayon::ThreadPoolBuilder::new()
        .num_threads(threads)
        .build()
        .map_err(|e| e.to_string())?;
    let rate = |spec: ControllerSpec| -> f64 {
        let s: f64 = pool.install(|| {
            (0..matches)
                .into_par_iter()
                .map(|k| {
                    let map_seed =
                        cqc_core::rng::derive_seed(&[cfg.run.seed, 0xAB1A, (k / 2) as u64]);
                    let map = cqc_core::map::gen::generate(&cfg, map_seed);
                    let seed = cqc_core::rng::derive_seed(&[map_seed, k as u64]);
                    let (specs, side) = if k % 2 == 0 {
                        ([spec, ControllerSpec::Baseline], 0)
                    } else {
                        ([ControllerSpec::Baseline, spec], 1)
                    };
                    match play_match(&cfg, &map, seed, specs, None).result.winner {
                        Some(w) if w == side => 1.0,
                        None => 0.5,
                        _ => 0.0,
                    }
                })
                .sum()
        });
        s / matches as f64
    };
    let full = rate(ControllerSpec::Brain(&g));
    let ablated = rate(ControllerSpec::BrainAblated(&g, a, b));
    println!(
        "genome {} vs baseline over {matches} matches (draws count 0.5):",
        g.id
    );
    println!("  all inputs:          win rate {full:.3}");
    println!("  {inputs} inputs zeroed ({a}..{b}): win rate {ablated:.3}");
    Ok(())
}
