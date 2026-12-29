//! 2D cohesive-bond fracture and mixed-mode (Mode I / Mode II) shear crack criterion.
//!
//! Splits a solid block into polygonal fragments held together by cohesive bonds that track both
//! normal tension (`sigma_n`) and sideways shear (`tau_s`). Brittle materials snap at low strain;
//! ductile metals accumulate plastic shear first before tearing along a ~45-degree shear band.
//!
//! Zero external dependencies.

use std::f64::consts::PI;

/// Loading scenario for the 2D fracture simulator.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadMode {
    /// Drops a heavy striker onto the beam from above.
    ImpactDrop,
    /// Pushes the top half sideways against the fixed bottom half (shear band fracture).
    SidewaysShear,
    /// Three-point bending load downward on the center of a supported bar.
    ThreePointBend,
    /// Uniaxial tension pulling left and right ends apart.
    TensilePull,
    /// Pre-notched plate pulled apart in Mode-I tension so the crack unzips from the notch tip.
    NotchedPlate,
    /// Free-falling block dropped onto a rigid floor to shatter on impact.
    ShatterDrop,
}

/// One polygonal shard in the fracture simulation.
#[derive(Debug, Clone)]
pub struct Shard {
    /// Center position `(x, y)`.
    pub pos: [f64; 2],
    /// Rotation angle in radians.
    pub angle: f64,
    /// Linear velocity `(vx, vy)`.
    pub vel: [f64; 2],
    /// Angular velocity in rad/s.
    pub omega: f64,
    /// Local polygon outline centered around `(0, 0)`.
    pub poly: Vec<[f64; 2]>,
    /// True for pinned boundary shards.
    pub pinned: bool,
    /// Cumulative plastic damage `[0, 1]` before snapping.
    pub plastic_strain: f64,
}

/// Cohesive bond joining two neighboring shards until equivalent stress exceeds toughness.
#[derive(Debug, Clone)]
pub struct Bond {
    /// First shard index.
    pub a: usize,
    /// Second shard index.
    pub b: usize,
    /// Rest offset vector in shard `a`'s frame.
    pub rest: [f64; 2],
    /// True while intact; false once snapped.
    pub intact: bool,
    /// Current normalized stress ratio (`>= 1.0` triggers crack).
    pub stress_ratio: f64,
    /// Shear dominance fraction (`0` = pure tension, `1` = pure sideways shear).
    pub shear_share: f64,
}

/// Result of analyzing mixed-mode tensile + sideways shear stress (Mohr's circle + crack angle).
#[derive(Debug, Clone, Copy)]
pub struct FractureCriterion {
    /// Maximum principal stress `sigma_1`.
    pub sigma_1: f64,
    /// Minimum principal stress `sigma_2`.
    pub sigma_2: f64,
    /// Von Mises equivalent stress `sqrt(sigma^2 + 3 * tau^2)`.
    pub von_mises: f64,
    /// Mohr's circle radius `sqrt((sigma/2)^2 + tau^2)`.
    pub mohr_radius: f64,
    /// Principal tensile crack plane angle in degrees (perpendicular to `sigma_1`).
    pub crack_angle_deg: f64,
    /// True when `von_mises >= toughness`.
    pub will_fracture: bool,
}

/// Computes principal stresses, Mohr radius, von Mises stress, and crack angle for 2D tension + shear.
#[must_use]
pub fn fracture_criterion(sigma: f64, tau: f64, toughness: f64) -> FractureCriterion {
    let avg = 0.5 * sigma;
    let radius = (avg * avg + tau * tau).sqrt();
    let sigma_1 = avg + radius;
    let sigma_2 = avg - radius;
    let von_mises = (sigma * sigma + 3.0 * tau * tau).sqrt();
    // Principal stress direction: tan(2*theta) = 2*tau / sigma. Crack opens perpendicular to sigma_1.
    let principal_deg = (0.5 * (2.0 * tau).atan2(sigma)).to_degrees();
    let crack_angle_deg = if principal_deg >= 0.0 {
        principal_deg - 90.0
    } else {
        principal_deg + 90.0
    };
    FractureCriterion {
        sigma_1,
        sigma_2,
        von_mises,
        mohr_radius: radius,
        crack_angle_deg,
        will_fracture: von_mises >= toughness.max(1e-6),
    }
}

/// Interactive 2D cohesive-bond fracture world.
#[derive(Debug, Clone)]
pub struct FractureWorld {
    /// All shards forming the body.
    pub shards: Vec<Shard>,
    /// Cohesive bonds between adjacent shards.
    pub bonds: Vec<Bond>,
    /// Active loading scenario.
    pub mode: LoadMode,
    /// Strength threshold before a bond yields or breaks.
    pub strength: f64,
    /// Ductility from `0.0` (brittle glass) to `1.0` (ductile metal with plastic yielding).
    pub ductility: f64,
    /// Elapsed simulation time in seconds.
    pub time: f64,
    /// Total number of snapped bonds so far.
    pub broken_count: usize,
    /// Active falling impactor `(x, y, vy, radius)` used in `ImpactDrop`.
    pub striker: [f64; 4],
}

fn hash_unit(seed: u32) -> f64 {
    let mut h = seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    h = ((h >> ((h >> 28).wrapping_add(4))) ^ h).wrapping_mul(277_803_737);
    f64::from(h ^ (h >> 22)) / f64::from(u32::MAX)
}

impl FractureWorld {
    /// Creates a perturbed cellular beam/plate ready for the chosen fracture mode.
    #[must_use]
    pub fn new(mode: LoadMode, ductility: f64) -> Self {
        let cols = 9usize;
        let rows = 4usize;
        let w = 4.6;
        let h = 2.0;
        let dx = w / cols as f64;
        let dy = h / rows as f64;
        let y_base = match mode {
            LoadMode::ImpactDrop | LoadMode::ThreePointBend => 0.45,
            LoadMode::ShatterDrop => 2.1,
            _ => 0.1,
        };

        let mut grid_pts = vec![[0.0; 2]; (cols + 1) * (rows + 1)];
        for r in 0..=rows {
            for c in 0..=cols {
                let mut x = -0.5 * w + c as f64 * dx;
                let mut y = y_base + r as f64 * dy;
                if c > 0 && c < cols && r > 0 && r < rows {
                    let s = (r * 31 + c * 17) as u32;
                    x += (hash_unit(s) - 0.5) * dx * 0.42;
                    y += (hash_unit(s + 97) - 0.5) * dy * 0.42;
                }
                grid_pts[r * (cols + 1) + c] = [x, y];
            }
        }

        let mut shards = Vec::with_capacity(cols * rows);
        let at = |r: usize, c: usize| grid_pts[r * (cols + 1) + c];
        for r in 0..rows {
            for c in 0..cols {
                let p0 = at(r, c);
                let p1 = at(r, c + 1);
                let p2 = at(r + 1, c + 1);
                let p3 = at(r + 1, c);
                let cx = 0.25 * (p0[0] + p1[0] + p2[0] + p3[0]);
                let cy = 0.25 * (p0[1] + p1[1] + p2[1] + p3[1]);
                let poly = vec![
                    [p0[0] - cx, p0[1] - cy],
                    [p1[0] - cx, p1[1] - cy],
                    [p2[0] - cx, p2[1] - cy],
                    [p3[0] - cx, p3[1] - cy],
                ];
                let pinned = match mode {
                    LoadMode::SidewaysShear => r == 0,
                    LoadMode::ThreePointBend => r == 0 && (c == 0 || c + 1 == cols),
                    LoadMode::TensilePull => c == 0,
                    LoadMode::NotchedPlate => c == 0,
                    LoadMode::ShatterDrop => false,
                    LoadMode::ImpactDrop => c == 0 || c + 1 == cols,
                };
                let vel = if mode == LoadMode::ShatterDrop {
                    [0.0, -3.2]
                } else {
                    [0.0, 0.0]
                };
                shards.push(Shard {
                    pos: [cx, cy],
                    angle: 0.0,
                    vel,
                    omega: 0.0,
                    poly,
                    pinned,
                    plastic_strain: 0.0,
                });
            }
        }

        let mut bonds = Vec::new();
        let idx = |r: usize, c: usize| r * cols + c;
        let mut add_bond = |a: usize, b: usize| {
            bonds.push(Bond {
                a,
                b,
                rest: [
                    shards[b].pos[0] - shards[a].pos[0],
                    shards[b].pos[1] - shards[a].pos[1],
                ],
                intact: true,
                stress_ratio: 0.0,
                shear_share: 0.0,
            });
        };
        for r in 0..rows {
            for c in 0..cols {
                if c + 1 < cols {
                    add_bond(idx(r, c), idx(r, c + 1));
                }
                if r + 1 < rows {
                    add_bond(idx(r, c), idx(r + 1, c));
                }
                if r + 1 < rows && c + 1 < cols {
                    add_bond(idx(r, c), idx(r + 1, c + 1));
                }
            }
        }

        let mut broken_count = 0;
        if mode == LoadMode::NotchedPlate {
            // Pre-cut a sharp bottom center notch so Mode-I tension concentrates at the tip.
            let mid_left = idx(0, 4);
            let mid_right = idx(0, 5);
            let upper_left = idx(1, 4);
            let upper_right = idx(1, 5);
            for bond in &mut bonds {
                let is_notch = (bond.a == mid_left && bond.b == mid_right)
                    || (bond.a == upper_left && bond.b == upper_right)
                    || (bond.a == mid_left && bond.b == upper_right);
                if is_notch {
                    bond.intact = false;
                    broken_count += 1;
                }
            }
        }

        Self {
            shards,
            bonds,
            mode,
            strength: if mode == LoadMode::ShatterDrop {
                0.095
            } else {
                0.14
            },
            ductility: ductility.clamp(0.0, 1.0),
            time: 0.0,
            broken_count,
            striker: [0.0, 3.8, -1.8, 0.48],
        }
    }

    /// Applies an interactive localized impulse near `(x, y)` so users can strike anywhere.
    pub fn strike(&mut self, x: f64, y: f64, vx: f64, vy: f64) {
        let radius = 1.05;
        for s in &mut self.shards {
            if s.pinned {
                continue;
            }
            let dx = s.pos[0] - x;
            let dy = s.pos[1] - y;
            let d = dx.hypot(dy);
            if d < radius {
                let falloff = 1.0 - d / radius;
                let nx = if d > 1e-4 { dx / d } else { 0.0 };
                let ny = if d > 1e-4 { dy / d } else { 1.0 };
                s.vel[0] += (vx + nx * 3.8) * falloff;
                s.vel[1] += (vy + ny * 3.8) * falloff;
                s.omega += (nx * vy - ny * vx) * 0.6 * falloff;
            }
        }
    }

    /// Fraction of bonds broken (`0.0..=1.0`).
    #[must_use]
    pub fn broken_fraction(&self) -> f64 {
        if self.bonds.is_empty() {
            0.0
        } else {
            self.broken_count as f64 / self.bonds.len() as f64
        }
    }

    /// Advances cohesive bonds, fracture breaking, plastic yielding, and shard rigid dynamics.
    pub fn step(&mut self, dt: f64) {
        self.time += dt;
        let stiffness = 135.0;
        let gravity = -6.0;

        // Apply external loading depending on scenario.
        match self.mode {
            LoadMode::ImpactDrop => {
                self.striker[2] += gravity * dt;
                self.striker[1] += self.striker[2] * dt;
                let [sx, sy, svy, sr] = self.striker;
                for s in &mut self.shards {
                    if s.pinned {
                        continue;
                    }
                    let dx = s.pos[0] - sx;
                    let dy = s.pos[1] - sy;
                    let d = dx.hypot(dy);
                    if d < sr + 0.34 && d > 1e-6 {
                        let push = (sr + 0.34 - d) * 38.0;
                        s.vel[0] += (dx / d) * push * dt * 2.5;
                        s.vel[1] += ((dy / d) * push + svy * 1.4) * dt * 2.5;
                        self.striker[2] *= 0.985;
                    }
                }
                if self.striker[1] < 0.55 {
                    self.striker[1] = 0.55;
                    self.striker[2] = self.striker[2].abs() * 0.25;
                }
            }
            LoadMode::SidewaysShear => {
                for s in &mut self.shards {
                    if s.pos[1] > 1.55 {
                        s.vel[0] += 8.5 * dt;
                    }
                }
            }
            LoadMode::ThreePointBend => {
                for s in &mut self.shards {
                    if !s.pinned && s.pos[0].abs() < 0.65 && s.pos[1] > 1.75 {
                        s.vel[1] -= 9.5 * dt;
                    }
                }
            }
            LoadMode::TensilePull | LoadMode::NotchedPlate => {
                let pull = if self.mode == LoadMode::NotchedPlate {
                    6.8
                } else {
                    5.5
                };
                for s in &mut self.shards {
                    if !s.pinned && s.pos[0] > 1.35 {
                        s.vel[0] += pull * dt;
                    }
                }
            }
            LoadMode::ShatterDrop => {
                // Free-falling body breaks under impact recoil against the floor.
                for s in &mut self.shards {
                    if !s.pinned && s.pos[1] < 0.24 {
                        s.vel[1] += 5.5 * dt;
                        s.vel[0] += s.pos[0] * 4.2 * dt;
                    }
                }
            }
        }

        // Evaluate bond tension & sideways shear forces and break overloaded bonds.
        let yield_mult = 1.0 + self.ductility * 1.1;
        let break_thresh = self.strength * yield_mult;
        for bond in &mut self.bonds {
            if !bond.intact {
                continue;
            }
            let a = &self.shards[bond.a];
            let b = &self.shards[bond.b];
            let rest_len = bond.rest[0].hypot(bond.rest[1]).max(1e-5);
            let rx = bond.rest[0] / rest_len;
            let ry = bond.rest[1] / rest_len;
            let tx = -ry;
            let ty = rx;

            let dx = (b.pos[0] - a.pos[0]) - bond.rest[0];
            let dy = (b.pos[1] - a.pos[1]) - bond.rest[1];
            let normal_ext = dx * rx + dy * ry;
            let shear_ext = (dx * tx + dy * ty).abs();
            // Mixed-mode von Mises equivalent deformation.
            let eq = (normal_ext * normal_ext + 3.0 * shear_ext * shear_ext).sqrt();
            let ratio = eq / break_thresh;
            bond.stress_ratio = ratio;
            bond.shear_share = if eq > 1e-6 {
                (3.0 * shear_ext * shear_ext / (eq * eq)).clamp(0.0, 1.0)
            } else {
                0.0
            };

            // Ductile plastic yielding shifts the bond rest vector before snapping.
            if self.ductility > 0.08 && ratio > 0.55 && ratio < 1.0 {
                let flow = 0.028 * self.ductility;
                bond.rest[0] += dx * flow;
                bond.rest[1] += dy * flow;
                self.shards[bond.a].plastic_strain =
                    (self.shards[bond.a].plastic_strain + flow * 0.8).min(1.0);
                self.shards[bond.b].plastic_strain =
                    (self.shards[bond.b].plastic_strain + flow * 0.8).min(1.0);
            }

            let damage =
                0.5 * (self.shards[bond.a].plastic_strain + self.shards[bond.b].plastic_strain);
            if ratio >= 1.0 || damage >= 0.45 {
                bond.intact = false;
                self.broken_count += 1;
                // Release small elastic recoil impulse perpendicular/tangential to the snap.
                let kick = 0.35 * (1.0 - 0.45 * self.ductility);
                if !self.shards[bond.a].pinned {
                    self.shards[bond.a].omega -= kick * (dy * rx - dx * ry).signum();
                }
                if !self.shards[bond.b].pinned {
                    self.shards[bond.b].omega += kick * (dy * rx - dx * ry).signum();
                }
                continue;
            }

            let fx = dx * stiffness;
            let fy = dy * stiffness;
            if !self.shards[bond.a].pinned {
                self.shards[bond.a].vel[0] += fx * dt;
                self.shards[bond.a].vel[1] += fy * dt;
            }
            if !self.shards[bond.b].pinned {
                self.shards[bond.b].vel[0] -= fx * dt;
                self.shards[bond.b].vel[1] -= fy * dt;
            }
        }

        // Integrate shard motion + floor bounce.
        for s in &mut self.shards {
            if s.pinned {
                s.vel = [0.0, 0.0];
                continue;
            }
            s.vel[1] += gravity * 0.45 * dt;
            s.vel[0] *= 0.988;
            s.vel[1] *= 0.988;
            s.omega *= 0.97;
            s.pos[0] += s.vel[0] * dt;
            s.pos[1] += s.vel[1] * dt;
            s.angle = (s.angle + s.omega * dt).rem_euclid(2.0 * PI);
            if s.pos[1] < 0.05 {
                s.pos[1] = 0.05;
                s.vel[1] = s.vel[1].abs() * 0.25;
                s.vel[0] *= 0.85;
            }
        }
    }
}
