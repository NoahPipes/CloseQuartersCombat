//! Replay recording (SPEC 15.3; SIM-04, DATA-01).

pub mod recorder;

pub use recorder::{HashRecorder, NoRecorder, Recorder};
