//! Bindings of `algorithms::mechanics::ogc`.

use algorithms::mechanics::ogc::{self, Method, Shape, Threads};
use algorithms::mechanics::vbd::Vec2;
use std::f64::consts::TAU;
use wasm_bindgen::prelude::*;

const RADIUS: f64 = 0.03;

fn row(from: Vec2, to: Vec2, count: usize) -> Vec<Vec2> {
    let at = |i: usize| {
        let t = i as f64 / (count - 1) as f64;
        [
            from[0] + t * (to[0] - from[0]),
            from[1] + t * (to[1] - from[1]),
        ]
    };
    (0..count).map(at).collect()
}

fn ring(center: Vec2, radius: f64, count: usize) -> Vec<Vec2> {
    let at = |i: usize| (TAU * i as f64 / count as f64).sin_cos();
    (0..count)
        .map(at)
        .map(|(s, c)| [center[0] + radius * c, center[1] + radius * s])
        .collect()
}

/// Threads and rings in a box.
#[wasm_bindgen]
pub struct OgcScene {
    threads: Threads,
}

#[wasm_bindgen]
impl OgcScene {
    /// The scene `box`: a box with two pegs, three threads and two rings above it. Or the scene
    /// `rows`: three threads side by side, two of them close to each other.
    #[wasm_bindgen(constructor)]
    pub fn new(name: &str) -> Result<Self, String> {
        // Wide zones allow large circles, which are easier to see in the scene `rows`.
        let mut threads = Threads::new(if name == "rows" { 0.12 } else { RADIUS });
        match name {
            "box" => {
                threads.add(
                    &[[-1.2, 1.5], [-1.2, 0.0], [1.2, 0.0], [1.2, 1.5]],
                    Shape::Wall,
                );
                for x in [-0.45, 0.45] {
                    threads.add(&[[x - 0.08, 0.5], [x + 0.08, 0.5]], Shape::Wall);
                }
                for k in 0..3 {
                    let y = 0.75 + 0.17 * f64::from(k);
                    threads.add(&row([-0.95, y], [0.95, y + 0.05], 24), Shape::Thread);
                }
                for x in [-0.5, 0.4] {
                    threads.add(&ring([x, 1.42], 0.15, 14), Shape::Ring);
                }
            }
            "rows" => {
                for (y, bend) in [(0.0, 0.0), (0.32, 0.335), (0.75, 0.0)] {
                    let mut points = row([-1.1, y], [1.1, y], 10);
                    for p in &mut points {
                        // Only the middle of the second thread comes close to the first one.
                        p[1] -= bend * (-12.0 * p[0] * p[0]).exp();
                    }
                    threads.add(&points, Shape::Thread);
                }
            }
            _ => return Err(format!("no scene is called {name}")),
        }
        Ok(Self { threads })
    }

    pub fn points(&self) -> Vec<f64> {
        self.threads.points().as_flattened().to_vec()
    }

    /// Two numbers of points for each piece of thread.
    pub fn edges(&self) -> Vec<u32> {
        self.threads
            .edges()
            .as_flattened()
            .iter()
            .map(|&i| i as u32)
            .collect()
    }

    /// Whether each point belongs to a wall.
    pub fn fixed(&self) -> Vec<u8> {
        (0..self.threads.points().len())
            .map(|i| u8::from(self.threads.is_fixed(i)))
            .collect()
    }

    /// How far a point may move from where it is now.
    pub fn circles(&self) -> Vec<f64> {
        self.threads.circles().to_vec()
    }

    /// How far the zones reach.
    #[wasm_bindgen(getter)]
    pub fn radius(&self) -> f64 {
        self.threads.radius()
    }

    /// Pulls a point to a place. A negative number of a point lets go.
    pub fn pull(&mut self, point: i32, x: f64, y: f64) {
        let point = usize::try_from(point)
            .ok()
            .filter(|&p| p < self.threads.points().len());
        self.threads.pull(
            point
                .filter(|_| x.is_finite() && y.is_finite())
                .map(|p| (p, [x, y])),
        );
    }

    /// Throws all threads and rings upward and to the side.
    pub fn shake(&mut self, speed: f64) {
        for point in 0..self.threads.points().len() {
            let (sin, cos) = (1.7 * (point / 12) as f64).sin_cos();
            self.threads.throw(point, [speed * cos, speed * sin.abs()]);
        }
    }

    pub fn step(&mut self, seconds: f64, circles: bool) {
        self.threads.step(
            seconds,
            Method {
                rounds: 14,
                circles,
            },
        );
    }

    /// Measures all distances again.
    pub fn measure(&mut self) {
        self.threads.check();
    }

    /// An x and a y for each place where two threads cross.
    pub fn crossings(&self) -> Vec<f64> {
        self.threads.crossings().as_flattened().to_vec()
    }

    #[wasm_bindgen(getter, js_name = smallestGap)]
    pub fn smallest_gap(&self) -> f64 {
        self.threads.smallest_gap()
    }

    /// How often the last step measured all distances.
    #[wasm_bindgen(getter)]
    pub fn checks(&self) -> usize {
        self.threads.checks()
    }

    /// The share of its way that each point may go, if `moves` has an `x` and a `y` for each point.
    pub fn shares(&self, moves: &[f64], one_for_all: bool) -> Result<Vec<f64>, String> {
        let (moves, rest) = moves.as_chunks::<2>();
        if moves.len() != self.threads.points().len() || !rest.is_empty() {
            return Err("there must be two numbers for each point".to_string());
        }
        Ok(self.threads.shares(moves, one_for_all))
    }
}

/// Force of a zone in newtons at a distance, for the picture of its curve.
#[wasm_bindgen(js_name = ogcForce)]
pub fn ogc_force(distance: f64, radius: f64, stiffness: f64) -> f64 {
    -ogc::push(distance, radius, stiffness)[1]
}
