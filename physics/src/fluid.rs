//! Position Based Fluids (Macklin and Müller 2013).
//!
//! A fluid is a set of particles that keep a constant density. The density at a particle is a
//! weighted count of its neighbors (*smoothed particle hydrodynamics*, SPH):
//! `ρᵢ = Σⱼ W(xᵢ − xⱼ)`. Whenever `ρᵢ` exceeds the rest density `ρ₀`, the constraint
//! `Cᵢ = ρᵢ/ρ₀ − 1 ≤ 0` pushes particle and neighbors apart along the gradient of the density:
//!
//! ```text
//! λᵢ  = −Cᵢ / (Σₖ |∇ₖ Cᵢ|² + ε)
//! Δxᵢ = Σⱼ (λᵢ + λⱼ + s) ∇W(xᵢ − xⱼ) / ρ₀
//! ```
//!
//! The small term `s` keeps particles from clumping. Viscosity then blends each velocity with
//! those of its neighbors. Walls and bodies push fluid particles like any other particle, and
//! are pushed back: buoyancy needs no extra code.

use crate::math_util::{V3, add, len, len_sq, mul_add, scale, sub};
use crate::particle::Particle;

/// Kernel radius per particle spacing. Two spacings give about 30 neighbors.
const REACH: f32 = 2.0;
/// Softens the density constraint (ε), relative to its stiffness at rest.
const RELAXATION: f32 = 0.05;
/// Strength of the repulsion that keeps particles from clumping (s).
const ANTI_CLUMPING: f32 = 0.01;

/// A liquid made of consecutive particles in `PhysicsState::particles`.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Fluid {
    /// Index of the first particle.
    pub particle_offset: usize,
    /// Number of particles.
    pub num_particles: usize,
    /// Distance between particles at rest density, in meters.
    pub spacing: f32,
    /// Share of the velocity difference to its neighbors that a particle loses per substep,
    /// in \[0, 1\]. Water is near 0.01, honey near 0.5.
    pub viscosity: f32,
}

impl Fluid {
    /// Creates a water-like fluid from `num_particles` particles.
    #[must_use]
    pub fn new(particle_offset: usize, num_particles: usize, spacing: f32) -> Self {
        Self {
            particle_offset,
            num_particles,
            spacing,
            viscosity: 0.01,
        }
    }

    /// Sets the viscosity.
    #[must_use]
    pub fn with_viscosity(mut self, viscosity: f32) -> Self {
        self.viscosity = viscosity;
        self
    }

    /// Indices of the particles.
    #[must_use]
    pub fn range(&self) -> std::ops::Range<usize> {
        self.particle_offset..self.particle_offset + self.num_particles
    }

    /// Distance within which particles influence each other.
    #[must_use]
    pub fn kernel_radius(&self) -> f32 {
        REACH * self.spacing
    }

    /// Kernel at distance `r`: how much a particle there adds to the density, and how hard it
    /// pushes. A lattice at rest has a density of 1.
    #[must_use]
    pub fn kernel(&self, r: f32) -> (f32, f32) {
        let kernel = Kernel::new(self);
        (kernel.weight(r * r), kernel.slope(r))
    }

    /// Density at each particle relative to the rest density.
    #[must_use]
    pub fn densities(&self, particles: &[Particle]) -> Vec<f32> {
        let x: Vec<V3> = particles[self.range()].iter().map(|p| p.x).collect();
        let kernel = Kernel::new(self);
        let mut grid = Grid::default();
        grid.build(&x, kernel.radius);
        let mut densities = vec![0.0; x.len()];
        for (i, density) in densities.iter_mut().enumerate() {
            grid.for_each_near(&x, i, kernel.radius, |j| {
                *density += kernel.weight(len_sq(sub(x[i], x[j])));
            });
        }
        densities
    }

    /// The particles inside the kernel of the particle `index`, with their distance and how much
    /// each one adds to the density there. The particle itself is one of them.
    ///
    /// This looks at every particle of the fluid. The solver uses a grid instead.
    #[must_use]
    pub fn neighbors(&self, particles: &[Particle], index: usize) -> Vec<(usize, f32, f32)> {
        let center = particles[index].x;
        let all = self.range().map(|i| (i, len(sub(particles[i].x, center))));
        all.filter(|(_, r)| *r < self.kernel_radius())
            .map(|(i, r)| (i, r, self.kernel(r).0))
            .collect()
    }
}

/// Smoothing kernels, scaled so that a cubic lattice at rest spacing has density 1.
#[derive(Clone, Copy, Debug)]
struct Kernel {
    radius: f32,
    weight_scale: f32,
    slope_scale: f32,
    /// ε of the density constraint.
    relaxation: f32,
}

impl Kernel {
    fn new(fluid: &Fluid) -> Self {
        let radius = fluid.kernel_radius();
        let mut kernel = Self {
            radius,
            weight_scale: 1.0,
            slope_scale: 0.0,
            relaxation: 0.0,
        };
        let reach = REACH.ceil() as i32;
        let lattice = move || {
            (-reach..=reach).flat_map(move |x| {
                (-reach..=reach).flat_map(move |y| (-reach..=reach).map(move |z| [x, y, z]))
            })
        };
        let distances = || lattice().map(|p| len(p.map(|c| c as f32)) * fluid.spacing);
        kernel.weight_scale = 1.0 / distances().map(|r| kernel.weight(r * r)).sum::<f32>();
        // Both kernels must integrate to the same mass. Poly6 has the factor 315/(64 π h⁹) and the
        // gradient of the spiky kernel 45/(π h⁶), so their ratio is 64/7 h³.
        kernel.slope_scale = 64.0 / 7.0 * kernel.weight_scale * radius.powi(3);
        let stiffness: f32 = distances().map(|r| kernel.slope(r).powi(2)).sum();
        kernel.relaxation = RELAXATION * stiffness;
        kernel
    }

    /// Poly6 kernel of the squared distance: smooth at the center and cheap.
    fn weight(&self, r2: f32) -> f32 {
        let d = (self.radius * self.radius - r2).max(0.0);
        self.weight_scale * d * d * d
    }

    /// Size of the spiky gradient. Unlike poly6 it stays large when particles get very close.
    fn slope(&self, r: f32) -> f32 {
        let d = (self.radius - r).max(0.0);
        if r > 1e-6 * self.radius {
            self.slope_scale * d * d
        } else {
            0.0
        }
    }
}

/// Uniform grid with cells as large as the kernel, stored as a hash table.
#[derive(Debug, Default)]
struct Grid {
    cells: Vec<[i32; 3]>,
    /// Particles of bucket `b` are `items[starts[b]..starts[b + 1]]`.
    starts: Vec<u32>,
    items: Vec<u32>,
}

impl Grid {
    fn bucket(&self, c: [i32; 3]) -> usize {
        let hash = (c[0].wrapping_mul(73_856_093))
            ^ (c[1].wrapping_mul(19_349_663))
            ^ (c[2].wrapping_mul(83_492_791));
        hash as u32 as usize & (self.starts.len() - 2)
    }

    fn build(&mut self, x: &[V3], size: f32) {
        self.cells.clear();
        self.cells
            .extend(x.iter().map(|p| p.map(|c| (c / size).floor() as i32)));
        // One more entry than buckets, so that `starts[b + 1]` always exists.
        let buckets = x.len().next_power_of_two().max(2);
        self.starts.clear();
        self.starts.resize(buckets + 1, 0);
        for i in 0..x.len() {
            let b = self.bucket(self.cells[i]);
            self.starts[b + 1] += 1;
        }
        for b in 0..buckets {
            self.starts[b + 1] += self.starts[b];
        }
        self.items.clear();
        self.items.resize(x.len(), 0);
        // Filling from the back keeps `starts` valid without a copy.
        let mut end: Vec<u32> = self.starts[1..].to_vec();
        for i in (0..x.len()).rev() {
            let b = self.bucket(self.cells[i]);
            end[b] -= 1;
            self.items[end[b] as usize] = i as u32;
        }
    }

    /// Calls `f` for every particle closer than `radius` to particle `i`, including itself.
    fn for_each_near(&self, x: &[V3], i: usize, radius: f32, mut f: impl FnMut(usize)) {
        let center = self.cells[i];
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let cell = [center[0] + dx, center[1] + dy, center[2] + dz];
                    let b = self.bucket(cell);
                    for &j in &self.items[self.starts[b] as usize..self.starts[b + 1] as usize] {
                        let j = j as usize;
                        // Different cells may share a bucket.
                        if self.cells[j] == cell && len_sq(sub(x[i], x[j])) < radius * radius {
                            f(j);
                        }
                    }
                }
            }
        }
    }
}

/// Reusable solver memory of one fluid.
#[derive(Debug, Default)]
pub(crate) struct FluidSolver {
    grid: Grid,
    starts: Vec<usize>,
    neighbors: Vec<u32>,
    lambda: Vec<f32>,
    change: Vec<V3>,
}

impl FluidSolver {
    /// Finds the neighbors for one substep. `x` holds the predicted positions of the fluid.
    pub fn find_neighbors(&mut self, fluid: &Fluid, x: &[V3]) {
        let radius = fluid.kernel_radius();
        self.grid.build(x, radius);
        self.starts.clear();
        self.neighbors.clear();
        self.starts.push(0);
        for i in 0..x.len() {
            let neighbors = &mut self.neighbors;
            self.grid.for_each_near(x, i, radius, |j| {
                if j != i {
                    neighbors.push(j as u32);
                }
            });
            self.starts.push(self.neighbors.len());
        }
    }

    fn neighbors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
        let range = self.starts[i]..self.starts[i + 1];
        self.neighbors[range].iter().map(|j| *j as usize)
    }

    /// One iteration of the density constraint for all particles at once (Jacobi).
    pub fn solve_density(&mut self, fluid: &Fluid, particles: &[Particle], x: &mut [V3]) {
        let kernel = Kernel::new(fluid);
        self.lambda.clear();
        for i in 0..x.len() {
            let mut density = kernel.weight(0.0);
            let (mut own, mut others) = ([0.0; 3], 0.0);
            for j in self.neighbors(i) {
                let d = sub(x[i], x[j]);
                let r = len(d);
                density += kernel.weight(r * r);
                let slope = kernel.slope(r);
                own = mul_add(own, d, -slope / r.max(1e-9));
                others += slope * slope;
            }
            let excess = (density - 1.0).max(0.0);
            self.lambda
                .push(-excess / (len_sq(own) + others + kernel.relaxation));
        }

        let clump = ANTI_CLUMPING * RELAXATION / kernel.relaxation;
        let near = kernel.weight((0.3 * kernel.radius).powi(2));
        self.change.clear();
        for i in 0..x.len() {
            let mut change = [0.0; 3];
            for j in self.neighbors(i) {
                let d = sub(x[i], x[j]);
                let r = len(d);
                let s = -clump * (kernel.weight(r * r) / near).powi(4);
                let push = self.lambda[i] + self.lambda[j] + s;
                change = mul_add(change, d, -push * kernel.slope(r) / r.max(1e-9));
            }
            self.change.push(change);
        }
        let limit = 0.25 * fluid.spacing;
        for ((x, c), p) in x.iter_mut().zip(&self.change).zip(particles) {
            if p.inv_mass > 0.0 {
                let size = len(*c);
                let c = if size > limit {
                    scale(*c, limit / size)
                } else {
                    *c
                };
                *x = add(*x, c);
            }
        }
    }

    /// Blends each velocity with its neighbors' (XSPH viscosity). Keeps the total momentum.
    pub fn apply_viscosity(&mut self, fluid: &Fluid, particles: &mut [Particle], x: &[V3]) {
        if fluid.viscosity <= 0.0 {
            return;
        }
        let kernel = Kernel::new(fluid);
        self.change.clear();
        for i in 0..x.len() {
            let mut change = [0.0; 3];
            for j in self.neighbors(i) {
                let w = kernel.weight(len_sq(sub(x[i], x[j])));
                change = mul_add(change, sub(particles[j].v, particles[i].v), w);
            }
            self.change.push(change);
        }
        for (p, c) in particles.iter_mut().zip(&self.change) {
            if p.inv_mass > 0.0 {
                p.v = mul_add(p.v, *c, fluid.viscosity.min(1.0));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_finds_the_same_neighbors_as_brute_force() {
        let x: Vec<V3> = (0..300)
            .map(|i| {
                let t = i as f32;
                [(t * 1.31).sin(), (t * 2.17).cos(), (t * 0.73).sin() - 0.4]
            })
            .collect();
        let mut grid = Grid::default();
        grid.build(&x, 0.3);
        for i in 0..x.len() {
            let mut found = Vec::new();
            grid.for_each_near(&x, i, 0.3, |j| found.push(j));
            found.sort_unstable();
            let want: Vec<usize> = (0..x.len())
                .filter(|&j| len_sq(sub(x[i], x[j])) < 0.09)
                .collect();
            assert_eq!(found, want);
        }
    }

    #[test]
    fn slope_is_the_scale_of_the_weights_derivative() {
        // The two kernels differ in shape, but over a whole lattice they must predict a similar
        // change of density when the fluid is squeezed by 1 %.
        let fluid = Fluid::new(0, 0, 0.1);
        let kernel = Kernel::new(&fluid);
        let sum = |spacing: f32, f: &dyn Fn(f32) -> f32| -> f32 {
            let mut total = 0.0;
            for x in -3..=3 {
                for y in -3..=3 {
                    for z in -3..=3 {
                        total += f(len([x, y, z].map(|c| c as f32)) * spacing);
                    }
                }
            }
            total
        };
        assert!((sum(0.1, &|r| kernel.weight(r * r)) - 1.0).abs() < 1e-4);
        let measured = sum(0.099, &|r| kernel.weight(r * r)) - 1.0;
        let predicted = 0.01 * sum(0.1, &|r| r * kernel.slope(r));
        let ratio = predicted / measured;
        assert!((0.6..1.6).contains(&ratio), "ratio {ratio}");
    }
}
