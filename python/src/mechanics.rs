use crate::convert::{Callback, Numbers, Table, grid, invalid, require};
use algorithms::mechanics::adhesion::NormalAdhesion;
use algorithms::mechanics::friction::{Limit, Surface};
use algorithms::mechanics::integrators::DormandPrince;
use algorithms::mechanics::stability::Method;
use algorithms::mechanics::truss::{Support, Truss};
use algorithms::mechanics::wear::{self, Material, Rubbing};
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

    /// The largest step with which a method stays stable, or 0 if no step is short enough.
    ///
    /// `rates` are the numbers λ of the equations y' = λ y, as pairs of a real and an imaginary
    /// part. A spring with the mass m, the stiffness k and no damping has the rates (0, ±√(k/m)).
    /// The methods are "euler", "midpoint", "runge-kutta", "symplectic", "leapfrog", "implicit" and
    /// "trapezoidal".
    #[pyfunction]
    fn largest_step(method: &str, rates: Vec<[f64; 2]>) -> PyResult<f64> {
        let method = match method {
            "euler" => Method::ExplicitEuler,
            "midpoint" => Method::MidpointRule,
            "runge-kutta" => Method::RungeKutta4,
            "symplectic" => Method::SymplecticEuler,
            "leapfrog" => Method::Leapfrog,
            "implicit" => Method::ImplicitEuler,
            "trapezoidal" => Method::TrapezoidalRule,
            _ => return Err(invalid(format!("there is no method {method}"))),
        };
        Ok(method.largest_step(&rates))
    }

    /// One time step of a thing that slides on a surface, with dry friction. Returns the new
    /// velocity, which is exactly (0.0, 0.0) if friction holds the thing.
    ///
    /// `pull` is the acceleration by all other forces along the surface, and `press` is the one that
    /// presses on it, such as 9.81. `sliding` and `resting` are the friction coefficients along x
    /// and across it.
    #[pyfunction]
    #[pyo3(signature = (velocity, pull, press, step, sliding, resting=None))]
    fn slide(
        velocity: [f64; 2],
        pull: [f64; 2],
        press: f64,
        step: f64,
        sliding: [f64; 2],
        resting: Option<[f64; 2]>,
    ) -> PyResult<[f64; 2]> {
        let resting = resting.unwrap_or(sliding);
        let mut all = sliding.iter().chain(&resting).chain([&press, &step]);
        let valid = all.all(|v| (0.0..1e6).contains(v));
        require(valid, "press, step and coefficients must not be negative")?;
        let surface = Surface {
            resting: Limit::ellipse(resting[0], resting[1]),
            sliding: Limit::ellipse(sliding[0], sliding[1]),
        };
        Ok(surface.step(velocity, pull, press, step).velocity)
    }

    /// The force with which glue pulls at each of the `gaps` between two surfaces.
    ///
    /// It grows up to `strength` at the gap `peak`, gets weaker after that, and is 0 from the gap
    /// `reach` on, where the glue has let go.
    #[pyfunction]
    fn glue_force(gaps: Numbers, strength: f64, peak: f64, reach: f64) -> PyResult<Vec<f64>> {
        let glue = NormalAdhesion::new(peak, reach, strength, 1.0).map_err(invalid)?;
        Ok(gaps.0.iter().map(|&gap| glue.force(gap)).collect())
    }

    /// The volume in mm³ that a body loses when something rubs on it (Archard, 1953): coefficient
    /// times load in N times way in mm, divided by the hardness in N/mm².
    #[pyfunction]
    fn archard(coefficient: f64, load: f64, way: f64, hardness: f64) -> PyResult<f64> {
        require(hardness > 0.0, "hardness must be more than 0")?;
        Ok(wear::archard(coefficient, load, way, hardness))
    }

    /// A block that rubs on a plate. Both get lower, and a part of what they lose sticks to the
    /// other one.
    #[pyclass(name = "Rubbing")]
    struct PyRubbing(Rubbing);

    #[pymethods]
    impl PyRubbing {
        /// `underside` is the height of the underside of the block for each cell in mm, and `plate`
        /// is the number of cells of the plate along x and z. A material is its hardness in N/mm²,
        /// its wear coefficient, and the share of its loss that sticks to the other body.
        #[new]
        fn new(
            underside: Table,
            plate: [usize; 2],
            cell: f64,
            load: f64,
            block_material: (f64, f64, f64),
            plate_material: (f64, f64, f64),
        ) -> PyResult<Self> {
            let material = |(hardness, coefficient, sticks)| Material {
                hardness,
                coefficient,
                sticks,
            };
            let materials = [block_material, plate_material].map(material);
            let size = [underside.columns, underside.rows];
            let pair = Rubbing::new(&underside.data, size, plate, cell, materials);
            let mut pair = pair.map_err(invalid)?;
            pair.set_load(load).map_err(invalid)?;
            Ok(Self(pair))
        }

        /// Slides the first cell of the block to a cell of the plate, or to the nearest possible one.
        fn slide_to(&mut self, x: usize, z: usize) {
            self.0.slide_to([x, z]);
        }

        /// The way so far in mm.
        fn way(&self) -> f64 {
            self.0.way()
        }

        /// The volumes in mm³ that the block and the plate have lost.
        fn lost(&self) -> [f64; 2] {
            [self.0.block().lost, self.0.plate().lost]
        }

        /// The volumes in mm³ that stick to the block and to the plate.
        fn stuck(&self) -> [f64; 2] {
            self.0.stuck()
        }

        /// The volume in mm³ that became dust.
        fn debris(&self) -> f64 {
            self.0.debris()
        }

        /// The depth in mm that each cell of the plate has lost, row by row.
        fn plate_worn(&self) -> Vec<Vec<f64>> {
            grid(&self.0.plate().worn, self.0.plate().width)
        }

        /// The thickness in mm of the film on each cell of the plate, row by row.
        fn plate_film(&self) -> Vec<Vec<f64>> {
            grid(&self.0.plate().film, self.0.plate().width)
        }

        /// The pressure in N/mm² under each cell of the block, row by row.
        fn pressure(&self) -> Vec<Vec<f64>> {
            grid(self.0.pressure(), self.0.block().width)
        }
    }
}
