//! cqc-sim: command-line front end for the CloseQuartersCombat simulator (SPEC 18).

fn main() {
    let code = cqc_sim::cli::run();
    std::process::exit(code);
}
