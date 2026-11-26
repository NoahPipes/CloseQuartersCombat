//! Session log: every progress line goes to stdout and to logs/session_<utc>.log (SPEC 15.1).

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;

pub struct Logger {
    file: Option<File>,
    pub quiet: bool,
}

impl Logger {
    pub fn new(path: Option<&Path>) -> Self {
        let file = path.and_then(|p| {
            if let Some(d) = p.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            OpenOptions::new().create(true).append(true).open(p).ok()
        });
        Logger { file, quiet: false }
    }

    pub fn line(&mut self, s: &str) {
        if !self.quiet {
            println!("{s}");
        }
        if let Some(f) = self.file.as_mut() {
            let _ = writeln!(f, "{s}");
            let _ = f.flush();
        }
    }
}
