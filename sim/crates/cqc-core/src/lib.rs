//! CloseQuartersCombat core library (ARC-01, ARC-02).
//!
//! Pure simulation code: map generation, physics, weapons, sensors, neural network,
//! match runner and replay encoding. No rendering, audio, networking or file-system access;
//! callers pass data in and get data out.

pub mod config;
pub mod rng;

pub use config::Config;
pub use rng::Rng;

/// Simulator version recorded in replays, checkpoints and run metadata.
pub const SIM_VERSION: &str = env!("CARGO_PKG_VERSION");
