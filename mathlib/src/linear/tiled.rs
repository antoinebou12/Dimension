//! The matrix product as groups of workers compute it on a graphics card, step by step.
//!
//! This is the shader `WGSL_MATMUL_TILED_16` of `mathlib::gpu`, but it runs on the processor, with
//! groups of any size, and keeps what every worker has after each step.

use crate::{Matrix, Storage};

/// What all workers do in one step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TiledPhase {
    /// Each worker copies one number of A and one of B into the shared memory of its group. Together,
    /// the group gets the columns of A and the rows of B from this one on.
    Fetch(usize),
    /// Each worker multiplies its numbers with this index and adds the product to its sum.
    Multiply(usize),
    /// Each worker writes its sum into the result.
    Write,
}

/// The state after one step. The lists have one number for each worker, column by column like C.
#[derive(Clone, Debug)]
pub struct TiledStep {
    /// What happened.
    pub phase: TiledPhase,
    /// The products of this step, or zeros.
    pub products: Vec<f32>,
    /// The sums so far.
    pub sums: Vec<f32>,
}

/// A whole product with its steps.
#[derive(Clone, Debug)]
pub struct TiledProduct {
    /// The product.
    pub result: Matrix<f32>,
    /// The steps, the same ones for each group.
    pub steps: Vec<TiledStep>,
    /// Numbers that all workers together read from A and B.
    pub reads: usize,
}

/// Multiplies `a` and `b` with groups of `size` × `size` workers, one worker for each number of the
/// result. Returns `None` if the shapes do not fit, if a side or `size` is zero, or if a matrix is not
/// stored column by column.
#[must_use]
pub fn tiled_product(a: &Matrix<f32>, b: &Matrix<f32>, size: usize) -> Option<TiledProduct> {
    let [m, k, n] = [a.rows(), a.cols(), b.cols()];
    let by_column = a.storage == Storage::Column && b.storage == Storage::Column;
    if b.rows() != k || [m, k, n, size].contains(&0) || !by_column {
        return None;
    }
    let steps = (0..k).flat_map(|at| {
        let fetch = (at % size == 0).then_some(TiledPhase::Fetch(at));
        fetch.into_iter().chain([TiledPhase::Multiply(at)])
    });
    let mut product = TiledProduct {
        result: Matrix::with_storage(m, n, Storage::Column),
        steps: steps
            .chain([TiledPhase::Write])
            .map(|phase| TiledStep {
                phase,
                products: vec![0.0; m * n],
                sums: vec![0.0; m * n],
            })
            .collect(),
        reads: 0,
    };
    for base_col in (0..n).step_by(size) {
        for base_row in (0..m).step_by(size) {
            run_group(a, b, size, [base_row, base_col], &mut product);
        }
    }
    Some(product)
}

/// The shader for one group, with the names of its variables.
fn run_group(
    a: &Matrix<f32>,
    b: &Matrix<f32>,
    size: usize,
    [base_row, base_col]: [usize; 2],
    product: &mut TiledProduct,
) {
    let [m, k, n] = [a.rows(), a.cols(), b.cols()];
    let workers: Vec<[usize; 2]> = (0..size * size).map(|w| [w / size, w % size]).collect();
    let mut a_tile = vec![0.0; size * size];
    let mut b_tile = vec![0.0; size * size];
    let mut sum = vec![0.0; size * size];
    for step in &mut product.steps {
        match step.phase {
            TiledPhase::Fetch(t_base) => {
                for (worker, &[local_i, local_j]) in workers.iter().enumerate() {
                    let (a_row, a_col) = (base_row + local_i, t_base + local_j);
                    let (b_row, b_col) = (t_base + local_i, base_col + local_j);
                    let (in_a, in_b) = (a_row < m && a_col < k, b_row < k && b_col < n);
                    a_tile[worker] = if in_a { a.get(a_row, a_col) } else { 0.0 };
                    b_tile[worker] = if in_b { b.get(b_row, b_col) } else { 0.0 };
                    product.reads += usize::from(in_a) + usize::from(in_b);
                }
            }
            TiledPhase::Multiply(at) => {
                let at = at % size;
                for (worker, &[local_i, local_j]) in workers.iter().enumerate() {
                    let result = a_tile[local_i * size + at] * b_tile[at * size + local_j];
                    sum[worker] += result;
                    let (i, j) = (base_row + local_i, base_col + local_j);
                    if i < m && j < n {
                        step.products[j * m + i] = result;
                    }
                }
            }
            TiledPhase::Write => {}
        }
        for (worker, &[local_i, local_j]) in workers.iter().enumerate() {
            let (i, j) = (base_row + local_i, base_col + local_j);
            if i < m && j < n {
                step.sums[j * m + i] = sum[worker];
                if step.phase == TiledPhase::Write {
                    product.result.set(i, j, sum[worker]);
                }
            }
        }
    }
}
