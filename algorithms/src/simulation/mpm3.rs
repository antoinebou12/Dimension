//! Jelly, snow, sand, mud, paste and water in 3D with the material point method (MLS-MPM).
//!
//! Each particle carries its place, speed, velocity gradient and left Cauchy-Green stretch
//! `B = F * F^T` (stored as six symmetric numbers `[xx, yy, zz, xy, xz, yz]`). Storing `B`
//! directly keeps every constitutive update rotation-invariant using only a 3x3 symmetric
//! Jacobi eigendecomposition instead of a full SVD.
//!
//! Hard balls can fall into the material. They trade momentum with the nodes that they cover, so
//! what one side loses, the other one gets.
//!
//! Sources:
//! - Hu, Fang, Ge et al., "A Moving Least Squares Material Point Method", SIGGRAPH 2018.
//! - Stomakhin, Schroeder, Chai et al., "A Material Point Method for Snow Simulation", 2013.
//! - Klar, Gast, Pradhana et al., "Drucker-Prager Elastoplasticity for Sand Animation", 2016.

use super::mpm::{Law, Material, creep, weights};

/// Nodes of the grid beyond each wall.
const BORDER: usize = 2;
/// Particles along each side of a cell in a new block (2x2x2 = 8 per cell).
const PER_SIDE: f32 = 2.0;
/// Maximum hardening multiplier for pressed snow.
const HARDEST: f32 = 3.0;
/// One grid node: momentum (or speed after `move_grid`), and mass.
pub type Node3 = [f32; 4];

/// A particle of 3D continuum material.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Particle3 {
    /// Position in meters from `(0, 0, 0)`.
    pub place: [f32; 3],
    /// Velocity in meters per second.
    pub speed: [f32; 3],
    /// Affine velocity gradient `C` in row-major 3x3 order.
    pub change: [f32; 9],
    /// Left Cauchy-Green stretch `B = F * F^T` as `[xx, yy, zz, xy, xz, yz]`.
    pub shape: [f32; 6],
    /// Snow: plastic volume ratio (`1` at rest). Sand: tensile buffer (`0` at rest).
    /// Liquid: local fullness (`1` at rest).
    pub memory: f32,
    /// Kirchhoff stress for this stretch in pascals, in the order of `shape`.
    pub stress: [f32; 6],
    /// Material slot index.
    pub material: usize,
}

impl Particle3 {
    /// Creates an unstressed particle for `material` law `law`.
    #[must_use]
    pub const fn new(place: [f32; 3], speed: [f32; 3], material: usize, law: Law) -> Self {
        let memory = if matches!(law, Law::Sand { .. } | Law::Mud { .. }) {
            0.0
        } else {
            1.0
        };
        Self {
            place,
            speed,
            change: [0.0; 9],
            shape: [1.0, 1.0, 1.0, 0.0, 0.0, 0.0],
            memory,
            stress: [0.0; 6],
            material,
        }
    }
}

/// A hard ball inside the 3D tank.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sphere {
    /// Center in meters.
    pub center: [f32; 3],
    /// Radius in meters.
    pub radius: f32,
    /// Velocity in meters per second.
    pub speed: [f32; 3],
    /// In kilograms. With 0, the material does not move the ball, and the caller has to.
    pub mass: f32,
}

/// Symmetric 3x3 eigendecomposition using cyclic Jacobi rotations.
///
/// Input order is `[xx, yy, zz, xy, xz, yz]`. Returns eigenvalues and orthonormal eigenvectors
/// as columns (`vecs[row][col]`).
#[must_use]
pub fn eig_sym3([xx, yy, zz, xy, xz, yz]: [f32; 6]) -> ([f32; 3], [[f32; 3]; 3]) {
    let mut a = [[xx, xy, xz], [xy, yy, yz], [xz, yz, zz]];
    let mut v = [[1.0_f32, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

    for _ in 0..8 {
        let mut converged = true;
        for (p, q) in [(0, 1), (0, 2), (1, 2)] {
            let apq = a[p][q];
            let scale = a[p][p].abs() + a[q][q].abs() + 1e-12;
            if apq.abs() <= 4e-7 * scale {
                continue;
            }
            converged = false;
            let tau = (a[q][q] - a[p][p]) / (2.0 * apq);
            let t = if tau >= 0.0 {
                1.0 / (tau + (1.0 + tau * tau).sqrt())
            } else {
                -1.0 / (-tau + (1.0 + tau * tau).sqrt())
            };
            let c = 1.0 / (1.0 + t * t).sqrt();
            let s = t * c;

            let app = a[p][p];
            let aqq = a[q][q];
            a[p][p] = c * c * app - 2.0 * s * c * apq + s * s * aqq;
            a[q][q] = s * s * app + 2.0 * s * c * apq + c * c * aqq;
            a[p][q] = 0.0;
            a[q][p] = 0.0;

            let r = 3 - p - q;
            let arp = a[r][p];
            let arq = a[r][q];
            a[r][p] = c * arp - s * arq;
            a[p][r] = a[r][p];
            a[r][q] = s * arp + c * arq;
            a[q][r] = a[r][q];

            for row in &mut v {
                let vrp = row[p];
                let vrq = row[q];
                row[p] = c * vrp - s * vrq;
                row[q] = s * vrp + c * vrq;
            }
        }
        if converged {
            break;
        }
    }
    ([a[0][0], a[1][1], a[2][2]], v)
}

/// Rebuilds symmetric matrix `[xx, yy, zz, xy, xz, yz]` from eigenvalues and eigenvector columns.
#[must_use]
pub fn compose_sym3(vals: [f32; 3], v: [[f32; 3]; 3]) -> [f32; 6] {
    let mut out = [0.0_f32; 6];
    let pairs = [(0, 0), (1, 1), (2, 2), (0, 1), (0, 2), (1, 2)];
    for (slot, &(r, c)) in pairs.iter().enumerate() {
        out[slot] =
            vals[0] * v[r][0] * v[c][0] + vals[1] * v[r][1] * v[c][1] + vals[2] * v[r][2] * v[c][2];
    }
    out
}

/// Determinant of a symmetric 3x3 matrix `[xx, yy, zz, xy, xz, yz]`.
#[inline]
fn det_sym3([xx, yy, zz, xy, xz, yz]: [f32; 6]) -> f32 {
    xx * (yy * zz - yz * yz) - xy * (xy * zz - xz * yz) + xz * (xy * yz - yy * xz)
}

/// Updates symmetric `B` via `A * B * A^T` where `A` is row-major 3x3.
fn sym3_congruence(a: [f32; 9], [xx, yy, zz, xy, xz, yz]: [f32; 6]) -> [f32; 6] {
    let b = [[xx, xy, xz], [xy, yy, yz], [xz, yz, zz]];
    let mut ab = [[0.0_f32; 3]; 3];
    for r in 0..3 {
        for c in 0..3 {
            ab[r][c] = a[3 * r] * b[0][c] + a[3 * r + 1] * b[1][c] + a[3 * r + 2] * b[2][c];
        }
    }
    let mut out = [0.0_f32; 6];
    let pairs = [(0, 0), (1, 1), (2, 2), (0, 1), (0, 2), (1, 2)];
    for (slot, &(r, c)) in pairs.iter().enumerate() {
        out[slot] = ab[r][0] * a[3 * c] + ab[r][1] * a[3 * c + 1] + ab[r][2] * a[3 * c + 2];
    }
    out
}

/// Determinant of row-major 3x3 matrix.
#[inline]
fn det3(m: [f32; 9]) -> f32 {
    m[0] * (m[4] * m[8] - m[5] * m[7]) - m[1] * (m[3] * m[8] - m[5] * m[6])
        + m[2] * (m[3] * m[7] - m[4] * m[6])
}

/// Computes symmetric Kirchhoff stress `[xx, yy, zz, xy, xz, yz]` for a 3D particle.
#[must_use]
pub fn stress3(material: &Material, particle: &Particle3) -> [f32; 6] {
    let Material { shear, bulk, .. } = *material;
    let [xx, yy, zz, xy, xz, yz] = particle.shape;
    match material.law {
        Law::Jelly => {
            let j_ln = det_sym3(particle.shape).max(1e-6).ln() * 0.5;
            let p = bulk * j_ln;
            [
                shear * (xx - 1.0) + p,
                shear * (yy - 1.0) + p,
                shear * (zz - 1.0) + p,
                shear * xy,
                shear * xz,
                shear * yz,
            ]
        }
        Law::Snow { .. } | Law::Sand { .. } | Law::Paste { .. } | Law::Mud { .. } => {
            let (vals, vecs) = eig_sym3(particle.shape);
            let s = vals.map(|v| v.max(1e-6).sqrt());
            compose_sym3(principal(material, s, particle.memory), vecs)
        }
        Law::Liquid { viscosity } => {
            let fullness = particle.memory.max(0.5);
            let pressure = bulk * (particle.memory - 1.0).max(0.0);
            let c = particle.change;
            [
                (2.0 * viscosity * c[0] - pressure) / fullness,
                (2.0 * viscosity * c[4] - pressure) / fullness,
                (2.0 * viscosity * c[8] - pressure) / fullness,
                viscosity * (c[1] + c[3]) / fullness,
                viscosity * (c[2] + c[6]) / fullness,
                viscosity * (c[5] + c[7]) / fullness,
            ]
        }
    }
}

/// Stress along the three main directions of a solid that is stretched by `s` along them.
fn principal(material: &Material, s: [f32; 3], memory: f32) -> [f32; 3] {
    let Material { shear, bulk, .. } = *material;
    if let Law::Snow { hardening } = material.law {
        let j = s[0] * s[1] * s[2];
        let hard = (hardening * (1.0 - memory)).exp().clamp(0.05, HARDEST);
        let pressure = bulk * (j - 1.0) * j;
        return s.map(|si| hard * (2.0 * shear * (si - 1.0) * si + pressure));
    }
    let eps = s.map(f32::ln);
    let tr = eps[0] + eps[1] + eps[2];
    eps.map(|ei| 2.0 * shear * ei + bulk * tr)
}

/// Advances a 3D particle's deformation by `dt` seconds, applies plasticity, and updates its stress.
pub fn deform3(material: &Material, particle: &mut Particle3, dt: f32) {
    let c = particle.change;
    let a = [
        1.0 + dt * c[0],
        dt * c[1],
        dt * c[2],
        dt * c[3],
        1.0 + dt * c[4],
        dt * c[5],
        dt * c[6],
        dt * c[7],
        1.0 + dt * c[8],
    ];
    if let Law::Liquid { .. } = material.law {
        particle.memory = (particle.memory / det3(a).clamp(0.2, 5.0)).clamp(0.2, 4.0);
        particle.stress = stress3(material, particle);
        return;
    }
    particle.shape = sym3_congruence(a, particle.shape);
    if matches!(material.law, Law::Jelly) {
        particle.stress = stress3(material, particle);
        return;
    }

    let (vals, vecs) = eig_sym3(particle.shape);
    let s = vals.map(|v| v.max(1e-6).sqrt());
    let new_s = match material.law {
        Law::Jelly | Law::Liquid { .. } => return,
        Law::Snow { .. } => {
            let keep = s.map(|si| si.clamp(1.0 - 0.025, 1.0 + 0.0075));
            let old_j = s[0] * s[1] * s[2];
            let new_j = keep[0] * keep[1] * keep[2];
            particle.memory = (particle.memory * old_j / new_j).clamp(0.6, 20.0);
            keep
        }
        Law::Sand { friction } => {
            let eps = s.map(|si| si.ln() + particle.memory / 3.0);
            let vol = eps[0] + eps[1] + eps[2];
            particle.memory = vol.max(0.0);
            if vol >= 0.0 {
                [1.0; 3]
            } else {
                let mean = vol / 3.0;
                let dev = eps.map(|ei| ei - mean);
                let norm = (dev[0] * dev[0] + dev[1] * dev[1] + dev[2] * dev[2]).sqrt();
                let sin_p = friction.sin();
                let alpha = (2.0_f32 / 3.0).sqrt() * (2.0 * sin_p) / (3.0 - sin_p);
                let most = -alpha * (3.0 * material.bulk + 2.0 * material.shear) * vol
                    / (2.0 * material.shear.max(1e-6));
                let scale = (most / norm.max(1e-12)).min(1.0);
                dev.map(|di| (mean + scale * di).exp())
            }
        }
        Law::Mud {
            cohesion,
            friction,
            viscosity,
            index,
        } => {
            let eps = s.map(|si| si.ln() + particle.memory / 3.0);
            let all = eps[0] + eps[1] + eps[2];
            let stiff = material.bulk + 2.0 / 3.0 * material.shear;
            let vol = all.min(cohesion / stiff);
            particle.memory = all - vol;
            let dev = eps.map(|ei| ei - all / 3.0);
            let norm = (dev[0] * dev[0] + dev[1] * dev[1] + dev[2] * dev[2]).sqrt();
            let stress = material.shear * norm * std::f32::consts::SQRT_2;
            // Drucker and Prager, with the friction of sand above, as the stress in pure shear.
            let sine = friction.sin();
            let slope = 2.0 * 3.0_f32.sqrt() * sine / (3.0 - sine);
            let limit = (cohesion * friction.cos() - slope * stiff * vol).max(0.0);
            let share = if stress > limit {
                let left = creep(stress - limit, material.shear * dt, viscosity, index);
                (limit + left) / stress
            } else {
                1.0
            };
            dev.map(|di| (vol / 3.0 + share * di).exp())
        }
        Law::Paste {
            yield_stress,
            viscosity,
        } => {
            let eps = s.map(|si| si.ln());
            let mean = (eps[0] + eps[1] + eps[2]) / 3.0;
            let dev = eps.map(|ei| ei - mean);
            let norm = (dev[0] * dev[0] + dev[1] * dev[1] + dev[2] * dev[2]).sqrt();
            // Factor sqrt(2) matches the 2D Bingham limit for pure shear.
            let stress = material.shear * norm * std::f32::consts::SQRT_2;
            let ratio = if stress > yield_stress {
                let k = material.shear * dt / viscosity.max(1e-6);
                (stress + k * yield_stress) / ((1.0 + k) * stress)
            } else {
                1.0
            };
            dev.map(|di| (mean + ratio * di).exp())
        }
    };
    particle.shape = compose_sym3(new_s.map(|si| si * si), vecs);
    particle.stress = compose_sym3(principal(material, new_s, particle.memory), vecs);
}

/// `a + t * b` for four numbers at once.
#[inline]
fn plus(a: [f32; 4], t: f32, b: [f32; 4]) -> [f32; 4] {
    [
        a[0] + t * b[0],
        a[1] + t * b[1],
        a[2] + t * b[2],
        a[3] + t * b[3],
    ]
}

/// The sum of three nodes with weights.
#[inline]
fn blend(w: [f32; 3], row: &[Node3]) -> Node3 {
    let (a, b, c) = (row[0], row[1], row[2]);
    std::array::from_fn(|k| w[0] * a[k] + w[1] * b[k] + w[2] * c[k])
}

#[inline]
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Three quasi-random numbers in `[-0.5, 0.5]` from a particle index.
fn scatter3(number: usize) -> [f32; 3] {
    [0.819_172_5, 0.671_043_6, 0.549_700_5].map(|x| (number as f32 * x).fract() - 0.5)
}

/// True for materials that look up how full the grid is around them.
const fn counts(law: Law) -> bool {
    matches!(law, Law::Liquid { .. } | Law::Sand { .. } | Law::Mud { .. })
}

/// Projects velocity onto a surface normal with Coulomb friction.
fn slide3(speed: [f32; 3], normal: [f32; 3], friction: f32) -> [f32; 3] {
    let into = speed[0] * normal[0] + speed[1] * normal[1] + speed[2] * normal[2];
    if into >= 0.0 {
        return speed;
    }
    let along = [
        speed[0] - into * normal[0],
        speed[1] - into * normal[1],
        speed[2] - into * normal[2],
    ];
    let fast = (along[0] * along[0] + along[1] * along[1] + along[2] * along[2]).sqrt();
    let share = (1.0 + friction * into / fast.max(1e-9)).max(0.0);
    [share * along[0], share * along[1], share * along[2]]
}

/// A 3D box containing MLS-MPM continuum materials.
#[derive(Debug, Clone)]
pub struct Mpm3 {
    nx: usize,
    ny: usize,
    nz: usize,
    cell: f32,
    materials: Vec<Material>,
    /// All simulated particles.
    pub particles: Vec<Particle3>,
    /// Hard sphere colliders inside the box.
    pub spheres: Vec<Sphere>,
    /// Gravity vector in m/s^2.
    pub gravity: [f32; 3],
    /// Friction coefficient against walls and spheres.
    pub friction: f32,
    /// When true, material sticks to the tank walls.
    pub sticky: bool,
    /// Grid nodes stored `(z * sy + y) * sx + x`.
    pub nodes: Vec<Node3>,
    /// How full each node is, with 1 at rest. Only liquids and sand need it.
    fullness: Vec<f32>,
    room: [Vec<f32>; 3],
}

impl Mpm3 {
    /// Grid padding beyond each tank wall.
    pub const BORDER: usize = BORDER;

    /// Creates an empty 3D tank of `nx * ny * nz` cells.
    #[must_use]
    pub fn new(nx: usize, ny: usize, nz: usize, cell: f32) -> Self {
        let room_axis = |cells: usize| {
            let mut r = vec![1.0; cells + 1 + 2 * BORDER];
            let last = r.len() - 1;
            for (k, share) in [
                (0, 1.0),
                (BORDER - 1, 1.0 / 48.0),
                (BORDER, 0.5),
                (BORDER + 1, 47.0 / 48.0),
            ] {
                r[k] = share;
                r[last - k] = share;
            }
            r
        };
        let sx = nx + 1 + 2 * BORDER;
        let sy = ny + 1 + 2 * BORDER;
        let sz = nz + 1 + 2 * BORDER;
        Self {
            nx,
            ny,
            nz,
            cell,
            materials: Vec::new(),
            particles: Vec::new(),
            spheres: Vec::new(),
            gravity: [0.0, -9.81, 0.0],
            friction: 0.5,
            sticky: false,
            nodes: vec![[0.0; 4]; sx * sy * sz],
            fullness: vec![0.0; sx * sy * sz],
            room: [room_axis(nx), room_axis(ny), room_axis(nz)],
        }
    }

    /// Tank dimensions `[width, height, depth]` in meters.
    #[must_use]
    pub fn size(&self) -> [f32; 3] {
        [
            self.nx as f32 * self.cell,
            self.ny as f32 * self.cell,
            self.nz as f32 * self.cell,
        ]
    }

    /// Grid dimensions including border padding.
    #[must_use]
    pub const fn grid_dims(&self) -> [usize; 3] {
        [
            self.nx + 1 + 2 * BORDER,
            self.ny + 1 + 2 * BORDER,
            self.nz + 1 + 2 * BORDER,
        ]
    }

    /// Rest volume of one particle in cubic meters.
    #[must_use]
    pub fn volume(&self) -> f32 {
        (self.cell / PER_SIDE).powi(3)
    }

    /// Registers a material and returns its slot index.
    pub fn add_material(&mut self, material: Material) -> usize {
        self.materials.push(material);
        self.materials.len() - 1
    }

    /// Returns all registered materials.
    #[must_use]
    pub fn materials(&self) -> &[Material] {
        &self.materials
    }

    /// Replaces the material at `index` without clearing particle state.
    pub fn set_material(&mut self, index: usize, material: Material) {
        self.materials[index] = material;
    }

    /// Fills an axis-aligned box with particles (8 per cell).
    pub fn add_block(&mut self, material: usize, min: [f32; 3], max: [f32; 3]) {
        self.add(material, min, max, [0.0; 3], |_| true);
    }

    /// Fills a sphere with particles moving at `speed`.
    pub fn add_ball(&mut self, material: usize, center: [f32; 3], radius: f32, speed: [f32; 3]) {
        let low = center.map(|c| c - radius);
        let high = center.map(|c| c + radius);
        self.add(material, low, high, speed, |p| {
            let d = [p[0] - center[0], p[1] - center[1], p[2] - center[2]];
            d[0] * d[0] + d[1] * d[1] + d[2] * d[2] <= radius * radius
        });
    }

    fn add(
        &mut self,
        material: usize,
        min: [f32; 3],
        max: [f32; 3],
        speed: [f32; 3],
        inside: impl Fn([f32; 3]) -> bool,
    ) {
        let law = self.materials[material].law;
        let gap = self.cell / PER_SIDE;
        let count = |k: usize| ((max[k] - min[k]) / gap).round().max(0.0) as usize;
        let shift = match law {
            Law::Sand { .. } | Law::Paste { .. } | Law::Mud { .. } => 0.45,
            Law::Jelly | Law::Snow { .. } | Law::Liquid { .. } => 0.0,
        };
        for k in 0..count(2) {
            for j in 0..count(1) {
                for i in 0..count(0) {
                    let off = scatter3(self.particles.len()).map(|x| 0.5 + shift * x);
                    let place = [
                        min[0] + (i as f32 + off[0]) * gap,
                        min[1] + (j as f32 + off[1]) * gap,
                        min[2] + (k as f32 + off[2]) * gap,
                    ];
                    if inside(place) {
                        self.particles
                            .push(Particle3::new(place, speed, material, law));
                    }
                }
            }
        }
    }

    /// Longest CFL-safe substep in seconds.
    #[must_use]
    pub fn longest_step(&self) -> f32 {
        let mut longest = f32::INFINITY;
        for m in &self.materials {
            longest = longest.min(0.45 * self.cell / m.sound());
            if let Law::Liquid { viscosity } = m.law {
                longest =
                    longest.min(m.density * self.cell * self.cell / (10.0 * viscosity.max(1e-6)));
            }
        }
        longest.max(1e-4)
    }

    /// Advances the simulation by `time` seconds using safe substeps.
    pub fn advance(&mut self, time: f32) -> usize {
        let steps = (time / self.longest_step()).ceil().clamp(1.0, 24.0) as usize;
        let dt = time / steps as f32;
        for _ in 0..steps {
            self.step(dt);
        }
        steps
    }

    /// Executes one full MLS-MPM substep: P2G, grid update, G2P.
    pub fn step(&mut self, dt: f32) {
        self.write_grid(dt);
        self.move_grid(dt);
        self.read_grid(dt);
    }

    fn around(&self, place: [f32; 3]) -> ([usize; 3], [f32; 3], [[f32; 3]; 3]) {
        let [sx, sy, sz] = self.grid_dims();
        let limits = [sx - 3, sy - 3, sz - 3];
        let at = place.map(|x| x / self.cell + BORDER as f32);
        let first =
            [0, 1, 2].map(|k| ((at[k] - 0.5).floor() as isize).clamp(0, limits[k] as isize));
        let from = [0, 1, 2].map(|k| at[k] - first[k] as f32);
        let w = from.map(weights);
        (
            [first[0] as usize, first[1] as usize, first[2] as usize],
            from,
            w,
        )
    }

    /// Transfers particle mass, momentum, and stress forces onto the 3D grid.
    pub fn write_grid(&mut self, dt: f32) {
        self.nodes.fill([0.0; 4]);
        self.fullness.fill(0.0);
        let [sx, sy, _] = self.grid_dims();
        let vol = self.volume();
        let pull = -dt * vol * 4.0 / self.cell;
        let counted = self.materials.iter().any(|m| counts(m.law));

        for p in &self.particles {
            let mass = self.materials[p.material].density * vol;
            let [sxx, syy, szz, sxy, sxz, syz] = p.stress.map(|s| pull * s);
            let c = p.change.map(|c| mass * self.cell * c);
            // How momentum and mass change from node to node, along x, y and z.
            let along = [
                [c[0] + sxx, c[3] + sxy, c[6] + sxz, 0.0],
                [c[1] + sxy, c[4] + syy, c[7] + syz, 0.0],
                [c[2] + sxz, c[5] + syz, c[8] + szz, 0.0],
            ];
            let own = [
                mass * p.speed[0],
                mass * p.speed[1],
                mass * p.speed[2],
                mass,
            ];
            let ([ix, iy, iz], from, [wx, wy, wz]) = self.around(p.place);

            for (k, &wzk) in wz.iter().enumerate() {
                let at_z = plus(own, k as f32 - from[2], along[2]);
                for (j, &wyj) in wy.iter().enumerate() {
                    let at_y = plus(at_z, j as f32 - from[1], along[1]);
                    let base = ((iz + k) * sy + iy + j) * sx + ix;
                    for (i, node) in self.nodes[base..base + 3].iter_mut().enumerate() {
                        let at_x = plus(at_y, i as f32 - from[0], along[0]);
                        *node = plus(*node, wx[i] * wyj * wzk, at_x);
                    }
                    if counted {
                        for (full, wxi) in self.fullness[base..base + 3].iter_mut().zip(wx) {
                            *full += wxi * wyj * wzk * vol;
                        }
                    }
                }
            }
        }
    }

    /// Converts grid momentum into velocity, applies gravity, balls, and tank walls.
    pub fn move_grid(&mut self, dt: f32) {
        let [sx, sy, sz] = self.grid_dims();
        let pull = self.gravity.map(|g| dt * g);
        for node in self.nodes.iter_mut().filter(|n| n[3] > 0.0) {
            for axis in 0..3 {
                node[axis] = node[axis] / node[3] + pull[axis];
            }
        }
        for number in 0..self.spheres.len() {
            self.move_sphere(number, dt);
        }

        let whole = self.cell.powi(3);
        let limit = 0.5 * self.cell / dt.max(1e-6);
        let last = [sx, sy, sz].map(|n| n - 1 - BORDER);
        let mut idx = 0;
        for k in 0..sz {
            for j in 0..sy {
                for i in 0..sx {
                    let node = &mut self.nodes[idx];
                    let full = &mut self.fullness[idx];
                    idx += 1;
                    if node[3] <= 0.0 {
                        continue;
                    }
                    *full /= whole * self.room[0][i] * self.room[1][j] * self.room[2][k];
                    let mut speed = [node[0], node[1], node[2]];
                    for (axis, at) in [i, j, k].into_iter().enumerate() {
                        if at > BORDER && at < last[axis] {
                            continue;
                        }
                        let mut normal = [0.0; 3];
                        normal[axis] = if at <= BORDER { 1.0 } else { -1.0 };
                        speed = if self.sticky {
                            [0.0; 3]
                        } else {
                            slide3(speed, normal, self.friction)
                        };
                    }
                    let fast =
                        (speed[0] * speed[0] + speed[1] * speed[1] + speed[2] * speed[2]).sqrt();
                    let scale = if fast > limit { limit / fast } else { 1.0 };
                    *node = [
                        scale * speed[0],
                        scale * speed[1],
                        scale * speed[2],
                        node[3],
                    ];
                }
            }
        }
    }

    /// Lets a ball and the nodes that it covers push each other, and moves the ball.
    fn move_sphere(&mut self, number: usize, dt: f32) {
        let mut s = self.spheres[number];
        if s.mass > 0.0 {
            s.speed = [0, 1, 2].map(|k| s.speed[k] + dt * self.gravity[k]);
        }
        // Half a cell more, because a particle fills that much around its middle. Only so, a light ball
        // floats as high as Archimedes says.
        let reach = s.radius + 0.5 * self.cell;
        let dims = self.grid_dims();
        let range = |axis: usize| {
            let at = |x: f32| (x / self.cell + BORDER as f32).max(0.0) as usize;
            at(s.center[axis] - reach)..(at(s.center[axis] + reach) + 2).min(dims[axis])
        };
        let mut hits: Vec<(usize, [f32; 3])> = Vec::new();
        for k in range(2) {
            for j in range(1) {
                for i in range(0) {
                    let place = [i, j, k].map(|n| (n as f32 - BORDER as f32) * self.cell);
                    let away = [0, 1, 2].map(|a| place[a] - s.center[a]);
                    let dist = dot3(away, away).sqrt();
                    let idx = (k * dims[1] + j) * dims[0] + i;
                    if dist < reach && self.nodes[idx][3] > 0.0 {
                        hits.push((idx, away.map(|a| a / dist.max(1e-6))));
                    }
                }
            }
        }
        let start = s.speed;
        if s.mass > 0.0 {
            // First guess: all of them stick together. A light ball in heavy sand needs that.
            let mut sum = [0, 1, 2, 3].map(|k| if k < 3 { s.mass * start[k] } else { s.mass });
            for &(idx, normal) in &hits {
                let node = self.nodes[idx];
                let into = dot3([0, 1, 2].map(|k| node[k] - start[k]), normal);
                if into < 0.0 {
                    let speed = [0, 1, 2].map(|k| start[k] + into * normal[k]);
                    sum = plus(sum, node[3], [speed[0], speed[1], speed[2], 1.0]);
                }
            }
            s.speed = [0, 1, 2].map(|k| sum[k] / sum[3]);
        }
        let mut given = [0.0; 3];
        for (idx, normal) in hits {
            let node = &mut self.nodes[idx];
            let own = [0, 1, 2].map(|k| node[k] - s.speed[k]);
            let slid = slide3(own, normal, self.friction);
            for k in 0..3 {
                given[k] += node[3] * (slid[k] - own[k]);
                node[k] = slid[k] + s.speed[k];
            }
        }
        if s.mass > 0.0 {
            s.speed = [0, 1, 2].map(|k| start[k] - given[k] / s.mass);
            for (axis, size) in self.size().into_iter().enumerate() {
                let place = s.center[axis] + dt * s.speed[axis];
                s.center[axis] = place.clamp(s.radius, (size - s.radius).max(s.radius));
                if (place - s.center[axis]) * s.speed[axis] > 0.0 {
                    s.speed[axis] *= -0.3;
                }
            }
        }
        self.spheres[number] = s;
    }

    /// Momentum of the material and of all balls with a mass, in kilogram meters per second.
    #[must_use]
    pub fn momentum(&self) -> [f64; 3] {
        let volume = self.volume();
        let own = |p: &Particle3| (self.materials[p.material].density * volume, p.speed);
        let parts = self.particles.iter().map(own);
        let all = parts.chain(self.spheres.iter().map(|s| (s.mass, s.speed)));
        all.fold([0.0; 3], |sum, (mass, speed)| {
            [0, 1, 2].map(|k| sum[k] + f64::from(mass) * f64::from(speed[k]))
        })
    }

    /// Volume of a material compared to the one at rest, or 1 without any of it.
    #[must_use]
    pub fn volume_share(&self, material: usize) -> f64 {
        let law = self.materials[material].law;
        let ratio = |p: &Particle3| {
            let elastic = det_sym3(p.shape).max(0.0).sqrt();
            f64::from(match law {
                Law::Jelly | Law::Paste { .. } => elastic,
                Law::Snow { .. } => elastic * p.memory,
                Law::Sand { .. } | Law::Mud { .. } => elastic * p.memory.exp(),
                Law::Liquid { .. } => 1.0 / p.memory.max(1.0),
            })
        };
        let own = self.particles.iter().filter(|p| p.material == material);
        let (count, sum) = own.fold((0.0, 0.0), |(n, sum), p| (n + 1.0, sum + ratio(p)));
        if count > 0.0 { sum / count } else { 1.0 }
    }

    /// Reads grid velocities back to particles, updates positions and deformation gradients.
    pub fn read_grid(&mut self, dt: f32) {
        let [sx, sy, _] = self.grid_dims();
        let [w_box, h_box, d_box] = self.size();
        let slope = 4.0 / self.cell;
        let mut particles = std::mem::take(&mut self.particles);

        for p in &mut particles {
            let ([ix, iy, iz], from, [wx, wy, wz]) = self.around(p.place);
            let mut sum = [0.0_f32; 4];
            let far = [0, 1, 2].map(|i| wx[i] * (i as f32 - from[0]));
            // Speed times the way to the node, along x, y and z.
            let mut turn = [[0.0_f32; 4]; 3];
            let mut full = 0.0;
            let counted = counts(self.materials[p.material].law);
            for (k, &wzk) in wz.iter().enumerate() {
                for (j, &wyj) in wy.iter().enumerate() {
                    let base = ((iz + k) * sy + iy + j) * sx + ix;
                    let row = &self.nodes[base..base + 3];
                    let speeds = blend(wx, row);
                    let along = blend(far, row);
                    let w = wyj * wzk;
                    sum = plus(sum, w, speeds);
                    turn[0] = plus(turn[0], w, along);
                    turn[1] = plus(turn[1], w * (j as f32 - from[1]), speeds);
                    turn[2] = plus(turn[2], w * (k as f32 - from[2]), speeds);
                    if counted {
                        let row = &self.fullness[base..base + 3];
                        full += w * (wx[0] * row[0] + wx[1] * row[1] + wx[2] * row[2]);
                    }
                }
            }

            p.speed = [sum[0], sum[1], sum[2]];
            p.change = std::array::from_fn(|n| slope * turn[n % 3][n / 3]);
            p.place = [
                p.place[0] + dt * sum[0],
                p.place[1] + dt * sum[1],
                p.place[2] + dt * sum[2],
            ];
            let material = &self.materials[p.material];
            if matches!(material.law, Law::Liquid { .. }) {
                p.memory = full;
            }
            deform3(material, p, dt);
            if matches!(material.law, Law::Sand { .. } | Law::Mud { .. }) {
                // Sand is never looser than it looks on the grid, or a poured heap would shrink to half.
                p.memory = p.memory.min(-full.clamp(1e-6, 1.0).ln());
            }
            for s in &self.spheres {
                let away = [
                    p.place[0] - s.center[0],
                    p.place[1] - s.center[1],
                    p.place[2] - s.center[2],
                ];
                let dist = (away[0] * away[0] + away[1] * away[1] + away[2] * away[2])
                    .sqrt()
                    .max(1e-6);
                if dist < s.radius {
                    p.place = [0, 1, 2].map(|k| s.center[k] + away[k] * s.radius / dist);
                }
            }
            p.place = [
                p.place[0].clamp(0.0, w_box),
                p.place[1].clamp(0.0, h_box),
                p.place[2].clamp(0.0, d_box),
            ];
        }
        self.particles = particles;
    }
}
