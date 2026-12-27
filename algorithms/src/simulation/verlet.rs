//! Cloth without speeds: Verlet integration with links that are corrected a few times.
//!
//! The method keeps only the place of a particle now and its place one step ago. Their difference is
//! the speed, so the speed is always right, also after a link has moved the particle. Each link then
//! moves its two ends until its length fits. Moving them by a part of the error only makes the cloth
//! softer, but this softness depends on the number of rounds and on the time step. With a compliance
//! and a memory for each link (XPBD) it does not. A step costs one walk over the links per round.
//!
//! The sources are Jakobsen, "Advanced character physics", Game Developers Conference, 2001, and
//! Macklin, Müller, Chentanez, "XPBD: Position-based simulation of compliant constrained dynamics",
//! 2016.

use super::cloth::Link;

/// How a link gives way.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Softness {
    /// Each correction removes this part of the error. 1 is as stiff as possible.
    Factor(f32),
    /// The link gets longer by this many meters for each newton, like a real spring.
    Compliance(f32),
}

/// Particles of the same mass, and links between them.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::cloth::Link;
/// use algorithms::simulation::verlet::VerletCloth;
///
/// // A pendulum of one link.
/// let link = Link { ends: [0, 1], rest: 1.0 };
/// let mut cloth = VerletCloth::new(vec![[0.0; 3], [1.0, 0.0, 0.0]], vec![link], 0.1);
/// cloth.fixed.push(0);
/// for _ in 0..10 {
///     cloth.step(0.01, 20);
/// }
/// let [x, y, _] = cloth.positions[1];
/// assert!(y < 0.0 && (x.hypot(y) - 1.0).abs() < 1e-3);
/// ```
#[derive(Debug, Clone)]
pub struct VerletCloth {
    /// Where the particles are now.
    pub positions: Vec<[f32; 3]>,
    /// Where they were one step ago.
    pub before: Vec<[f32; 3]>,
    /// The particles that do not move.
    pub fixed: Vec<usize>,
    /// The links between them.
    pub links: Vec<Link>,
    /// Mass of one particle.
    pub mass: f32,
    /// Acceleration of all particles.
    pub gravity: [f32; 3],
    /// How much of the motion is left after a step. A little less than 1 stands for the air.
    pub keep: f32,
    /// How the links give way.
    pub softness: Softness,
    /// The pull of each link so far in this step. Only a compliance needs it.
    pulls: Vec<f32>,
}

impl VerletCloth {
    /// Particles at rest.
    #[must_use]
    pub fn new(positions: Vec<[f32; 3]>, links: Vec<Link>, mass: f32) -> Self {
        Self {
            before: positions.clone(),
            positions,
            fixed: Vec::new(),
            pulls: vec![0.0; links.len()],
            links,
            mass,
            gravity: [0.0, -9.81, 0.0],
            keep: 0.99,
            softness: Softness::Factor(1.0),
        }
    }

    /// A strip of cloth that hangs down from its first row, which is fixed. Threads run along both
    /// directions. Particle number `row * columns + column` belongs to a row along X.
    #[must_use]
    pub fn strip(columns: usize, rows: usize, spacing: f32, mass: f32) -> Self {
        let place = |i: usize| {
            let (row, column) = ((i / columns) as f32, (i % columns) as f32);
            let middle = 0.5 * (columns - 1) as f32;
            [spacing * (column - middle), -spacing * row, 0.0]
        };
        let link = |a: usize, b: usize| Link {
            ends: [a as u32, b as u32],
            rest: spacing,
        };
        let mut links = Vec::new();
        for i in 0..rows * columns {
            if i >= columns {
                links.push(link(i - columns, i));
            }
            if i % columns > 0 {
                links.push(link(i - 1, i));
            }
        }
        let positions = (0..rows * columns).map(place).collect();
        let mut strip = Self::new(positions, links, mass);
        strip.fixed.extend(0..columns);
        strip
    }

    /// Moves all particles, and then goes over all links for a number of rounds.
    ///
    /// The time step should always have the same length, because the last step is the speed.
    pub fn step(&mut self, time: f32, rounds: usize) {
        let fall = self.gravity.map(|g| g * time * time);
        for (x, before) in self.positions.iter_mut().zip(&mut self.before) {
            let now = *x;
            for k in 0..3 {
                x[k] += self.keep * (now[k] - before[k]) + fall[k];
            }
            *before = now;
        }
        self.pulls.fill(0.0);
        for _ in 0..rounds {
            self.put_back_fixed();
            for (link, pull) in self.links.iter().zip(&mut self.pulls) {
                let [a, b] = link.ends.map(|i| i as usize);
                let (from, to) = (self.positions[a], self.positions[b]);
                let d = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
                let length = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
                if length == 0.0 {
                    continue;
                }
                // How far each end moves.
                let error = length - link.rest;
                let way = match self.softness {
                    Softness::Factor(part) => 0.5 * part * error,
                    Softness::Compliance(compliance) => {
                        // The pull that is still missing: the link should be longer by the
                        // compliance times its pull, and not shorter.
                        let soft = compliance * self.mass / (time * time);
                        let missing = (error - soft * *pull) / (2.0 + soft);
                        *pull += missing;
                        missing
                    }
                };
                for k in 0..3 {
                    self.positions[a][k] += way * d[k] / length;
                    self.positions[b][k] -= way * d[k] / length;
                }
            }
        }
        self.put_back_fixed();
    }

    /// The links also move the fixed particles, so they go back to their place after each round.
    fn put_back_fixed(&mut self) {
        for &i in &self.fixed {
            self.positions[i] = self.before[i];
        }
    }

    /// Removes the links that a straight cut from `a` to `b` crosses, seen along the Z axis. Returns
    /// how many there were.
    pub fn cut(&mut self, a: [f32; 2], b: [f32; 2]) -> usize {
        // Positive if r lies to the left of the line from p to q.
        let side = |p: [f32; 2], q: [f32; 2], r: [f32; 2]| {
            (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
        };
        let count = self.links.len();
        let x = &self.positions;
        self.links.retain(|link| {
            let [c, d] = link.ends.map(|i| [x[i as usize][0], x[i as usize][1]]);
            let apart = side(a, b, c) * side(a, b, d) >= 0.0;
            apart || side(c, d, a) * side(c, d, b) >= 0.0
        });
        count - self.links.len()
    }

    /// Removes the links that are longer than `limit` times their length at rest. Returns how many
    /// there were.
    pub fn snap(&mut self, limit: f32) -> usize {
        let count = self.links.len();
        let x = &self.positions;
        self.links.retain(|link| {
            let [a, b] = link.ends.map(|i| x[i as usize]);
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= (limit * link.rest).powi(2)
        });
        count - self.links.len()
    }

    /// How much longer the links are than they should be on average, as a part of their length.
    #[must_use]
    pub fn average_stretch(&self) -> f32 {
        let longer = |link: &Link| {
            let [a, b] = link.ends.map(|i| self.positions[i as usize]);
            let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() / link.rest - 1.0
        };
        self.links.iter().map(longer).sum::<f32>() / self.links.len().max(1) as f32
    }
}
