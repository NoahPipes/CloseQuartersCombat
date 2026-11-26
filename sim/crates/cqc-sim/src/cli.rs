use crate::commands;
use crate::render;
use clap::{Parser, Subcommand};
use cqc_core::map::gen::generate;
use cqc_core::map::validate::validate;
use cqc_core::map::Map;
use cqc_core::Config;
use std::path::{Path, PathBuf};

#[derive(Parser)]
#[command(
    name = "cqc-sim",
    version,
    about = "CloseQuartersCombat simulator / trainer"
)]
pub struct Cli {
    #[command(subcommand)]
    pub cmd: Cmd,
}

#[derive(Subcommand)]
pub enum Cmd {
    /// Check a config file and print the effective values (defaults filled in).
    ValidateConfig {
        /// Path to a config.toml file.
        config: PathBuf,
    },
    /// Start a new training run.
    Train {
        #[arg(long)]
        config: PathBuf,
        /// Run directory to create (runs/<name>).
        #[arg(long)]
        out: PathBuf,
        /// Stop cleanly before this much wall time, e.g. 4h45m (default: run.time_budget).
        #[arg(long)]
        time_budget: Option<String>,
        /// Worker threads (default: run.threads, SLURM_CPUS_PER_TASK or all cores).
        #[arg(long)]
        threads: Option<usize>,
        /// Stop after this many generations in total (overrides ga.max_generations).
        #[arg(long)]
        generations: Option<u64>,
        /// Only write progress to the session log, not stdout.
        #[arg(long)]
        quiet: bool,
    },
    /// Continue a run from its latest valid checkpoint.
    Resume {
        /// Run directory.
        run: PathBuf,
        #[arg(long)]
        time_budget: Option<String>,
        #[arg(long)]
        threads: Option<usize>,
        /// Stop after this many generations in total.
        #[arg(long)]
        generations: Option<u64>,
        /// Continue even if the config differs from the checkpoint (logs every changed key).
        #[arg(long)]
        allow_config_change: bool,
        /// Use this config instead of the one stored in the checkpoint.
        #[arg(long)]
        config: Option<PathBuf>,
        #[arg(long)]
        quiet: bool,
    },
    /// Export a genome (best of a generation) from a run's champions or checkpoints.
    ExportChampion {
        run: PathBuf,
        /// Generation number, or `latest`.
        #[arg(long, default_value = "latest")]
        generation: String,
        #[arg(long)]
        out: PathBuf,
    },
    /// Round-robin between saved genomes (JSON files in a folder); prints a win-rate table.
    Tournament {
        #[arg(long)]
        genomes: PathBuf,
        /// Matches per pair (half on each side).
        #[arg(long, default_value_t = 10)]
        matches: usize,
        #[arg(long)]
        config: Option<PathBuf>,
        #[arg(long)]
        threads: Option<usize>,
        /// Include the scripted baseline bot as a participant.
        #[arg(long)]
        baseline: bool,
    },
    /// Ablation check (SPEC 20.3): a genome's win rate vs the baseline with and without an input group.
    Ablate {
        #[arg(long)]
        genome: PathBuf,
        #[arg(long)]
        config: Option<PathBuf>,
        /// Input group to zero: enemy, friend, wall, scalars or memory.
        #[arg(long, default_value = "enemy")]
        inputs: String,
        #[arg(long, default_value_t = 200)]
        matches: usize,
        #[arg(long)]
        threads: Option<usize>,
    },
    /// Performance benchmark: ticks/s, matches/s, per-phase timing, scaling and recording overhead.
    Bench {
        #[arg(long)]
        config: Option<PathBuf>,
        #[arg(long, default_value_t = 1)]
        threads: usize,
        /// Matches per thread.
        #[arg(long, default_value_t = 8)]
        matches: usize,
        /// Also measure replay recording overhead.
        #[arg(long)]
        record: bool,
    },
    /// Play (and optionally record) a single match between two controllers.
    Match {
        /// Blue controller: genome JSON path, `random-genome:SEED`, `baseline`, `dummy` or `random`.
        #[arg(long)]
        a: String,
        /// Red controller: genome JSON path, `random-genome:SEED`, `baseline`, `dummy` or `random`.
        #[arg(long)]
        b: String,
        /// Match seed.
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Map seed (defaults to the match seed).
        #[arg(long)]
        map_seed: Option<u64>,
        #[arg(long)]
        config: Option<PathBuf>,
        /// Hand-made text map instead of a generated one.
        #[arg(long)]
        map_file: Option<PathBuf>,
        /// Write a .cqr replay here.
        #[arg(long)]
        replay: Option<PathBuf>,
        /// Omit the sensor/brain debug channel from the replay.
        #[arg(long)]
        no_debug: bool,
        /// Override the replay's created_utc (for reproducible golden files).
        #[arg(long, hide = true)]
        created_utc: Option<String>,
        /// Run name stored in the replay header.
        #[arg(long)]
        run_name: Option<String>,
    },
    /// Print a replay's header and summary.
    ReplayInfo { file: PathBuf },
    /// Export a replay as JSON (full, or a compact summary).
    ReplayToJson {
        file: PathBuf,
        #[arg(long)]
        out: Option<PathBuf>,
        /// Only the header, counts and a few decoded frames.
        #[arg(long)]
        summary: bool,
    },
    /// Generate (or load) a map and write it as PNG and/or JSON for inspection.
    Mapgen {
        /// Map seed.
        #[arg(long, default_value_t = 1)]
        seed: u64,
        /// Config file (defaults are used if omitted).
        #[arg(long)]
        config: Option<PathBuf>,
        /// Load a hand-made text map (# wall, . empty, B/R spawn tiles) instead of generating.
        #[arg(long)]
        map_file: Option<PathBuf>,
        /// Write a PNG rendering here.
        #[arg(long, alias = "out")]
        png: Option<PathBuf>,
        /// Write the map as JSON here.
        #[arg(long)]
        json: Option<PathBuf>,
        /// Approximate PNG size in pixels.
        #[arg(long, default_value_t = 800)]
        size: usize,
    },
}

pub fn load_config(path: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    Config::from_toml_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn config_or_default(path: &Option<PathBuf>) -> Result<Config, String> {
    match path {
        Some(p) => load_config(p),
        None => Ok(Config::default()),
    }
}

pub fn load_map(cfg: &Config, seed: u64, map_file: &Option<PathBuf>) -> Result<Map, String> {
    match map_file {
        Some(p) => {
            let text = std::fs::read_to_string(p)
                .map_err(|e| format!("cannot read {}: {e}", p.display()))?;
            Map::from_text(&text, cfg.map.tile_size_m as f32)
                .map_err(|e| format!("{}: {e}", p.display()))
        }
        None => Ok(generate(cfg, seed)),
    }
}

fn mapgen(
    seed: u64,
    config: Option<PathBuf>,
    map_file: Option<PathBuf>,
    png: Option<PathBuf>,
    json: Option<PathBuf>,
    size: usize,
) -> Result<(), String> {
    let mut cfg = config_or_default(&config)?;
    if let Some(p) = &map_file {
        let text =
            std::fs::read_to_string(p).map_err(|e| format!("cannot read {}: {e}", p.display()))?;
        let n = text
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with(';'))
            .count();
        cfg.map.grid_size = n;
    }
    let map = load_map(&cfg, seed, &map_file)?;
    if map.info.fallback {
        eprintln!(
            "warning: map generation failed {} times; using the fallback map",
            map.info.regenerations
        );
    }
    let errs = validate(&map, &cfg);
    println!(
        "map seed {} grid {}x{} density {:.3} stamps {} regenerations {} pockets_filled {} valid {}",
        seed,
        map.n,
        map.n,
        map.wall_density(),
        map.info.stamps_placed,
        map.info.regenerations,
        map.info.pockets_filled,
        if errs.is_empty() { "yes".to_string() } else { format!("no {errs:?}") }
    );
    for row in map.rows() {
        if map.n <= 40 {
            println!("{row}");
        }
    }
    if let Some(p) = png {
        render::render_map(&map, &cfg, size).write_png(&p)?;
        println!("wrote {}", p.display());
    }
    if let Some(p) = json {
        let s = serde_json::to_string_pretty(&map.to_json(&cfg)).map_err(|e| e.to_string())?;
        std::fs::write(&p, s).map_err(|e| format!("cannot write {}: {e}", p.display()))?;
        println!("wrote {}", p.display());
    }
    Ok(())
}

pub fn run() -> i32 {
    let cli = Cli::parse();
    let res = match cli.cmd {
        Cmd::Match {
            a,
            b,
            seed,
            map_seed,
            config,
            map_file,
            replay,
            no_debug,
            created_utc,
            run_name,
        } => commands::cmd_match(commands::MatchArgs {
            a,
            b,
            seed,
            map_seed,
            config,
            map_file,
            replay,
            no_debug,
            created_utc,
            run_name,
        }),
        Cmd::Train {
            config,
            out,
            time_budget,
            threads,
            generations,
            quiet,
        } => crate::commands::cmd_train(config, out, time_budget, threads, generations, quiet),
        Cmd::Resume {
            run,
            time_budget,
            threads,
            generations,
            allow_config_change,
            config,
            quiet,
        } => crate::commands::cmd_resume(
            run,
            time_budget,
            threads,
            generations,
            allow_config_change,
            config,
            quiet,
        ),
        Cmd::ExportChampion {
            run,
            generation,
            out,
        } => crate::commands::cmd_export_champion(run, generation, out),
        Cmd::Tournament {
            genomes,
            matches,
            config,
            threads,
            baseline,
        } => crate::commands::cmd_tournament(genomes, matches, config, threads, baseline),
        Cmd::Ablate {
            genome,
            config,
            inputs,
            matches,
            threads,
        } => crate::commands::cmd_ablate(genome, config, inputs, matches, threads),
        Cmd::Bench {
            config,
            threads,
            matches,
            record,
        } => config_or_default(&config)
            .map(|c| print!("{}", crate::bench::run_bench(&c, threads, matches, record))),
        Cmd::ReplayInfo { file } => commands::cmd_replay_info(file),
        Cmd::ReplayToJson { file, out, summary } => {
            commands::cmd_replay_to_json(file, out, summary)
        }
        Cmd::Mapgen {
            seed,
            config,
            map_file,
            png,
            json,
            size,
        } => mapgen(seed, config, map_file, png, json, size),
        Cmd::ValidateConfig { config } => load_config(&config).map(|c| {
            println!(
                "# effective configuration for {} (hash {:016x})",
                config.display(),
                c.hash()
            );
            print!("{}", c.to_toml_string());
        }),
    };
    match res {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("error: {e}");
            1
        }
    }
}
