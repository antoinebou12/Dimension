//! Example: minimize the sphere function with CMA-ES.
//! Run with: `cargo run -p mathlib -F genetic --example cmaes`
//! With all messages of the library: `cargo run -p mathlib -F genetic --example cmaes -- debug`

use mathlib::events::{self, Level};
use mathlib::{CmaEsBuilder, CmaEsResult};

fn sphere(x: &[f64]) -> f64 {
    x.iter().map(|&v| v * v).sum()
}

fn main() {
    let details = std::env::args().any(|word| word == "debug");
    events::listen(move |event| {
        if details || event.level >= Level::Info {
            eprintln!("{event}");
        }
    });

    let dim = 6;
    let mean = vec![1.0; dim];
    let mut opt = CmaEsBuilder::new(dim, mean, 0.3)
        .max_generations(150)
        .seed(42)
        .build();
    let result: CmaEsResult = opt.optimize(sphere);
    println!("Best fitness: {}", result.fitness);
    println!("Solution: {:?}", result.solution);
    println!("Generations: {}", result.generations);
}
