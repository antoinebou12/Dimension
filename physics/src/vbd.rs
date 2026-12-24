//! Vertex Block Descent (Chen et al., SIGGRAPH 2024) for neo-Hookean soft bodies.
//!
//! Implicit Euler is the minimum of one energy: inertia plus elasticity. VBD lowers it one vertex
//! at a time. Each vertex solves its own 3×3 Newton system `H Δx = f` with all others fixed:
//!
//! ```text
//! f = −m/h² (x − y) − Σ V (μ F g + λ (J − a) c)
//! H =  m/h² I       + Σ V (μ |g|² I + λ c cᵀ)
//! ```
//!
//! where the sums run over the tetrahedra around the vertex, `y` is where the vertex would go
//! without elastic forces, `g = ∂F/∂x`, `J = det F`, `c = cof(F) g` and `a = 1 + μ/λ`. `J` is
//! linear in the position of a single vertex, so `H` has no other terms and is always positive definite.
//! That is why the energy can only go down, whatever the stiffness or time step.

use crate::math_util::{V3, add, cross, dot, len_sq, mul_add, scale, solve3, sub};
use crate::particle::Particle;
use crate::softbody::SoftBody;

/// One corner of a tetrahedron, as seen from its vertex.
#[derive(Clone, Copy, Debug)]
struct Corner {
    tet: usize,
    /// `∂F/∂x` for this vertex: moving it by `d` adds `d gᵀ` to `F`.
    gradient: V3,
}

/// Solver memory for one soft body: which tetrahedra touch each vertex.
#[derive(Debug, Default)]
pub(crate) struct SoftSolver {
    /// Corners of vertex `i` are `corners[starts[i]..starts[i + 1]]`.
    starts: Vec<usize>,
    corners: Vec<Corner>,
    /// Columns of the deformation gradient of each tetrahedron at the current positions.
    deformation: Vec<[V3; 3]>,
}

impl SoftSolver {
    pub fn new(body: &SoftBody) -> Self {
        let mesh = &body.mesh;
        let mut starts = vec![0; body.num_vertices + 1];
        for &v in mesh.tets.iter().flatten() {
            starts[v + 1] += 1;
        }
        for i in 0..body.num_vertices {
            starts[i + 1] += starts[i];
        }
        let empty = Corner {
            tet: 0,
            gradient: [0.0; 3],
        };
        let mut corners = vec![empty; 4 * mesh.tets.len()];
        let mut next = starts.clone();
        for (tet, (vertices, d)) in mesh.tets.iter().zip(&mesh.dm_inv).enumerate() {
            let rows = [[d[0], d[1], d[2]], [d[3], d[4], d[5]], [d[6], d[7], d[8]]];
            let first = scale(add(add(rows[0], rows[1]), rows[2]), -1.0);
            for (&v, gradient) in vertices.iter().zip([first, rows[0], rows[1], rows[2]]) {
                corners[next[v]] = Corner { tet, gradient };
                next[v] += 1;
            }
        }
        Self {
            starts,
            corners,
            deformation: Vec::with_capacity(mesh.tets.len()),
        }
    }

    /// Whether this memory still belongs to `body`.
    pub fn fits(&self, body: &SoftBody) -> bool {
        self.starts.len() == body.num_vertices + 1 && self.corners.len() == 4 * body.mesh.tets.len()
    }

    fn measure_deformation(&mut self, body: &SoftBody, x: &[V3]) {
        self.deformation.clear();
        let tets = body.mesh.tets.iter().zip(&body.mesh.dm_inv);
        self.deformation.extend(tets.map(|(t, d)| {
            let e = [1, 2, 3].map(|k| sub(x[t[k]], x[t[0]]));
            [0, 1, 2].map(|c| {
                let sum = mul_add(scale(e[0], d[c]), e[1], d[3 + c]);
                mul_add(sum, e[2], d[6 + c])
            })
        }));
    }

    /// One sweep over all vertices. The slices hold this body's vertices only.
    ///
    /// `goal` is the position each vertex would reach without elastic forces.
    pub fn sweep(
        &mut self,
        body: &SoftBody,
        particles: &[Particle],
        goal: &[V3],
        x: &mut [V3],
        h: f32,
    ) {
        self.measure_deformation(body, x);
        for v in 0..body.num_vertices {
            if particles[v].inv_mass <= 0.0 {
                continue;
            }
            let inertia = 1.0 / (particles[v].inv_mass * h * h);
            let (elastic, mut hessian) = self.elastic_forces(body, v);
            let force = mul_add(elastic, sub(goal[v], x[v]), inertia);
            for i in 0..3 {
                hessian[4 * i] += inertia;
            }
            let step = solve_spd(&hessian, force);
            x[v] = add(x[v], step);
            for corner in &self.corners[self.starts[v]..self.starts[v + 1]] {
                let f = &mut self.deformation[corner.tet];
                for (column, g) in f.iter_mut().zip(corner.gradient) {
                    *column = mul_add(*column, step, g);
                }
            }
        }
    }

    /// Elastic force on vertex `v` and its stiffness, from the current deformation gradients.
    fn elastic_forces(&self, body: &SoftBody, v: usize) -> (V3, [f32; 9]) {
        let Material { mu, lambda, rest } = Material::of(body);
        let mut force = [0.0; 3];
        let mut diagonal = 0.0;
        // Upper triangle of the sum of c cᵀ: xx, xy, xz, yy, yz, zz.
        let mut outer = [0.0_f32; 6];
        for corner in &self.corners[self.starts[v]..self.starts[v + 1]] {
            let volume = body.mesh.rest_volumes[corner.tet];
            let g = corner.gradient;
            let [f0, f1, f2] = self.deformation[corner.tet];
            let f12 = cross(f1, f2);
            let c = mul_add(
                mul_add(scale(f12, g[0]), cross(f2, f0), g[1]),
                cross(f0, f1),
                g[2],
            );
            let stretch = mul_add(mul_add(scale(f0, g[0]), f1, g[1]), f2, g[2]);
            let pressure = volume * lambda * (dot(f0, f12) - rest);
            force = mul_add(force, stretch, -volume * mu);
            force = mul_add(force, c, -pressure);
            diagonal += volume * mu * len_sq(g);
            let k = volume * lambda;
            outer[0] += k * c[0] * c[0];
            outer[1] += k * c[0] * c[1];
            outer[2] += k * c[0] * c[2];
            outer[3] += k * c[1] * c[1];
            outer[4] += k * c[1] * c[2];
            outer[5] += k * c[2] * c[2];
        }
        let [xx, xy, xz, yy, yz, zz] = outer;
        let hessian = [
            xx + diagonal,
            xy,
            xz,
            xy,
            yy + diagonal,
            yz,
            xz,
            yz,
            zz + diagonal,
        ];
        (force, hessian)
    }

    /// Gradient of the incremental potential at `x`, zero at fixed vertices.
    pub fn gradient(
        &mut self,
        body: &SoftBody,
        particles: &[Particle],
        goal: &[V3],
        x: &[V3],
        h: f32,
    ) -> Vec<V3> {
        self.measure_deformation(body, x);
        (0..body.num_vertices)
            .map(|v| {
                if particles[v].inv_mass <= 0.0 {
                    return [0.0; 3];
                }
                let inertia = 1.0 / (particles[v].inv_mass * h * h);
                let (elastic, _) = self.elastic_forces(body, v);
                scale(mul_add(elastic, sub(goal[v], x[v]), inertia), -1.0)
            })
            .collect()
    }

    /// Incremental potential at `x`, zero for an undeformed body at its goal.
    pub fn energy(
        &mut self,
        body: &SoftBody,
        particles: &[Particle],
        goal: &[V3],
        x: &[V3],
        h: f32,
    ) -> f32 {
        self.measure_deformation(body, x);
        let Material { mu, lambda, rest } = Material::of(body);
        let inertia: f32 = (0..body.num_vertices)
            .filter(|v| particles[*v].inv_mass > 0.0)
            .map(|v| 0.5 * len_sq(sub(goal[v], x[v])) / (particles[v].inv_mass * h * h))
            .sum();
        let elastic: f32 = self
            .deformation
            .iter()
            .zip(&body.mesh.rest_volumes)
            .map(|([f0, f1, f2], volume)| {
                let stretch = len_sq(*f0) + len_sq(*f1) + len_sq(*f2) - 3.0;
                let bulge = dot(*f0, cross(*f1, *f2)) - rest;
                let at_rest = 1.0 - rest;
                let bulk = bulge * bulge - at_rest * at_rest;
                0.5 * volume * (mu * stretch + lambda * bulk)
            })
            .sum();
        inertia + elastic
    }
}

/// Coefficients of the energy density `μ/2 (|F|² − 3) + λ/2 (det F − rest)²`.
struct Material {
    mu: f32,
    lambda: f32,
    rest: f32,
}

impl Material {
    fn of(body: &SoftBody) -> Self {
        // Linearized at rest, this energy has the bulk term λ' − μ, so λ' = λ + μ gives back the
        // Lamé parameters the user asked for.
        let lambda = body.lambda + body.mu;
        Self {
            mu: body.mu,
            lambda,
            rest: 1.0 + body.mu / lambda.max(f32::MIN_POSITIVE),
        }
    }
}

/// Solves `m · x = b` for a positive definite `m`, scaled so large stiffnesses do not overflow.
fn solve_spd(m: &[f32; 9], b: V3) -> V3 {
    let size = m[0] + m[4] + m[8];
    solve3(&m.map(|c| c / size), scale(b, 1.0 / size))
}
