//! Gaussian elimination and LU as a list of steps, for pages that explain them.
//!
//! [`solve_steps`] works on the equations [A | b], as one does by hand. It also tells apart systems
//! without an answer and systems with many. [`lu_steps`] keeps the factors in the places where the
//! zeros appear, as [`Lu`] does, and then solves the two triangles. It can leave out the row swaps
//! or round like `f32`, to show why both matter.
//!
//! To solve a system, use [`solve`](super::solve::solve). It does the same without the notes.
//!
//! ```
//! use mathlib::linear::elimination::{Answer, solve_steps};
//! use mathlib::{Matrix, Storage, Vector};
//!
//! // x + y = 2 and x + y = 3 can never hold together.
//! let a = Matrix::from_vec(&[1.0, 1.0, 1.0, 1.0], 2, 2, Storage::Row);
//! let trace = solve_steps(&a, &Vector::from_slice(&[2.0, 3.0])).unwrap();
//! assert_eq!(trace.answer, Answer::None { row: 1 });
//! ```

use super::lu::Lu;
use super::solve::SolveError;
use crate::decomposition::svd::svd_econ;
use crate::matrix::Matrix;
use crate::vector::Vector;

/// Numbers below this part of the largest one count as zero in [`solve_steps`], because rounding
/// leaves such numbers behind where there should be a zero.
const NOISE: f64 = 1e-12;

/// What a step does. Rows, columns and unknowns count from 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    /// Nothing is done yet.
    Start,
    /// Rows `row` and `other` change places, so that the largest number of the column comes first.
    Swap {
        /// The column that needs a pivot.
        column: usize,
        /// Where the pivot belongs.
        row: usize,
        /// Where it was.
        other: usize,
    },
    /// Row `row` loses `factor` times row `from`, which leaves a zero in the column.
    Subtract {
        /// The column that gets the zero.
        column: usize,
        /// The row with the pivot.
        from: usize,
        /// The row that changes.
        row: usize,
        /// The number to clear, divided by the pivot.
        factor: f64,
    },
    /// The column has only zeros where a pivot should be.
    NoPivot {
        /// That column.
        column: usize,
    },
    /// L y = P b gives one more number of y, from top to bottom.
    Forward {
        /// Its place.
        row: usize,
    },
    /// U x = y gives one more unknown, from bottom to top.
    Backward {
        /// Its place.
        row: usize,
    },
}

/// The equations after a step.
#[derive(Clone, Debug)]
pub struct Equations {
    /// What happened.
    pub action: Action,
    /// The numbers in front of the unknowns.
    pub a: Matrix<f64>,
    /// The right sides.
    pub b: Vec<f64>,
    /// Which of the original equations each row comes from.
    pub order: Vec<usize>,
}

/// What a system of equations has to say about x.
#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    /// There is one x.
    One(Vec<f64>),
    /// There is none, because this row says 0 = something else.
    None {
        /// The row at the end of the elimination.
        row: usize,
    },
    /// Every `point` + any multiple of the `directions` is one.
    Many {
        /// One of the answers.
        point: Vec<f64>,
        /// Where one can go from there.
        directions: Vec<Vec<f64>>,
    },
}

/// All steps of an elimination, and what they lead to.
#[derive(Clone, Debug)]
pub struct SolveSteps {
    /// From the start to the last step.
    pub steps: Vec<Equations>,
    /// The result.
    pub answer: Answer,
}

/// Solves A x = b like by hand, and keeps the equations after every step.
///
/// The steps back to the unknowns clear the rest of each row, so that it reads "xᵢ = number".
///
/// # Errors
///
/// [`SolveError::NotSquare`] if A is not square or b has another length. A system without exactly
/// one answer is no error, see [`Answer`].
pub fn solve_steps(a: &Matrix<f64>, b: &Vector<f64>) -> Result<SolveSteps, SolveError> {
    let n = a.rows();
    if a.cols() != n || b.rows() != n {
        return Err(SolveError::NotSquare);
    }
    let largest = |values: &[f64]| values.iter().fold(0.0_f64, |top, v| top.max(v.abs()));
    let tiny = NOISE * largest(a.data());
    let mut now = Equations {
        action: Action::Start,
        a: a.clone(),
        b: b.data().to_vec(),
        order: (0..n).collect(),
    };
    let mut steps = vec![now.clone()];
    let mut keep = |now: &Equations, action| {
        steps.push(Equations {
            action,
            ..now.clone()
        });
    };
    let mut pivots = Vec::new();
    for column in 0..n {
        let row = pivots.len();
        let other = largest_below(&now.a, column, row);
        if now.a.get(other, column).abs() <= tiny {
            (row..n).for_each(|i| now.a.set(i, column, 0.0));
            keep(&now, Action::NoPivot { column });
            continue;
        }
        if other != row {
            swap_rows(&mut now.a, row, other);
            now.b.swap(row, other);
            now.order.swap(row, other);
            keep(&now, Action::Swap { column, row, other });
        }
        for i in row + 1..n {
            let factor = now.a.get(i, column) / now.a.get(row, column);
            if factor == 0.0 {
                continue;
            }
            now.a.set(i, column, 0.0);
            for j in column + 1..n {
                let left = now.a.get(i, j) - factor * now.a.get(row, j);
                now.a.set(i, j, if left.abs() <= tiny { 0.0 } else { left });
            }
            now.b[i] -= factor * now.b[row];
            let action = Action::Subtract {
                column,
                from: row,
                row: i,
                factor,
            };
            keep(&now, action);
        }
        pivots.push(column);
    }

    let rank = pivots.len();
    let none = NOISE * largest(b.data()).max(largest(a.data()));
    let answer = if let Some(row) = (rank..n).find(|&i| now.b[i].abs() > none) {
        Answer::None { row }
    } else if rank < n {
        many(&now, &pivots)
    } else {
        for row in (0..n).rev() {
            let known: f64 = (row + 1..n).map(|j| now.a.get(row, j) * now.b[j]).sum();
            now.b[row] = (now.b[row] - known) / now.a.get(row, row);
            (0..n).for_each(|j| now.a.set(row, j, f64::from(u8::from(j == row))));
            keep(&now, Action::Backward { row });
        }
        Answer::One(now.b)
    };
    Ok(SolveSteps { steps, answer })
}

/// The answers of a system with fewer pivots than unknowns: each unknown without one is free.
fn many(end: &Equations, pivots: &[usize]) -> Answer {
    let n = end.b.len();
    let back = |b: &dyn Fn(usize) -> f64, mut x: Vec<f64>| {
        for (row, &column) in pivots.iter().enumerate().rev() {
            let known: f64 = (column + 1..n).map(|j| end.a.get(row, j) * x[j]).sum();
            x[column] = (b(row) - known) / end.a.get(row, column);
        }
        x
    };
    let free = (0..n).filter(|column| !pivots.contains(column));
    let unit = |i: usize| (0..n).map(|j| f64::from(u8::from(i == j))).collect();
    Answer::Many {
        point: back(&|row| end.b[row], vec![0.0; n]),
        directions: free.map(|column| back(&|_| 0.0, unit(column))).collect(),
    }
}

/// How [`lu_steps`] calculates. The default is what [`Lu`] does.
#[derive(Clone, Copy, Debug)]
pub struct LuOptions {
    /// Bring the largest number of the column to the diagonal first.
    pub swaps: bool,
    /// Round every result to an `f32`, which has about 7 digits instead of 16.
    pub single: bool,
}

impl Default for LuOptions {
    fn default() -> Self {
        Self {
            swaps: true,
            single: false,
        }
    }
}

/// The numbers of an LU decomposition and its two triangular solves after a step.
#[derive(Clone, Debug)]
pub struct Factors {
    /// What happened.
    pub action: Action,
    /// U on and above the diagonal. Below it the factors, which are L, and what is left of A.
    pub lu: Matrix<f64>,
    /// Row i of P A is row `order[i]` of A.
    pub order: Vec<usize>,
    /// y with L y = P b. NaN for numbers that are not known yet.
    pub y: Vec<f64>,
    /// x with U x = y. NaN for numbers that are not known yet.
    pub x: Vec<f64>,
}

/// Decomposes P A = L U, solves L y = P b and U x = y, and keeps the numbers after every step.
///
/// If a pivot is zero, the last step is [`Action::NoPivot`]. Without row swaps this also happens
/// for matrices that have a decomposition.
///
/// # Errors
///
/// [`SolveError::NotSquare`] if A is not square or b has another length.
pub fn lu_steps(
    a: &Matrix<f64>,
    b: &Vector<f64>,
    options: LuOptions,
) -> Result<Vec<Factors>, SolveError> {
    let n = a.rows();
    if a.cols() != n || b.rows() != n {
        return Err(SolveError::NotSquare);
    }
    // One operation in f64, rounded to f32, gives the same number as the operation in f32.
    let round = |x: f64| {
        if options.single {
            f64::from(x as f32)
        } else {
            x
        }
    };
    let mut lu = a.clone();
    lu.data_mut().iter_mut().for_each(|x| *x = round(*x));
    let mut now = Factors {
        action: Action::Start,
        lu,
        order: (0..n).collect(),
        y: vec![f64::NAN; n],
        x: vec![f64::NAN; n],
    };
    let mut steps = vec![now.clone()];
    let mut keep = |now: &Factors, action| {
        steps.push(Factors {
            action,
            ..now.clone()
        });
    };
    for column in 0..n {
        let other = if options.swaps {
            largest_below(&now.lu, column, column)
        } else {
            column
        };
        if now.lu.get(other, column) == 0.0 {
            keep(&now, Action::NoPivot { column });
            return Ok(steps);
        }
        if other != column {
            swap_rows(&mut now.lu, column, other);
            now.order.swap(column, other);
            let row = column;
            keep(&now, Action::Swap { column, row, other });
        }
        for row in column + 1..n {
            let factor = round(now.lu.get(row, column) / now.lu.get(column, column));
            now.lu.set(row, column, factor);
            for j in column + 1..n {
                let part = round(factor * now.lu.get(column, j));
                now.lu.set(row, j, round(now.lu.get(row, j) - part));
            }
            if factor != 0.0 {
                let action = Action::Subtract {
                    column,
                    from: column,
                    row,
                    factor,
                };
                keep(&now, action);
            }
        }
    }
    for row in 0..n {
        let start = round(b.get(now.order[row]));
        now.y[row] = (0..row).fold(start, |sum, j| {
            round(sum - round(now.lu.get(row, j) * now.y[j]))
        });
        keep(&now, Action::Forward { row });
    }
    for row in (0..n).rev() {
        let sum = (row + 1..n).fold(now.y[row], |sum, j| {
            round(sum - round(now.lu.get(row, j) * now.x[j]))
        });
        now.x[row] = round(sum / now.lu.get(row, row));
        keep(&now, Action::Backward { row });
    }
    Ok(steps)
}

/// Multiplications and divisions of an LU decomposition of an n × n matrix, and of the two
/// triangular solves for one right side: (n³ − n) / 3 and n².
#[must_use]
pub fn lu_work(n: u64) -> (u64, u64) {
    ((n * n * n - n) / 3, n * n)
}

/// How much a relative error of b can grow in x at most: the largest stretch of A divided by the
/// smallest one. Infinite if A is singular.
#[must_use]
pub fn condition_number(a: &Matrix<f64>) -> f64 {
    let svd = svd_econ(a);
    let sigma = svd.sigma().data();
    let largest = sigma.iter().copied().fold(0.0, f64::max);
    let smallest = sigma.iter().copied().fold(f64::INFINITY, f64::min);
    if smallest <= f64::EPSILON * largest {
        f64::INFINITY
    } else {
        largest / smallest
    }
}

/// Solves A x = b for every b whose numbers are each off by `error` up or down.
///
/// If no number of b is off by more, x lies between these 2ⁿ corners. Bit i of the place in the
/// list tells the direction of the error in `b[i]`.
///
/// # Errors
///
/// [`SolveError::NotSquare`] or [`SolveError::Singular`], as for [`solve`](super::solve::solve).
pub fn corners(
    a: &Matrix<f64>,
    b: &Vector<f64>,
    error: f64,
) -> Result<Vec<Vector<f64>>, SolveError> {
    let n = a.rows();
    if b.rows() != n {
        return Err(SolveError::NotSquare);
    }
    let lu = Lu::new(a)?;
    let corner = |bits: usize| {
        let moved = |i: usize| b.get(i) + if bits >> i & 1 == 1 { error } else { -error };
        lu.solve(&Vector::from_slice(&(0..n).map(moved).collect::<Vec<_>>()))
    };
    Ok((0..1 << n).map(corner).collect())
}

/// The row from `row` on with the largest number of the column, the first one if there are several.
fn largest_below(a: &Matrix<f64>, column: usize, row: usize) -> usize {
    (row + 1..a.rows()).fold(row, |best, i| {
        if a.get(i, column).abs() > a.get(best, column).abs() {
            i
        } else {
            best
        }
    })
}

fn swap_rows(a: &mut Matrix<f64>, row: usize, other: usize) {
    for j in 0..a.cols() {
        let (above, below) = (a.get(row, j), a.get(other, j));
        a.set(row, j, below);
        a.set(other, j, above);
    }
}
