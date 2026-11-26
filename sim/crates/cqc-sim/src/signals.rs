//! Graceful shutdown on SIGTERM, SIGINT and SIGUSR1 (HPC-02): the flag is checked between
//! generations; the current generation finishes, a checkpoint is written and the process exits 0.
//! A second Ctrl-C exits immediately.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

pub struct StopFlag(Arc<AtomicBool>);

impl StopFlag {
    pub fn install() -> Self {
        let flag = Arc::new(AtomicBool::new(false));
        #[cfg(unix)]
        {
            use signal_hook::consts::{SIGINT, SIGTERM, SIGUSR1};
            let _ = signal_hook::flag::register_conditional_shutdown(SIGINT, 130, flag.clone());
            for sig in [SIGTERM, SIGINT, SIGUSR1] {
                let _ = signal_hook::flag::register(sig, flag.clone());
            }
        }
        StopFlag(flag)
    }

    pub fn requested(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }

    pub fn request(&self) {
        self.0.store(true, Ordering::SeqCst)
    }
}
