//! Implicit incompressible SPH (IISPH): water with one system of equations for all pressures.
//!
//! The step asks which pressures bring every density back to 1 at its end. A pressure also moves the
//! neighbors, so each answer depends on the others. The method starts with a guess and improves all
//! pressures at the same time, round after round (relaxed Jacobi). It never writes the matrix down:
//! two passes over the pairs of neighbors do the same as multiplying with it.
//!
//! Ihmsen, Cornelis, Solenthaler, Horvath, Teschner, *Implicit Incompressible SPH*, 2014.

use super::sph::{Water, left_over};

/// Water with a solver for the density.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::{iisph::Iisph, sph::Water};
///
/// let mut water = Water::new([1.0, 0.5], 0.05);
/// water.fill([0.0, 0.0], [0.5, 0.4]);
/// let mut iisph = Iisph::new(water);
/// (0..100).for_each(|_| iisph.step(0.005));
/// assert!(iisph.water.error() < 0.01);
/// ```
#[derive(Debug, Clone)]
pub struct Iisph {
    /// The particles.
    pub water: Water,
    /// The solver stops when the densities are wrong by less than this on average.
    pub tolerance: f64,
    /// The solver stops after this many rounds in any case.
    pub most_rounds: usize,
    /// How many rounds the last step needed.
    pub rounds: usize,
    /// Pressure of each particle, divided by the density of water and the square of its own.
    pub pressures: Vec<f64>,
}

impl Iisph {
    /// Takes over the water.
    #[must_use]
    pub fn new(water: Water) -> Self {
        Self {
            water,
            tolerance: 1e-3,
            most_rounds: 100,
            rounds: 0,
            pressures: Vec::new(),
        }
    }

    /// Moves the water by one step.
    pub fn step(&mut self, step: f64) {
        let water = &mut self.water;
        water.predict(step);
        // Half of the last pressures is the best guess for this method.
        self.pressures.iter_mut().for_each(|p| *p *= 0.5);
        self.pressures.resize(water.positions.len(), 0.0);
        let free = water.velocities.clone();
        self.rounds = 0;
        loop {
            water.velocities.clone_from(&free);
            water.push(&self.pressures, step);
            let rates = water.squeezing().into_iter().zip(&water.densities);
            let errors: Vec<_> = rates.map(|(r, d)| d + step * r - 1.0).collect();
            let good = self.rounds >= 2 && left_over(&self.pressures, &errors) < self.tolerance;
            if good || self.rounds >= self.most_rounds {
                break;
            }
            water.relax(&mut self.pressures, &errors, step);
            self.rounds += 1;
        }
        water.advance(step);
    }
}
