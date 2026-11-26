//! cqc-sim library: training loop, genetic algorithm, scheduling, checkpoints and CLI commands.

#![allow(
    clippy::needless_range_loop,
    clippy::too_many_arguments,
    clippy::manual_is_multiple_of
)]

pub mod bench;
pub mod checkpoint;
pub mod cli;
pub mod commands;
pub mod fitness;
pub mod ga;
pub mod hof;
pub mod logging;
pub mod render;
pub mod schedule;
pub mod session;
pub mod signals;
pub mod train;
pub mod util;
