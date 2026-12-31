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

mod liquids;
mod thick;

pub use liquids::{LIQUIDS, Liquid};
pub use thick::{Flow, Heat};

use crate::math_util::{V3, len, len_sq, mul_add, sub};
use crate::particle::Particle;
use mathlib::cpu::x4::f32x4;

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
    /// in \[0, 1\]. Water is near 0.01. It stands for the small whirls that the particles do not
    /// show, and calms thin fluids. For thick ones there is [`Self::flow`].
    pub viscosity: f32,
    /// How thick it is, in units that can be looked up. Without it, only [`Self::viscosity`] counts.
    #[cfg_attr(feature = "serde", serde(default))]
    pub flow: Option<Flow>,
    /// Temperature of each particle, for fluids that get thicker as they cool.
    #[cfg_attr(feature = "serde", serde(default))]
    pub heat: Option<Heat>,
    /// Friction on walls and bodies, as a share of theirs. Water slides (0), honey sticks (1).
    #[cfg_attr(feature = "serde", serde(default))]
    pub grip: f32,
    /// Shear around each particle in 1/s, from the last substep. Only fluids with a [`Flow`] have it.
    #[cfg_attr(feature = "serde", serde(default))]
    pub rates: Vec<f32>,
    /// What the thickness changed of each speed in the last substep. The next one starts from it.
    #[cfg_attr(feature = "serde", serde(default))]
    pub drag: Vec<V3>,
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
            flow: None,
            heat: None,
            grip: 0.0,
            rates: Vec::new(),
            drag: Vec::new(),
        }
    }

    /// Sets the viscosity.
    #[must_use]
    pub fn with_viscosity(mut self, viscosity: f32) -> Self {
        self.viscosity = viscosity;
        self
    }

    /// Makes the fluid as thick as `flow` says.
    #[must_use]
    pub fn with_flow(mut self, flow: Flow) -> Self {
        self.flow = Some(flow);
        self
    }

    /// How thick the particle `i` of this fluid is now, in Pa·s.
    #[must_use]
    pub fn viscosity_of(&self, i: usize) -> f32 {
        let warm = self.heat.as_ref().map_or(1.0, |heat| heat.factor(i));
        let rate = self.rates.get(i).copied().unwrap_or(0.0);
        self.flow.map_or(0.0, |flow| warm * flow.viscosity(rate))
    }

    /// Drops what came from the last substep, after the particles were put somewhere else.
    pub fn forget(&mut self) {
        self.rates.clear();
        self.drag.clear();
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
        let mut solver = FluidSolver::default();
        solver.find_neighbors(self, &x);
        let order = &solver.grid.order;
        let mut densities = vec![kernel.weight(0.0); x.len()];
        FluidSolver::for_each_group(&solver.partners, &solver.ends, |i, _, places| {
            for j in places.into_iter().filter(|j| *j < x.len()) {
                let [i, j] = [i, j].map(|k| order[k] as usize);
                let weight = kernel.weight(len_sq(sub(x[i], x[j])));
                densities[i] += weight;
                densities[j] += weight;
            }
        });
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
    /// Weights times squared distances along one axis, for a lattice at rest.
    moment: f32,
}

impl Kernel {
    fn new(fluid: &Fluid) -> Self {
        let radius = fluid.kernel_radius();
        let mut kernel = Self {
            radius,
            weight_scale: 1.0,
            slope_scale: 0.0,
            relaxation: 0.0,
            moment: 0.0,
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
        kernel.moment = distances()
            .map(|r| kernel.weight(r * r) * r * r)
            .sum::<f32>()
            / 3.0;
        kernel
    }

    /// Poly6 kernel of the squared distance: smooth at the center and cheap.
    fn weight(&self, r2: f32) -> f32 {
        let d = (self.radius * self.radius - r2).max(0.0);
        self.weight_scale * d * d * d
    }

    /// For four partners of place `i`: how far `i` is from them, and their weights.
    fn four(&self, spots: &[f32x4], i: usize, places: [usize; 4]) -> ([f32x4; 3], f32x4) {
        let [x, y, z, _] = between(spots, i, places);
        let inner = f32x4::splat(self.radius * self.radius) - (x * x + y * y + z * z);
        let inner = inner.fast_max(f32x4::ZERO);
        let weight = f32x4::splat(self.weight_scale) * inner * inner * inner;
        ([x, y, z], weight)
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

/// Lies outside of every kernel, and its square is still a number.
const FAR: f32 = 1e18;

/// For each pattern of four bits: how many are set, and which. Writing all four numbers and keeping
/// some of them needs no branch.
const HITS: [(usize, [u32; 4]); 16] = {
    let mut table = [(0, [0; 4]); 16];
    let mut bits = 0;
    while bits < 64 {
        let (pattern, k) = (bits / 4, bits % 4);
        if pattern >> k & 1 == 1 {
            let (count, found) = &mut table[pattern];
            found[*count] = k as u32;
            *count += 1;
        }
        bits += 1;
    }
    table
};

/// Particles in the order of a uniform grid, whose cells are as large as the kernel. Neighbors are
/// close together there.
#[derive(Debug, Default)]
struct Grid {
    size: [usize; 3],
    /// Where each cell starts in the order.
    starts: Vec<u32>,
    /// The particle at each place of the order.
    order: Vec<u32>,
    /// Positions in the order, and then four far away, so that every place starts a group of four.
    at: [Vec<f32>; 3],
    /// Newer positions in the order, one particle after the other, and one far away.
    spots: Vec<f32x4>,
    cells: Vec<u32>,
}

impl Grid {
    fn build(&mut self, x: &[V3], radius: f32) {
        let (mut low, mut high, mut sum) = ([f32::MAX; 3], [f32::MIN; 3], [0.0; 3]);
        for p in x {
            for k in 0..3 {
                (low[k], high[k]) = (low[k].min(p[k]), high[k].max(p[k]));
                sum[k] += p[k];
            }
        }
        let mut size = [0, 1, 2].map(|k| ((high[k] - low[k]) / radius).min(1e6) as usize + 1);
        let most = 8 * x.len() as u64 + 512;
        while size.iter().map(|s| *s as u64).product::<u64>() > most {
            let widest = (0..3).max_by_key(|k| size[*k]).unwrap_or(0);
            size[widest] = size[widest].div_ceil(2);
        }
        // A few particles far away do not fit then, and go to the cells at the border. That keeps
        // neighbors in cells that touch.
        let corner = [0, 1, 2].map(|k| {
            let wide = size[k] as f32 * radius;
            let middle = sum[k] / x.len().max(1) as f32;
            (middle - 0.5 * wide).min(high[k] - wide).max(low[k])
        });
        self.size = size;
        self.cells.clear();
        self.cells.extend(x.iter().map(|p| {
            let [a, b, c] =
                [0, 1, 2].map(|k| (((p[k] - corner[k]) / radius) as usize).min(size[k] - 1));
            (a + size[0] * (b + size[1] * c)) as u32
        }));
        self.starts.clear();
        self.starts.resize(size.iter().product::<usize>() + 1, 0);
        for cell in &self.cells {
            self.starts[*cell as usize] += 1;
        }
        let mut end = 0;
        for start in &mut self.starts {
            end += *start;
            *start = end;
        }
        self.order.clear();
        self.order.resize(x.len(), 0);
        for (i, cell) in self.cells.iter().enumerate().rev() {
            let start = &mut self.starts[*cell as usize];
            *start -= 1;
            self.order[*start as usize] = i as u32;
        }
        for (k, at) in self.at.iter_mut().enumerate() {
            at.clear();
            at.extend(self.order.iter().map(|i| x[*i as usize][k]));
            at.extend([FAR; 4]);
        }
    }

    fn place(&mut self, x: &[V3]) {
        self.spots.clear();
        self.spots
            .extend(self.order.iter().map(|i| four(x[*i as usize])));
        self.spots.push(four([FAR; 3]));
    }

    /// Finds every pair closer than `radius` once. The partners of place `i` are
    /// `partners[ends[i - 1]..ends[i]]`, filled up to a multiple of four with a place far away.
    fn pairs(&self, radius: f32, partners: &mut Vec<u32>, ends: &mut Vec<usize>) {
        partners.clear();
        ends.clear();
        let reach = f32x4::splat(radius * radius);
        let [nx, ny, nz] = self.size;
        let cells =
            (0..nz).flat_map(|z| (0..ny).flat_map(move |y| (0..nx).map(move |x| [x, y, z])));
        for (cell, [x, y, z]) in cells.enumerate() {
            let own = self.starts[cell]..self.starts[cell + 1];
            if own.is_empty() {
                continue;
            }
            // The cells of a row are one after the other, so one range covers three of them. Only
            // later cells count, because the earlier ones found their pairs with this one.
            let row = |y: usize, z: usize| {
                if y >= ny || z >= nz {
                    return 0..0;
                }
                let first = nx * (y + ny * z);
                let (from, to) = (first + x.saturating_sub(1), first + (x + 1).min(nx - 1));
                self.starts[from]..self.starts[to + 1]
            };
            let rest = self.starts[cell + 1 + usize::from(x + 1 < nx)];
            let rows = [
                row(y + 1, z),
                row(y.wrapping_sub(1), z + 1),
                row(y, z + 1),
                row(y + 1, z + 1),
            ];
            for i in own {
                let p = [0, 1, 2].map(|k| f32x4::splat(self.at[k][i as usize]));
                for range in std::iter::once(i + 1..rest).chain(rows.iter().cloned()) {
                    for j in range.clone().step_by(4) {
                        let d = [0, 1, 2].map(|k| p[k] - group(&self.at[k], j as usize));
                        let r2 = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                        let inside = (1 << (range.end - j).min(4)) - 1;
                        let hits = reach.cmp_gt(r2).sign_bits() & inside;
                        let (count, found) = HITS[hits as usize];
                        let end = partners.len() + count;
                        partners.extend(found.map(|k| j + k));
                        partners.truncate(end);
                    }
                }
                partners.resize(partners.len().next_multiple_of(4), self.order.len() as u32);
                ends.push(partners.len());
            }
        }
    }
}

fn group(numbers: &[f32], start: usize) -> f32x4 {
    let four: [f32; 4] = numbers[start..start + 4].try_into().expect("four numbers");
    four.into()
}

fn gather(numbers: &[f32], places: [usize; 4]) -> f32x4 {
    places.map(|i| numbers[i]).into()
}

fn four([x, y, z]: V3) -> f32x4 {
    [x, y, z, 0.0].into()
}

fn three(four: f32x4) -> V3 {
    let [x, y, z, _] = four.to_array();
    [x, y, z]
}

/// Differences of particle `i` to four partners: all x, all y, all z and all fourth numbers.
#[inline(always)]
fn between(numbers: &[f32x4], i: usize, places: [usize; 4]) -> [f32x4; 4] {
    let own = numbers[i];
    f32x4::transpose(places.map(|j| own - numbers[j]))
}

/// Reusable solver memory of one fluid. All of it is in the order of the grid, with one more
/// particle at the end that is far away and touches nothing.
#[derive(Debug, Default)]
pub(crate) struct FluidSolver {
    grid: Grid,
    partners: Vec<u32>,
    ends: Vec<usize>,
    /// Gradient (three numbers) of each group of four pairs, and what keeps them from clumping.
    kernels: Vec<[f32x4; 4]>,
    /// Gradient and density at each particle.
    sums: Vec<f32x4>,
    /// Sum of the squared slopes at each particle.
    steep: Vec<f32>,
    lambda: Vec<f32>,
    velocity: Vec<f32x4>,
    change: Vec<f32x4>,
    thick: thick::Thick,
}

impl FluidSolver {
    /// Finds the neighbors for one substep. `x` holds the predicted positions of the fluid.
    pub fn find_neighbors(&mut self, fluid: &Fluid, x: &[V3]) {
        let radius = fluid.kernel_radius();
        self.grid.build(x, radius);
        self.grid.pairs(radius, &mut self.partners, &mut self.ends);
    }

    /// Calls `visit` with each particle, the number of a group of four pairs, and its partners.
    fn for_each_group(
        partners: &[u32],
        ends: &[usize],
        mut visit: impl FnMut(usize, usize, [usize; 4]),
    ) {
        let mut start = 0;
        for (i, end) in ends.iter().enumerate() {
            for (k, four) in partners[start..*end].as_chunks().0.iter().enumerate() {
                visit(i, start / 4 + k, four.map(|j| j as usize));
            }
            start = *end;
        }
    }

    /// One iteration of the density constraint for all particles at once (Jacobi).
    pub fn solve_density(&mut self, fluid: &Fluid, particles: &[Particle], x: &mut [V3]) {
        let kernel = Kernel::new(fluid);
        let all = f32x4::splat;
        let (radius, zero) = (all(kernel.radius), f32x4::ZERO);
        let (square, tiny) = (radius * radius, all(1e-6 * kernel.radius));
        let (heavy, slant) = (all(kernel.weight_scale), all(kernel.slope_scale));
        let clump = all(ANTI_CLUMPING * RELAXATION / kernel.relaxation);
        let near = all(1.0 / kernel.weight((0.3 * kernel.radius).powi(2)));
        // The gradient has the other sign at `i`, and the density has not.
        let turned = f32x4::new([-1.0, -1.0, -1.0, 1.0]);
        let n = x.len();
        self.grid.place(x);
        self.kernels.clear();
        self.sums.clear();
        self.sums.resize(n + 1, zero);
        self.steep.clear();
        self.steep.resize(n + 1, 0.0);
        let Self {
            grid,
            kernels,
            sums,
            steep,
            ..
        } = self;
        Self::for_each_group(&self.partners, &self.ends, |i, _, places| {
            let [x, y, z, _] = between(&grid.spots, i, places);
            let r2 = x * x + y * y + z * z;
            let r = r2.sqrt();
            let inner = (square - r2).fast_max(zero);
            let weight = heavy * inner * inner * inner;
            let left = (radius - r).fast_max(zero);
            let slope = r.cmp_gt(tiny).blend(slant * left * left, zero);
            let along = slope / r.fast_max(tiny);
            let [x, y, z] = [x * along, y * along, z * along];
            let rows = f32x4::transpose([x, y, z, weight]);
            let slopes = (slope * slope).to_array();
            for ((j, row), slope) in places.into_iter().zip(rows).zip(slopes) {
                sums[j] = sums[j] + row;
                steep[j] += slope;
            }
            sums[i] = sums[i] + turned * (rows[0] + rows[1] + rows[2] + rows[3]);
            steep[i] += slopes[0] + slopes[1] + slopes[2] + slopes[3];
            let close = weight * near;
            let close = close * close;
            kernels.push([x, y, z, clump * close * close]);
        });
        let alone = kernel.weight(0.0) - 1.0;
        self.lambda.clear();
        self.lambda
            .extend(self.sums[..n].iter().zip(&self.steep).map(|(sum, steep)| {
                let [x, y, z, density] = sum.to_array();
                let excess = (alone + density).max(0.0);
                -excess / (len_sq([x, y, z]) + steep + kernel.relaxation)
            }));
        self.lambda.push(0.0);

        self.change.clear();
        self.change.resize(n + 1, zero);
        let (lambda, change) = (&self.lambda, &mut self.change);
        Self::for_each_group(&self.partners, &self.ends, |i, k, places| {
            let [x, y, z, apart] = self.kernels[k];
            let push = all(lambda[i]) + gather(lambda, places) - apart;
            spread(change, i, places, [x * push, y * push, z * push]);
        });
        let limit = 0.25 * fluid.spacing;
        for (i, c) in self.grid.order.iter().zip(&self.change) {
            let i = *i as usize;
            if particles[i].inv_mass > 0.0 {
                let c = three(*c);
                let size = len(c);
                let short = if size > limit { limit / size } else { 1.0 };
                x[i] = mul_add(x[i], c, short);
            }
        }
    }

    /// Blends each velocity with its neighbors' (XSPH viscosity). Keeps the total momentum.
    pub fn apply_viscosity(&mut self, fluid: &Fluid, particles: &mut [Particle], x: &[V3]) {
        if fluid.viscosity <= 0.0 {
            return;
        }
        let kernel = Kernel::new(fluid);
        self.grid.place(x);
        let order = &self.grid.order;
        self.velocity.clear();
        self.velocity
            .extend(order.iter().map(|i| four(particles[*i as usize].v)));
        self.velocity.push(f32x4::ZERO);
        self.change.clear();
        self.change.resize(x.len() + 1, f32x4::ZERO);
        let (spots, velocity, change) = (&self.grid.spots, &self.velocity, &mut self.change);
        Self::for_each_group(&self.partners, &self.ends, |i, _, places| {
            let (_, weight) = kernel.four(spots, i, places);
            let [x, y, z, _] = between(velocity, i, places);
            spread(change, i, places, [x * weight, y * weight, z * weight]);
        });
        for (i, c) in order.iter().zip(&self.change) {
            let p = &mut particles[*i as usize];
            if p.inv_mass > 0.0 {
                p.v = mul_add(p.v, three(*c), fluid.viscosity.min(1.0));
            }
        }
    }
}

/// Adds four vectors to the partners, and takes them from particle `i`.
#[inline(always)]
fn spread(change: &mut [f32x4], i: usize, places: [usize; 4], [x, y, z]: [f32x4; 3]) {
    let rows = f32x4::transpose([x, y, z, f32x4::ZERO]);
    for (j, row) in places.into_iter().zip(rows) {
        change[j] = change[j] + row;
    }
    change[i] = change[i] - (rows[0] + rows[1] + rows[2] + rows[3]);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_finds_the_same_pairs_as_brute_force() {
        let mut x: Vec<V3> = (0..300)
            .map(|i| {
                let t = i as f32;
                [(t * 1.31).sin(), (t * 2.17).cos(), (t * 0.73).sin() - 0.4]
            })
            .collect();
        // Two that flew away make the grid too small for all.
        x.extend([[4e4, 0.1, 0.0], [4e4, 0.2, 0.1], [-3.0, -9e8, 2.0]]);
        let (mut partners, mut ends) = (Vec::new(), Vec::new());
        let mut grid = Grid::default();
        grid.build(&x, 0.3);
        grid.pairs(0.3, &mut partners, &mut ends);
        let mut found = Vec::new();
        FluidSolver::for_each_group(&partners, &ends, |i, _, places| {
            for j in places.into_iter().filter(|j| *j < x.len()) {
                let [a, b] = [i, j].map(|k| grid.order[k]);
                found.push([a.min(b), a.max(b)]);
            }
        });
        found.sort_unstable();
        let all = (0..x.len()).flat_map(|i| (i + 1..x.len()).map(move |j| [i, j]));
        let want: Vec<[u32; 2]> = all
            .filter(|&[i, j]| len_sq(sub(x[i], x[j])) < 0.09)
            .map(|pair| pair.map(|k| k as u32))
            .collect();
        assert_eq!(found, want);
        assert!(want.contains(&[300, 301]));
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
