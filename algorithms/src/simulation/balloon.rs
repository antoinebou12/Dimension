//! A balloon: gas in a closed skin of rubber.
//!
//! The gas only knows its volume. If it has half of the space, its pressure doubles (Boyle). The
//! volume inside of a net of triangles is the sum of one tetrahedron for each triangle, all with the
//! same point as their tip. Those that face the other way count as negative. The pressure then pushes
//! each triangle straight out, with a force that grows with its area.
//!
//! The rubber is a *neo-Hookean* skin. It keeps its volume, so it gets thinner when it is stretched.
//! This makes a balloon hard to blow up at first, and easier later.
//!
//! Each small step adds all forces and moves the particles. The steps are so short that a wave in the
//! rubber can not cross a triangle in one of them.
//!
//! Müller, Strehlow, *Rubber and Rubber Balloons*, 2004, for the two balloons. Beatty, *Topics in
//! Finite Elasticity*, 1987, for the pressure in a ball of rubber.

use super::cloth::{add_scaled, cross, dot, sub};
use std::f32::consts::PI;

/// Pressure of the air outside, in pascals.
pub const AIR: f32 = 101_325.0;

/// What the skin is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rubber {
    /// How much it resists a change of its shape (shear modulus), in pascals.
    pub stiffness: f32,
    /// Thickness of the skin at rest, in meters.
    pub thickness: f32,
    /// Weight of a cubic meter, in kilograms.
    pub density: f32,
}

impl Default for Rubber {
    fn default() -> Self {
        Self {
            stiffness: 4e5,
            thickness: 3e-4,
            density: 1000.0,
        }
    }
}

impl Rubber {
    /// Pressure, more than outside, in a ball whose radius is `stretch` times its `radius` at rest.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::simulation::balloon::Rubber;
    ///
    /// let rubber = Rubber::default();
    /// // The hardest moment is at about 1.38 times the radius.
    /// let hardest = rubber.pressure(0.05, 1.38);
    /// assert!(rubber.pressure(0.05, 1.1) < hardest && rubber.pressure(0.05, 2.0) < hardest);
    /// ```
    #[must_use]
    pub fn pressure(&self, radius: f32, stretch: f32) -> f32 {
        let s = stretch.max(1e-3);
        2.0 * self.stiffness * self.thickness / radius * (1.0 / s - s.powi(-7))
    }
}

/// A triangle of the skin at rest.
#[derive(Debug, Clone, Copy)]
struct Sheet {
    area: f32,
    /// Turns the two edges into how far the rubber is stretched in two directions.
    shape: [f32; 3],
}

#[derive(Debug, Clone)]
struct Hand {
    particles: Vec<usize>,
    mass: f32,
    target: [f32; 3],
}

/// Gas in a skin of rubber. All sizes are in meters, kilograms and seconds.
#[derive(Debug, Clone)]
pub struct Balloon {
    /// Where the particles of the skin are.
    pub positions: Vec<[f32; 3]>,
    /// How fast they move.
    pub velocities: Vec<[f32; 3]>,
    /// Three particles for each triangle, counterclockwise from outside.
    pub triangles: Vec<[u32; 3]>,
    /// The skin.
    pub rubber: Rubber,
    /// Space that the gas would take outside of the balloon, in cubic meters. Change it a little in
    /// each step: a lot of gas at once is an explosion.
    pub gas: f32,
    /// Acceleration of all particles.
    pub gravity: [f32; 3],
    /// Resistance of the air outside.
    pub air: f32,
    /// How well the skin grips the floor and the plate.
    pub friction: f32,
    /// Height of the floor.
    pub floor: Option<f32>,
    /// Height of a flat plate that presses from above.
    pub plate: Option<f32>,
    masses: Vec<f32>,
    sheets: Vec<Sheet>,
    forces: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    hand: Option<Hand>,
    /// The longest step that is safe.
    longest: f32,
    plate_force: f32,
}

impl Balloon {
    /// A closed net of triangles that is at rest in its current shape, filled to its volume.
    ///
    /// The skin also has to move the gas inside, so its particles are heavier than the rubber alone.
    #[must_use]
    pub fn new(positions: Vec<[f32; 3]>, triangles: Vec<[u32; 3]>, rubber: Rubber) -> Self {
        let mut masses = vec![0.0; positions.len()];
        let mut shortest = f32::INFINITY;
        let mut sheets = Vec::with_capacity(triangles.len());
        for t in &triangles {
            let [a, b, c] = t.map(|i| positions[i as usize]);
            let (p, q) = (sub(b, a), sub(c, a));
            let long = dot(p, p).sqrt();
            let along = dot(p, q) / long;
            let high = (dot(q, q) - along * along).max(1e-12).sqrt();
            shortest = shortest.min(high);
            let area = 0.5 * long * high;
            sheets.push(Sheet {
                area,
                shape: [1.0 / long, -along / (long * high), 1.0 / high],
            });
            for i in t {
                masses[*i as usize] += 1.6 * rubber.density * rubber.thickness * area / 3.0;
            }
        }
        let sound = (3.0 * rubber.stiffness / (1.6 * rubber.density)).sqrt();
        let mut balloon = Self {
            velocities: vec![[0.0; 3]; positions.len()],
            forces: vec![[0.0; 3]; positions.len()],
            normals: vec![[0.0; 3]; triangles.len()],
            gas: 0.0,
            gravity: [0.0, -9.81, 0.0],
            air: 1.0,
            friction: 0.6,
            floor: None,
            plate: None,
            hand: None,
            longest: 0.6 * shortest / sound,
            plate_force: 0.0,
            positions,
            triangles,
            rubber,
            masses,
            sheets,
        };
        balloon.gas = balloon.volume();
        balloon
    }

    /// Space inside, from one tetrahedron for each triangle.
    #[must_use]
    pub fn volume(&self) -> f32 {
        // Any point can be the tip. One nearby keeps the numbers small.
        let tip = self.positions[0];
        let part = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| sub(self.positions[i as usize], tip));
            dot(a, cross(b, c)) / 6.0
        };
        self.triangles.iter().map(part).sum()
    }

    /// How much more pressure there is inside than outside, in pascals.
    #[must_use]
    pub fn pressure(&self) -> f32 {
        self.pressure_at(self.volume())
    }

    fn pressure_at(&self, volume: f32) -> f32 {
        AIR * (self.gas / volume.max(1e-9) - 1.0)
    }

    /// Force of the skin on the plate during the last step, in newtons.
    #[must_use]
    pub fn plate_force(&self) -> f32 {
        self.plate_force
    }

    /// Area of the triangles that lie flat on the plate.
    #[must_use]
    pub fn plate_area(&self) -> f32 {
        let Some(plate) = self.plate else { return 0.0 };
        let flat = |t: &&[u32; 3]| {
            let near = |&i: &u32| self.positions[i as usize][1] > plate - 1e-4;
            t.iter().all(near)
        };
        let area = |t: &[u32; 3]| {
            let [a, b, c] = t.map(|i| self.positions[i as usize]);
            let normal = cross(sub(b, a), sub(c, a));
            0.5 * dot(normal, normal).sqrt()
        };
        self.triangles.iter().filter(flat).map(area).sum()
    }

    /// Takes all particles nearer than `reach` to one of them in the hand.
    pub fn grab(&mut self, index: usize, reach: f32) {
        let middle = self.positions[index];
        let near = |&i: &usize| {
            let way = sub(self.positions[i], middle);
            dot(way, way) <= reach * reach
        };
        let particles: Vec<_> = (0..self.positions.len()).filter(near).collect();
        let mass = particles.iter().map(|&i| self.masses[i]).sum();
        self.hand = Some(Hand {
            particles,
            mass,
            target: middle,
        });
    }

    /// Moves the hand. It pulls like a spring.
    pub fn move_hand(&mut self, target: [f32; 3]) {
        if let Some(hand) = &mut self.hand {
            hand.target = target;
        }
    }

    /// Lets go.
    pub fn release(&mut self) {
        self.hand = None;
    }

    /// Moves the balloon by one step, which has as many small steps inside as it needs.
    pub fn step(&mut self, time: f32) {
        let count = (time / self.longest).ceil().max(1.0);
        self.plate_force = 0.0;
        for _ in 0..count as usize {
            let pressure = self.measure_skin();
            self.push_and_pull(pressure);
            self.pull_by_hand();
            self.move_particles(time / count);
        }
        self.plate_force /= time;
    }

    /// Finds the normals of the triangles, and returns the pressure.
    fn measure_skin(&mut self) -> f32 {
        let tip = self.positions[0];
        let mut volume = 0.0;
        for (t, normal) in self.triangles.iter().zip(&mut self.normals) {
            let [a, b, c] = t.map(|i| self.positions[i as usize]);
            *normal = cross(sub(b, a), sub(c, a)); // twice as long as the area
            volume += dot(sub(a, tip), *normal) / 6.0; // the same as in `volume`
        }
        self.pressure_at(volume)
    }

    /// The weight, the air inside and outside, and the rubber.
    fn push_and_pull(&mut self, pressure: f32) {
        for (f, m) in self.forces.iter_mut().zip(&self.masses) {
            *f = self.gravity.map(|g| g * m);
        }
        let strength = self.rubber.stiffness * self.rubber.thickness;
        for ((t, sheet), &normal) in self.triangles.iter().zip(&self.sheets).zip(&self.normals) {
            let [i, j, k] = t.map(|i| i as usize);
            let [x0, x1, x2] = [i, j, k].map(|i| self.positions[i]);
            let [v0, v1, v2] = [i, j, k].map(|i| self.velocities[i]);
            let motion = add_scaled(add_scaled(v0, v1, 1.0), v2, 1.0);
            let size = dot(normal, normal).sqrt().max(1e-12);
            let push = (pressure - self.air * dot(motion, normal) / (3.0 * size)) / 6.0;
            let [s, b, h] = sheet.shape;
            let stretched = |p: [f32; 3], q: [f32; 3]| {
                let first = [p[0] * s, p[1] * s, p[2] * s];
                let second = add_scaled([p[0] * b, p[1] * b, p[2] * b], q, h);
                (first, second)
            };
            let (f, g) = stretched(sub(x1, x0), sub(x2, x0));
            let (ff, fg, gg) = (dot(f, f), dot(f, g), dot(g, g));
            // The rubber gets thinner by the same factor by which its area grows.
            let grown = (ff * gg - fg * fg).max(0.1);
            let thin = 1.0 / (grown * grown);
            // A little friction inside of the rubber stops it from ringing. It must not grow with the
            // stretch, or it would throw tight rubber back.
            let (df, dg) = stretched(sub(v1, v0), sub(v2, v0));
            let slow = 0.1 * self.longest / ff.max(gg).max(1.0);
            let across = 0.5 * slow * (dot(f, dg) + dot(g, df)) + fg * thin;
            let (one, two) = (
                1.0 - gg * thin + slow * dot(f, df),
                1.0 - ff * thin + slow * dot(g, dg),
            );
            let pull = -strength * sheet.area;
            let p = add_scaled([f[0] * one, f[1] * one, f[2] * one], g, across);
            let q = add_scaled([g[0] * two, g[1] * two, g[2] * two], f, across);
            let at_j = add_scaled([p[0] * s, p[1] * s, p[2] * s], q, b);
            let both = add_scaled(at_j, q, h);
            for (corner, rubber, part) in [(i, both, -pull), (j, at_j, pull), (k, q, pull * h)] {
                let force = add_scaled(self.forces[corner], normal, push);
                self.forces[corner] = add_scaled(force, rubber, part);
            }
        }
    }

    fn pull_by_hand(&mut self) {
        let Some(hand) = &self.hand else { return };
        let count = hand.particles.len() as f32;
        let sum = |all: &[[f32; 3]]| {
            let add = |s, &i: &usize| add_scaled(s, all[i], 1.0 / count);
            hand.particles.iter().fold([0.0; 3], add)
        };
        let way = sub(hand.target, sum(&self.positions));
        let force = add_scaled(way.map(|w| 60.0 * w), sum(&self.velocities), -0.25);
        let size = dot(force, force).sqrt();
        let most = (4.0 / size.max(1e-9)).min(1.0);
        for &i in &hand.particles {
            let part = most * self.masses[i] / hand.mass;
            self.forces[i] = add_scaled(self.forces[i], force, part);
        }
    }

    fn move_particles(&mut self, step: f32) {
        let (floor, plate) = (self.floor, self.plate);
        for i in 0..self.positions.len() {
            let mut v = add_scaled(self.velocities[i], self.forces[i], step / self.masses[i]);
            let height = self.positions[i][1];
            let next = height + step * v[1];
            let low = floor.filter(|f| next < *f);
            let high = plate.filter(|p| next > *p);
            if let Some(wall) = high.or(low) {
                // A plate that comes down fast does not throw the skin away.
                let wanted = ((wall - height) / step).clamp(-3.0, 3.0);
                let hit = (wanted - v[1]).abs();
                v[1] = wanted;
                let slide = v[0].hypot(v[2]);
                let keep = (1.0 - self.friction * hit / slide.max(1e-9)).max(0.0);
                (v[0], v[2]) = (v[0] * keep, v[2] * keep);
                if high.is_some() {
                    self.plate_force += self.masses[i] * hit;
                }
            }
            self.velocities[i] = v;
            self.positions[i] = add_scaled(self.positions[i], v, step);
        }
    }
}

/// Two round balloons of the same kind with a tube between them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pair {
    /// Their skin.
    pub rubber: Rubber,
    /// Radius of both at rest, in meters.
    pub radius: f32,
    /// How much air each of them has, in cubic meters.
    pub volumes: [f32; 2],
}

impl Pair {
    /// Radius of each balloon, as a part of its radius at rest.
    #[must_use]
    pub fn stretches(&self) -> [f32; 2] {
        let radius = |v: f32| (0.75 * v / PI).cbrt();
        self.volumes.map(|v| radius(v) / self.radius)
    }

    /// Pressure in each balloon, more than outside.
    #[must_use]
    pub fn pressures(&self) -> [f32; 2] {
        self.stretches()
            .map(|s| self.rubber.pressure(self.radius, s))
    }

    /// Lets air flow through the tube, from the balloon with more pressure to the other one. `width`
    /// is the flow in cubic meters per second for each pascal.
    pub fn flow(&mut self, width: f32, time: f32) {
        // Short steps, so that the pressures can meet without a jump to the other side.
        for _ in 0..32 {
            let [a, b] = self.pressures();
            let moved = (width * (a - b) * time / 32.0).clamp(-self.volumes[1], self.volumes[0]);
            self.volumes[0] -= moved;
            self.volumes[1] += moved;
        }
    }
}
