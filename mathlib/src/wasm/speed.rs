//! WASM bindings for the pages about speed: lanes, trips to the graphics card, and groups of workers.

use std::hint::black_box;
use std::ops::{Add, Mul};

use wasm_bindgen::prelude::*;

use crate::cpu::rounds::{Round, Work, rounds_f32, rounds_f64};
use crate::cpu::{sequential, simd};
use crate::linear::tiled::{TiledPhase, TiledProduct, tiled_product};
use crate::{Matrix, Storage};

fn work(name: &str, factor: f64) -> Result<Work, JsError> {
    match name {
        "add" => Ok(Work::Add),
        "scale" => Ok(Work::Scale(factor)),
        "dot" => Ok(Work::Dot),
        _ => Err(JsError::new("the work is add, scale or dot")),
    }
}

fn single(numbers: &[f64]) -> Vec<f32> {
    numbers.iter().map(|&x| x as f32).collect()
}

/// The rounds of a loop over two lists of the same length, with 8 numbers for each round: the first
/// index, the count of lanes, their four results, the sum so far, and the count of instructions.
#[wasm_bindgen(js_name = laneRounds)]
pub fn lane_rounds(
    name: &str,
    factor: f64,
    a: &[f64],
    b: &[f64],
    double: bool,
    lanes: bool,
) -> Result<Vec<f64>, JsError> {
    if a.len() != b.len() {
        return Err(JsError::new("both lists need the same length"));
    }
    let work = work(name, factor)?;
    let rounds = if double {
        rounds_f64(work, a, b, lanes)
    } else {
        rounds_f32(work, &single(a), &single(b), lanes)
    };
    let numbers = |round: &Round| {
        let [p, q, r, s] = round.results;
        let [at, lanes, instructions] =
            [round.at, round.lanes, round.instructions].map(|x| x as f64);
        [at, lanes, p, q, r, s, round.total, instructions]
    };
    Ok(rounds.iter().flat_map(numbers).collect())
}

/// The steps of a matrix product with groups of workers.
#[wasm_bindgen]
pub struct TiledSteps(TiledProduct);

#[wasm_bindgen]
impl TiledSteps {
    /// Multiplies A (m × k) and B (k × n), both column by column, with groups of `size` × `size`.
    #[wasm_bindgen(constructor)]
    pub fn new(
        m: usize,
        k: usize,
        n: usize,
        a: &[f32],
        b: &[f32],
        size: usize,
    ) -> Result<TiledSteps, JsError> {
        if a.len() != m * k || b.len() != k * n {
            return Err(JsError::new("the count of numbers does not fit the shape"));
        }
        let a = Matrix::from_vec(a, m, k, Storage::Column);
        let b = Matrix::from_vec(b, k, n, Storage::Column);
        tiled_product(&a, &b, size)
            .map(Self)
            .ok_or_else(|| JsError::new("a side is zero"))
    }

    /// Steps of each group.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.0.steps.len()
    }

    /// Numbers that all workers together read from A and B.
    #[wasm_bindgen(getter)]
    pub fn reads(&self) -> usize {
        self.0.reads
    }

    /// Two numbers: 0 for fetching, 1 for multiplying or 2 for writing, and the index in k.
    pub fn phase(&self, step: usize) -> Vec<usize> {
        match self.0.steps.get(step).map(|step| step.phase) {
            Some(TiledPhase::Fetch(at)) => vec![0, at],
            Some(TiledPhase::Multiply(at)) => vec![1, at],
            _ => vec![2, 0],
        }
    }

    /// The products of a step, column by column.
    pub fn products(&self, step: usize) -> Vec<f32> {
        let step = self.0.steps.get(step);
        step.map_or_else(Vec::new, |step| step.products.clone())
    }

    /// The sums after a step, column by column.
    pub fn sums(&self, step: usize) -> Vec<f32> {
        let step = self.0.steps.get(step);
        step.map_or_else(Vec::new, |step| step.sums.clone())
    }
}

/// Numbers around 0.5 without a pattern that the processor could guess.
fn numbers(n: usize) -> Vec<f64> {
    let mut state = 1_u32;
    let mut next = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(state >> 8) / f64::from(1 << 24)
    };
    (0..n).map(|_| next()).collect()
}

/// Reads a number so that the compiler cannot join it with its neighbors.
fn alone<T: Copy>(x: &T) -> T {
    // SAFETY: a number behind a reference can always be read.
    unsafe { std::ptr::read_volatile(x) }
}

/// Add, scale and dot for one kind of number.
struct Loops<T> {
    add: fn(&[T], &[T], &mut [T]),
    scale: fn(T, &[T], &mut [T]),
    dot: fn(&[T], &[T]) -> T,
}

impl<T: Copy + From<f32> + Into<f64> + Add<Output = T> + Mul<Output = T> + 'static> Loops<T> {
    /// Loops that really take one number at a time. The compiler would turn some of the loops in
    /// `cpu::sequential` into loops with lanes.
    fn one_by_one() -> Self {
        Self {
            add: |a, b, out| {
                for ((out, x), y) in out.iter_mut().zip(a).zip(b) {
                    *out = alone(x) + alone(y);
                }
            },
            scale: |s, a, out| {
                for (out, x) in out.iter_mut().zip(a) {
                    *out = s * alone(x);
                }
            },
            dot: |a, b| {
                let products = a.iter().zip(b).map(|(x, y)| alone(x) * alone(y));
                products.fold(T::from(0.0), |sum, x| sum + x)
            },
        }
    }

    /// One round of the work. It returns a number of the result, so that the compiler cannot skip it.
    fn round(self, work: Work, a: Vec<T>, b: Vec<T>) -> Box<dyn FnMut() -> f64> {
        let mut out = b.clone();
        let last = |x: &[T]| x.last().map_or(0.0, |&x| x.into());
        match work {
            Work::Add => Box::new(move || {
                (self.add)(black_box(&a), black_box(&b), &mut out);
                last(black_box(&out))
            }),
            Work::Scale(s) => Box::new(move || {
                (self.scale)(T::from(s as f32), black_box(&a), &mut out);
                last(black_box(&out))
            }),
            Work::Dot => Box::new(move || (self.dot)(black_box(&a), black_box(&b)).into()),
        }
    }
}

/// The loops of a module of `cpu` for one kind of number.
macro_rules! loops {
    ($module:ident, $add:ident, $scale:ident, $dot:ident) => {
        Loops {
            add: $module::$add,
            scale: $module::$scale,
            dot: $module::$dot,
        }
    };
}

/// Something to time. It prepares its numbers once, and `run` repeats the work.
#[wasm_bindgen]
pub struct SpeedJob {
    round: Box<dyn FnMut() -> f64>,
    bytes: usize,
}

#[wasm_bindgen]
impl SpeedJob {
    /// A loop over vectors with `n` numbers: add, scale or dot. `way` is "one" for one number at a
    /// time, "plain" for the plain loop of the library, which the compiler may turn into lanes, or
    /// "lanes" for the loop of the library with lanes.
    pub fn vector(name: &str, n: usize, double: bool, way: &str) -> Result<SpeedJob, JsError> {
        let work = work(name, 0.75)?;
        let (a, b) = (numbers(n), numbers(n));
        let round = if double {
            let loops = match way {
                "one" => Loops::one_by_one(),
                "plain" => loops!(sequential, add_f64, scalar_mul_f64, dot_f64),
                _ => loops!(simd, add_f64, scalar_mul_f64, dot_f64),
            };
            loops.round(work, a, b)
        } else {
            let loops = match way {
                "one" => Loops::one_by_one(),
                "plain" => loops!(sequential, add_f32, scalar_mul_f32, dot_f32),
                _ => loops!(simd, add_f32, scalar_mul_f32, dot_f32),
            };
            loops.round(work, single(&a), single(&b))
        };
        let lists = if work == Work::Add { 3 } else { 2 };
        let bytes = lists * n * if double { 8 } else { 4 };
        Ok(SpeedJob { round, bytes })
    }

    /// The product of two n × n matrices with 32-bit numbers, on the processor.
    pub fn product(n: usize) -> SpeedJob {
        let a = Matrix::from_vec(&single(&numbers(n * n)), n, n, Storage::Column);
        let b = a.clone();
        SpeedJob {
            round: Box::new(move || {
                let c = black_box(&a) * black_box(&b);
                black_box(&c).data().last().map_or(0.0, |&x| x.into())
            }),
            bytes: 3 * n * n * size_of::<f32>(),
        }
    }

    /// Repeats the work.
    pub fn run(&mut self, times: u32) -> f64 {
        (0..times).map(|_| black_box((self.round)())).sum()
    }

    /// Memory of the numbers that the work reads and writes, in bytes.
    #[wasm_bindgen(getter)]
    pub fn bytes(&self) -> usize {
        self.bytes
    }
}

#[cfg(feature = "gpu")]
#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = performance, js_name = now)]
    fn clock() -> f64;
}

/// Adds one vector to another one on the graphics card `rounds` times, both with `n` numbers. The
/// promise gives the milliseconds for copying there, for computing and for copying back, or null if
/// the card is not ready or computed something wrong. See [`add_trip`](crate::gpu::add_trip) for `stops`.
#[cfg(feature = "gpu")]
#[wasm_bindgen(js_name = gpuTrip)]
pub fn gpu_trip(n: usize, rounds: u32, stops: bool) -> js_sys::Promise {
    let start: Vec<f32> = (0..n).map(|i| (i % 100) as f32).collect();
    let step: Vec<f32> = (0..n).map(|i| (i % 3) as f32).collect();
    wasm_bindgen_futures::future_to_promise(async move {
        let trip = crate::gpu::add_trip(&start, &step, rounds, stops, clock).await;
        let right = |numbers: &[f32]| {
            let sum = |i: usize| start[i] + rounds as f32 * step[i];
            [0, n / 2, n - 1]
                .iter()
                .all(|&i| (numbers[i] - sum(i)).abs() < 0.5)
        };
        Ok(match trip.filter(|trip| right(&trip.numbers)) {
            Some(trip) => {
                js_sys::Float64Array::from([trip.there, trip.work, trip.back].as_slice()).into()
            }
            None => JsValue::NULL,
        })
    })
}
