//! Training loop (SPEC 13.1, 13.8, 15.1, 15.6; HPC-08).

use crate::fitness::{score, Terms};
use crate::ga::{elite_count, initial_population, next_population, rank};
use crate::hof::HallOfFame;
use crate::logging::Logger;
use crate::schedule::{benchmark_jobs, build_schedule, MatchJob, Purpose, Slot};
use crate::util::*;
use cqc_core::brain::Genome;
use cqc_core::config::{Config, EliteFitness};
use cqc_core::controller::ControllerSpec;
use cqc_core::map::gen::generate;
use cqc_core::match_runner::MatchResult;
use cqc_core::replay::{gzip, play_match, MatchOutcome, ReplayMeta, TeamInfo};
use cqc_core::rng::{derive_seed, Rng};
use rayon::prelude::*;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::time::Instant;

pub const GIT_HASH: &str = env!("CQC_GIT_HASH");

/// Everything needed to continue training exactly (saved in checkpoints, SPEC 15.4).
#[derive(Debug, Clone)]
pub struct TrainState {
    /// Next generation to evaluate.
    pub generation: u64,
    pub population: Vec<Genome>,
    pub hof: HallOfFame,
    /// (generation, win rate vs baseline).
    pub benchmark_history: Vec<(u64, f64)>,
    /// Ids of the elites copied into the current population (for elite turnover).
    pub prev_elites: Vec<String>,
    /// Best genome at the end of the previous session (end-of-session replays).
    pub prev_session_best: Option<Genome>,
    /// Best genome of the last evaluated generation.
    pub last_best: Option<Genome>,
}

impl TrainState {
    pub fn new(cfg: &Config) -> Self {
        TrainState {
            generation: 0,
            population: initial_population(cfg),
            hof: HallOfFame::default(),
            benchmark_history: Vec::new(),
            prev_elites: Vec::new(),
            prev_session_best: None,
            last_best: None,
        }
    }
}

/// Result of one job.
pub struct JobResult {
    pub result: MatchResult,
    pub stats: [cqc_core::match_runner::TeamStats; 2],
}

pub fn spec_for<'a>(slot: Slot, pop: &'a [Genome], hof: &'a HallOfFame) -> ControllerSpec<'a> {
    match slot {
        Slot::Pop(i) => ControllerSpec::Brain(&pop[i]),
        Slot::Hof(i) => ControllerSpec::Brain(&hof.members[i]),
        Slot::Baseline => ControllerSpec::Baseline,
    }
}

/// Run jobs in parallel (one match per rayon task, results in job order).
pub fn run_jobs(
    cfg: &Config,
    jobs: &[MatchJob],
    pop: &[Genome],
    hof: &HallOfFame,
) -> Vec<JobResult> {
    jobs.par_iter()
        .map(|j| {
            let map = generate(cfg, j.map_seed);
            let out = play_match(
                cfg,
                &map,
                j.match_seed,
                [
                    spec_for(j.sides[0], pop, hof),
                    spec_for(j.sides[1], pop, hof),
                ],
                None,
            );
            JobResult {
                result: out.result,
                stats: out.stats,
            }
        })
        .collect()
}

/// Thread count: explicit > config > SLURM_CPUS_PER_TASK > available cores (PERF-02, HPC-06).
pub fn resolve_threads(cli: Option<usize>, cfg: &Config) -> usize {
    if let Some(t) = cli.filter(|&t| t > 0) {
        return t;
    }
    if cfg.run.threads > 0 {
        return cfg.run.threads;
    }
    if let Some(t) = std::env::var("SLURM_CPUS_PER_TASK")
        .ok()
        .and_then(|s| s.trim().parse::<usize>().ok())
        .filter(|&t| t > 0)
    {
        return t;
    }
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
}

fn ga_rng(cfg: &Config, generation: u64, purpose: u64) -> Rng {
    Rng::from_parts(&[cfg.run.seed, generation, purpose])
}

/// Statistics of one generation (one line of generations.jsonl, SPEC 15.6).
pub struct GenerationOutcome {
    pub log: Value,
    pub fitness: Vec<f64>,
    pub order: Vec<usize>,
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<f64>() / v.len() as f64
    }
}

/// Evaluate the current population: schedule, play, score, rank, benchmark, log fields.
pub fn evaluate_generation(cfg: &Config, st: &TrainState) -> GenerationOutcome {
    let t0 = Instant::now();
    let g = st.generation;
    let pop = &st.population;
    let n = pop.len();
    let mut rng = ga_rng(cfg, g, 0x5C4E);
    let jobs = build_schedule(cfg, n, st.hof.len(), g, &mut rng);
    let results = run_jobs(cfg, &jobs, pop, &st.hof);
    let max_ticks = cfg.max_ticks();

    let mut sum = vec![Terms::default(); n];
    let mut count = vec![0usize; n];
    let (mut dur, mut timeouts, mut acc, mut ff, mut team_matches) =
        (0.0, 0usize, 0.0, 0.0, 0usize);
    let mut commands = [0.0f64; 3];
    let (mut hof_score, mut hof_n) = (0.0, 0usize);
    let (mut bl_score, mut bl_n) = (0.0, 0usize);
    for (j, r) in jobs.iter().zip(&results) {
        dur += r.result.end_tick as f64 / cfg.match_.tick_rate_hz as f64;
        if r.result.end_tick >= max_ticks {
            timeouts += 1;
        }
        for k in 0..3 {
            commands[k] += (r.stats[0].commands[k] + r.stats[1].commands[k]) as f64;
        }
        for side in 0..2 {
            if let Slot::Pop(i) = j.sides[side] {
                let t = score(
                    &cfg.fitness,
                    &r.result,
                    side as u8,
                    &r.stats[side],
                    max_ticks,
                );
                sum[i].add(&t);
                count[i] += 1;
                acc += r.stats[side].accuracy as f64;
                ff += r.stats[side].friendly_damage as f64;
                team_matches += 1;
                let won = match r.result.winner {
                    Some(w) if w as usize == side => 1.0,
                    None => 0.5,
                    _ => 0.0,
                };
                if j.purpose == Purpose::Hof {
                    hof_n += 1;
                    hof_score += won;
                }
                if j.purpose == Purpose::BaselineFit {
                    bl_n += 1;
                    bl_score += won;
                }
            }
        }
    }
    let mut terms = Vec::with_capacity(n);
    let mut fitness = Vec::with_capacity(n);
    for i in 0..n {
        let mut t = sum[i];
        if count[i] > 0 {
            t.scale(1.0 / count[i] as f64);
        }
        let mut f = t.total();
        if cfg.ga.elite_fitness == EliteFitness::Ema {
            if let Some(prev) = pop[i].fitness {
                f = cfg.ga.ema_factor * f + (1.0 - cfg.ga.ema_factor) * prev;
            }
        }
        terms.push(t);
        fitness.push(f);
    }
    let order = rank(&fitness);
    let best = order[0];

    // Baseline benchmark (measurement only).
    let mut win_rate_vs_baseline = Value::Null;
    let mut bench_matches = 0;
    if cfg.ga.benchmark_every > 0 && g % cfg.ga.benchmark_every == 0 && cfg.ga.benchmark_matches > 0
    {
        let mut brng = ga_rng(cfg, g, 0xBE4C);
        let bj = benchmark_jobs(cfg, best, g, &mut brng);
        let br = run_jobs(cfg, &bj, pop, &st.hof);
        let mut s = 0.0;
        for (j, r) in bj.iter().zip(&br) {
            let side = if j.sides[0] == Slot::Pop(best) { 0 } else { 1 };
            s += match r.result.winner {
                Some(w) if w == side => 1.0,
                None => 0.5,
                _ => 0.0,
            };
        }
        bench_matches = bj.len();
        win_rate_vs_baseline = json!(s / bj.len() as f64);
    }

    let mut sorted = fitness.clone();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let median = if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    };
    let fm = mean(&fitness);
    let std = (fitness.iter().map(|f| (f - fm).powi(2)).sum::<f64>() / n as f64).sqrt();
    let mut terms_mean = Terms::default();
    for t in &terms {
        terms_mean.add(t);
    }
    terms_mean.scale(1.0 / n as f64);
    let e = elite_count(cfg);
    let top: Vec<&String> = order.iter().take(e).map(|&i| &pop[i].id).collect();
    let turnover = st.prev_elites.iter().filter(|id| !top.contains(id)).count();
    let tm = team_matches.max(1) as f64;
    let nm = jobs.len().max(1) as f64;
    let log = json!({
        "generation": g,
        "wall_time_s": t0.elapsed().as_secs_f64(),
        "matches": jobs.len() + bench_matches,
        "fitness_best": fitness[best],
        "fitness_mean": fm,
        "fitness_median": median,
        "fitness_std": std,
        "terms_mean": terms_mean.to_json(),
        "terms_best": terms[best].to_json(),
        "win_rate_vs_baseline": win_rate_vs_baseline,
        "win_rate_vs_hof": if hof_n > 0 { json!(hof_score / hof_n as f64) } else { Value::Null },
        "population_win_rate_vs_baseline": if bl_n > 0 { json!(bl_score / bl_n as f64) } else { Value::Null },
        "avg_match_duration_s": dur / nm,
        "timeout_fraction": timeouts as f64 / nm,
        "accuracy_mean": acc / tm,
        "friendly_fire_mean": ff / tm,
        "commands_per_match": commands.iter().map(|c| c / nm).collect::<Vec<_>>(),
        "sigma_mean": pop.iter().map(|g| g.sigma as f64).sum::<f64>() / n as f64,
        "elite_turnover": turnover,
        "best_genome_id": pop[best].id,
        "best_genome_age": pop[best].elite_age,
        "hof_size": st.hof.len(),
    });
    GenerationOutcome {
        log,
        fitness,
        order,
    }
}

/// Apply the outcome: HoF, next population. Returns the best genome (with fitness).
pub fn advance(cfg: &Config, st: &mut TrainState, out: &GenerationOutcome) -> Genome {
    let g = st.generation;
    let mut best = st.population[out.order[0]].clone();
    best.fitness = Some(out.fitness[out.order[0]]);
    if cfg.ga.hof_every > 0 && g % cfg.ga.hof_every == 0 {
        st.hof.add(best.clone(), cfg.ga.hof_size);
    }
    if let Some(Value::Number(n)) = out.log.get("win_rate_vs_baseline") {
        st.benchmark_history.push((g, n.as_f64().unwrap_or(0.0)));
    }
    let mut rng = ga_rng(cfg, g, 0x6A);
    let next = next_population(cfg, &st.population, &out.fitness, g, &mut rng);
    let e = elite_count(cfg);
    st.prev_elites = next.iter().take(e).map(|g| g.id.clone()).collect();
    st.population = next;
    st.generation += 1;
    st.last_best = Some(best.clone());
    best
}

/// Paths inside a run directory (SPEC 15.1).
pub struct RunDir {
    pub root: PathBuf,
}

impl RunDir {
    pub fn new(root: &Path) -> Self {
        RunDir {
            root: root.to_path_buf(),
        }
    }
    pub fn config(&self) -> PathBuf {
        self.root.join("config.toml")
    }
    pub fn run_json(&self) -> PathBuf {
        self.root.join("run.json")
    }
    pub fn generations(&self) -> PathBuf {
        self.root.join("generations.jsonl")
    }
    pub fn checkpoints(&self) -> PathBuf {
        self.root.join("checkpoints")
    }
    pub fn champions(&self) -> PathBuf {
        self.root.join("champions")
    }
    pub fn hof(&self) -> PathBuf {
        self.root.join("hof")
    }
    pub fn replays(&self) -> PathBuf {
        self.root.join("replays")
    }
    pub fn logs(&self) -> PathBuf {
        self.root.join("logs")
    }
    pub fn create(&self) -> Result<(), String> {
        for d in [
            self.root.clone(),
            self.checkpoints(),
            self.champions(),
            self.hof(),
            self.replays(),
            self.logs(),
        ] {
            std::fs::create_dir_all(&d)
                .map_err(|e| format!("cannot create {}: {e}", d.display()))?;
        }
        Ok(())
    }
}

fn append_line(path: &Path, line: &str) -> Result<(), String> {
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("cannot open {}: {e}", path.display()))?;
    writeln!(f, "{line}").map_err(|e| format!("cannot write {}: {e}", path.display()))
}

/// Record a replay of `a` (Blue) vs `b` (Red) and add it to replays/index.json.
pub fn record_replay(
    cfg: &Config,
    dir: &RunDir,
    generation: u64,
    kind: &str,
    file: &str,
    a: (ControllerSpec, TeamInfo),
    b: (ControllerSpec, TeamInfo),
    salt: u64,
) -> Result<(), String> {
    let map_seed = derive_seed(&[cfg.run.seed, generation, 0x4E9, salt]);
    let match_seed = derive_seed(&[cfg.run.seed, generation, 0x4EA, salt]);
    let map = generate(cfg, map_seed);
    let teams = [a.1, b.1];
    let ids: Vec<String> = teams
        .iter()
        .map(|t| t.genome_id.clone().unwrap_or_else(|| t.controller.clone()))
        .collect();
    let meta = ReplayMeta {
        run: cfg.run.name.clone(),
        created_utc: utc_iso(unix_now()),
        match_seed,
        map_seed,
        teams,
        debug_channel: cfg.replay.debug_channel,
        extra: json!({ "kind": kind, "generation": generation }),
    };
    let out: MatchOutcome = play_match(cfg, &map, match_seed, [a.0, b.0], Some(meta));
    let gz = gzip(out.replay.as_ref().unwrap());
    write_bytes(&dir.replays().join(file), &gz)?;
    let idx_path = dir.replays().join("index.json");
    let mut idx: Value = std::fs::read_to_string(&idx_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| json!({ "run": cfg.run.name, "replays": [] }));
    let list = idx["replays"].as_array_mut().unwrap();
    list.retain(|e| e["file"] != file);
    list.push(json!({
        "file": file,
        "generation": generation,
        "kind": kind,
        "teams": ids,
        "winner": out.result.winner,
        "duration_s": out.result.end_tick as f64 / cfg.match_.tick_rate_hz as f64,
        "size_bytes": gz.len(),
    }));
    write_bytes(
        &idx_path,
        serde_json::to_string_pretty(&idx).unwrap().as_bytes(),
    )
}

fn team(g: &Genome, team: u8) -> TeamInfo {
    let mut t = TeamInfo::new(team, "brain");
    t.genome_id = Some(g.id.clone());
    t.generation = Some(g.birth_generation);
    t.fitness = g.fitness;
    t
}

/// Periodic replays (SPEC 13.8): best vs second (both sides) and best vs baseline.
pub fn sample_replays(
    cfg: &Config,
    dir: &RunDir,
    generation: u64,
    best: &Genome,
    second: &Genome,
) -> Result<(), String> {
    let g = generation;
    record_replay(
        cfg,
        dir,
        g,
        "best_vs_second",
        &format!("g{g:06}_best_vs_second.cqr"),
        (ControllerSpec::Brain(best), team(best, 0)),
        (ControllerSpec::Brain(second), team(second, 1)),
        1,
    )?;
    record_replay(
        cfg,
        dir,
        g,
        "second_vs_best",
        &format!("g{g:06}_second_vs_best.cqr"),
        (ControllerSpec::Brain(second), team(second, 0)),
        (ControllerSpec::Brain(best), team(best, 1)),
        1,
    )?;
    record_replay(
        cfg,
        dir,
        g,
        "best_vs_baseline",
        &format!("g{g:06}_best_vs_baseline.cqr"),
        (ControllerSpec::Brain(best), team(best, 0)),
        (ControllerSpec::Baseline, TeamInfo::new(1, "baseline")),
        2,
    )
}

pub struct TrainOptions {
    pub time_budget_s: f64,
    pub max_generations: Option<u64>,
    pub threads: usize,
    pub quiet: bool,
}

/// What ended a training session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    GenerationLimit,
    TimeBudget,
    Signal,
}

/// Train until a stop condition. `st` is updated in place.
pub fn train_loop(
    cfg: &Config,
    dir: &RunDir,
    st: &mut TrainState,
    opts: &TrainOptions,
    log: &mut Logger,
    stop_flag: &dyn Fn() -> bool,
    on_generation: &mut dyn FnMut(&TrainState, &mut Logger) -> Result<(), String>,
) -> Result<StopReason, String> {
    let session_start = Instant::now();
    let limit = opts.max_generations.or(if cfg.ga.max_generations > 0 {
        Some(cfg.ga.max_generations)
    } else {
        None
    });
    let mut gen_times: Vec<f64> = Vec::new();
    loop {
        if let Some(l) = limit {
            if st.generation >= l {
                return Ok(StopReason::GenerationLimit);
            }
        }
        if stop_flag() {
            return Ok(StopReason::Signal);
        }
        // Would another generation fit in the budget?
        let elapsed = session_start.elapsed().as_secs_f64();
        let est = gen_times.iter().rev().take(5).copied().fold(0.0, f64::max);
        if elapsed + est * cfg.run.budget_safety_factor > opts.time_budget_s {
            return Ok(StopReason::TimeBudget);
        }
        let t0 = Instant::now();
        let out = evaluate_generation(cfg, st);
        let g = st.generation;
        let (best_i, second_i) = (out.order[0], out.order[1.min(out.order.len() - 1)]);
        let mut second = st.population[second_i].clone();
        second.fitness = Some(out.fitness[second_i]);
        let best = advance(cfg, st, &out);
        append_line(&dir.generations(), &out.log.to_string())?;
        if cfg.ga.champion_every > 0 && g % cfg.ga.champion_every == 0 {
            write_bytes(
                &dir.champions().join(format!("g{g:06}_best.json")),
                best.to_json().as_bytes(),
            )?;
        }
        if cfg.replay.every > 0 && g % cfg.replay.every == 0 {
            sample_replays(cfg, dir, g, &best, &second)?;
        }
        let _ = best_i;
        let dt = t0.elapsed().as_secs_f64();
        gen_times.push(dt);
        let elapsed = session_start.elapsed().as_secs_f64();
        let remaining = ((opts.time_budget_s - elapsed) / dt.max(1e-9)).max(0.0);
        let wr = match out.log["win_rate_vs_baseline"].as_f64() {
            Some(w) => format!("{w:.2}"),
            None => "-".into(),
        };
        log.line(&format!(
            "gen {g:>6}  best {:>8.2}  mean {:>8.2}  vs_baseline {wr:>4}  {:.2} s/gen  ~{:.0} gens left in budget",
            out.log["fitness_best"].as_f64().unwrap_or(0.0),
            out.log["fitness_mean"].as_f64().unwrap_or(0.0),
            dt,
            remaining
        ));
        on_generation(st, log)?;
    }
}

pub fn write_run_json(dir: &RunDir, cfg: &Config, sessions: &[Value]) -> Result<(), String> {
    let host = std::fs::read_to_string("/etc/hostname")
        .ok()
        .map(|s| s.trim().to_string())
        .or_else(|| std::env::var("HOSTNAME").ok())
        .unwrap_or_else(|| "unknown".into());
    let cpu = std::fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("model name"))
                .map(|l| l.split(':').nth(1).unwrap_or("").trim().to_string())
        })
        .unwrap_or_else(|| "unknown".into());
    let v = json!({
        "run_id": format!("{}-{:016x}", cfg.run.name, cfg.run.seed),
        "name": cfg.run.name,
        "master_seed": cfg.run.seed,
        "sim_version": cqc_core::SIM_VERSION,
        "git_hash": GIT_HASH,
        "host": host,
        "cpu": cpu,
        "config_hash": format!("{:016x}", cfg.hash()),
        "sessions": sessions,
    });
    write_bytes(
        &dir.run_json(),
        serde_json::to_string_pretty(&v).unwrap().as_bytes(),
    )
}

pub fn read_sessions(dir: &RunDir) -> Vec<Value> {
    std::fs::read_to_string(dir.run_json())
        .ok()
        .and_then(|s| serde_json::from_str::<Value>(&s).ok())
        .and_then(|v| v["sessions"].as_array().cloned())
        .unwrap_or_default()
}
