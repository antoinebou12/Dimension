//! Work to be timed in the browser: the kernels of this library, ready to run again and again.
//!
//! A job prepares its numbers once. `run(times)` repeats the work and returns a number that depends
//! on the result, so that the compiler cannot leave the work out. The clock is on the other side, in
//! `demo/wasm-demo/timing.js`.

use std::hint::black_box;

use wasm_bindgen::prelude::*;

use crate::cpu::sequential;
#[cfg(feature = "simd")]
use crate::cpu::simd;
use crate::linear::product::{LoopOrder, multiply};
use crate::structure::access::{Walk, sum_walk};
use crate::structure::patterns;
use crate::structure::sparse::mul_triplets;
use crate::summation::{kahan_sum, naive_sum};
use crate::{Matrix, SparseMatrixCCS, SparseMatrixCRS, SparseStorage, Storage, Vector};

/// Something to time.
#[wasm_bindgen]
pub struct BenchJob {
    round: Box<dyn FnMut() -> f64>,
    bytes: usize,
    operations: usize,
}

/// Numbers around 0.5 without a pattern that the processor could guess.
fn numbers(n: usize) -> Vec<f64> {
    let mut state = 1;
    (0..n).map(|_| patterns::split_mix(&mut state)).collect()
}

fn single(values: &[f64]) -> Vec<f32> {
    values.iter().map(|&x| x as f32).collect()
}

pub(super) fn loop_order(name: &str) -> Result<LoopOrder, JsError> {
    match name {
        "ijk" => Ok(LoopOrder::Ijk),
        "ikj" => Ok(LoopOrder::Ikj),
        "jki" => Ok(LoopOrder::Jki),
        "blocked" => Ok(LoopOrder::Blocked),
        _ => Err(JsError::new("the loop order is ijk, ikj, jki or blocked")),
    }
}

#[wasm_bindgen]
impl BenchJob {
    /// Repeats the work.
    pub fn run(&mut self, times: u32) -> f64 {
        (0..times).map(|_| black_box((self.round)())).sum()
    }

    /// Memory of the numbers that the work reads, in bytes.
    #[wasm_bindgen(getter)]
    pub fn bytes(&self) -> f64 {
        self.bytes as f64
    }

    /// Additions and multiplications in one repetition.
    #[wasm_bindgen(getter)]
    pub fn operations(&self) -> f64 {
        self.operations as f64
    }

    /// Adds all entries of an n × n matrix that is stored column by column.
    #[wasm_bindgen(js_name = matrixSum)]
    pub fn matrix_sum(n: usize, by_row: bool) -> BenchJob {
        let matrix = Matrix::from_vec(&numbers(n * n), n, n, Storage::Column);
        let order = if by_row { Walk::ByRow } else { Walk::ByColumn };
        BenchJob {
            round: Box::new(move || sum_walk(black_box(&matrix), order)),
            bytes: n * n * 8,
            operations: n * n,
        }
    }

    /// Product of two n × n matrices with one of the loop orders ijk, ikj, jki and blocked.
    pub fn product(n: usize, order: &str, double: bool) -> Result<BenchJob, JsError> {
        fn job<T>(n: usize, order: LoopOrder, a: Vec<T>, last: fn(T) -> f64) -> BenchJob
        where
            T: Copy
                + Default
                + From<u8>
                + std::ops::AddAssign
                + std::ops::Mul<Output = T>
                + 'static,
        {
            let b = a.clone();
            let mut c = vec![T::default(); n * n];
            BenchJob {
                round: Box::new(move || {
                    multiply(order, [n; 3], black_box(&a), black_box(&b), &mut c);
                    black_box(&c).last().map_or(0.0, |&x| last(x))
                }),
                bytes: 3 * n * n * size_of::<T>(),
                operations: 2 * n * n * n,
            }
        }
        let order = loop_order(order)?;
        let a = numbers(n * n);
        Ok(if double {
            job(n, order, a, |x| x)
        } else {
            job(n, order, single(&a), f64::from)
        })
    }

    /// Adds n numbers. `method` is naive (one by one), lanes (several at a time) or kahan.
    pub fn sum(n: usize, method: &str, double: bool) -> Result<BenchJob, JsError> {
        let values = numbers(n);
        let round = if double {
            let add: fn(&[f64]) -> f64 = match method {
                "naive" => naive_sum,
                "kahan" => kahan_sum,
                #[cfg(feature = "simd")]
                "lanes" => simd::sum_f64,
                _ => return Err(JsError::new("the sum is naive, lanes or kahan")),
            };
            Box::new(move || add(black_box(&values))) as Box<dyn FnMut() -> f64>
        } else {
            let add: fn(&[f32]) -> f32 = match method {
                "naive" => naive_sum,
                "kahan" => kahan_sum,
                #[cfg(feature = "simd")]
                "lanes" => simd::sum_f32,
                _ => return Err(JsError::new("the sum is naive, lanes or kahan")),
            };
            let values = single(&values);
            Box::new(move || f64::from(add(black_box(&values))))
        };
        Ok(BenchJob {
            round,
            bytes: n * if double { 8 } else { 4 },
            operations: n,
        })
    }

    /// Dot product of two lists of n numbers, one by one or with several at a time.
    pub fn dot(n: usize, lanes: bool, double: bool) -> Result<BenchJob, JsError> {
        #[cfg(not(feature = "simd"))]
        if lanes {
            return Err(JsError::new("this build has no SIMD"));
        }
        let a = numbers(n);
        let b: Vec<f64> = a.iter().rev().copied().collect();
        let round = if double {
            let dot = match lanes {
                #[cfg(feature = "simd")]
                true => simd::dot_f64,
                _ => sequential::dot_f64,
            };
            Box::new(move || dot(black_box(&a), black_box(&b))) as Box<dyn FnMut() -> f64>
        } else {
            let dot = match lanes {
                #[cfg(feature = "simd")]
                true => simd::dot_f32,
                _ => sequential::dot_f32,
            };
            let (a, b) = (single(&a), single(&b));
            Box::new(move || f64::from(dot(black_box(&a), black_box(&b))))
        };
        Ok(BenchJob {
            round,
            bytes: 2 * n * if double { 8 } else { 4 },
            operations: 2 * n,
        })
    }

    /// Matrix times vector for an n × n matrix with `per_row` entries in each row at random places.
    /// `format` is dense, coo, csr or csc.
    #[wasm_bindgen(js_name = matrixVector)]
    pub fn matrix_vector(n: usize, per_row: usize, format: &str) -> Result<BenchJob, JsError> {
        if per_row > n {
            return Err(JsError::new("a row has only n places"));
        }
        let triplets = patterns::scattered(n, per_row, 7);
        let x = Vector::from_slice(&numbers(n));
        let entries = triplets.len();
        let last = |y: Vector<f64>| y.data().last().copied().unwrap_or(0.0);
        let (round, bytes): (Box<dyn FnMut() -> f64>, usize) = match format {
            "dense" => {
                let mut matrix = Matrix::<f64>::with_storage(n, n, Storage::Column);
                for t in &triplets {
                    matrix.set(t.i as usize, t.j as usize, t.val);
                }
                let round = move || last(black_box(&matrix) * black_box(&x));
                (Box::new(round), n * n * 8)
            }
            "coo" => {
                let bytes = size_of_val(triplets.as_slice());
                let round = move || last(mul_triplets(n, black_box(&triplets), black_box(&x)));
                (Box::new(round), bytes)
            }
            "csr" => {
                let matrix = SparseMatrixCRS::from_triplets(n, n, &triplets);
                let bytes = matrix.bytes();
                let round = move || last(black_box(&matrix).mul_vector(black_box(&x)));
                (Box::new(round), bytes)
            }
            "csc" => {
                let matrix = SparseMatrixCCS::from_triplets(n, n, &triplets);
                let bytes = matrix.bytes();
                let round = move || last(black_box(&matrix).mul_vector(black_box(&x)));
                (Box::new(round), bytes)
            }
            _ => return Err(JsError::new("the format is dense, coo, csr or csc")),
        };
        let operations = 2 * if format == "dense" { n * n } else { entries };
        Ok(BenchJob {
            round,
            bytes,
            operations,
        })
    }
}
