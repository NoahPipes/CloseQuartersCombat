//! cqc-sim: command-line front end for the CloseQuartersCombat simulator (SPEC 18).

fn main() {
    // Exit quietly when stdout is a closed pipe (e.g. `cqc-sim ... | head`), like standard tools.
    #[cfg(unix)]
    unsafe {
        libc::signal(libc::SIGPIPE, libc::SIG_DFL);
    }
    let code = cqc_sim::cli::run();
    std::process::exit(code);
}
