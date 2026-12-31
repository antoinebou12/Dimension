//! Water in 2D as particles that push each other with pressure (smoothed particle hydrodynamics).
//!
//! Each particle measures its density with a kernel. Where the water is squeezed it has pressure,
//! and particles flow from high to low pressure. [`Water`] holds what all methods of this kind have
//! in common: the particles, their neighbors, the walls, and the two sums that matter. One tells how
//! fast the water is being squeezed, and the other one turns pressure into speed.
//!
//! The methods only differ in how they find the pressure. [`PlainSph`] is the simplest one: the
//! pressure follows from the density, like the force of a spring from its length. A stiff spring
//! needs short time steps. [`Iisph`](super::iisph::Iisph) and [`Dfsph`](super::dfsph::Dfsph) look
//! for pressures that fit all particles together, and get along with longer steps.
//!
//! Koschier, Bender, Solenthaler, Teschner, *Smoothed Particle Hydrodynamics Techniques for the
//! Physics Based Simulation of Fluids and Solids*, 2019.

use super::hash_grid::HashGrid;
use super::kernels::{Kernel, Shape};

/// Two particles that are near each other.
#[derive(Debug, Clone, Copy)]
struct Pair {
    ends: [u32; 2],
    /// How much each one adds to the density of the other.
    weight: f64,
    /// How this weight changes when the first one moves.
    gradient: [f64; 2],
}

/// Particles of water in a closed box, and what they feel.
///
/// Densities are compared to calm water, so 1.01 means squeezed by one percent. The solvers work
/// with pressures that are divided by the density of water and by the square of the density here.
#[derive(Debug, Clone)]
pub struct Water {
    /// Where the particles are. The box starts at (0, 0).
    pub positions: Vec<[f64; 2]>,
    /// How fast they move.
    pub velocities: Vec<[f64; 2]>,
    /// Density at each particle.
    pub densities: Vec<f64>,
    /// Acceleration of all particles.
    pub gravity: [f64; 2],
    /// How quickly neighbors take over the speed of each other, per second (XSPH).
    pub viscosity: f64,
    size: [f64; 2],
    spacing: f64,
    kernel: Kernel,
    /// What one particle adds to a density for a weight of 1.
    mass: f64,
    /// Two layers of particles behind each wall. They never move.
    walls: Vec<[f64; 2]>,
    wall_grid: HashGrid,
    grid: HashGrid,
    places: Vec<[f32; 3]>,
    pairs: Vec<Pair>,
    /// Sum of the gradients to all particles of the walls.
    wall_gradients: Vec<[f64; 2]>,
    /// How quickly the density of a particle falls because of a pressure of 1 in it.
    relief: Vec<f64>,
}

const fn flat(p: [f64; 2]) -> [f32; 3] {
    [p[0] as f32, p[1] as f32, 0.0]
}

fn dot(a: [f64; 2], b: [f64; 2]) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}

fn add(sum: &mut [f64; 2], x: [f64; 2], factor: f64) {
    sum[0] += factor * x[0];
    sum[1] += factor * x[1];
}

impl Water {
    /// An empty box. Calm water has one particle on each square of `spacing` × `spacing`, and the
    /// kernel ends at twice the spacing.
    ///
    /// # Panics
    ///
    /// If the box is smaller than one particle.
    #[must_use]
    pub fn new(size: [f64; 2], spacing: f64) -> Self {
        assert!(spacing > 0.0 && size[0].min(size[1]) >= spacing, "no room");
        let reach = 2.0 * spacing;
        let kernel = Kernel::new(Shape::CubicSpline, reach, 2);
        let near = (-2..=2).flat_map(|x| (-2..=2).map(move |y| f64::from(x * x + y * y)));
        let calm: f64 = near.map(|r| kernel.weight(spacing * r.sqrt())).sum();
        let [columns, rows] = size.map(|s| (s / spacing).round() as i32);
        let outside = |x: &i32, y: &i32| *x < 0 || *y < 0 || *x >= columns || *y >= rows;
        let around = (-2..columns + 2).flat_map(|x| (-2..rows + 2).map(move |y| (x, y)));
        let walls: Vec<_> = around
            .filter(|(x, y)| outside(x, y))
            .map(|(x, y)| [x, y].map(|k| (f64::from(k) + 0.5) * spacing))
            .collect();
        let places: Vec<_> = walls.iter().map(|p| flat(*p)).collect();
        let mut wall_grid = HashGrid::default();
        wall_grid.rebuild(&places, reach as f32);
        Self {
            positions: Vec::new(),
            velocities: Vec::new(),
            densities: Vec::new(),
            gravity: [0.0, -9.81],
            viscosity: 2.0,
            size: [columns, rows].map(|n| f64::from(n) * spacing),
            spacing,
            kernel,
            mass: 1.0 / calm,
            walls,
            wall_grid,
            grid: HashGrid::default(),
            places: Vec::new(),
            pairs: Vec::new(),
            wall_gradients: Vec::new(),
            relief: Vec::new(),
        }
    }

    /// Adds calm water in the rectangle from `min` to `max`.
    pub fn fill(&mut self, min: [f64; 2], max: [f64; 2]) {
        let count = [0, 1].map(|k| ((max[k] - min[k]) / self.spacing).round().max(0.0) as usize);
        for row in 0..count[1] {
            for column in 0..count[0] {
                let at = [column, row].map(|n| (n as f64 + 0.5) * self.spacing);
                self.positions.push([min[0] + at[0], min[1] + at[1]]);
                self.velocities.push([0.0; 2]);
            }
        }
        self.look_around();
    }

    /// What a particle at `a` feels of one at `b`: weight and gradient.
    fn feel(&self, a: [f64; 2], b: [f64; 2]) -> (f64, [f64; 2]) {
        // The tiny number gives two particles at the same place a direction to move apart.
        let d = [a[0] - b[0] + 1e-9, a[1] - b[1]];
        let r = dot(d, d).sqrt();
        let along = self.mass * self.kernel.slope(r) / r;
        (self.mass * self.kernel.weight(r), d.map(|x| x * along))
    }

    /// Finds the neighbors of all particles, and measures the densities.
    ///
    /// Call it after moving particles by hand. The solvers do it at the end of a step.
    pub fn look_around(&mut self) {
        let count = self.positions.len();
        self.places.clear();
        self.places.extend(self.positions.iter().map(|p| flat(*p)));
        let reach = 2.0 * self.spacing;
        self.grid.rebuild(&self.places, reach as f32);
        let mut densities = vec![self.mass * self.kernel.weight(0.0); count];
        let mut wall_gradients = vec![[0.0; 2]; count];
        for (i, &here) in self.positions.iter().enumerate() {
            if (0..2).all(|k| here[k] >= reach && here[k] <= self.size[k] - reach) {
                continue;
            }
            self.wall_grid.visit_near(self.places[i], |b| {
                let (weight, gradient) = self.feel(here, self.walls[b as usize]);
                densities[i] += weight;
                add(&mut wall_gradients[i], gradient, 1.0);
            });
        }
        let mut sums = wall_gradients.clone();
        let mut squares = vec![0.0; count];
        let mut pairs = std::mem::take(&mut self.pairs);
        pairs.clear();
        self.grid.visit_pairs(&self.places, reach as f32, |i, j| {
            let [a, b] = [i as usize, j as usize];
            let (weight, gradient) = self.feel(self.positions[a], self.positions[b]);
            for (end, sign) in [(a, 1.0), (b, -1.0)] {
                densities[end] += weight;
                add(&mut sums[end], gradient, sign);
                squares[end] += dot(gradient, gradient);
            }
            pairs.push(Pair {
                ends: [i, j],
                weight,
                gradient,
            });
        });
        // A particle alone would divide by zero.
        let least = 1e-6 / (self.spacing * self.spacing);
        let relief = |(sum, squares): (&[f64; 2], f64)| (dot(*sum, *sum) + squares).max(least);
        self.relief = sums.iter().zip(squares).map(relief).collect();
        self.densities = densities;
        self.wall_gradients = wall_gradients;
        self.pairs = pairs;
    }

    /// Lets gravity and viscosity change the speeds.
    pub fn predict(&mut self, step: f64) {
        let share = (self.viscosity * step).min(0.5);
        let before = self.velocities.clone();
        for v in &mut self.velocities {
            add(v, self.gravity, step);
        }
        for pair in &self.pairs {
            let [a, b] = pair.ends.map(|i| i as usize);
            let apart = [before[b][0] - before[a][0], before[b][1] - before[a][1]];
            add(&mut self.velocities[a], apart, share * pair.weight);
            add(&mut self.velocities[b], apart, -share * pair.weight);
        }
    }

    /// How fast the density of each particle grows with the present speeds, per second.
    ///
    /// This is the divergence of the flow with the opposite sign.
    #[must_use]
    pub fn squeezing(&self) -> Vec<f64> {
        let own = self.velocities.iter().zip(&self.wall_gradients);
        let mut rates: Vec<_> = own.map(|(v, wall)| dot(*v, *wall)).collect();
        for pair in &self.pairs {
            let [a, b] = pair.ends.map(|i| i as usize);
            let [v, w] = [self.velocities[a], self.velocities[b]];
            let rate = dot([v[0] - w[0], v[1] - w[1]], pair.gradient);
            rates[a] += rate;
            rates[b] += rate;
        }
        rates
    }

    /// Lets pressure change the speeds.
    ///
    /// Both particles of a pair get the same push in opposite directions, so no momentum gets lost.
    pub fn push(&mut self, pressures: &[f64], step: f64) {
        let own = self.velocities.iter_mut().zip(&self.wall_gradients);
        for ((v, wall), pressure) in own.zip(pressures) {
            add(v, *wall, -step * pressure);
        }
        for pair in &self.pairs {
            let [a, b] = pair.ends.map(|i| i as usize);
            let push = step * (pressures[a] + pressures[b]);
            add(&mut self.velocities[a], pair.gradient, -push);
            add(&mut self.velocities[b], pair.gradient, push);
        }
    }

    /// One round of the solvers. `errors` is by how much each density will be wrong. Changes the
    /// pressures so that each particle would repair half of its own error, and returns the changes.
    ///
    /// All neighbors do the same at the same moment, so the whole error would be too much. Pressure
    /// never gets negative, because water does not pull.
    pub(super) fn relax(&self, pressures: &mut [f64], errors: &[f64], step: f64) -> Vec<f64> {
        let own = pressures.iter_mut().zip(errors).zip(&self.relief);
        own.map(|((pressure, error), relief)| {
            let before = *pressure;
            *pressure = (before + 0.5 * error / (relief * step * step)).max(0.0);
            *pressure - before
        })
        .collect()
    }

    /// Moves the particles, and looks around at the new places.
    pub fn advance(&mut self, step: f64) {
        let margin = 0.1 * self.spacing;
        for (x, v) in self.positions.iter_mut().zip(&mut self.velocities) {
            for k in 0..2 {
                x[k] += step * v[k];
                let inside = x[k].clamp(margin, self.size[k] - margin);
                if inside != x[k] {
                    (x[k], v[k]) = (inside, 0.0);
                }
            }
        }
        self.look_around();
    }

    /// How much the water is squeezed on average.
    ///
    /// Particles at the surface miss neighbors, so only too much density counts.
    #[must_use]
    pub fn error(&self) -> f64 {
        let excess = self.densities.iter().map(|d| (d - 1.0).max(0.0));
        excess.sum::<f64>() / self.densities.len().max(1) as f64
    }

    /// Energy of the motion and of the height, for each kilogram of water.
    #[must_use]
    pub fn energy(&self) -> f64 {
        let one = |(x, v): (&[f64; 2], &[f64; 2])| 0.5 * dot(*v, *v) - dot(self.gravity, *x);
        let all = self.positions.iter().zip(&self.velocities);
        all.map(one).sum::<f64>() / self.positions.len().max(1) as f64
    }

    /// The particles of the walls.
    #[must_use]
    pub fn walls(&self) -> &[[f64; 2]] {
        &self.walls
    }
}

/// Average error that the pressures leave. Where nothing pushes, too little density is fine.
pub(super) fn left_over(pressures: &[f64], errors: &[f64]) -> f64 {
    let wrong = |(p, e): (&f64, &f64)| if *p > 0.0 { e.abs() } else { e.max(0.0) };
    pressures.iter().zip(errors).map(wrong).sum::<f64>() / errors.len().max(1) as f64
}

/// Water whose pressure follows from its density, as in the first methods of this kind.
///
/// Becker, Teschner, *Weakly Compressible SPH for Free Surface Flows*, 2007.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::sph::{PlainSph, Water};
///
/// let mut water = Water::new([1.0, 0.5], 0.05);
/// water.fill([0.0, 0.0], [0.5, 0.4]);
/// let mut plain = PlainSph { water, stiffness: 400.0 };
/// (0..500).for_each(|_| plain.step(0.001));
/// assert!(plain.water.error() < 0.01);
/// ```
#[derive(Debug, Clone)]
pub struct PlainSph {
    /// The particles.
    pub water: Water,
    /// Pressure for twice the density, divided by the density. Its root is the speed of sound.
    pub stiffness: f64,
}

impl PlainSph {
    /// Moves the water by one step.
    pub fn step(&mut self, step: f64) {
        self.water.predict(step);
        let pressure = |d: &f64| self.stiffness * (d - 1.0).max(0.0) / (d * d);
        let pressures: Vec<_> = self.water.densities.iter().map(pressure).collect();
        self.water.push(&pressures, step);
        self.water.advance(step);
    }
}
