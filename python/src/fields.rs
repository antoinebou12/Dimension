use crate::convert::{Table, grid, require};
use algorithms::fields::diffusion::{ConjugateGradient, POISSON, Plate};
use algorithms::fields::electric::{self, Charge};
use algorithms::fields::magnetic::{self, Wire};
use algorithms::fields::magnets;
use pyo3::prelude::*;

/// Electric and magnetic fields, and heat. All in SI units.
#[pymodule]
pub mod fields {
    use super::*;

    /// The electric field in V/m at a point. `charges` are pairs of a place (x, y, z) in meters and
    /// an amount in coulombs.
    #[pyfunction]
    fn electric_field(charges: Vec<([f64; 3], f64)>, at: [f64; 3]) -> [f64; 3] {
        electric::field(&to_charges(charges), at)
    }

    /// The electric potential in volts at a point.
    #[pyfunction]
    fn electric_potential(charges: Vec<([f64; 3], f64)>, at: [f64; 3]) -> f64 {
        electric::potential(&to_charges(charges), at)
    }

    /// The magnetic field in teslas at a point. Each wire is a path of points (x, y, z) in meters
    /// and a current in amperes (Biot and Savart).
    #[pyfunction]
    fn magnetic_field(wires: Vec<(Vec<[f64; 3]>, f64)>, at: [f64; 3]) -> [f64; 3] {
        let wires: Vec<_> = wires
            .into_iter()
            .map(|(path, current)| Wire { path, current })
            .collect();
        magnetic::field(&wires, at)
    }

    /// The field in teslas of a small magnet, seen as a dipole. `moment` is in A·m² and points from
    /// the south pole to the north pole, and `offset` leads from the magnet to the place, in meters.
    #[pyfunction]
    fn dipole_field(moment: [f64; 3], offset: [f64; 3]) -> [f64; 3] {
        magnets::dipole_field(moment, offset, 0.0)
    }

    /// The force in newtons of the small magnet `other` on the small magnet `moment`. `offset` leads
    /// from the other one to this one, in meters.
    #[pyfunction]
    fn dipole_force(moment: [f64; 3], other: [f64; 3], offset: [f64; 3]) -> [f64; 3] {
        magnets::dipole_force(moment, other, offset, 0.0)
    }

    /// The path of the wire of a coil around the x axis, for `magnetic_field`.
    #[pyfunction]
    #[pyo3(signature = (radius, length, turns, x=0.0, sides=32))]
    fn coil(radius: f64, length: f64, turns: usize, x: f64, sides: usize) -> Vec<[f64; 3]> {
        magnetic::coil(x, radius, length, turns, sides)
    }

    /// The temperatures of a plate after a while. No heat gets lost at the edges.
    ///
    /// `rate` is the diffusivity of the material times the duration, divided by the area of a cell.
    /// Large rates are fine, because the steps are implicit.
    #[pyfunction]
    #[pyo3(signature = (plate, rate, steps=10))]
    fn spread_heat(plate: Table, rate: f64, steps: u32) -> PyResult<Vec<Vec<f64>>> {
        require(!plate.data.is_empty(), "the plate needs cells")?;
        require(rate >= 0.0 && steps > 0, "rate and steps must be positive")?;
        let shape = Plate::new(plate.columns, plate.rows);
        let mut solver = ConjugateGradient::default();
        let mut heat = plate.data;
        for _ in 0..steps {
            shape.heat_implicit(&mut heat, rate / f64::from(steps), &mut solver);
        }
        Ok(grid(&heat, plate.columns))
    }

    /// Solves the Poisson equation: each cell is the mean of its neighbors plus a quarter of
    /// `source`. The cells at the edge stay 0.
    #[pyfunction]
    #[pyo3(signature = (source, tolerance=1e-10))]
    fn solve_poisson(source: Table, tolerance: f64) -> PyResult<Vec<Vec<f64>>> {
        let (width, height) = (source.columns, source.rows);
        require(!source.data.is_empty(), "the source needs cells")?;
        let mut plate = Plate::new(width, height);
        for (i, fixed) in plate.fixed.iter_mut().enumerate() {
            let (x, y) = (i % width, i / width);
            *fixed = x == 0 || y == 0 || x + 1 == width || y + 1 == height;
        }
        let mut u = vec![0.0; width * height];
        let most = 10 * (width + height);
        ConjugateGradient::default().solve(&plate, POISSON, &mut u, &source.data, tolerance, most);
        Ok(grid(&u, width))
    }

    fn to_charges(charges: Vec<([f64; 3], f64)>) -> Vec<Charge> {
        let charge = |(place, amount)| Charge { place, amount };
        charges.into_iter().map(charge).collect()
    }
}
