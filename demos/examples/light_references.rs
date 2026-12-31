//! Computes the almost perfect pictures for the page `offline-rendering`, which measures the error of
//! each method against them. It needs some minutes.
//!
//! ```bash
//! cargo run --release -p demos --example light_references
//! ```

use algorithms::rendering::light_methods::{Method, Painting};
use algorithms::rendering::path_tracing::mis::{Heuristic, Search};
use algorithms::rendering::path_tracing::{
    Camera, Scene, caustics, cornell_box, hidden_lamp, plates,
};
use algorithms::rendering::vector::Vec3;
use std::path::Path;
use std::time::{Duration, Instant};

/// The same as in `offline-rendering.js`.
const SIZE: [usize; 2] = [240, 160];
const THREADS: u64 = 4;
const TIME: Duration = Duration::from_secs(50);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let paths = Method::paths(Search::Both(Heuristic::Power));
    let photons = Method::Photons {
        count: 60_000,
        radius: 0.03,
        progressive: true,
    };
    let scenes: [(&str, (Scene, Camera), Method); 4] = [
        ("room", cornell_box(), paths),
        ("plates", plates(1.0, 1.0), paths),
        ("caustics", caustics(0.87), photons),
        ("hidden", hidden_lamp(), paths),
    ];
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("wasm-demo/offline-rendering");
    for (name, scene, method) in scenes {
        let (picture, rounds) = paint(&scene, method);
        let rgba: Vec<u8> = (picture.iter())
            .flat_map(|color| {
                let [r, g, b] = color.to_srgb();
                [r, g, b, 255]
            })
            .collect();
        let file = folder.join(format!("{name}.png"));
        std::fs::write(
            &file,
            exchange::png::encode_png(SIZE[0] as u32, SIZE[1] as u32, &rgba),
        )?;
        println!("{}: {rounds} rounds", file.display());
    }
    Ok(())
}

/// The average of one picture per thread, and the rounds of all of them.
fn paint(scene: &(Scene, Camera), method: Method) -> (Vec<Vec3>, u32) {
    let pixels = SIZE[0] * SIZE[1];
    let paintings: Vec<Painting> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..THREADS)
            .map(|seed| {
                scope.spawn(move || {
                    let mut painting = Painting::new(scene.clone(), SIZE, method, 100 + seed);
                    let start = Instant::now();
                    while start.elapsed() < TIME {
                        painting.paint(pixels);
                    }
                    painting
                })
            })
            .collect();
        (threads.into_iter())
            .map(|thread| thread.join().expect("a thread has stopped"))
            .collect()
    });
    let rounds = paintings.iter().map(Painting::rounds).sum();
    let average = |i| {
        (paintings.iter()).fold(Vec3::ZERO, |sum, painting| {
            sum + painting.color(i) * (f64::from(painting.rounds()) / f64::from(rounds))
        })
    };
    ((0..pixels).map(average).collect(), rounds)
}
