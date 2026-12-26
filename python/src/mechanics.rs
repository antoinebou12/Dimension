use crate::convert::{Callback, Numbers, invalid, require};
use algorithms::mechanics::integrators::DormandPrince;
use algorithms::mechanics::truss::{Support, Truss};
use pyo3::prelude::*;

/// Things that stand still, and things that move.
#[pymodule]
pub mod mechanics {
    use super::*;

    /// The force in each bar of a truss, positive if the bar is pulled.
    ///
    /// `joints` and `loads` are lists of (x, y), and `bars` are pairs of joint numbers. The joint
    /// `pin` is fixed, and the joint `roller` can only move sideways.
    #[pyfunction]
    fn truss_forces(
        joints: Vec<[f64; 2]>,
        bars: Vec<[usize; 2]>,
        loads: Vec<[f64; 2]>,
        pin: usize,
        roller: usize,
    ) -> PyResult<Vec<f64>> {
        let same = joints.len() == loads.len();
        require(same, "each joint needs a load, which can be (0, 0)")?;
        let truss = Truss {
            joints,
            bars,
            supports: vec![(pin, Support::Pin), (roller, Support::Roller)],
        };
        Ok(truss.solve(&loads).map_err(invalid)?.bars)
    }

    /// Follows the differential equation state' = f(t, state) from `start` to `end`.
    ///
    /// The method of Dormand and Prince chooses the steps itself, so that the error of each step
    /// stays below `tolerance`. Returns a list of (t, state).
    #[pyfunction]
    #[pyo3(signature = (f, state, start, end, tolerance=1e-9))]
    fn solve_ode(
        f: Bound<'_, PyAny>,
        state: Numbers,
        start: f64,
        end: f64,
        tolerance: f64,
    ) -> PyResult<Vec<(f64, Vec<f64>)>> {
        require(tolerance > 0.0, "tolerance must be more than 0")?;
        require(end > start, "end must be later than start")?;
        let f = Callback::new(f);
        let mut solver = DormandPrince::new(start, &state.0, (end - start) / 100.0, tolerance);
        let mut path = vec![(start, state.0)];
        while solver.time() < end {
            if let Err(stuck) = solver.step(|t, y, slope| f.change(t, y, slope), end) {
                // An exception in f is the better explanation, if there is one.
                f.finish(())?;
                return Err(invalid(stuck));
            }
            path.push((solver.time(), solver.state().to_vec()));
        }
        f.finish(path)
    }
}
