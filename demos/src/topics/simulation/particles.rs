//! Smoothing kernels, and water made of particles in 2D.

use super::{check, check_index};
use algorithms::more_statistic::Pcg32;
use algorithms::simulation::kernels::{Kernel, Shape};
use algorithms::simulation::particle_fluid::ParticleFluid;
use wasm_bindgen::prelude::*;

fn kernel(name: &str, radius: f64, dimensions: usize) -> Result<Kernel, String> {
    let shape = match name {
        "poly6" => Shape::Poly6,
        "spiky" => Shape::Spiky,
        "viscosity" => Shape::Viscosity,
        "spline" => Shape::CubicSpline,
        "wendland" => Shape::WendlandC2,
        _ => return Err(format!("unknown kernel {name}")),
    };
    check("the radius", radius, 1e-6..=1e6)?;
    if !matches!(dimensions, 2 | 3) {
        return Err(format!("only 2 or 3 dimensions, not {dimensions}"));
    }
    Ok(Kernel::new(shape, radius, dimensions))
}

/// Four numbers for each of `samples` distances from 0 to `end`: distance, weight, slope and
/// Laplacian. The first distance is a little more than 0, where all of them are finite.
#[wasm_bindgen(js_name = kernelCurve)]
pub fn kernel_curve(
    name: &str,
    radius: f64,
    dimensions: usize,
    end: f64,
    samples: usize,
) -> Result<Vec<f64>, String> {
    let kernel = kernel(name, radius, dimensions)?;
    let samples = samples.clamp(2, 100_000);
    let at = |i: usize| (end * i as f64 / (samples - 1) as f64).max(1e-6 * radius);
    let four = |r| [r, kernel.weight(r), kernel.slope(r), kernel.laplacian(r)];
    Ok((0..samples).flat_map(|i| four(at(i))).collect())
}

/// The volume of a kernel, added up over 1000 thin rings or shells.
#[wasm_bindgen(js_name = kernelVolume)]
pub fn kernel_volume(name: &str, radius: f64, dimensions: usize) -> Result<f64, String> {
    Ok(kernel(name, radius, dimensions)?.volume(1000))
}

/// Water made of particles. All lists are in the order in which the particles were added.
#[wasm_bindgen]
pub struct ParticleLab {
    water: ParticleFluid,
}

impl ParticleLab {
    /// Puts values back into the order of the numbers of the particles.
    fn ordered(&self, values: impl Iterator<Item = [f32; 2]>) -> Vec<f32> {
        let mut out = vec![0.0; 2 * self.water.ids.len()];
        for (id, value) in self.water.ids.iter().zip(values) {
            let at = 2 * *id as usize;
            out[at..at + 2].copy_from_slice(&value);
        }
        out
    }

    fn ordered_numbers(&self, values: &[f32]) -> Vec<f32> {
        let mut out = vec![0.0; self.water.ids.len()];
        for (id, value) in self.water.ids.iter().zip(values) {
            out[*id as usize] = *value;
        }
        out
    }

    fn place_of(&self, id: usize) -> Result<usize, String> {
        check_index("particle", id, self.water.ids.len())?;
        let found = self.water.ids.iter().position(|i| *i as usize == id);
        found.ok_or_else(|| format!("particle {id} is lost"))
    }
}

#[wasm_bindgen]
impl ParticleLab {
    /// An empty box.
    #[wasm_bindgen(constructor)]
    pub fn new(width: f32, height: f32, spacing: f32) -> Result<ParticleLab, String> {
        check("the spacing", f64::from(spacing), 1e-3..=10.0)?;
        for size in [width, height] {
            check("the size", f64::from(size / spacing), 1.0..=2000.0)?;
        }
        Ok(Self {
            water: ParticleFluid::new([width, height], spacing),
        })
    }

    /// Fills a rectangle with calm water.
    pub fn fill(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.water.fill([x0, y0], [x1, y1]);
    }

    /// Moves each particle by up to `distance` along x and y.
    pub fn scatter(&mut self, distance: f32, seed: u32) {
        let mut random = Pcg32::new(u64::from(seed));
        for place in &mut self.water.positions {
            *place = place.map(|x| x + distance * (2.0 * random.unit_f32() - 1.0));
        }
    }

    /// Gives a speed to the particles around a place, like a hand in the water.
    pub fn stir(&mut self, x: f32, y: f32, radius: f32, vx: f32, vy: f32) {
        let water = &mut self.water;
        for (p, v) in water.positions.iter().zip(&mut water.velocities) {
            let distance = (p[0] - x).hypot(p[1] - y);
            let share = (1.0 - distance / radius.max(1e-6)).max(0.0);
            *v = [v[0] + share * (vx - v[0]), v[1] + share * (vy - v[1])];
        }
    }

    /// Puts a particle at another place.
    #[wasm_bindgen(js_name = moveTo)]
    pub fn move_to(&mut self, id: usize, x: f32, y: f32) -> Result<(), String> {
        let at = self.place_of(id)?;
        self.water.positions[at] = [x, y];
        Ok(())
    }

    /// Small steps in one step, and rounds in one small step.
    #[wasm_bindgen(js_name = setSteps)]
    pub fn set_steps(&mut self, substeps: usize, rounds: usize) {
        self.water.substeps = substeps.clamp(1, 100);
        self.water.rounds = rounds.clamp(1, 100);
    }

    /// Push against clumps, pull of particles with few neighbors, and viscosity.
    #[wasm_bindgen(js_name = setOptions)]
    pub fn set_options(&mut self, spread: f32, cohesion: f32, viscosity: f32) {
        self.water.spread = spread.clamp(0.0, 1.0);
        self.water.cohesion = cohesion.clamp(0.0, 1.0);
        self.water.viscosity = viscosity.clamp(0.0, 1.0);
    }

    /// Acceleration of all particles.
    #[wasm_bindgen(js_name = setGravity)]
    pub fn set_gravity(&mut self, x: f32, y: f32) {
        self.water.gravity = [x, y];
    }

    /// Radius of the kernel.
    #[wasm_bindgen(getter)]
    pub fn radius(&self) -> f32 {
        self.water.radius()
    }

    /// Moves the water.
    pub fn step(&mut self, time: f32) {
        self.water.step(time);
    }

    /// Finds the neighbors and measures the density of each particle, without moving any.
    pub fn measure(&mut self) {
        self.water.find_pairs();
        self.water.measure_density();
    }

    /// Moves all particles by one round of corrections.
    pub fn correct(&mut self) {
        self.water.find_pairs();
        self.water.correct_density();
        self.water.measure_density();
    }

    /// Where one round of corrections would move each particle, as a vector.
    pub fn corrections(&self) -> Vec<f32> {
        let mut copy = Self {
            water: self.water.clone(),
        };
        copy.water.find_pairs();
        copy.water.correct_density();
        copy.ordered(copy.water.corrections.iter().copied())
    }

    /// Two numbers for each particle.
    pub fn positions(&self) -> Vec<f32> {
        self.ordered(self.water.positions.iter().copied())
    }

    /// Two numbers for each particle.
    pub fn velocities(&self) -> Vec<f32> {
        self.ordered(self.water.velocities.iter().copied())
    }

    /// Density of each particle. Calm water has 1.
    pub fn densities(&self) -> Vec<f32> {
        self.ordered_numbers(&self.water.densities)
    }

    /// The number λ of each particle.
    pub fn pushes(&self) -> Vec<f32> {
        self.ordered_numbers(&self.water.pushes)
    }

    /// Number of pairs of neighbors.
    pub fn pairs(&self) -> usize {
        self.water.pair_count()
    }

    /// Three numbers for each neighbor of a particle and for itself: its number, the distance, and
    /// its part of the density.
    pub fn neighbors(&self, name: &str, id: usize) -> Result<Vec<f32>, String> {
        let radius = f64::from(self.water.radius());
        let kernel = kernel(name, radius, 2)?;
        let here = self.water.positions[self.place_of(id)?];
        let distance = |p: &[f32; 2]| f64::from((p[0] - here[0]).hypot(p[1] - here[1]));
        let near = self.water.ids.iter().zip(&self.water.positions);
        let near: Vec<_> = near
            .map(|(id, p)| (*id, distance(p)))
            .filter(|(_, r)| *r < radius)
            .map(|(id, r)| (id, r, kernel.weight(r.max(1e-6 * radius))))
            .collect();
        let sum: f64 = near.iter().map(|(.., w)| w).sum();
        let three = |(id, r, w): (u32, f64, f64)| [id as f32, r as f32, (w / sum) as f32];
        Ok(near.into_iter().flat_map(three).collect())
    }

    /// The density on a grid of places over the whole box, row by row from below. Calm water has
    /// about 1.
    #[wasm_bindgen(js_name = densityField)]
    pub fn density_field(
        &self,
        name: &str,
        width: f64,
        height: f64,
        spacing: f64,
        columns: usize,
    ) -> Result<Vec<f32>, String> {
        let kernel = kernel(name, f64::from(self.water.radius()), 2)?;
        check("the number of columns", columns as f64, 1.0..=1000.0)?;
        let cell = width / columns as f64;
        let rows = (height / cell).round().clamp(1.0, 1000.0) as usize;
        let mut particles: Vec<_> = self
            .water
            .positions
            .iter()
            .map(|p| p.map(f64::from))
            .collect();
        // Behind a wall, the water goes on like in a mirror.
        for (k, size) in [width, height].into_iter().enumerate() {
            for i in 0..particles.len() {
                for wall in [0.0, size] {
                    let mut mirrored = particles[i];
                    mirrored[k] = 2.0 * wall - mirrored[k];
                    if (mirrored[k] - wall).abs() < f64::from(self.water.radius()) {
                        particles.push(mirrored);
                    }
                }
            }
        }
        let place = |i: usize| [i % columns, i / columns].map(|k| (k as f64 + 0.5) * cell);
        let mass = spacing * spacing;
        let density = |i| kernel.density(&particles, mass, place(i)) as f32;
        Ok((0..columns * rows).map(density).collect())
    }
}
