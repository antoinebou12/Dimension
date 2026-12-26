use crate::convert::{Callback, invalid, require};
use pyo3::prelude::*;

/// Functions without a formula: roots, areas and slopes. The function can be written in Python.
#[pymodule]
pub mod numerical {
    use super::*;

    /// The x between a and b with f(x) = 0, where f(a) and f(b) have different signs (Brent).
    #[pyfunction]
    #[pyo3(signature = (f, a, b, tolerance=1e-12))]
    fn root(f: Bound<'_, PyAny>, a: f64, b: f64, tolerance: f64) -> PyResult<f64> {
        require(tolerance > 0.0, "tolerance must be more than 0")?;
        let f = Callback::new(f);
        let result = mathlib::brent(|x| f.at(x), a, b, tolerance, 200);
        let result = f.finish(result)?;
        if result.converged || result.fx == 0.0 {
            Ok(result.x)
        } else {
            Err(invalid(
                "no root found, f(a) and f(b) must have different signs",
            ))
        }
    }

    /// The area under f from a to b (Gauss-Legendre with ten points in each part).
    #[pyfunction]
    #[pyo3(signature = (f, a, b, parts=8))]
    fn integrate(f: Bound<'_, PyAny>, a: f64, b: f64, parts: u32) -> PyResult<f64> {
        require(parts > 0, "parts must be at least 1")?;
        let f = Callback::new(f);
        let at = |k: u32| a + (b - a) * f64::from(k) / f64::from(parts);
        let part = |k| mathlib::gauss_legendre(|x| f.at(x), at(k), at(k + 1), 10);
        let area = (0..parts).map(part).sum();
        f.finish(area)
    }

    /// The slope of f at x, from two values next to it.
    #[pyfunction]
    fn derivative(f: Bound<'_, PyAny>, x: f64) -> PyResult<f64> {
        let f = Callback::new(f);
        let slope = mathlib::diff_central(|x| f.at(x), x, mathlib::default_step(x));
        f.finish(slope)
    }
}
