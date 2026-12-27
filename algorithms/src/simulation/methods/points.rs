//! Points that only know their neighbors.
//!
//! Each point looks at the points around it, and asks which stretch and which shear explain best how
//! they moved. From this it knows its stress, and pushes and pulls on them. Nobody has to make a net
//! first, and who is a neighbor can change at any time. Particle water works in the same way, but
//! looks for new neighbors in each step. Here they stay the same, because jelly remembers its shape.
//!
//! The answer that fits best can hide a movement: points can go back and forth like a zigzag, and the
//! mean of them does not change. So what the best answer does not explain is pulled back too.
//!
//! A step takes a time that grows with the number of points and of their neighbors.
//!
//! Müller, Keiser, Nealen, Pauly, Gross, Alexa, *Point Based Animation of Elastic, Plastic and Melting
//! Objects*, 2004. Ganzenmüller, *An hourglass control algorithm for Lagrangian Smooth Particle
//! Hydrodynamics*, 2015, for the zigzag.

use super::{Material, Matrix, Method, Scene, inverse, times};

#[derive(Debug, Clone, Copy)]
struct Neighbor {
    point: usize,
    /// Where it was at rest, as seen from the point.
    way: [f64; 2],
    /// Near neighbors count more.
    weight: f64,
}

/// A soft body out of points without a net.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::methods::{Material, Method, Scene, points::Points};
///
/// let jelly = Material { young: 2e6, poisson: 0.3, density: 1000.0 };
/// let mut beam = Points::new(&Scene::beam([1.0, 0.2], 6, jelly));
/// let tip = beam.points().len() - 1;
/// let before = beam.points()[tip][1];
/// for _ in 0..200 {
///     beam.step(2e-4);
/// }
/// assert!(beam.points()[tip][1] < before);
/// ```
#[derive(Debug, Clone)]
pub struct Points {
    points: Vec<[f64; 2]>,
    velocities: Vec<[f64; 2]>,
    neighbors: Vec<Vec<Neighbor>>,
    /// How far the neighbors are spread in each direction, turned around.
    spreads: Vec<Matrix>,
    areas: Vec<f64>,
    masses: Vec<f64>,
    held: Vec<bool>,
    material: Material,
    spacing: f64,
    gravity: f64,
    drag: f64,
}

impl Points {
    /// Finds the neighbors of each point.
    #[must_use]
    pub fn new(scene: &Scene) -> Self {
        let reach = 2.2 * scene.spacing;
        let mut neighbors = Vec::new();
        let mut spreads = Vec::new();
        for (i, p) in scene.points.iter().enumerate() {
            let mut near = Vec::new();
            let mut spread = [[0.0; 2]; 2];
            for (point, q) in scene.points.iter().enumerate() {
                let way = [q[0] - p[0], q[1] - p[1]];
                let part = way[0].hypot(way[1]) / reach;
                if point == i || part >= 1.0 {
                    continue;
                }
                let weight = scene.areas[point] * (1.0 - part * part).powi(2);
                for r in 0..2 {
                    for c in 0..2 {
                        spread[r][c] += weight * way[r] * way[c];
                    }
                }
                near.push(Neighbor { point, way, weight });
            }
            neighbors.push(near);
            spreads.push(inverse(spread));
        }
        Self {
            points: scene.points.clone(),
            velocities: scene.velocities.clone(),
            neighbors,
            spreads,
            areas: scene.areas.clone(),
            masses: scene.masses(),
            held: scene.held(),
            material: scene.material,
            spacing: scene.spacing,
            gravity: scene.gravity,
            drag: scene.drag,
        }
    }

    /// The deformation that explains best how the neighbors of a point moved.
    #[must_use]
    pub fn deformation(&self, i: usize) -> [[f64; 2]; 2] {
        let mut moved = [[0.0; 2]; 2];
        for near in &self.neighbors[i] {
            for r in 0..2 {
                let now = self.points[near.point][r] - self.points[i][r];
                for c in 0..2 {
                    moved[r][c] += near.weight * now * near.way[c];
                }
            }
        }
        let [a, b] = self.spreads[i];
        moved.map(|row| [0, 1].map(|c| row[0] * a[c] + row[1] * b[c]))
    }

    /// The numbers of the neighbors of a point.
    #[must_use]
    pub fn neighbors(&self, i: usize) -> Vec<usize> {
        self.neighbors[i].iter().map(|near| near.point).collect()
    }

    fn forces(&self) -> Vec<[f64; 2]> {
        let mut forces = vec![[0.0; 2]; self.points.len()];
        let [shape, _] = self.material.parts();
        for i in 0..self.points.len() {
            let f = self.deformation(i);
            let stress = self.material.stress(f);
            let spread = self.spreads[i];
            for near in &self.neighbors[i] {
                let j = near.point;
                let expected = times(f, near.way);
                let push = times(stress, times(spread, near.way));
                // What the deformation does not explain.
                let extra = 0.5 * shape * (spread[0][0] + spread[1][1]);
                for r in 0..2 {
                    let missed = self.points[j][r] - self.points[i][r] - expected[r];
                    let force = self.areas[i] * near.weight * (push[r] + extra * missed);
                    forces[i][r] += force;
                    forces[j][r] -= force;
                }
            }
        }
        forces
    }
}

impl Method for Points {
    fn step(&mut self, time: f64) {
        let forces = self.forces();
        let keep = (-self.drag * time).exp();
        for (i, force) in forces.into_iter().enumerate() {
            if self.held[i] {
                continue;
            }
            for r in 0..2 {
                let down = if r == 1 { self.gravity } else { 0.0 };
                let faster = force[r] / self.masses[i] - down;
                self.velocities[i][r] = keep * (self.velocities[i][r] + time * faster);
                self.points[i][r] += time * self.velocities[i][r];
            }
        }
    }

    fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    fn velocities(&self) -> &[[f64; 2]] {
        &self.velocities
    }

    fn longest_step(&self) -> Option<f64> {
        Some(0.4 * self.spacing / self.material.sound())
    }
}
