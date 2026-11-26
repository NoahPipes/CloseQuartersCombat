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
