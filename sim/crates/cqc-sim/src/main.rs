//! cqc-sim: command-line front end for the CloseQuartersCombat simulator (SPEC 18).

mod cli;

fn main() {
    let code = cli::run();
    std::process::exit(code);
}
