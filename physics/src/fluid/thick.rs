//! Thick fluids, from honey to cornstarch and lava.
//!
//! Layers that slide past each other drag each other along. Between two particles, that is a force
//! on the line through both, so it slows down shear but no turning. All new speeds are found at
//! once, which stays stable however thick the fluid is:
//!
//! ```text
//! vᵢ + Σⱼ sᵢⱼ Wᵢⱼ n (n · (vᵢ − vⱼ)) = vᵢ*      sᵢⱼ = 10 Δt μᵢⱼ / (ρ m)
//! ```
//!
//! Here `n` is the direction from `j` to `i`, and `m = Σⱼ Wᵢⱼ x²` belongs to the kernel. The matrix is
//! symmetric and positive definite, so conjugate gradients solve it. Each particle has a thickness
//! `μ` of its own, from the shear around it and from its temperature.
//!
//! After Weiler et al., "A Physically Consistent Implicit Viscosity Solver for SPH Fluids" (2018).

use super::{Fluid, FluidSolver, Grid, Kernel, gather, spread};
use crate::math_util::{V3, mul_add, sub};
use crate::particle::Particle;
use mathlib::cpu::x4::f32x4;

/// Conjugate gradients stop here, or when the error is this share of what gravity adds to the speed.
const MOST_ROUNDS: usize = 24;
const PRECISION: f32 = 0.03;
/// Thicker than this, in m²/s, nobody sees a difference.
const THICKEST: f32 = 50.0;
/// Of the earth, in m/s².
const GRAVITY: f32 = 9.81;
/// Slower shear than this, in 1/s, counts as none. A paste at rest would be infinitely thick.
const SLOWEST: f32 = 0.05;

/// How a fluid resists when its layers slide. The stress is `yield_stress + thickness · rate^power`,
/// as Herschel and Bulkley said in 1926.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Flow {
    /// Below this stress in pascals, nothing flows.
    pub yield_stress: f32,
    /// Stress at a rate of 1/s on top of that. With the power 1, this is the viscosity in Pa·s.
    pub thickness: f32,
    /// Below 1 for fluids that get thinner when they are stirred, above 1 for thicker.
    pub power: f32,
}

impl Flow {
    /// A fluid with the same viscosity at all speeds, in pascal seconds.
    #[must_use]
    pub const fn simple(viscosity: f32) -> Self {
        Self {
            yield_stress: 0.0,
            thickness: viscosity,
            power: 1.0,
        }
    }

    /// How thick the fluid feels at this shear rate: stress divided by rate, in Pa·s.
    #[must_use]
    pub fn viscosity(&self, rate: f32) -> f32 {
        let rate = rate.hypot(SLOWEST);
        self.yield_stress / rate + self.thickness * rate.powf(self.power - 1.0)
    }
}

/// Temperatures of a fluid that gets thicker while it cools, for example lava.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Heat {
    /// Temperature of each particle in °C.
    pub temperatures: Vec<f32>,
    /// Temperature around the fluid in °C.
    pub air: f32,
    /// Share of the difference to the air that a particle at the surface loses in a second.
    pub cooling: f32,
    /// How fast heat moves through the fluid, in m²/s.
    pub conduction: f32,
    /// At this temperature, the thickness is that of the [`Flow`].
    pub reference: f32,
    /// So many degrees less make it ten times as thick.
    pub decade: f32,
}

impl Heat {
    /// How many times thicker the particle `i` is than at the reference.
    pub(super) fn factor(&self, i: usize) -> f32 {
        let below = self.reference - self.temperatures.get(i).copied().unwrap_or(self.air);
        10.0_f32.powf((below / self.decade.max(1.0)).clamp(-3.0, 5.0))
    }
}

/// Memory of the solver, in the order of the grid unless it says otherwise.
#[derive(Clone, Debug, Default)]
pub(super) struct Thick {
    /// For four pairs: the direction, as long as the root of how strongly they drag.
    links: Vec<[f32x4; 3]>,
    /// Viscosity in Pa·s.
    thickness: Vec<f32>,
    shear: Vec<[f32; 6]>,
    speed: [Vec<f32>; 3],
    way: [Vec<f32>; 3],
    dragged: Vec<V3>,
    error: Vec<V3>,
    diagonal: Vec<V3>,
}

fn dot(a: &[V3], b: &[V3]) -> f32 {
    let sum = |a: &V3, b: &V3| f64::from(a[0] * b[0] + a[1] * b[1] + a[2] * b[2]);
    a.iter().zip(b).map(|(a, b)| sum(a, b)).sum::<f64>() as f32
}

impl FluidSolver {
    /// Slows down shear as the [`Flow`] of the fluid says. `x` holds the positions at which the
    /// neighbors were found.
    pub fn apply_flow(&mut self, fluid: &mut Fluid, particles: &mut [Particle], x: &[V3], h: f32) {
        let mass = particles.iter().find(|p| p.inv_mass > 0.0);
        let (Some(mass), true) = (mass.map(|p| 1.0 / p.inv_mass), fluid.flow.is_some()) else {
            return;
        };
        let density = mass / fluid.spacing.powi(3);
        let kernel = Kernel::new(fluid);
        let scale = 10.0 * h / (density * kernel.moment);
        // Water is so thin that nobody would see a difference.
        let same =
            fluid.heat.is_none() && fluid.flow.is_some_and(|f| f == Flow::simple(f.thickness));
        if same && scale * fluid.viscosity_of(0) < 1e-3 {
            return;
        }
        fluid.rates.resize(particles.len(), 0.0);
        fluid.drag.resize(particles.len(), [0.0; 3]);
        self.grid.place(x);
        let Self {
            grid,
            partners,
            ends,
            thick,
            ..
        } = self;
        let numbers = || grid.order.iter().map(|i| *i as usize);
        let most = THICKEST * density;
        thick.thickness.clear();
        thick
            .thickness
            .extend(numbers().map(|i| fluid.viscosity_of(i).clamp(1e-9, most)));
        thick.thickness.push(1.0);
        let before: Vec<V3> = numbers().map(|i| particles[i].v).collect();
        thick.link(grid, partners, ends, &kernel, scale);
        let guess: Vec<V3> = numbers().map(|i| fluid.drag[i]).collect();
        let goal = before.len() as f32 * (PRECISION * GRAVITY * h).powi(2);
        thick.solve(partners, ends, [&before, &guess], goal);
        thick.measure(grid, partners, ends, &kernel, &mut fluid.rates);
        for (k, i) in numbers().enumerate() {
            let p = &mut particles[i];
            if p.inv_mass > 0.0 {
                let v = [0, 1, 2].map(|c| thick.speed[c][k]);
                fluid.drag[i] = sub(v, before[k]);
                p.x = mul_add(p.x, fluid.drag[i], h);
                p.v = v;
            }
        }
    }

    /// Spreads heat between neighbors and cools the surface.
    pub fn spread_heat(&mut self, fluid: &mut Fluid, h: f32) {
        let kernel = Kernel::new(fluid);
        let Some(heat) = &mut fluid.heat else { return };
        let grid = &self.grid;
        let n = grid.order.len();
        heat.temperatures.resize(n, heat.reference);
        let numbers = || grid.order.iter().map(|i| *i as usize);
        let mut warm: Vec<f32> = numbers().map(|i| heat.temperatures[i]).collect();
        warm.push(0.0);
        // Heat that arrives, and the density: a particle at the surface has fewer neighbors.
        let mut change = vec![[0.0, kernel.weight(0.0)]; n + 1];
        let share = f32x4::splat((h * heat.conduction / kernel.moment).min(0.4));
        Self::for_each_group(&self.partners, &self.ends, |i, _, places| {
            let (_, weight) = kernel.four(&grid.at, i, places);
            let flow = (f32x4::splat(warm[i]) - gather(&warm, places)) * weight * share;
            let (flow, weight) = (flow.to_array(), weight.to_array());
            for (l, j) in places.into_iter().enumerate() {
                change[j][0] += flow[l];
                change[j][1] += weight[l];
                change[i][0] -= flow[l];
                change[i][1] += weight[l];
            }
        });
        for (k, i) in numbers().enumerate() {
            let [gained, density] = change[k];
            let bare = (1.25 * (1.0 - density)).clamp(0.0, 1.0);
            let lost = (h * heat.cooling * bare).min(1.0) * (warm[k] - heat.air);
            heat.temperatures[i] = warm[k] + gained - lost;
        }
    }
}

impl Thick {
    /// How strongly each pair drags, and the diagonal of the matrix.
    fn link(&mut self, grid: &Grid, partners: &[u32], ends: &[usize], kernel: &Kernel, scale: f32) {
        let n = grid.order.len();
        self.links.clear();
        self.diagonal.clear();
        self.diagonal.resize(n + 1, [1.0; 3]);
        let tiny = f32x4::splat(1e-9);
        FluidSolver::for_each_group(partners, ends, |i, _, places| {
            let (d, weight) = kernel.four(&grid.at, i, places);
            let (a, b) = (
                f32x4::splat(self.thickness[i]),
                gather(&self.thickness, places),
            );
            // The harmonic mean: where thin and thick fluid meet, the thin one slides.
            let both = f32x4::splat(2.0 * scale) * a * b / (a + b);
            let square = d[0] * d[0] + d[1] * d[1] + d[2] * d[2] + tiny;
            let size = (both * weight / square).sqrt();
            let link = d.map(|c| c * size);
            for (k, g) in link.iter().enumerate() {
                let part = (*g * *g).to_array();
                for (l, j) in places.into_iter().enumerate() {
                    self.diagonal[j][k] += part[l];
                    self.diagonal[i][k] += part[l];
                }
            }
            self.links.push(link);
        });
    }

    /// The matrix times `way`, into `dragged`.
    fn drag(&mut self, partners: &[u32], ends: &[usize]) {
        let Self {
            links,
            way,
            dragged,
            ..
        } = self;
        let n = way[0].len() - 1;
        dragged.clear();
        dragged.extend((0..n).map(|i| [way[0][i], way[1][i], way[2][i]]));
        dragged.push([0.0; 3]);
        let mut group = links.iter();
        FluidSolver::for_each_group(partners, ends, |i, _, places| {
            let Some(g) = group.next() else { return };
            let apart = [0, 1, 2].map(|k| gather(&way[k], places) - f32x4::splat(way[k][i]));
            let along = g[0] * apart[0] + g[1] * apart[1] + g[2] * apart[2];
            spread(dragged, i, places, g.map(|g| g * along));
        });
        dragged.truncate(n);
    }

    /// Conjugate gradients with the diagonal as a preconditioner. They start from the change of the
    /// last substep: a paste at rest needs almost the same forces again. The sum of these changes
    /// is zero, so the fluid as a whole keeps its speed.
    fn solve(&mut self, partners: &[u32], ends: &[usize], [before, guess]: [&[V3]; 2], goal: f32) {
        let n = before.len();
        for k in 0..3 {
            self.speed[k].clear();
            self.speed[k].extend(before.iter().zip(guess).map(|(v, g)| v[k] + g[k]));
            self.speed[k].push(0.0);
            self.way[k].clone_from(&self.speed[k]);
        }
        self.drag(partners, ends);
        self.error.clear();
        self.error
            .extend(before.iter().zip(&self.dragged).map(|(b, a)| sub(*b, *a)));
        let ease = |error: &[V3], diagonal: &[V3]| -> Vec<V3> {
            let one = |(e, d): (&V3, &V3)| [e[0] / d[0], e[1] / d[1], e[2] / d[2]];
            error.iter().zip(diagonal).map(one).collect()
        };
        let mut eased = ease(&self.error, &self.diagonal);
        let mut left = dot(&self.error, &eased);
        let mut way = eased.clone();
        for _ in 0..MOST_ROUNDS {
            if left <= goal {
                break;
            }
            for (k, lane) in self.way.iter_mut().enumerate() {
                lane.clear();
                lane.extend(way.iter().map(|w| w[k]));
                lane.push(0.0);
            }
            self.drag(partners, ends);
            let step = left / dot(&way, &self.dragged).max(1e-20);
            for i in 0..n {
                for (k, speed) in self.speed.iter_mut().enumerate() {
                    speed[i] += step * way[i][k];
                }
                self.error[i] = mul_add(self.error[i], self.dragged[i], -step);
            }
            eased = ease(&self.error, &self.diagonal);
            let next = dot(&self.error, &eased);
            let keep = next / left;
            left = next;
            for (w, e) in way.iter_mut().zip(&eased) {
                *w = mul_add(*e, *w, keep);
            }
        }
    }

    /// The shear around each particle, for the thickness in the next substep.
    fn measure(
        &mut self,
        grid: &Grid,
        partners: &[u32],
        ends: &[usize],
        kernel: &Kernel,
        rates: &mut [f32],
    ) {
        let n = grid.order.len();
        self.shear.clear();
        self.shear.resize(n + 1, [0.0; 6]);
        let (speed, shear) = (&self.speed, &mut self.shear);
        let half = f32x4::splat(0.5);
        FluidSolver::for_each_group(partners, ends, |i, _, places| {
            let (d, weight) = kernel.four(&grid.at, i, places);
            let v = [0, 1, 2].map(|k| f32x4::splat(speed[k][i]) - gather(&speed[k], places));
            let mixed = |a: usize, b: usize| (v[a] * d[b] + v[b] * d[a]) * half;
            let parts = [
                v[0] * d[0],
                v[1] * d[1],
                v[2] * d[2],
                mixed(0, 1),
                mixed(0, 2),
                mixed(1, 2),
            ];
            for (k, part) in parts.into_iter().enumerate() {
                let part = (part * weight).to_array();
                for (l, j) in places.into_iter().enumerate() {
                    shear[j][k] += part[l];
                    shear[i][k] += part[l];
                }
            }
        });
        for (k, i) in grid.order.iter().enumerate() {
            let [xx, yy, zz, xy, xz, yz] = shear[k].map(|s| s / kernel.moment);
            let square = xx * xx + yy * yy + zz * zz + 2.0 * (xy * xy + xz * xz + yz * yz);
            // Half of the old value, or a paste would switch between solid and liquid in each step.
            let rate = &mut rates[*i as usize];
            *rate = 0.5 * (*rate + (2.0 * square).sqrt());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math_util::{cross, len};

    /// Water that has come to rest in a tank gets the speeds `v`, which the thickness alone then
    /// changes for `steps` steps of 1 ms.
    fn tank(flow: Flow, v: impl Fn(V3) -> V3, steps: usize) -> Vec<[V3; 2]> {
        let mut world = crate::PhysicsWorld::new();
        world.add_container([0.0; 3], [0.6, 1.0, 0.4]);
        world.add_fluid_box([0.0, -0.2, 0.0], [11, 15, 7], 0.1, 1000.0);
        (0..60).for_each(|_| world.step(1.0 / 60.0));
        let mut fluid = world.state.fluids[0].clone().with_flow(flow);
        let particles = &mut world.state.particles;
        particles.iter_mut().for_each(|p| p.v = v(p.x));
        let x: Vec<V3> = particles.iter().map(|p| p.x).collect();
        let mut solver = FluidSolver::default();
        solver.find_neighbors(&fluid, &x);
        for _ in 0..steps {
            solver.apply_flow(&mut fluid, particles, &x, 1e-3);
        }
        x.iter().zip(&*particles).map(|(x, p)| [*x, p.v]).collect()
    }

    #[test]
    fn a_wave_of_sliding_layers_fades_as_the_formula_says() {
        let k = 2.0 * std::f32::consts::PI / 0.8;
        let wave = |p: V3| [(k * p[1]).cos(), 0.0, 0.0];
        // Only the middle, because the tank ends and the formula has no end.
        let (mut up, mut down) = (0.0, 0.0);
        for [x, v] in tank(Flow::simple(100.0), wave, 100) {
            if x[0].abs() < 0.2 && (x[1] + 0.4).abs() < 0.2 && x[2].abs() < 0.15 {
                up += v[0] * wave(x)[0];
                down += wave(x)[0].powi(2);
            }
        }
        let wanted = (-0.1 * k * k * 0.1_f32).exp();
        assert!(
            (up / down / wanted - 1.0).abs() < 0.12,
            "{} not {wanted}",
            up / down
        );
    }

    #[test]
    fn a_thick_fluid_goes_on_turning() {
        let turn = |p: V3| cross([0.0, 0.0, 2.0], p);
        for [x, v] in tank(Flow::simple(500.0), turn, 100) {
            assert!(
                len(sub(v, turn(x))) < 0.02 * (1.0 + len(turn(x))),
                "{v:?} at {x:?}"
            );
        }
    }

    #[test]
    fn stirring_thins_ketchup_and_thickens_starch() {
        let ketchup = Flow {
            yield_stress: 20.0,
            thickness: 8.0,
            power: 0.4,
        };
        let starch = Flow {
            yield_stress: 0.0,
            thickness: 5.0,
            power: 2.0,
        };
        assert!(ketchup.viscosity(0.1) > 10.0 * ketchup.viscosity(10.0));
        assert!((starch.viscosity(10.0) / starch.viscosity(1.0) - 10.0).abs() < 0.1);
    }
}
