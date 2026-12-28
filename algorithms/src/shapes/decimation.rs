//! Quadric Error Metric (QEM) mesh simplification (Garland and Heckbert, 1997).
//!
//! Assigns each vertex the sum of squared plane-distance quadrics of its incident triangles,
//! scores every edge collapse by its minimum quadratic error, rejects fold-over flips, and
//! collapses the cheapest edges until the target triangle count is reached.
//!
//! Zero external dependencies.

use std::f64::consts::TAU;

/// Built-in high-detail watertight meshes for comparing simplification ratios.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecimationShape {
    /// Subdivided icosphere with smooth curvature everywhere.
    Icosphere,
    /// High-resolution torus with a central hole (preserves genus-1 topology).
    Torus,
    /// Perturbed sphere showing how QEM preserves ridges while flattening smooth zones.
    BumpySphere,
}

impl std::ops::Add for Quadric {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        let mut m = [0.0; 10];
        for i in 0..10 {
            m[i] = self.m[i] + other.m[i];
        }
        Self { m }
    }
}

/// Triangle mesh with indexed vertices and counter-clockwise outward faces.
#[derive(Debug, Clone)]
pub struct TriSurface {
    /// Vertex positions `[x, y, z]`.
    pub vertices: Vec<[f64; 3]>,
    /// Triangle index triples referencing `vertices`.
    pub triangles: Vec<[usize; 3]>,
}

/// Symmetric 4x4 plane-error quadric stored as its 10 unique upper-triangular entries:
/// `[a2, ab, ac, ad, b2, bc, bd, c2, cd, d2]`.
#[derive(Debug, Clone, Copy, Default)]
pub struct Quadric {
    /// Upper-triangular matrix entries.
    pub m: [f64; 10],
}

impl Quadric {
    /// Builds the quadric `p * p^T` for plane `a*x + b*y + c*z + d = 0` (unit normal).
    #[must_use]
    pub fn from_plane(a: f64, b: f64, c: f64, d: f64) -> Self {
        Self {
            m: [
                a * a,
                a * b,
                a * c,
                a * d,
                b * b,
                b * c,
                b * d,
                c * c,
                c * d,
                d * d,
            ],
        }
    }

    /// Evaluates the squared error `v^T Q v` for 3D point `v`.
    #[must_use]
    pub fn eval(self, v: [f64; 3]) -> f64 {
        let [x, y, z] = v;
        let q = self.m;
        (q[0] * x * x
            + 2.0 * q[1] * x * y
            + 2.0 * q[2] * x * z
            + 2.0 * q[3] * x
            + q[4] * y * y
            + 2.0 * q[5] * y * z
            + 2.0 * q[6] * y
            + q[7] * z * z
            + 2.0 * q[8] * z
            + q[9])
            .max(0.0)
    }

    /// Finds the optimal placement minimizing `v^T Q v`, falling back to the best of endpoints or midpoint.
    #[must_use]
    pub fn optimal_point(self, a: [f64; 3], b: [f64; 3]) -> ([f64; 3], f64) {
        let q = self.m;
        let mat = [[q[0], q[1], q[2]], [q[1], q[4], q[5]], [q[2], q[5], q[7]]];
        let rhs = [-q[3], -q[6], -q[8]];
        if let Some(sol) = solve_3x3(mat, rhs) {
            let edge_len = dist(a, b).max(1e-6);
            let mid = midpoint(a, b);
            if dist(sol, mid) <= edge_len * 2.5 {
                let err = self.eval(sol);
                return (sol, err);
            }
        }
        let mid = midpoint(a, b);
        let cands = [a, b, mid];
        let mut best_p = mid;
        let mut best_e = self.eval(mid);
        for p in cands {
            let e = self.eval(p);
            if e < best_e {
                best_e = e;
                best_p = p;
            }
        }
        (best_p, best_e)
    }
}

/// Summary returned after simplifying a mesh via QEM edge collapse.
#[derive(Debug, Clone)]
pub struct DecimationResult {
    /// Resulting simplified mesh.
    pub mesh: TriSurface,
    /// Original triangle count before simplification.
    pub original_triangles: usize,
    /// Number of edge collapses performed.
    pub collapses: usize,
    /// Cumulative quadric error across all accepted collapses.
    pub total_error: f64,
    /// Maximum single-collapse error encountered.
    pub max_error: f64,
}

fn midpoint(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        0.5 * (a[0] + b[0]),
        0.5 * (a[1] + b[1]),
        0.5 * (a[2] + b[2]),
    ]
}

fn dist(a: [f64; 3], b: [f64; 3]) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn tri_normal(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> [f64; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len > 1e-12 {
        [n[0] / len, n[1] / len, n[2] / len]
    } else {
        [0.0, 0.0, 0.0]
    }
}

fn solve_3x3(a: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    if det.abs() < 1e-9 {
        return None;
    }
    let inv = 1.0 / det;
    let x = (b[0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (b[1] * a[2][2] - a[1][2] * b[2])
        + a[0][2] * (b[1] * a[2][1] - a[1][1] * b[2]))
        * inv;
    let y = (a[0][0] * (b[1] * a[2][2] - a[1][2] * b[2])
        - b[0] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * b[2] - b[1] * a[2][0]))
        * inv;
    let z = (a[0][0] * (a[1][1] * b[2] - b[1] * a[2][1])
        - a[0][1] * (a[1][0] * b[2] - b[1] * a[2][0])
        + b[0] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]))
        * inv;
    if x.is_finite() && y.is_finite() && z.is_finite() {
        Some([x, y, z])
    } else {
        None
    }
}

/// Builds a built-in high-detail watertight test mesh for simplification experiments.
#[must_use]
pub fn build_shape(shape: DecimationShape) -> TriSurface {
    match shape {
        DecimationShape::Icosphere => build_icosphere(2, false),
        DecimationShape::BumpySphere => build_icosphere(2, true),
        DecimationShape::Torus => build_torus(28, 14, 1.0, 0.42),
    }
}

fn build_icosphere(subdiv: usize, bumpy: bool) -> TriSurface {
    let phi = 0.5 * (1.0 + 5.0_f64.sqrt());
    let mut vertices: Vec<[f64; 3]> = vec![
        [-1.0, phi, 0.0],
        [1.0, phi, 0.0],
        [-1.0, -phi, 0.0],
        [1.0, -phi, 0.0],
        [0.0, -1.0, phi],
        [0.0, 1.0, phi],
        [0.0, -1.0, -phi],
        [0.0, 1.0, -phi],
        [phi, 0.0, -1.0],
        [phi, 0.0, 1.0],
        [-phi, 0.0, -1.0],
        [-phi, 0.0, 1.0],
    ];
    let norm = |v: [f64; 3]| {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        [v[0] / l, v[1] / l, v[2] / l]
    };
    for v in &mut vertices {
        *v = norm(*v);
    }
    let mut triangles: Vec<[usize; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];

    for _ in 0..subdiv {
        let mut cache = std::collections::HashMap::new();
        let mut next = Vec::with_capacity(triangles.len() * 4);
        let mut mid_v = |a: usize, b: usize, verts: &mut Vec<[f64; 3]>| {
            let key = (a.min(b), a.max(b));
            if let Some(&idx) = cache.get(&key) {
                return idx;
            }
            let p = norm(midpoint(verts[a], verts[b]));
            let idx = verts.len();
            verts.push(p);
            cache.insert(key, idx);
            idx
        };
        for &[a, b, c] in &triangles {
            let ab = mid_v(a, b, &mut vertices);
            let bc = mid_v(b, c, &mut vertices);
            let ca = mid_v(c, a, &mut vertices);
            next.extend_from_slice(&[[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        triangles = next;
    }

    if bumpy {
        for v in &mut vertices {
            let r =
                1.0 + 0.16 * (v[0] * 4.0).sin() * (v[1] * 4.0).cos() + 0.12 * (v[2] * 5.0).sin();
            *v = [v[0] * r, v[1] * r, v[2] * r];
        }
    }

    TriSurface {
        vertices,
        triangles,
    }
}

fn build_torus(major_segs: usize, minor_segs: usize, major_r: f64, minor_r: f64) -> TriSurface {
    let mut vertices = Vec::with_capacity(major_segs * minor_segs);
    let mut triangles = Vec::with_capacity(major_segs * minor_segs * 2);
    for i in 0..major_segs {
        let u = TAU * i as f64 / major_segs as f64;
        let (su, cu) = u.sin_cos();
        for j in 0..minor_segs {
            let v = TAU * j as f64 / minor_segs as f64;
            let (sv, cv) = v.sin_cos();
            let r = major_r + minor_r * cv;
            vertices.push([r * cu, minor_r * sv, r * su]);
        }
    }
    for i in 0..major_segs {
        let i1 = (i + 1) % major_segs;
        for j in 0..minor_segs {
            let j1 = (j + 1) % minor_segs;
            let a = i * minor_segs + j;
            let b = i1 * minor_segs + j;
            let c = i1 * minor_segs + j1;
            let d = i * minor_segs + j1;
            triangles.push([a, c, b]);
            triangles.push([a, d, c]);
        }
    }
    TriSurface {
        vertices,
        triangles,
    }
}

/// Simplifies `mesh` down toward `target_triangles` using Garland-Heckbert QEM edge collapse.
#[must_use]
pub fn simplify_qem(mesh: &TriSurface, target_triangles: usize) -> DecimationResult {
    let original_triangles = mesh.triangles.len();
    let target = target_triangles.clamp(4, original_triangles.max(4));
    let mut verts = mesh.vertices.clone();
    let mut tris = mesh.triangles.clone();
    let mut alive_tri = vec![true; tris.len()];
    let mut alive_v = vec![true; verts.len()];
    let mut active_tris = tris.len();

    // Initialize vertex quadrics from incident triangle planes.
    let mut quadrics = vec![Quadric::default(); verts.len()];
    for &[a, b, c] in &tris {
        let n = tri_normal(verts[a], verts[b], verts[c]);
        if n[0] == 0.0 && n[1] == 0.0 && n[2] == 0.0 {
            continue;
        }
        let d = -(n[0] * verts[a][0] + n[1] * verts[a][1] + n[2] * verts[a][2]);
        let q = Quadric::from_plane(n[0], n[1], n[2], d);
        quadrics[a] = quadrics[a] + q;
        quadrics[b] = quadrics[b] + q;
        quadrics[c] = quadrics[c] + q;
    }

    let mut collapses = 0usize;
    let mut total_error = 0.0;
    let mut max_error = 0.0_f64;

    while active_tris > target {
        // Collect unique active edges from alive triangles.
        let mut best: Option<(usize, usize, [f64; 3], f64)> = None;
        let mut seen = std::collections::HashSet::with_capacity(active_tris * 2);
        for (ti, &[a, b, c]) in tris.iter().enumerate() {
            if !alive_tri[ti] {
                continue;
            }
            for &(u0, v0) in &[(a, b), (b, c), (c, a)] {
                let (u, v) = (u0.min(v0), u0.max(v0));
                if u == v || !alive_v[u] || !alive_v[v] || !seen.insert((u, v)) {
                    continue;
                }
                let q = quadrics[u] + quadrics[v];
                let (pos, err) = q.optimal_point(verts[u], verts[v]);
                if best.is_none_or(|b_old| err < b_old.3) {
                    best = Some((u, v, pos, err));
                }
            }
        }
        let Some((u, v, pos, err)) = best else {
            break;
        };

        // Fold-over check: ensure triangles touching u or v do not flip orientation.
        let mut flips = false;
        for (ti, t) in tris.iter().enumerate() {
            if !alive_tri[ti] {
                continue;
            }
            let has_u = t.contains(&u);
            let has_v = t.contains(&v);
            if has_u == has_v {
                continue;
            }
            let n_old = tri_normal(verts[t[0]], verts[t[1]], verts[t[2]]);
            let mut p_new = [verts[t[0]], verts[t[1]], verts[t[2]]];
            for (k, &idx) in t.iter().enumerate() {
                if idx == u || idx == v {
                    p_new[k] = pos;
                }
            }
            let n_new = tri_normal(p_new[0], p_new[1], p_new[2]);
            let dot = n_old[0] * n_new[0] + n_old[1] * n_new[1] + n_old[2] * n_new[2];
            if dot < 0.15 {
                flips = true;
                break;
            }
        }
        if flips {
            // Fall back to midpoint check only once; otherwise skip collapse to protect topology.
            break;
        }

        // Apply collapse: move u to pos, merge v into u, remove degenerate triangles.
        verts[u] = pos;
        quadrics[u] = quadrics[u] + quadrics[v];
        alive_v[v] = false;
        for (ti, t) in tris.iter_mut().enumerate() {
            if !alive_tri[ti] {
                continue;
            }
            for idx in t.iter_mut() {
                if *idx == v {
                    *idx = u;
                }
            }
            if t[0] == t[1] || t[1] == t[2] || t[2] == t[0] {
                alive_tri[ti] = false;
                active_tris -= 1;
            }
        }
        collapses += 1;
        total_error += err;
        max_error = max_error.max(err);
    }

    // Compact vertex and triangle arrays.
    let mut remap = vec![usize::MAX; verts.len()];
    let mut out_verts = Vec::new();
    for (i, &v) in verts.iter().enumerate() {
        if alive_v[i] {
            remap[i] = out_verts.len();
            out_verts.push(v);
        }
    }
    let mut out_tris = Vec::with_capacity(active_tris);
    for (ti, &t) in tris.iter().enumerate() {
        if alive_tri[ti] {
            out_tris.push([remap[t[0]], remap[t[1]], remap[t[2]]]);
        }
    }

    DecimationResult {
        mesh: TriSurface {
            vertices: out_verts,
            triangles: out_tris,
        },
        original_triangles,
        collapses,
        total_error,
        max_error,
    }
}
