//! WASM bindings for Monte Carlo (π estimation and integration).

use std::f64::consts::PI;

use wasm_bindgen::prelude::*;

use crate::monte_carlo::{MonteCarlo, in_ball, integrate_grid};

/// Estimates π by Monte Carlo. With `simd` feature, uses vectorized path.
#[wasm_bindgen(js_name = estimatePi)]
pub fn estimate_pi_wasm(seed: u64, n_samples: u64) -> f64 {
    crate::estimate_pi(seed, n_samples)
}

/// Integrates ∫ₐᵇ x² dx by Monte Carlo (uniform sampling). For demo use; ∫₀¹ x² dx = 1/3.
#[wasm_bindgen(js_name = integrateXSquared)]
pub fn integrate_x_squared_wasm(a: f64, b: f64, n_samples: u64, seed: u64) -> f64 {
    crate::integrate_1d(|x| x * x, a, b, n_samples, seed)
}

/// Uses all bits of the generator. From a small seed, its first number would be 0.
fn spread(seed: u32) -> u64 {
    u64::from(seed)
        .wrapping_add(1)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

type Function<const D: usize> = Box<dyn Fn(&[f64; D]) -> f64>;

/// A run without its number of dimensions.
trait Run {
    fn throw(&mut self, count: u32, keep: u32) -> Vec<f64>;
    /// Count, average, estimate and error.
    fn numbers(&self) -> [f64; 4];
}

impl<const D: usize> Run for MonteCarlo<D, Function<D>> {
    fn throw(&mut self, count: u32, keep: u32) -> Vec<f64> {
        let skip = count.saturating_sub(keep);
        self.by_ref().take(skip as usize).for_each(drop);
        self.take((count - skip) as usize)
            .flat_map(|sample| sample.point.into_iter().chain([sample.value]))
            .collect()
    }

    fn numbers(&self) -> [f64; 4] {
        [
            self.count() as f64,
            self.average(),
            self.estimate(),
            self.error(),
        ]
    }
}

/// The functions of the page over a box from 0 to 3 along x and from 0 to 2 along y.
fn landscape(kind: &str) -> Result<fn(f64, f64) -> f64, JsError> {
    fn square(v: f64) -> f64 {
        v * v
    }
    Ok(match kind {
        "hill" => |x, y| {
            let far = square((x - 1.2) / 0.8) + square((y - 1.1) / 0.75);
            0.3 + 1.6 * (-far).exp()
        },
        "waves" => |x, y| 1.0 + 0.45 * (3.4 * x).sin() + 0.35 * (4.1 * y + 0.6 * x).cos(),
        "peak" => |x, y| {
            let far = square((x - 1.9) / 0.14) + square((y - 0.9) / 0.2);
            0.15 + 1.75 * (-far).exp()
        },
        _ => return Err(JsError::new("unknown function")),
    })
}

/// A Monte Carlo run that goes on whenever the page asks for it.
#[wasm_bindgen(js_name = WasmMonteCarlo)]
pub struct WasmMonteCarlo {
    run: Box<dyn Run>,
    truth: f64,
}

#[wasm_bindgen(js_class = WasmMonteCarlo)]
impl WasmMonteCarlo {
    /// `ball` counts points in a disk (2 dimensions) or a ball (3). `hill`, `waves` and `peak` are
    /// functions of one or two numbers.
    #[wasm_bindgen(constructor)]
    pub fn new(kind: &str, dimensions: u32, seed: u32) -> Result<WasmMonteCarlo, JsError> {
        fn start<const D: usize>(
            f: Function<D>,
            low: [f64; D],
            high: [f64; D],
            seed: u32,
        ) -> Box<dyn Run> {
            Box::new(MonteCarlo::new(f, low, high, spread(seed)))
        }
        let (run, truth) = if kind == "ball" {
            match dimensions {
                2 => (
                    start(Box::new(|p| in_ball(p).into()), [-1.0; 2], [1.0; 2], seed),
                    PI,
                ),
                3 => (
                    start(Box::new(|p| in_ball(p).into()), [-1.0; 3], [1.0; 3], seed),
                    4.0 * PI / 3.0,
                ),
                _ => return Err(JsError::new("a ball has 2 or 3 dimensions here")),
            }
        } else {
            let f = landscape(kind)?;
            // A fine grid is as good as exact for these smooth functions.
            match dimensions {
                1 => {
                    let line = move |p: &[f64; 1]| f(p[0], 1.0);
                    let truth = integrate_grid(line, [0.0], [3.0], 20_000);
                    (start(Box::new(line), [0.0], [3.0], seed), truth)
                }
                2 => {
                    let ground = move |p: &[f64; 2]| f(p[0], p[1]);
                    let truth = integrate_grid(ground, [0.0; 2], [3.0, 2.0], 400);
                    (start(Box::new(ground), [0.0; 2], [3.0, 2.0], seed), truth)
                }
                _ => return Err(JsError::new("these functions take 1 or 2 numbers")),
            }
        };
        Ok(Self { run, truth })
    }

    /// Adds `count` points. Returns the last `keep` of them, each with its coordinates and its value.
    pub fn throw(&mut self, count: u32, keep: u32) -> Vec<f64> {
        self.run.throw(count, keep)
    }

    /// The number of points, the average value, the estimate and its standard error.
    pub fn numbers(&self) -> Vec<f64> {
        self.run.numbers().to_vec()
    }

    /// What the estimate should be.
    #[wasm_bindgen(getter)]
    pub fn truth(&self) -> f64 {
        self.truth
    }
}

/// The value of `hill`, `waves` or `peak` at a place. With one number, y is 1.
#[wasm_bindgen(js_name = monteCarloFunction)]
pub fn monte_carlo_function(kind: &str, x: f64, y: f64) -> Result<f64, JsError> {
    Ok(landscape(kind)?(x, y))
}

/// The same integral with a grid and with random points, both with at most `points` looks at the function.
/// Returns the points of the grid on each side, the error of the grid, and the standard error of the
/// random points. The function is a round hill in 1 to 10 dimensions, and its integral is 1.
#[wasm_bindgen(js_name = gridAndChance)]
pub fn grid_and_chance(dimensions: u32, points: u32, seed: u32) -> Result<Vec<f64>, JsError> {
    fn both<const D: usize>(points: u32, seed: u32) -> Vec<f64> {
        let hill = |p: &[f64; D]| p.iter().map(|x| 0.5 * PI * (PI * x).sin()).product::<f64>();
        let fits = |side: &u32| side.checked_pow(D as u32).is_some_and(|n| n <= points);
        let side = (2..=points).take_while(fits).last().unwrap_or(1);
        let grid = integrate_grid(hill, [0.0; D], [1.0; D], side as usize);
        let mut run = MonteCarlo::new(hill, [0.0; D], [1.0; D], spread(seed));
        run.by_ref().take(points as usize).for_each(drop);
        vec![f64::from(side), (grid - 1.0).abs(), run.error()]
    }
    let points = points.clamp(2, 1_000_000);
    Ok(match dimensions {
        1 => both::<1>(points, seed),
        2 => both::<2>(points, seed),
        3 => both::<3>(points, seed),
        4 => both::<4>(points, seed),
        5 => both::<5>(points, seed),
        6 => both::<6>(points, seed),
        7 => both::<7>(points, seed),
        8 => both::<8>(points, seed),
        9 => both::<9>(points, seed),
        10 => both::<10>(points, seed),
        _ => return Err(JsError::new("from 1 to 10 dimensions")),
    })
}
