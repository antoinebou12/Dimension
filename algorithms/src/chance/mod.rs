//! Random numbers, distributions, and what a sample tells about the whole.

pub mod distributions;
pub mod gaussian;
pub mod kalman;
pub mod markov;
pub mod metropolis;
pub mod pagerank;
pub mod random;
pub mod statistics;

pub use random::Pcg32;
