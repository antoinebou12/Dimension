//! The next moment is the lowest point of an energy.
//!
//! Two things pull on each point. Its own motion wants it to go straight on, and the material wants
//! its shape back. Both cost energy, and the place where the sum is lowest is the next step of
//! implicit Euler. So a step of time becomes a question that has an answer for each length of the
//! step: it can not explode. The price is a large system of equations, and long steps also calm the
//! motion down.
//!
//! Newton's method finds the lowest point: it fits a bowl to the energy, jumps to its bottom, and
//! goes only a part of the way if that is not lower. With `n` points in rows of `r`, the equations
//! take a time that grows with `n r²`.
//!
//! Martin, Thomaszewski, Grinspun, Gross, *Example-Based Elastic Materials*, 2011, for the energy of
//! a step. Gast, Schroeder, Stomakhin, Jiang, Teran, *Optimization Integrator for Large Time Steps*,
//! 2015.

use super::{Material, Method, Scene, Triangle, growth, times, turn_in};

/// A soft body out of triangles that looks for the lowest energy.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::methods::{Material, Method, Scene, energy::Energy};
///
/// // Steps of a tenth of a second, in which sound crosses the beam many times.
/// let jelly = Material { young: 2e6, poisson: 0.3, density: 1000.0 };
/// let mut beam = Energy::new(&Scene::beam([1.0, 0.2], 6, jelly));
/// for _ in 0..50 {
///     beam.step(0.1);
/// }
/// // It hangs still.
/// assert!(beam.velocities().iter().flatten().all(|v| v.abs() < 1e-3));
/// ```
#[derive(Debug, Clone)]
pub struct Energy {
    points: Vec<[f64; 2]>,
    velocities: Vec<[f64; 2]>,
    triangles: Vec<Triangle>,
    masses: Vec<f64>,
    held: Vec<bool>,
    material: Material,
    gravity: f64,
    drag: f64,
    /// How far from the diagonal the equations have numbers.
    band: usize,
    /// How many bowls the last step needed.
    pub rounds: usize,
}

impl Energy {
    /// Prepares the triangles of a scene.
    #[must_use]
    pub fn new(scene: &Scene) -> Self {
        let far = |[a, b, c]: &[usize; 3]| a.max(b).max(c) - a.min(b).min(c);
        let widest = scene.triangles.iter().map(far).max().unwrap_or(0);
        Self {
            points: scene.points.clone(),
            velocities: scene.velocities.clone(),
            triangles: Triangle::all(scene),
            masses: scene.masses(),
            held: scene.held(),
            material: scene.material,
            gravity: scene.gravity,
            drag: scene.drag,
            band: 2 * widest + 2,
            rounds: 0,
        }
    }

    /// The energy of a step to these points, where `ahead` is where all of them would fly without the
    /// material.
    fn cost(&self, points: &[[f64; 2]], ahead: &[[f64; 2]], time: f64) -> f64 {
        let mut whole = 0.0;
        for i in 0..points.len() {
            let away = [0, 1].map(|r| points[i][r] - ahead[i][r]);
            let square = away[0] * away[0] + away[1] * away[1];
            whole += 0.5 * self.masses[i] * square / (time * time);
        }
        for triangle in &self.triangles {
            whole += triangle.area * self.material.energy(triangle.deformation(points));
        }
        whole
    }

    /// The way to the bottom of the bowl that fits the energy here.
    fn way_down(&self, ahead: &[[f64; 2]], time: f64) -> Vec<f64> {
        let mut bowl = Band::new(2 * self.points.len(), self.band);
        let mut slope = vec![0.0; 2 * self.points.len()];
        for i in 0..self.points.len() {
            let mass = self.masses[i] / (time * time);
            for r in 0..2 {
                *bowl.at(2 * i + r, 2 * i + r) += mass;
                slope[2 * i + r] += mass * (ahead[i][r] - self.points[i][r]);
            }
        }
        let [shape, area] = self.material.parts();
        for triangle in &self.triangles {
            let f = triangle.deformation(&self.points);
            let stress = self.material.stress(f);
            let (turn, grow) = (turn_in(f), growth(f));
            // How the nearest turn follows. Where this would bend the bowl down, it stays flat.
            let follow = (2.0 / (f[0][0] + f[1][1]).hypot(f[1][0] - f[0][1])).min(1.0);
            let side = turn.map(|[x, y]| [y, -x]);
            for (a, way) in triangle.corners.into_iter().zip(triangle.ways) {
                let force = times(stress, way);
                let (side_a, grow_a) = (times(side, way), times(grow, way));
                for r in 0..2 {
                    slope[2 * a + r] -= triangle.area * force[r];
                }
                for (b, other) in triangle.corners.into_iter().zip(triangle.ways) {
                    let (side_b, grow_b) = (times(side, other), times(grow, other));
                    let same = 2.0 * shape * (way[0] * other[0] + way[1] * other[1]);
                    for r in 0..2 {
                        for c in 0..2 {
                            if 2 * a + r < 2 * b + c {
                                continue; // both halves are the same
                            }
                            let mut part = area * grow_a[r] * grow_b[c];
                            part -= shape * follow * side_a[r] * side_b[c];
                            if r == c {
                                part += same;
                            }
                            *bowl.at(2 * a + r, 2 * b + c) += triangle.area * part;
                        }
                    }
                }
            }
        }
        for i in (0..self.points.len()).filter(|i| self.held[*i]) {
            for r in 0..2 {
                bowl.hold(2 * i + r);
                slope[2 * i + r] = 0.0;
            }
        }
        bowl.solve(slope)
    }
}

impl Method for Energy {
    fn step(&mut self, time: f64) {
        let keep = (-self.drag * time).exp();
        let before = self.points.clone();
        let mut ahead = before.clone();
        for i in (0..ahead.len()).filter(|i| !self.held[*i]) {
            ahead[i][0] += time * self.velocities[i][0];
            ahead[i][1] += time * (self.velocities[i][1] - time * self.gravity);
        }
        let mut cost = self.cost(&self.points, &ahead, time);
        self.rounds = 0;
        while self.rounds < 30 {
            self.rounds += 1;
            let way = self.way_down(&ahead, time);
            let farthest = way.iter().fold(0.0f64, |most, x| most.max(x.abs()));
            // Go a part of the way, until it is lower there.
            let mut part = 1.0;
            while part > 1e-6 {
                let there: Vec<_> = (0..self.points.len())
                    .map(|i| [0, 1].map(|r| self.points[i][r] + part * way[2 * i + r]))
                    .collect();
                let new = self.cost(&there, &ahead, time);
                if new <= cost {
                    (self.points, cost) = (there, new);
                    break;
                }
                part *= 0.5;
            }
            if farthest * part < 1e-8 {
                break;
            }
        }
        for i in 0..self.points.len() {
            let moved = [0, 1].map(|r| self.points[i][r] - before[i][r]);
            self.velocities[i] = moved.map(|x| keep * x / time);
        }
    }

    fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    fn velocities(&self) -> &[[f64; 2]] {
        &self.velocities
    }

    fn longest_step(&self) -> Option<f64> {
        None
    }
}

/// A symmetric matrix with numbers only near its diagonal. It stores the lower half.
#[derive(Debug, Clone)]
struct Band {
    width: usize,
    /// Row `i` has the columns from `i + 1 - width` to `i`.
    rows: Vec<f64>,
}

impl Band {
    fn new(size: usize, width: usize) -> Self {
        Self {
            width,
            rows: vec![0.0; size * width],
        }
    }

    fn at(&mut self, row: usize, column: usize) -> &mut f64 {
        &mut self.rows[(row + 1) * self.width - 1 - (row - column)]
    }

    /// Takes an unknown out of the equations. Its answer is then 0.
    fn hold(&mut self, k: usize) {
        let size = self.rows.len() / self.width;
        for other in (k + 1).saturating_sub(self.width)..(k + self.width).min(size) {
            *self.at(k.max(other), k.min(other)) = if other == k { 1.0 } else { 0.0 };
        }
    }

    /// Solves the equations with the method of Cholesky.
    fn solve(mut self, mut right: Vec<f64>) -> Vec<f64> {
        let (size, width) = (right.len(), self.width);
        let first = |i: usize| (i + 1).saturating_sub(width);
        for i in 0..size {
            for j in first(i)..=i {
                let mut sum = *self.at(i, j);
                for k in first(i)..j {
                    sum -= *self.at(i, k) * *self.at(j, k);
                }
                *self.at(i, j) = if i == j {
                    sum.max(1e-300).sqrt()
                } else {
                    sum / *self.at(j, j)
                };
            }
            for k in first(i)..i {
                right[i] -= *self.at(i, k) * right[k];
            }
            right[i] /= *self.at(i, i);
        }
        for i in (0..size).rev() {
            right[i] /= *self.at(i, i);
            for k in first(i)..i {
                right[k] -= *self.at(i, k) * right[i];
            }
        }
        right
    }
}

/// A ball on a spring. It has a single unknown instead of thousands, so its energy can be drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ball {
    /// Height above the place where the spring is at rest.
    pub height: f64,
    /// Upward.
    pub velocity: f64,
    /// In kilograms.
    pub mass: f64,
    /// Force of the spring for each meter.
    pub stiffness: f64,
}

impl Ball {
    /// What it costs to be at another height after a step: for the motion, and for the spring.
    #[must_use]
    pub fn cost(&self, height: f64, time: f64) -> [f64; 2] {
        let away = height - self.height - time * self.velocity;
        [
            0.5 * self.mass * away * away / (time * time),
            0.5 * self.stiffness * height * height,
        ]
    }

    /// Goes to the height with the lowest cost.
    pub fn step(&mut self, time: f64) {
        let pull = self.mass / (time * time);
        let ahead = self.height + time * self.velocity;
        let next = pull * ahead / (pull + self.stiffness);
        self.velocity = (next - self.height) / time;
        self.height = next;
    }
}
