//! Rules for the triangles, repaired one after the other.
//!
//! First every point flies on as if it was alone. Then each triangle looks how far it is from its
//! shape and from its area, and moves its three corners back at once. The next triangle already sees
//! the new places. How soft a rule is decides how much of the mistake it repairs, so the material is
//! the same as for the energy. Nothing can explode, and no equations are solved. But one visit does
//! not repair everything, so with few small steps the material looks too soft.
//!
//! A step takes a time that grows with the number of triangles.
//!
//! Macklin, Müller, Chentanez, *XPBD*, 2016. Macklin, Storey, Lu, Terdiman, Chentanez, Jeschke,
//! Müller, *Small Steps in Physics Simulation*, 2019.

use super::{Material, Matrix, Method, Scene, Triangle, area_of, growth, times, turn_in};

/// A soft body out of triangles with two rules each.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::methods::{Material, Method, Scene, constraints::Constraints};
///
/// let jelly = Material { young: 2e6, poisson: 0.3, density: 1000.0 };
/// let mut beam = Constraints::new(&Scene::beam([1.0, 0.2], 6, jelly));
/// let tip = beam.points().len() - 1;
/// let before = beam.points()[tip][1];
/// for _ in 0..100 {
///     beam.step(1e-3);
/// }
/// assert!(beam.points()[tip][1] < before);
/// ```
#[derive(Debug, Clone)]
pub struct Constraints {
    points: Vec<[f64; 2]>,
    velocities: Vec<[f64; 2]>,
    triangles: Vec<Triangle>,
    /// How easily each point moves: one over its mass, and 0 if it is held.
    ease: Vec<f64>,
    material: Material,
    gravity: f64,
    drag: f64,
}

impl Constraints {
    /// Prepares the triangles of a scene.
    #[must_use]
    pub fn new(scene: &Scene) -> Self {
        let each = scene.masses().into_iter().zip(scene.held());
        let ease = each.map(|(mass, held)| if held { 0.0 } else { 1.0 / mass });
        Self {
            points: scene.points.clone(),
            velocities: scene.velocities.clone(),
            triangles: Triangle::all(scene),
            ease: ease.collect(),
            material: scene.material,
            gravity: scene.gravity,
            drag: scene.drag,
        }
    }

    /// Moves three corners so that a rule is met: `wrong` tells how far it is from that, `way` how
    /// this changes with the deformation, and `softness` how much may stay wrong.
    fn repair(&mut self, triangle: Triangle, wrong: f64, way: Matrix, softness: f64) {
        let ways = triangle.ways.map(|corner| times(way, corner));
        let mut give = softness;
        for (i, way) in triangle.corners.into_iter().zip(ways) {
            give += self.ease[i] * (way[0] * way[0] + way[1] * way[1]);
        }
        for (i, way) in triangle.corners.into_iter().zip(ways) {
            for r in 0..2 {
                self.points[i][r] -= self.ease[i] * way[r] * wrong / give;
            }
        }
    }
}

impl Method for Constraints {
    fn step(&mut self, time: f64) {
        let keep = (-self.drag * time).exp();
        let before = self.points.clone();
        for i in (0..self.points.len()).filter(|i| self.ease[*i] > 0.0) {
            self.velocities[i][1] -= time * self.gravity;
            for r in 0..2 {
                self.points[i][r] += time * self.velocities[i][r];
            }
        }
        let [shape, area] = self.material.parts();
        for t in 0..self.triangles.len() {
            let triangle = self.triangles[t];
            let whole = triangle.area * time * time;
            // The first rule: be a turned copy of the shape at rest.
            let f = triangle.deformation(&self.points);
            let turn = turn_in(f);
            let away = [0, 1].map(|r| [0, 1].map(|c| f[r][c] - turn[r][c]));
            let wrong = away.iter().flatten().map(|x| x * x).sum::<f64>().sqrt();
            if wrong > 1e-12 {
                let way = away.map(|row| row.map(|x| x / wrong));
                self.repair(triangle, wrong, way, 1.0 / (2.0 * shape * whole));
            }
            // The second rule: keep the area.
            let f = triangle.deformation(&self.points);
            self.repair(triangle, area_of(f) - 1.0, growth(f), 1.0 / (area * whole));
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
