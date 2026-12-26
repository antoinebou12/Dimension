use crate::convert::{Numbers, Table, invalid, require, rows, vector};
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
