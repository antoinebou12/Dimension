//! Particle Swarm Optimization (PSO).
//!
//! Canonical PSO: positions and velocities in a bounded search space, with inertia,
//! cognitive (personal best) and social (global best) terms. Uses an internal
//! deterministic RNG (no optional deps). Cost evaluation and slice math dispatch
//! to SIMD/parallel backends when features are enabled.

use crate::events::info;
use std::f64::consts::LN_2;

/// Result of a PSO run.
#[derive(Clone, Debug)]
pub struct PsoResult {
    /// Best position found.
    pub best_position: Vec<f64>,
    /// Cost at best position.
    pub best_cost: f64,
    /// Number of iterations performed.
    pub iterations: u32,
}

/// Optional PSO weights (inertia, cognitive, social). Defaults match standard PSO 2011.
#[derive(Clone, Debug)]
pub struct PsoOptions {
    /// Inertia weight on velocity (default: 1/(2*ln(2))).
    pub inertia: f64,
    /// Cognitive acceleration (default: 0.5 + ln(2)).
    pub cognitive: f64,
    /// Social acceleration (default: 0.5 + ln(2)).
    pub social: f64,
}

impl Default for PsoOptions {
    fn default() -> Self {
        Self {
            inertia: 1.0 / (2.0 * LN_2),
            cognitive: 0.5 + LN_2,
            social: 0.5 + LN_2,
        }
    }
}

/// One particle of a [`Swarm`].
#[derive(Clone, Debug)]
pub struct Particle {
    /// Its number, which stays the same while the swarm sorts itself.
    pub id: usize,
    /// Where it is.
    pub position: Vec<f64>,
    /// How it moved in the last step.
    pub velocity: Vec<f64>,
    /// Cost at its position.
    pub cost: f64,
    /// The best place that it has visited.
    pub best_position: Vec<f64>,
    /// Cost at that place.
    pub best_cost: f64,
    /// The parts of its velocity: what was left of the one before, the pull of its own best place,
    /// and the pull of the best place of the swarm.
    pub parts: [Vec<f64>; 3],
}

impl Particle {
    /// A particle that has seen only the place where it starts.
    #[must_use]
    pub fn new(id: usize, position: Vec<f64>, velocity: Vec<f64>, cost: f64) -> Self {
        let none = vec![0.0; position.len()];
        Self {
            id,
            best_position: position.clone(),
            best_cost: cost,
            position,
            velocity,
            cost,
            parts: [none.clone(), none.clone(), none],
        }
    }

    /// Moves once: v = w·v + c1·r1·(own best − x) + c2·r2·(swarm best − x), then x = x + v inside
    /// of the bounds. `random` gives r1 for each dimension and then r2, from 0 to 1. The cost stays
    /// the old one.
    pub fn fly(
        &mut self,
        swarm_best: &[f64],
        (low, high): (&[f64], &[f64]),
        options: &PsoOptions,
        mut random: impl FnMut() -> f64,
    ) {
        let [keep, own, swarm] = &mut self.parts;
        let mut scratch = vec![0.0_f64; keep.len()];
        let mut pull = |goal: &[f64], weight: f64, out: &mut [f64]| {
            sub_f64(goal, &self.position, &mut scratch);
            for v in &mut scratch {
                *v *= random();
            }
            scalar_mul_f64(weight, &scratch, out);
        };
        pull(&self.best_position, options.cognitive, own);
        pull(swarm_best, options.social, swarm);
        scalar_mul_f64(options.inertia, &self.velocity, keep);
        add_f64(keep, own, &mut scratch);
        add_f64(&scratch, swarm, &mut self.velocity);
        add_f64(&self.position, &self.velocity, &mut scratch);
        clamp_f64(&scratch, low, high, &mut self.position);
    }
}

/// Deterministic RNG (xorshift64) for reproducible PSO without a rand dependency.
#[derive(Clone, Debug)]
struct XorShift64 {
    state: u64,
}

impl XorShift64 {
    fn new(seed: u64) -> Self {
        Self {
            state: if seed == 0 { 1 } else { seed },
        }
    }

    fn next_u64(&mut self) -> u64 {
        let x = self.state;
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;
        x
    }

    /// Uniform [0, 1) from 53-bit fraction.
    #[allow(clippy::cast_precision_loss)]
    fn uniform01(&mut self) -> f64 {
        const INV_2_53: f64 = 1.0 / 9_007_199_254_740_992.0; // 2^53
        (self.next_u64() >> 11) as f64 * INV_2_53
    }

    /// Uniform in [low[i], high[i]) per dimension.
    fn uniform_in_bounds(&mut self, low: &[f64], high: &[f64], out: &mut [f64]) {
        assert_eq!(low.len(), high.len());
        assert_eq!(low.len(), out.len());
        for i in 0..out.len() {
            let u = self.uniform01();
            out[i] = low[i] + u * (high[i] - low[i]);
        }
    }
}

/// Slice ops dispatch (simd > parallel > sequential), same pattern as distance module.
#[inline]
fn add_f64(a: &[f64], b: &[f64], out: &mut [f64]) {
    #[cfg(feature = "simd")]
    return crate::cpu::simd::add_f64(a, b, out);
    #[cfg(all(
        feature = "parallel",
        not(target_arch = "wasm32"),
        not(feature = "simd")
    ))]
    return crate::cpu::parallel::par_add_f64(a, b, out);
    #[cfg(not(any(
        feature = "simd",
        all(feature = "parallel", not(target_arch = "wasm32"))
    )))]
    crate::cpu::sequential::add_f64(a, b, out);
}

#[inline]
fn sub_f64(a: &[f64], b: &[f64], out: &mut [f64]) {
    #[cfg(feature = "simd")]
    return crate::cpu::simd::sub_f64(a, b, out);
    #[cfg(all(
        feature = "parallel",
        not(target_arch = "wasm32"),
        not(feature = "simd")
    ))]
    return crate::cpu::parallel::par_sub_f64(a, b, out);
    #[cfg(not(any(
        feature = "simd",
        all(feature = "parallel", not(target_arch = "wasm32"))
    )))]
    crate::cpu::sequential::sub_f64(a, b, out);
}

#[inline]
fn scalar_mul_f64(s: f64, x: &[f64], out: &mut [f64]) {
    #[cfg(feature = "simd")]
    return crate::cpu::simd::scalar_mul_f64(s, x, out);
    #[cfg(all(
        feature = "parallel",
        not(target_arch = "wasm32"),
        not(feature = "simd")
    ))]
    return crate::cpu::parallel::par_scalar_mul_f64(s, x, out);
    #[cfg(not(any(
        feature = "simd",
        all(feature = "parallel", not(target_arch = "wasm32"))
    )))]
    crate::cpu::sequential::scalar_mul_f64(s, x, out);
}

/// Clamp position to bounds (element-wise). No cpu backend; simple loop.
fn clamp_f64(x: &[f64], low: &[f64], high: &[f64], out: &mut [f64]) {
    assert_eq!(x.len(), low.len());
    assert_eq!(x.len(), high.len());
    assert_eq!(x.len(), out.len());
    for i in 0..x.len() {
        out[i] = x[i].clamp(low[i], high[i]);
    }
}

/// Particles that search together, one step at a time. [`pso`] runs one to the end.
#[derive(Clone, Debug)]
pub struct Swarm {
    /// All particles, the one with the lowest cost first.
    pub particles: Vec<Particle>,
    /// The best place that any of them has visited.
    pub best_position: Vec<f64>,
    /// Cost at that place.
    pub best_cost: f64,
    bounds: (Vec<f64>, Vec<f64>),
    options: PsoOptions,
    rng: XorShift64,
}

impl Swarm {
    /// Puts `num_particles` particles at random places in the box, with random velocities. `costs`
    /// gives the cost at each place of a list. Without a `seed`, it follows from the box and the
    /// number of particles.
    ///
    /// # Panics
    ///
    /// If both ends of the box do not have the same length, or if there is no particle or dimension.
    pub fn new(
        bounds: (Vec<f64>, Vec<f64>),
        num_particles: usize,
        costs: impl FnOnce(&[Vec<f64>]) -> Vec<f64>,
        options: PsoOptions,
        seed: Option<u64>,
    ) -> Self {
        let (low, high) = &bounds;
        let dim = low.len();
        assert_eq!(high.len(), dim);
        assert!(num_particles >= 1);
        assert!(dim >= 1);

        let mut rng =
            XorShift64::new(seed.unwrap_or_else(|| seed_from_bounds(low, high, num_particles)));
        // Velocities from -delta to delta per dimension
        let delta: Vec<f64> = high.iter().zip(low).map(|(h, l)| h - l).collect();
        let delta_neg: Vec<f64> = delta.iter().map(|d| -d).collect();
        let (positions, velocities): (Vec<_>, Vec<_>) = (0..num_particles)
            .map(|_| {
                let mut position = vec![0.0_f64; dim];
                let mut velocity = vec![0.0_f64; dim];
                rng.uniform_in_bounds(low, high, &mut position);
                rng.uniform_in_bounds(&delta_neg, &delta, &mut velocity);
                (position, velocity)
            })
            .unzip();
        let costs = costs(&positions);
        let mut particles: Vec<Particle> = positions
            .into_iter()
            .zip(velocities)
            .zip(costs)
            .enumerate()
            .map(|(id, ((position, velocity), cost))| Particle::new(id, position, velocity, cost))
            .collect();
        sort_by_cost(&mut particles);
        Self {
            best_position: particles[0].best_position.clone(),
            best_cost: particles[0].best_cost,
            particles,
            bounds,
            options,
            rng,
        }
    }

    /// Moves every particle once and looks at the costs of their new places.
    pub fn step(&mut self, costs: impl FnOnce(&[Vec<f64>]) -> Vec<f64>) {
        let bounds = (self.bounds.0.as_slice(), self.bounds.1.as_slice());
        for p in &mut self.particles {
            p.fly(&self.best_position, bounds, &self.options, || {
                self.rng.uniform01()
            });
        }
        let positions: Vec<Vec<f64>> = self.particles.iter().map(|p| p.position.clone()).collect();
        for (p, c) in self.particles.iter_mut().zip(costs(&positions)) {
            p.cost = c;
            if c < p.best_cost {
                p.best_position.copy_from_slice(&p.position);
                p.best_cost = c;
                if c < self.best_cost {
                    self.best_cost = c;
                    self.best_position.copy_from_slice(&p.position);
                }
            }
        }
        sort_by_cost(&mut self.particles);
    }

    fn run(mut self, max_iters: u32, costs: impl Fn(&[Vec<f64>]) -> Vec<f64>) -> PsoResult {
        for _ in 0..max_iters {
            self.step(&costs);
        }
        info!(
            iterations = max_iters,
            best_cost = %self.best_cost,
            "pso completed"
        );
        PsoResult {
            best_position: self.best_position,
            best_cost: self.best_cost,
            iterations: max_iters,
        }
    }
}

fn sort_by_cost(particles: &mut [Particle]) {
    particles.sort_by(|a, b| {
        a.cost
            .partial_cmp(&b.cost)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
}

/// Run PSO: minimize `cost` over the box `(lower_bound, upper_bound)` with `num_particles`
/// particles for at most `max_iters` iterations. Optional `options` for weights; uses
/// a deterministic internal RNG (seed derived from bounds and `num_particles` for
/// reproducibility; a [`Swarm`] takes any seed).
///
/// Requires `cost` to be `Sync` when the `parallel` feature is enabled (bulk cost evaluation).
#[must_use]
pub fn pso<F>(
    bounds: (Vec<f64>, Vec<f64>),
    num_particles: usize,
    cost: F,
    max_iters: u32,
    options: Option<PsoOptions>,
) -> PsoResult
where
    F: Fn(&[f64]) -> f64 + Sync,
{
    let costs = |places: &[Vec<f64>]| bulk_cost(places, &cost);
    let options = options.unwrap_or_default();
    Swarm::new(bounds, num_particles, costs, options, None).run(max_iters, costs)
}

/// PSO with a cost function that does not need to be `Sync` (e.g. JS callbacks in wasm).
/// Uses sequential cost evaluation only. Prefer [`pso`] when the cost is `Sync` for possible parallel speedup.
#[must_use]
pub fn pso_sequential<F>(
    bounds: (Vec<f64>, Vec<f64>),
    num_particles: usize,
    cost: F,
    max_iters: u32,
    options: Option<PsoOptions>,
) -> PsoResult
where
    F: Fn(&[f64]) -> f64,
{
    let costs = |places: &[Vec<f64>]| places.iter().map(|p| cost(p)).collect();
    let options = options.unwrap_or_default();
    Swarm::new(bounds, num_particles, costs, options, None).run(max_iters, costs)
}

/// Bulk cost evaluation: sequential or parallel (with the feature "parallel", not on wasm32).
fn bulk_cost<F>(positions: &[Vec<f64>], cost: &F) -> Vec<f64>
where
    F: Fn(&[f64]) -> f64 + Sync,
{
    #[cfg(all(feature = "parallel", not(target_arch = "wasm32")))]
    {
        crate::cpu::threads::map(positions, |p| cost(p.as_slice()))
    }
    #[cfg(not(all(feature = "parallel", not(target_arch = "wasm32"))))]
    {
        positions.iter().map(|p| cost(p.as_slice())).collect()
    }
}

/// Seed for internal RNG from bounds and `num_particles` (deterministic).
fn seed_from_bounds(low: &[f64], high: &[f64], num_particles: usize) -> u64 {
    let mut h = num_particles as u64;
    for (i, (&a, &b)) in low.iter().zip(high.iter()).enumerate().take(8) {
        h = h.wrapping_add((i as u64).wrapping_mul(a.to_bits()));
        h = h.wrapping_add(b.to_bits());
    }
    if h == 0 { 1 } else { h }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sphere_cost(x: &[f64]) -> f64 {
        x.iter().map(|v| v * v).sum()
    }

    #[test]
    fn pso_sphere_small() {
        let dim = 4usize;
        let low = vec![-5.0; dim];
        let high = vec![5.0; dim];
        let result = pso(
            (low, high),
            20,
            sphere_cost,
            100,
            Some(PsoOptions::default()),
        );
        assert!(
            result.best_cost < 1.0,
            "sphere cost should be small, got {}",
            result.best_cost
        );
        for &x in &result.best_position {
            assert!(x.abs() < 2.0, "best position should be near 0");
        }
        assert_eq!(result.iterations, 100);
    }

    #[test]
    fn pso_bounds_respected() {
        let low = vec![-2.0, -3.0];
        let high = vec![2.0, 3.0];
        let result = pso((low.clone(), high.clone()), 10, sphere_cost, 5, None);
        for (i, &x) in result.best_position.iter().enumerate() {
            assert!(
                x >= low[i],
                "position[{}] {} below lower bound {}",
                i,
                x,
                low[i]
            );
            assert!(
                x <= high[i],
                "position[{}] {} above upper bound {}",
                i,
                x,
                high[i]
            );
        }
    }

    #[test]
    fn pso_deterministic() {
        let low = vec![-1.0, -1.0];
        let high = vec![1.0, 1.0];
        let r1 = pso((low.clone(), high.clone()), 8, sphere_cost, 20, None);
        let r2 = pso((low, high), 8, sphere_cost, 20, None);
        assert_eq!(r1.best_cost.to_bits(), r2.best_cost.to_bits());
        assert_eq!(r1.best_position.len(), r2.best_position.len());
        for (a, b) in r1.best_position.iter().zip(r2.best_position.iter()) {
            assert_eq!(a.to_bits(), b.to_bits());
        }
    }

    #[test]
    fn pso_population_size() {
        let low = vec![0.0, 0.0];
        let high = vec![1.0, 1.0];
        let result = pso((low, high), 1, sphere_cost, 3, None);
        assert_eq!(result.best_position.len(), 2);
        let result = pso((vec![0.0, 0.0], vec![1.0, 1.0]), 40, sphere_cost, 2, None);
        assert_eq!(result.best_position.len(), 2);
    }
}
