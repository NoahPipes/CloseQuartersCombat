//! Neural network brains (SPEC 11) and genomes (SPEC 15.5).

pub mod genome;
pub mod nn;

pub use genome::Genome;
pub use nn::{Arch, Scratch};
