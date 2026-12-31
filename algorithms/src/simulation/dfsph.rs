//! Divergence-free SPH (DFSPH): water with one solver for the density and one for the flow.
//!
//! The first solver finds speeds that lead to the right density at the end of the step, like
//! [`Iisph`](super::iisph::Iisph) does. But water that just fits can still rush into itself or into a
//! wall, and then the next step starts with a big error. So the second solver looks at the speeds
//! after the move, and changes them until nothing gets squeezed any more: the flow is free of
//! divergence. Both use the same neighbors and start with the pressures of the last step.
//!
//! The paper adds the full correction in each round and never takes pressure back. Here, a round adds
//! half of it and can take back, as in IISPH, and the second solver leaves out particles with hardly
//! any neighbors. The program of the authors, SPlisHSPlasH, does the same today.
//!
//! Bender, Koschier, *Divergence-Free Smoothed Particle Hydrodynamics*, 2015.

use super::sph::{Water, left_over};

/// Particles with a lower density have hardly any neighbors, like in spray. There is no flow around
/// them, so the second solver leaves them alone.
const LOOSE: f64 = 0.7;

/// Water with a solver for the density and one for the flow.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::{dfsph::Dfsph, sph::Water};
///
/// let mut water = Water::new([1.0, 0.5], 0.05);
/// water.fill([0.0, 0.0], [0.5, 0.4]);
/// let mut dfsph = Dfsph::new(water);
/// (0..100).for_each(|_| dfsph.step(0.005));
/// // Not squeezed, and not about to be.
/// assert!(dfsph.water.error() < 0.01);
/// assert!(dfsph.water.squeezing().iter().sum::<f64>() < 1.0);
/// ```
#[derive(Debug, Clone)]
pub struct Dfsph {
    /// The particles.
    pub water: Water,
    /// A solver stops when the densities are wrong, or change in a step, by less than this on
    /// average.
    pub tolerance: f64,
    /// A solver stops after this many rounds in any case.
    pub most_rounds: usize,
    /// Whether the second solver runs. Without it, the flow keeps its divergence.
    pub correct_flow: bool,
    /// How many rounds the last step needed: for the density, and for the flow.
    pub rounds: [usize; 2],
    pressures: [Vec<f64>; 2],
}

impl Dfsph {
    /// Takes over the water.
    #[must_use]
    pub fn new(water: Water) -> Self {
        Self {
            water,
            tolerance: 1e-3,
            most_rounds: 100,
            correct_flow: true,
            rounds: [0; 2],
            pressures: [Vec::new(), Vec::new()],
        }
    }

    /// Moves the water by one step.
    pub fn step(&mut self, step: f64) {
        self.water.predict(step);
        self.rounds[0] = self.solve(0, step);
        self.water.advance(step);
        self.rounds[1] = if self.correct_flow {
            self.solve(1, step)
        } else {
            0
        };
    }

    /// Solver 0 is for the density and solver 1 for the flow. They only differ in what is wrong.
    fn solve(&mut self, solver: usize, step: f64) -> usize {
        let water = &mut self.water;
        let pressures = &mut self.pressures[solver];
        pressures.resize(water.positions.len(), 0.0);
        let loose = |density: f64| solver == 1 && density < LOOSE;
        for (pressure, density) in pressures.iter_mut().zip(&water.densities) {
            if loose(*density) {
                *pressure = 0.0;
            }
        }
        water.push(pressures, step);
        for round in 0.. {
            let rates = water.squeezing().into_iter().zip(&water.densities);
            let error = |(rate, density): (f64, &f64)| match solver {
                0 => density - 1.0 + step * rate,
                _ if loose(*density) => 0.0,
                _ => step * rate,
            };
            let errors: Vec<_> = rates.map(error).collect();
            let good = round >= 2 - solver && left_over(pressures, &errors) < self.tolerance;
            if good || round >= self.most_rounds {
                return round;
            }
            let changes = water.relax(pressures, &errors, step);
            water.push(&changes, step);
        }
        unreachable!("the solver always stops")
    }
}
