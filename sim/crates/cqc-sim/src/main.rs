//! cqc-sim: command-line front end for the CloseQuartersCombat simulator (SPEC 18).
#![allow(
    clippy::needless_range_loop,
    clippy::too_many_arguments,
    clippy::manual_is_multiple_of
)]

mod cli;
mod commands;
mod render;
mod util;

fn main() {
    let code = cli::run();
    std::process::exit(code);
}
