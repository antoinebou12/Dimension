//! Tableau-based two-phase simplex implementation.

use super::{SimplexError, SimplexResult, SimplexStatus};
use crate::Storage;
use crate::matrix::Matrix;
use crate::vector::Vector;

const MAX_ITERATIONS: usize = 50_000;
/// If less than this share of the right-hand side is missing, it is rounding.
const MISSING: f64 = 1e-10;

/// What the simplex method does with a table.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SimplexAction {
    /// The variable of `column` starts to grow, and the one of `row` becomes 0.
    Pivot {
        /// Row of the variable that leaves the basis.
        row: usize,
        /// Column of the variable that enters it.
        column: usize,
    },
    /// Nothing makes the objective smaller, so this is the solution.
    Optimal,
    /// The artificial variables cannot become 0, so no solution exists.
    Infeasible,
    /// Nothing stops the variable of this column, so the objective has no smallest value.
    Unbounded {
        /// Column of the variable that can grow forever.
        column: usize,
    },
}

/// One table of the simplex method.
#[derive(Clone, Debug)]
pub struct SimplexStep {
    /// One row for each constraint and the objective row below them. The columns are the n variables,
    /// one artificial variable for each row, and the right-hand side, which ends with −c'x.
    pub table: Matrix<f64>,
    /// Column of the variable that each constraint row belongs to. All other variables are 0.
    pub basis: Vec<usize>,
    /// Phase I: the objective is the sum of the artificial variables, and it has to become 0.
    pub searching: bool,
    /// What happens with this table.
    pub action: SimplexAction,
}

/// Solve LP in standard form: minimize c'x subject to Ax = b, x >= 0.
///
/// - `c`: objective coefficients (length n).
/// - `A`: constraint matrix (m × n).
/// - `b`: right-hand side (length m).
///
/// Returns the solution vector x (length n), objective value, and status.
///
/// # Errors
///
/// Returns `SimplexError::InconsistentDimensions` if dimensions do not match.
/// Returns `SimplexError::Infeasible` if no feasible solution exists.
/// Returns `SimplexError::Unbounded` if the problem is unbounded.
/// Returns `SimplexError::MaxIterationsExceeded` if the iteration limit is hit.
pub fn simplex_solve(
    c: &Vector<f64>,
    a: &Matrix<f64>,
    b: &Vector<f64>,
) -> Result<SimplexResult, SimplexError> {
    let mut tableau = Tableau::new(c, a, b)?;
    tableau.run(c, |_, _, _| {})?;
    let n = tableau.n;
    Ok(SimplexResult {
        x: extract_solution(n, tableau.m, &tableau.tab, &tableau.basis),
        objective: -tableau.corner(),
        status: SimplexStatus::Optimal,
    })
}

/// All tables of [`simplex_solve`], for a look at how it works. The last one tells how it ends.
///
/// # Errors
///
/// Returns `SimplexError::InconsistentDimensions` if dimensions do not match.
/// Returns `SimplexError::MaxIterationsExceeded` if the iteration limit is hit.
pub fn simplex_steps(
    c: &Vector<f64>,
    a: &Matrix<f64>,
    b: &Vector<f64>,
) -> Result<Vec<SimplexStep>, SimplexError> {
    let mut tableau = Tableau::new(c, a, b)?;
    let mut steps = Vec::new();
    let end = tableau.run(c, |now, searching, action| {
        steps.push(SimplexStep {
            table: now.tab.clone(),
            basis: now.basis.clone(),
            searching,
            action,
        });
    });
    match end {
        Ok(()) | Err(SimplexError::Infeasible | SimplexError::Unbounded) => Ok(steps),
        Err(error) => Err(error),
    }
}

/// (m+1) rows × (n + m + 1) columns. Row-major for easy row ops.
/// Rows 0..m: constraints. Row m: objective.
/// Cols 0..n: variables. Cols n..n+m: artificial. Col n+m: right-hand side.
struct Tableau {
    tab: Matrix<f64>,
    basis: Vec<usize>,
    m: usize,
    n: usize,
}

impl Tableau {
    fn new(c: &Vector<f64>, a: &Matrix<f64>, b: &Vector<f64>) -> Result<Self, SimplexError> {
        let (m, n) = (a.rows(), a.cols());
        if b.rows() != m || c.rows() != n || m == 0 || n == 0 {
            return Err(SimplexError::InconsistentDimensions);
        }
        let mut tab = Matrix::with_storage(m + 1, n + m + 1, Storage::Row);
        tab.set_zero();
        for i in 0..m {
            // Flip rows so that b >= 0.
            let sign = if b.get(i) < 0.0 { -1.0 } else { 1.0 };
            for j in 0..n {
                tab.set(i, j, sign * a.get(i, j));
            }
            tab.set(i, n + m, sign * b.get(i));
            tab.set(i, n + i, 1.0);
        }

        // A row starts with its own slack variable if it has one, and otherwise with an artificial.
        let mut basis: Vec<usize> = (n..n + m).collect();
        for j in (0..n).filter(|&j| c.get(j) == 0.0) {
            let mut entries = (0..m).filter(|&i| tab.get(i, j) != 0.0);
            if let (Some(i), None) = (entries.next(), entries.next())
                && (tab.get(i, j) - 1.0).abs() < f64::EPSILON
                && basis[i] >= n
            {
                basis[i] = j;
            }
        }

        // Phase I objective row: the sum of the artificial variables, as reduced costs.
        for i in (0..m).filter(|&i| basis[i] >= n) {
            for j in (0..n).chain([n + m]) {
                tab.set(m, j, tab.get(m, j) - tab.get(i, j));
            }
        }
        Ok(Self { tab, basis, m, n })
    }

    /// The right-hand side of the objective row, which is minus the objective.
    fn corner(&self) -> f64 {
        self.tab.get(self.m, self.n + self.m)
    }

    /// Runs both phases. `watch` sees each table, the phase, and what happens next.
    fn run(
        &mut self,
        c: &Vector<f64>,
        mut watch: impl FnMut(&Self, bool, SimplexAction),
    ) -> Result<(), SimplexError> {
        let largest = (0..self.m).map(|i| self.tab.get(i, self.n + self.m));
        let rounding = MISSING * largest.fold(1.0, f64::max);
        let mut searching = true;
        for _ in 0..MAX_ITERATIONS {
            if searching && self.corner() >= -rounding {
                // The artificial variables that are left are 0. Swap them for others.
                if let Some((row, column)) = self.leftover() {
                    watch(self, true, SimplexAction::Pivot { row, column });
                    self.pivot(row, column);
                    continue;
                }
                self.start_phase_two(c);
                searching = false;
            }
            if !self.improve(searching, &mut watch)? {
                let (action, end) = if searching {
                    (SimplexAction::Infeasible, Err(SimplexError::Infeasible))
                } else {
                    (SimplexAction::Optimal, Ok(()))
                };
                watch(self, searching, action);
                return end;
            }
        }
        Err(SimplexError::MaxIterationsExceeded)
    }

    /// A pivot for a row whose artificial variable is 0. A row without one repeats other rows.
    fn leftover(&self) -> Option<(usize, usize)> {
        (0..self.m)
            .filter(|&i| self.basis[i] >= self.n)
            .find_map(|i| {
                let column = (0..self.n).find(|&j| self.tab.get(i, j).abs() > 1e-12)?;
                Some((i, column))
            })
    }

    /// One pivot that makes the objective smaller. Returns false if there is none.
    fn improve(
        &mut self,
        searching: bool,
        watch: &mut impl FnMut(&Self, bool, SimplexAction),
    ) -> Result<bool, SimplexError> {
        // Entering: the most negative reduced cost, and the first one on a tie.
        let mut enter = None;
        let mut best = -1e-12;
        for j in 0..self.n {
            let cost = self.tab.get(self.m, j);
            if cost < best {
                best = cost;
                enter = Some(j);
            }
        }
        let Some(column) = enter else {
            return Ok(false);
        };
        // Leaving: the smallest ratio b_i / A_ij with A_ij > 0.
        let mut leave = None;
        let mut min_ratio = f64::INFINITY;
        for i in 0..self.m {
            let a_ij = self.tab.get(i, column);
            if a_ij > 1e-12 {
                let ratio = self.tab.get(i, self.n + self.m) / a_ij;
                if ratio < min_ratio {
                    min_ratio = ratio;
                    leave = Some(i);
                }
            }
        }
        let Some(row) = leave else {
            watch(self, searching, SimplexAction::Unbounded { column });
            return Err(SimplexError::Unbounded);
        };
        watch(self, searching, SimplexAction::Pivot { row, column });
        self.pivot(row, column);
        Ok(true)
    }

    fn pivot(&mut self, row: usize, column: usize) {
        pivot(&mut self.tab, self.m, self.n + self.m + 1, row, column);
        self.basis[row] = column;
    }

    /// The objective row holds the reduced costs. A negative one means that c'x falls when this
    /// variable grows.
    fn start_phase_two(&mut self, c: &Vector<f64>) {
        let (m, n) = (self.m, self.n);
        for k in 0..=n + m {
            self.tab.set(m, k, if k < n { c.get(k) } else { 0.0 });
        }
        for i in 0..m {
            let basic = self.basis[i];
            let cost = if basic < n { c.get(basic) } else { 0.0 };
            if cost != 0.0 {
                for k in 0..=n + m {
                    self.tab
                        .set(m, k, self.tab.get(m, k) - cost * self.tab.get(i, k));
                }
            }
        }
    }
}

fn pivot(
    tab: &mut Matrix<f64>,
    num_constraint_rows: usize,
    cols: usize,
    leave_row: usize,
    enter_col: usize,
) {
    let pivot_val = tab.get(leave_row, enter_col);
    assert!(pivot_val.abs() > 1e-15);

    #[cfg(feature = "simd")]
    {
        use crate::cpu::simd::{scalar_mul_f64, sub_f64};
        let data = tab.data_mut();
        let stride = cols;
        let pivot_start = leave_row * stride;
        let mut pivot_copy = vec![0.0_f64; cols];
        pivot_copy.copy_from_slice(&data[pivot_start..pivot_start + cols]);
        let mut temp = vec![0.0_f64; cols];
        scalar_mul_f64(1.0 / pivot_val, &pivot_copy, &mut temp);
        data[pivot_start..pivot_start + cols].copy_from_slice(&temp);
        // Use normalized pivot row (in temp) for elimination: row_i -= fac * normalized_pivot_row
        pivot_copy.copy_from_slice(&temp);
        let mut row_buf = vec![0.0_f64; cols];
        for i in 0..=num_constraint_rows {
            if i == leave_row {
                continue;
            }
            let fac = data[i * stride + enter_col];
            if fac.abs() > 1e-15 {
                let row_start = i * stride;
                scalar_mul_f64(fac, &pivot_copy, &mut temp);
                sub_f64(&data[row_start..row_start + cols], &temp, &mut row_buf[..]);
                data[row_start..row_start + cols].copy_from_slice(&row_buf);
            }
        }
    }

    #[cfg(not(feature = "simd"))]
    {
        for j in 0..cols {
            tab.set(leave_row, j, tab.get(leave_row, j) / pivot_val);
        }
        for i in 0..=num_constraint_rows {
            if i == leave_row {
                continue;
            }
            let fac = tab.get(i, enter_col);
            if fac.abs() > 1e-15 {
                for j in 0..cols {
                    tab.set(i, j, tab.get(i, j) - fac * tab.get(leave_row, j));
                }
            }
        }
    }
}

fn extract_solution(n: usize, m: usize, tab: &Matrix<f64>, basic_col: &[usize]) -> Vector<f64> {
    let mut x = Vector::with_capacity(n);
    x.set_zero();
    let rhs_col = n + m;
    for (i, &jb) in basic_col.iter().enumerate().take(m) {
        if jb < n {
            x.set(jb, tab.get(i, rhs_col));
        }
    }
    x
}
