//! Random numbers, distributions, and what a sample tells about the whole.

pub mod absorbing;
pub mod distributions;
pub mod gaussian;
pub mod hidden_markov;
pub mod kalman;
pub mod markov;
pub mod memory;
pub mod metropolis;
pub mod pagerank;
pub mod random;
pub mod statistics;

pub use random::Pcg32;
