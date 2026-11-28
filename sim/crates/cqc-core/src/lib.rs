//! CloseQuartersCombat core library (ARC-01, ARC-02).
//!
//! Pure simulation code: map generation, physics, weapons, sensors, neural network,
//! match runner and replay encoding. No rendering, audio, networking or file-system access;
//! callers pass data in and get data out.

#![allow(
    clippy::needless_range_loop,
    clippy::too_many_arguments,
    clippy::manual_is_multiple_of
)]

pub mod action;
pub mod baseline_bot;
pub mod brain;
pub mod bullet;
pub mod config;
pub mod controller;
pub mod event;
pub mod geom;
pub mod map;
pub mod match_runner;
pub mod math;
pub mod nav;
pub mod params;
pub mod physics;
pub mod replay;
pub mod rng;
pub mod sensors;
pub mod soldier;

pub use config::Config;
pub use rng::Rng;

/// Simulator version recorded in replays, checkpoints and run metadata.
pub const SIM_VERSION: &str = env!("CARGO_PKG_VERSION");
