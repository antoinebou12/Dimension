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
//! That is why the energy can only go down when one vertex moves, whatever the stiffness or time step.
//!
//! In a thin sheet, a vertex and the one right behind it hold each other in place. One at a time,
//! they would need hundreds of sweeps to get anywhere, and what a few sweeps leave unsolved acts
//! like a force that adds energy. So such a pair solves one 6×6 system together:
//!
//! ```text
//! H' = Σ V (μ g·g' I + λ c c'ᵀ)
//! ```
//!
//! ties the two. `J` is not linear in both of them, so this is not the whole second derivative. It
//! keeps the system positive definite, but far from the rest shape, the step may raise the energy.
//! Then the two move one after the other, and the energy still only goes down.

use crate::math_util::{V3, add, cross, dot, len_sq, mul_add, scale, solve3, sub};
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

/// Two vertices that hold on to each other more than to all others together.
#[derive(Debug)]
struct Pair {
    vertices: [usize; 2],
    /// Each tetrahedron with both of them: the corner of the first, and `∂F/∂x` for the second.
    shared: Vec<(Corner, V3)>,
}

impl Pair {
    /// All pairs of a body. Only its thin parts have some.
    fn find(
        starts: &[usize],
        corners: &[Corner],
        tets: &[[usize; 4]],
        gradients: &[[V3; 4]],
    ) -> Vec<Self> {
        let around = |v: usize| {
            corners[starts[v]..starts[v + 1]].iter().flat_map(|a| {
                let others = tets[a.tet].into_iter().zip(gradients[a.tet]);
                others.map(move |(w, g)| (w, *a, g))
            })
        };
        let closest = |v: usize| {
            let mut pulls: Vec<(usize, f32)> = Vec::new();
            let mut whole = 0.0;
            for (w, a, g) in around(v) {
                let pull = -a.volume * dot(a.gradient, g);
                if w == v {
                    whole -= pull;
                } else if let Some(known) = pulls.iter_mut().find(|p| p.0 == w) {
                    known.1 += pull;
                } else {
                    pulls.push((w, pull));
                }
            }
            let strong = pulls.into_iter().find(|p| p.1 > 0.5 * whole);
            strong.map(|p| p.0)
        };
        let all: Vec<_> = (0..starts.len() - 1).map(closest).collect();
        let pairs = all.iter().enumerate().filter_map(|(v, w)| Some([v, (*w)?]));
        pairs
            .filter(|&[v, w]| v < w && all[w] == Some(v))
            .map(|[v, w]| Self {
                vertices: [v, w],
                shared: around(v)
                    .filter(|part| part.0 == w)
                    .map(|(_, corner, g)| (corner, g))
                    .collect(),
            })
            .collect()
    }
}

/// `m · v` for a matrix that is given by its columns.
fn mix(m: [f32x4; 3], v: V3) -> f32x4 {
    let [x, y, z] = v.map(f32x4::splat);
    m[0] * x + m[1] * y + m[2] * z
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
    pairs: Vec<Pair>,
    /// The pair that each vertex belongs to.
    pair_of: Vec<Option<usize>>,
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
        let rows = mesh.dm_inv.iter().map(|d| {
            let rows = [[d[0], d[1], d[2]], [d[3], d[4], d[5]], [d[6], d[7], d[8]]];
            let first = scale(add(add(rows[0], rows[1]), rows[2]), -1.0);
            [first, rows[0], rows[1], rows[2]]
        });
        let gradients: Vec<[V3; 4]> = rows.collect();
        for (tet, (vertices, gradients)) in mesh.tets.iter().zip(&gradients).enumerate() {
            for (&v, &gradient) in vertices.iter().zip(gradients) {
                corners[next[v]] = Corner {
                    tet,
                    gradient,
                    volume: mesh.rest_volumes[tet],
                };
                next[v] += 1;
            }
        }
        let pairs = Pair::find(&starts, &corners, &mesh.tets, &gradients);
        let mut pair_of = vec![None; body.num_vertices];
        for (k, pair) in pairs.iter().enumerate() {
            for v in pair.vertices {
                pair_of[v] = Some(k);
            }
        }
        Self {
            starts,
            corners,
            pairs,
            pair_of,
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
        let free = |v: usize| particles[v].inv_mass > 0.0;
        let way = |v: usize, x: &[V3]| {
            let inertia = 1.0 / (particles[v].inv_mass * h * h);
            (sub(goal[v], x[v]), inertia)
        };
        for v in (0..body.num_vertices).filter(|v| free(*v)) {
            let k = self.pair_of[v].filter(|k| self.pairs[*k].vertices.iter().all(|v| free(*v)));
            let Some(k) = k else {
                let (force, hessian) = self.system(&material, v, way(v, x));
                self.displace(x, v, solve_spd(&hessian, force));
                continue;
            };
            let both = self.pairs[k].vertices;
            if v == both[1] {
                continue;
            }
            let systems = both.map(|v| self.system(&material, v, way(v, x)));
            if let Some(steps) = self.steps_together(&material, k, systems) {
                self.displace(x, both[0], steps[0]);
                self.displace(x, both[1], steps[1]);
            } else {
                for v in both {
                    let (force, hessian) = self.system(&material, v, way(v, x));
                    self.displace(x, v, solve_spd(&hessian, force));
                }
            }
        }
    }

    /// Force on a vertex and its stiffness. `way` leads to where it wants to be without elastic
    /// forces, and `inertia` pulls it there.
    fn system(&self, material: &Material, v: usize, (way, inertia): (V3, f32)) -> (V3, [f32; 9]) {
        let (elastic, mut hessian) = self.elastic_forces(material, v);
        for i in 0..3 {
            hessian[4 * i] += inertia;
        }
        (mul_add(elastic, way, inertia), hessian)
    }

    /// The steps of a pair, or none if they would raise the energy.
    ///
    /// For steps `p` and `q`, `J` has one more term than the system knows, `(p × q)·F(g × g')`.
    /// With it, the change of the energy is exact.
    fn steps_together(
        &self,
        material: &Material,
        pair: usize,
        [a, b]: [(V3, [f32; 9]); 2],
    ) -> Option<[V3; 2]> {
        let shared = &self.pairs[pair].shared;
        // Volume of a tetrahedron and its slopes for both vertices, as a share of the volume at rest.
        let bulge = |corner: &Corner, other: V3| {
            let [f0, f1, f2] = self.deformation[corner.tet];
            let sides = [f1.cross(f2), f2.cross(f0), f0.cross(f1)];
            let slopes = [corner.gradient, other].map(|g| narrow(mix(sides, g)));
            ((f0 * sides[0]).reduce_add(), slopes)
        };
        let mut tie = [0.0; 9];
        for (corner, other) in shared {
            let (_, [ca, cb]) = bulge(corner, *other);
            let shear = corner.volume * material.mu * dot(corner.gradient, *other);
            for i in 0..3 {
                tie[4 * i] += shear;
                for j in 0..3 {
                    tie[3 * i + j] += corner.volume * material.lambda * ca[i] * cb[j];
                }
            }
        }
        let (force_a, force_b) = (a.0, b.0);
        let [p, q] = solve_pair(a, b, &tie);
        let turn = cross(p, q);
        let mut change = -0.5 * (dot(force_a, p) + dot(force_b, q));
        for (corner, other) in shared {
            let across = mix(self.deformation[corner.tet], cross(corner.gradient, *other));
            let extra = dot(narrow(across), turn);
            let (volume, [ca, cb]) = bulge(corner, *other);
            let known = volume - material.rest + dot(ca, p) + dot(cb, q);
            change += corner.volume * material.lambda * extra * (known + 0.5 * extra);
        }
        (change <= 0.0).then_some([p, q])
    }

    fn displace(&mut self, x: &mut [V3], v: usize, step: V3) {
        x[v] = add(x[v], step);
        let step = wide(step);
        for corner in &self.corners[self.starts[v]..self.starts[v + 1]] {
            let f = &mut self.deformation[corner.tet];
            for (column, g) in f.iter_mut().zip(corner.gradient) {
                *column = *column + step * f32x4::splat(g);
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

/// Solves for two vertices together, each with its force and its own stiffness. The first one is
/// expressed by the second one, which leaves 3 numbers to solve for.
fn solve_pair(
    (force_a, a): (V3, [f32; 9]),
    (force_b, b): (V3, [f32; 9]),
    tie: &[f32; 9],
) -> [V3; 2] {
    let column = |k: usize| [tie[k], tie[3 + k], tie[6 + k]];
    let alone = solve_spd(&a, force_a);
    let along = [0, 1, 2].map(|k| solve_spd(&a, column(k)));
    let rest = std::array::from_fn(|k| b[k] - dot(column(k / 3), along[k % 3]));
    let force = [0, 1, 2].map(|k| force_b[k] - dot(column(k), alone));
    let second = solve_spd(&rest, force);
    let first = (0..3).fold(alone, |x, k| mul_add(x, along[k], -second[k]));
    [first, second]
}

/// Solves `m · x = b` for a positive definite `m`, scaled so large stiffnesses do not overflow.
fn solve_spd(m: &[f32; 9], b: V3) -> V3 {
    let size = m[0] + m[4] + m[8];
    solve3(&m.map(|c| c / size), scale(b, 1.0 / size))
}
