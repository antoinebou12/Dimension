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

use crate::math_util::{V3, add, dot, len_sq, mul_add, scale, solve3, sub};
use crate::particle::Particle;
use crate::softbody::SoftBody;
use mathlib::cpu::x4::f32x4;

/// One corner of a tetrahedron, as seen from its vertex.
#[derive(Clone, Copy, Debug)]
struct Corner {
    tet: usize,
    /// `∂F/∂x` for this vertex: moving it by `d` adds `d gᵀ` to `F`.
    gradient: V3,
    /// Volume of the tetrahedron at rest.
    volume: f32,
}

/// A vector in the first three numbers.
fn wide([x, y, z]: V3) -> f32x4 {
    f32x4::new([x, y, z, 0.0])
}

fn narrow(v: f32x4) -> V3 {
    let [x, y, z, _] = v.to_array();
    [x, y, z]
}

/// Solver memory for one soft body: which tetrahedra touch each vertex.
#[derive(Debug, Default)]
pub(crate) struct SoftSolver {
    /// Corners of vertex `i` are `corners[starts[i]..starts[i + 1]]`.
    starts: Vec<usize>,
    corners: Vec<Corner>,
    /// Columns of the deformation gradient of each tetrahedron at the current positions.
    deformation: Vec<[f32x4; 3]>,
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
            volume: 0.0,
        };
        let mut corners = vec![empty; 4 * mesh.tets.len()];
        let mut next = starts.clone();
        for (tet, (vertices, d)) in mesh.tets.iter().zip(&mesh.dm_inv).enumerate() {
            let rows = [[d[0], d[1], d[2]], [d[3], d[4], d[5]], [d[6], d[7], d[8]]];
            let first = scale(add(add(rows[0], rows[1]), rows[2]), -1.0);
            for (&v, gradient) in vertices.iter().zip([first, rows[0], rows[1], rows[2]]) {
                corners[next[v]] = Corner {
                    tet,
                    gradient,
                    volume: mesh.rest_volumes[tet],
                };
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
            let [a, b, c, d3] = [wide(x[t[0]]), wide(x[t[1]]), wide(x[t[2]]), wide(x[t[3]])];
            let (e0, e1, e2) = (b - a, c - a, d3 - a);
            let four = f32x4::splat;
            let column = |c: usize| e0 * four(d[c]) + e1 * four(d[3 + c]) + e2 * four(d[6 + c]);
            [column(0), column(1), column(2)]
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
        let material = Material::of(body);
        for v in 0..body.num_vertices {
            if particles[v].inv_mass <= 0.0 {
                continue;
            }
            let inertia = 1.0 / (particles[v].inv_mass * h * h);
            let (elastic, mut hessian) = self.elastic_forces(&material, v);
            let force = mul_add(elastic, sub(goal[v], x[v]), inertia);
            for i in 0..3 {
                hessian[4 * i] += inertia;
            }
            let step = solve_spd(&hessian, force);
            x[v] = add(x[v], step);
            let step = wide(step);
            for corner in &self.corners[self.starts[v]..self.starts[v + 1]] {
                let f = &mut self.deformation[corner.tet];
                for (column, g) in f.iter_mut().zip(corner.gradient) {
                    *column = *column + step * f32x4::splat(g);
                }
            }
        }
    }

    /// Elastic force on vertex `v` and its stiffness, from the current deformation gradients.
    fn elastic_forces(&self, material: &Material, v: usize) -> (V3, [f32; 9]) {
        let Material { mu, lambda, rest } = *material;
        let four = f32x4::splat;
        let mut force = f32x4::ZERO;
        let mut diagonal = 0.0;
        // Columns of the sum of c cᵀ.
        let mut outer = [f32x4::ZERO; 3];
        for corner in &self.corners[self.starts[v]..self.starts[v + 1]] {
            let volume = corner.volume;
            let [g0, g1, g2] = corner.gradient.map(four);
            let [f0, f1, f2] = self.deformation[corner.tet];
            let f12 = f1.cross(f2);
            let c = f12 * g0 + f2.cross(f0) * g1 + f0.cross(f1) * g2;
            let stretch = f0 * g0 + f1 * g1 + f2 * g2;
            let pressure = volume * lambda * ((f0 * f12).reduce_add() - rest);
            force = force - stretch * four(volume * mu) - c * four(pressure);
            diagonal += volume * mu * len_sq(corner.gradient);
            let stiff = c * four(volume * lambda);
            for (column, part) in outer.iter_mut().zip(narrow(c)) {
                *column = *column + stiff * four(part);
            }
        }
        let [[xx, xy, xz], [_, yy, yz], [.., zz]] = outer.map(narrow);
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
        (narrow(force), hessian)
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
        let material = Material::of(body);
        (0..body.num_vertices)
            .map(|v| {
                if particles[v].inv_mass <= 0.0 {
                    return [0.0; 3];
                }
                let inertia = 1.0 / (particles[v].inv_mass * h * h);
                let (elastic, _) = self.elastic_forces(&material, v);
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
                let [f0, f12, f1, f2] = [*f0, f1.cross(*f2), *f1, *f2].map(narrow);
                let stretch = len_sq(f0) + len_sq(f1) + len_sq(f2) - 3.0;
                let bulge = dot(f0, f12) - rest;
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
