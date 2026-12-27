use crate::convert::{Numbers, Table, invalid, require, rows, vector};
use algorithms::optimization::conjugate_gradient;
use algorithms::optimization::pgs::Bounded;
use algorithms::optimization::proximal::Fit;
use pyo3::prelude::*;

type Rows = Vec<Vec<f64>>;

/// Matrices: equations, decompositions and linear programs.
#[pymodule]
pub mod linear {
    use super::*;

    /// Solves a x = b for a square matrix, with LU decomposition.
    #[pyfunction]
    fn solve(a: Table, b: Numbers) -> PyResult<Vec<f64>> {
        let a = a.square()?;
        require(b.0.len() == a.rows(), "b must have one number per row of a")?;
        let x = mathlib::solve(&a, &vector(&b)).map_err(invalid)?;
        Ok(x.as_slice().to_vec())
    }

    /// Solves a x = b step by step (conjugate gradient), for a symmetric and positive definite
    /// matrix. It stops when the error is below `tolerance` times the length of b. Returns x and the
    /// number of steps.
    #[pyfunction]
    #[pyo3(name = "conjugate_gradient", signature = (a, b, tolerance=1e-10))]
    fn solve_in_steps(
        py: Python<'_>,
        a: Table,
        b: Numbers,
        tolerance: f64,
    ) -> PyResult<(Vec<f64>, usize)> {
        let (n, b) = (b.0.len(), b.0);
        require(
            a.rows == n && a.columns == n,
            "a must be square, with one row per number of b",
        )?;
        let at = |row: usize, column: usize| a.data[row * n + column];
        let same = |x: f64, y: f64| (x - y).abs() <= 1e-9 * x.abs().max(y.abs());
        let symmetric = (0..n).all(|i| (0..i).all(|k| same(at(i, k), at(k, i))));
        require(symmetric, "a must be symmetric")?;
        let dot = |x: &[f64], y: &[f64]| x.iter().zip(y).map(|(x, y)| x * y).sum::<f64>();
        let multiply = |x: &[f64], out: &mut [f64]| {
            for (out, row) in out.iter_mut().zip(a.data.chunks_exact(n)) {
                *out = dot(row, x);
            }
        };
        let (error, most) = (tolerance * dot(&b, &b).sqrt(), 10 * n + 100);
        let result = py.detach(|| conjugate_gradient::solve(multiply, &b, error, most));
        let (x, steps) = result.map_err(invalid)?;
        require(steps < most, "the error does not get below the tolerance")?;
        Ok((x, steps))
    }

    /// Fits a x to b with few columns: the lowest |a x − b|² / 2 + price · Σ |x| (lasso). Most
    /// numbers of x are exactly 0, and more of them with a higher price.
    #[pyfunction]
    fn lasso(py: Python<'_>, a: Table, b: Numbers, price: f64) -> PyResult<Vec<f64>> {
        require(b.0.len() == a.rows, "b must have one number per row of a")?;
        require(price >= 0.0, "price must be at least 0")?;
        let fit = Fit::new(a.data, a.columns, b.0, price);
        Ok(py.detach(|| fit.best(1e-12, 100_000)).0)
    }

    /// The lowest point of xᵀ a x / 2 − b · x with low ≤ x ≤ high, for a symmetric and positive
    /// definite matrix (projected Gauss-Seidel). Limits can be infinite.
    #[pyfunction]
    fn solve_bounded(
        py: Python<'_>,
        a: Table,
        b: Numbers,
        low: Numbers,
        high: Numbers,
    ) -> PyResult<Vec<f64>> {
        let bowl = Bounded::new(a.data, b.0, low.0, high.0).map_err(invalid)?;
        let mut x = vec![0.0; bowl.size()];
        py.detach(|| bowl.solve(&mut x, 1e-12, 100_000));
        Ok(x)
    }

    /// The x that brings a x closest to b, for a matrix with more rows than columns.
    #[pyfunction]
    fn least_squares(a: Table, b: Numbers) -> PyResult<Vec<f64>> {
        require(
            a.rows >= a.columns,
            "a must have at least as many rows as columns",
        )?;
        require(b.0.len() == a.rows, "b must have one number per row of a")?;
        let qr = mathlib::qr(&a.matrix()).map_err(invalid)?;
        Ok(qr.solve(&vector(&b)).as_slice().to_vec())
    }

    /// The product of two matrices.
    #[pyfunction]
    fn multiply(a: Table, b: Table) -> PyResult<Rows> {
        require(
            a.columns == b.rows,
            "a must have as many columns as b has rows",
        )?;
        Ok(rows(&(&a.matrix() * &b.matrix())))
    }

    /// The determinant of a square matrix.
    #[pyfunction]
    fn determinant(a: Table) -> PyResult<f64> {
        match mathlib::det(&a.square()?) {
            Err(mathlib::LuError::Singular) => Ok(0.0),
            other => other.map_err(invalid),
        }
    }

    /// Orthogonal and triangular matrices (q, r) with q r = a.
    #[pyfunction]
    fn qr(a: Table) -> PyResult<(Rows, Rows)> {
        require(
            a.rows >= a.columns,
            "a must have at least as many rows as columns",
        )?;
        let result = mathlib::qr(&a.matrix()).map_err(invalid)?;
        Ok((rows(result.q()), rows(result.r())))
    }

    /// The lower triangular matrix l with l lᵀ = a, for a symmetric and positive definite matrix.
    #[pyfunction]
    fn cholesky(a: Table) -> PyResult<Rows> {
        let result = mathlib::chol(&a.square()?).map_err(invalid)?;
        Ok(rows(result.l()))
    }

    /// Singular value decomposition: (u, values, v) with u diag(values) vᵀ = a. The largest value
    /// comes first.
    #[pyfunction]
    fn svd(py: Python<'_>, a: Table) -> PyResult<(Rows, Vec<f64>, Rows)> {
        require(a.rows > 0 && a.columns > 0, "the matrix is empty")?;
        let result = py.detach(|| mathlib::svd_econ(&a.matrix()));
        let values = result.sigma().as_slice().to_vec();
        Ok((rows(result.u()), values, rows(result.v())))
    }

    /// The pseudoinverse, which solves equations with too many or too few unknowns.
    #[pyfunction]
    fn pseudoinverse(py: Python<'_>, a: Table) -> PyResult<Rows> {
        require(a.rows > 0 && a.columns > 0, "the matrix is empty")?;
        Ok(rows(&py.detach(|| mathlib::pinv(&a.matrix()))))
    }

    /// Linear program: the x ≥ 0 with a x = b that makes c · x smallest. Returns x and c · x.
    #[pyfunction]
    fn linear_program(c: Numbers, a: Table, b: Numbers) -> PyResult<(Vec<f64>, f64)> {
        let result = mathlib::simplex_solve(&vector(&c), &a.matrix(), &vector(&b));
        let result = result.map_err(invalid)?;
        Ok((result.x.as_slice().to_vec(), result.objective))
    }
}
