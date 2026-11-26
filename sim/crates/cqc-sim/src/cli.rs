use clap::{Parser, Subcommand};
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
}

pub fn load_config(path: &Path) -> Result<Config, String> {
    let text = std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    Config::from_toml_str(&text).map_err(|e| format!("{}: {e}", path.display()))
}

pub fn run() -> i32 {
    let cli = Cli::parse();
    let res = match cli.cmd {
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
