//! Splashing water in 3D using Particle-in-Cell (PIC) and Fluid-Implicit-Particle (FLIP).
//!
//! Particles carry position and velocity without numerical blurring; a 3D staggered MAC grid
//! enforces incompressibility with SOR pressure projection and drift compensation. Blending
//! between the new grid velocity (PIC) and the grid velocity delta (FLIP) trades calmness
//! against lively splashes.
//!
//! Sources:
//! - Zhu and Bridson, "Animating Sand as a Fluid", SIGGRAPH 2005.
//! - Muller, "Ten Minute Physics 18: How to write a FLIP water simulator".

/// A 3D tank of incompressible FLIP/PIC water with 1-cell solid walls.
#[derive(Debug, Clone)]
pub struct FlipWater3 {
    nx: usize,
    ny: usize,
    nz: usize,
    cell: f32,
    /// Particle positions in meters.
    pub positions: Vec<[f32; 3]>,
    /// Particle velocities in m/s.
    pub velocities: Vec<[f32; 3]>,
    /// Velocity in `+x` on the `-x` face of each cell.
    pub u: Vec<f32>,
    /// Velocity in `+y` on the `-y` face of each cell.
    pub v: Vec<f32>,
    /// Velocity in `+z` on the `-z` face of each cell.
    pub w: Vec<f32>,
    /// Pressure in speed units (`0` in air).
    pub pressure: Vec<f32>,
    /// Gravity vector in m/s^2.
    pub gravity: [f32; 3],
    /// FLIP blend ratio: `0` is pure PIC, `1` is pure FLIP.
    pub flip: f32,
    /// Successive over-relaxation factor in `[1, 1.9]`.
    pub over_relaxation: f32,
    /// Drift compensation push-out factor for overcrowded cells.
    pub firmness: f32,
    /// Number of particle push-apart sweeps per step.
    pub rounds_apart: usize,
    old_u: Vec<f32>,
    old_v: Vec<f32>,
    old_w: Vec<f32>,
    share_u: Vec<f32>,
    share_v: Vec<f32>,
    share_w: Vec<f32>,
    crowd: Vec<f32>,
    water: Vec<(u32, f32)>,
    outflow: Vec<f32>,
    starts: Vec<u32>,
    places: Vec<u32>,
    sorted: Vec<[f32; 3]>,
}

#[inline]
const fn idx3(x: usize, y: usize, z: usize, nx: usize, ny: usize) -> usize {
    (z * ny + y) * nx + x
}

#[inline]
fn corners3(x: f32, y: f32, z: f32, nx: usize, ny: usize, nz: usize) -> ([usize; 3], [f32; 8]) {
    let cx = x.clamp(0.0, (nx - 2) as f32);
    let cy = y.clamp(0.0, (ny - 2) as f32);
    let cz = z.clamp(0.0, (nz - 2) as f32);
    let ix = cx as usize;
    let iy = cy as usize;
    let iz = cz as usize;
    let sx = cx - ix as f32;
    let sy = cy - iy as f32;
    let sz = cz - iz as f32;
    let (mx, my, mz) = (1.0 - sx, 1.0 - sy, 1.0 - sz);
    let w = [
        mx * my * mz,
        sx * my * mz,
        mx * sy * mz,
        sx * sy * mz,
        mx * my * sz,
        sx * my * sz,
        mx * sy * sz,
        sx * sy * sz,
    ];
    ([ix, iy, iz], w)
}

#[inline]
fn write3(
    grid: &mut [f32],
    nx: usize,
    ny: usize,
    ([ix, iy, iz], w): ([usize; 3], [f32; 8]),
    val: f32,
) {
    let z0 = iz * ny;
    let z1 = z0 + ny;
    let r00 = (z0 + iy) * nx + ix;
    let r10 = (z0 + iy + 1) * nx + ix;
    let r01 = (z1 + iy) * nx + ix;
    let r11 = (z1 + iy + 1) * nx + ix;
    grid[r00] += w[0] * val;
    grid[r00 + 1] += w[1] * val;
    grid[r10] += w[2] * val;
    grid[r10 + 1] += w[3] * val;
    grid[r01] += w[4] * val;
    grid[r01 + 1] += w[5] * val;
    grid[r11] += w[6] * val;
    grid[r11 + 1] += w[7] * val;
}

#[inline]
fn read3(grid: &[f32], nx: usize, ny: usize, ([ix, iy, iz], w): ([usize; 3], [f32; 8])) -> f32 {
    let z0 = iz * ny;
    let z1 = z0 + ny;
    let r00 = (z0 + iy) * nx + ix;
    let r10 = (z0 + iy + 1) * nx + ix;
    let r01 = (z1 + iy) * nx + ix;
    let r11 = (z1 + iy + 1) * nx + ix;
    w[0] * grid[r00]
        + w[1] * grid[r00 + 1]
        + w[2] * grid[r10]
        + w[3] * grid[r10 + 1]
        + w[4] * grid[r01]
        + w[5] * grid[r01 + 1]
        + w[6] * grid[r11]
        + w[7] * grid[r11 + 1]
}

fn reorder3(values: &mut Vec<[f32; 3]>, spare: &mut Vec<[f32; 3]>, places: &[u32]) {
    spare.resize(values.len(), [0.0; 3]);
    for (v, &p) in values.iter().zip(places) {
        spare[p as usize] = *v;
    }
    std::mem::swap(values, spare);
}

impl FlipWater3 {
    /// Creates an empty 3D tank with 1-cell solid walls around the interior.
    ///
    /// # Panics
    ///
    /// Panics if any dimension is `<= 2` or `cell <= 0.0`.
    #[must_use]
    pub fn new(nx: usize, ny: usize, nz: usize, cell: f32) -> Self {
        assert!(nx > 2 && ny > 2 && nz > 2, "walls need two cells per axis");
        assert!(cell > 0.0, "cell size must be positive");
        let empty = vec![0.0; nx * ny * nz];
        Self {
            nx,
            ny,
            nz,
            cell,
            positions: Vec::new(),
            velocities: Vec::new(),
            u: empty.clone(),
            v: empty.clone(),
            w: empty.clone(),
            pressure: empty.clone(),
            gravity: [0.0, -9.81, 0.0],
            flip: 0.95,
            over_relaxation: 1.75,
            firmness: 0.12,
            rounds_apart: 2,
            old_u: empty.clone(),
            old_v: empty.clone(),
            old_w: empty.clone(),
            share_u: empty.clone(),
            share_v: empty.clone(),
            share_w: empty.clone(),
            crowd: empty,
            water: Vec::new(),
            outflow: Vec::new(),
            starts: Vec::new(),
            places: Vec::new(),
            sorted: Vec::new(),
        }
    }

    /// Fills an axis-aligned box with particles at rest (2x2x2 per cell).
    pub fn fill(&mut self, min: [f32; 3], max: [f32; 3]) {
        let spacing = 0.5 * self.cell;
        let count = [0, 1, 2].map(|k| ((max[k] - min[k]) / spacing).round().max(0.0) as usize);
        for iz in 0..count[2] {
            for iy in 0..count[1] {
                for ix in 0..count[0] {
                    self.positions.push([
                        min[0] + (ix as f32 + 0.5) * spacing,
                        min[1] + (iy as f32 + 0.5) * spacing,
                        min[2] + (iz as f32 + 0.5) * spacing,
                    ]);
                    self.velocities.push([0.0; 3]);
                }
            }
        }
    }

    /// Adds velocity to particles within `radius` of `center`.
    pub fn stir(&mut self, center: [f32; 3], radius: f32, vel: [f32; 3]) {
        let r = radius.max(1e-6);
        for (p, v) in self.positions.iter().zip(&mut self.velocities) {
            let d = [p[0] - center[0], p[1] - center[1], p[2] - center[2]];
            let dist = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            let share = (1.0 - dist / r).max(0.0);
            if share > 0.0 {
                for k in 0..3 {
                    v[k] += share * (vel[k] - v[k]);
                }
            }
        }
    }

    /// Advances the water by `dt` seconds with `rounds` pressure solver iterations.
    pub fn step(&mut self, dt: f32, rounds: usize) {
        self.move_particles(dt);
        self.sort_particles();
        for _ in 0..self.rounds_apart {
            self.keep_apart();
        }
        self.write_grid();
        self.solve_pressure(dt, rounds);
        self.read_grid();
    }

    /// Integrates particle positions under gravity and keeps them inside the tank.
    pub fn move_particles(&mut self, dt: f32) {
        for (x, v) in self.positions.iter_mut().zip(&mut self.velocities) {
            for k in 0..3 {
                v[k] += dt * self.gravity[k];
                x[k] += dt * v[k];
            }
        }
        self.keep_inside();
    }

    fn keep_inside(&mut self) {
        let low = 1.25 * self.cell;
        let high = [self.nx, self.ny, self.nz].map(|n| (n as f32 - 1.25) * self.cell);
        for (x, v) in self.positions.iter_mut().zip(&mut self.velocities) {
            for k in 0..3 {
                let clamped = x[k].clamp(low, high[k]);
                if clamped != x[k] {
                    x[k] = clamped;
                    v[k] = 0.0;
                }
            }
        }
    }

    fn sort_particles(&mut self) {
        let (nx, ny, nz) = (self.nx, self.ny, self.nz);
        let scale = 1.0 / self.cell;
        self.starts.clear();
        self.starts.resize(nx * ny * nz + 1, 0);
        self.places.clear();
        for x in &self.positions {
            let ix = ((x[0] * scale) as usize).min(nx - 1);
            let iy = ((x[1] * scale) as usize).min(ny - 1);
            let iz = ((x[2] * scale) as usize).min(nz - 1);
            let c = idx3(ix, iy, iz, nx, ny);
            self.places.push(c as u32);
            self.starts[c] += 1;
        }
        let mut end = 0;
        for s in &mut self.starts {
            end += *s;
            *s = end;
        }
        for place in self.places.iter_mut().rev() {
            let s = &mut self.starts[*place as usize];
            *s -= 1;
            *place = *s;
        }
        reorder3(&mut self.positions, &mut self.sorted, &self.places);
        reorder3(&mut self.velocities, &mut self.sorted, &self.places);
    }

    fn keep_apart(&mut self) {
        let wanted = 0.5 * self.cell;
        let wanted_sq = wanted * wanted;
        let (nx, ny, nz) = (self.nx, self.ny, self.nz);
        for z in 1..nz - 1 {
            for y in 1..ny - 1 {
                for x in 1..nx - 1 {
                    let cell = idx3(x, y, z, nx, ny);
                    let start_i = self.starts[cell] as usize;
                    let end_i = self.starts[cell + 1] as usize;
                    for i in start_i..end_i {
                        for dz in 0..=1 {
                            let z2 = z + dz;
                            let dy_start = if dz == 0 { 0 } else { -1 };
                            for dy in dy_start..=1 {
                                let y2 = (y as isize + dy) as usize;
                                let dx_start = if dz == 0 && dy == 0 { 0 } else { -1 };
                                for dx in dx_start..=1 {
                                    let x2 = (x as isize + dx) as usize;
                                    let other = idx3(x2, y2, z2, nx, ny);
                                    let j_start = if other == cell {
                                        i + 1
                                    } else {
                                        self.starts[other] as usize
                                    };
                                    let j_end = self.starts[other + 1] as usize;
                                    for j in j_start..j_end {
                                        let a = self.positions[i];
                                        let b = self.positions[j];
                                        let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                                        let sq = d[0] * d[0] + d[1] * d[1] + d[2] * d[2];
                                        if sq >= wanted_sq || sq <= 1e-12 {
                                            continue;
                                        }
                                        let dist = sq.sqrt();
                                        let half = 0.5 * (wanted - dist) / dist;
                                        self.positions[i] = [
                                            a[0] - half * d[0],
                                            a[1] - half * d[1],
                                            a[2] - half * d[2],
                                        ];
                                        self.positions[j] = [
                                            b[0] + half * d[0],
                                            b[1] + half * d[1],
                                            b[2] + half * d[2],
                                        ];
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
        self.keep_inside();
    }

    /// Transfers particle velocities onto staggered MAC faces and marks wet cells.
    pub fn write_grid(&mut self) {
        let (nx, ny, nz) = (self.nx, self.ny, self.nz);
        let scale = 1.0 / self.cell;
        let len = nx * ny * nz;
        for buf in [
            &mut self.u,
            &mut self.v,
            &mut self.w,
            &mut self.share_u,
            &mut self.share_v,
            &mut self.share_w,
            &mut self.crowd,
            &mut self.outflow,
        ] {
            buf.clear();
            buf.resize(len, 0.0);
        }

        for (p, vel) in self.positions.iter().zip(&self.velocities) {
            let [x, y, z] = p.map(|c| c * scale);
            let cu = corners3(x, y - 0.5, z - 0.5, nx, ny, nz);
            write3(&mut self.u, nx, ny, cu, vel[0]);
            write3(&mut self.share_u, nx, ny, cu, 1.0);

            let cv = corners3(x - 0.5, y, z - 0.5, nx, ny, nz);
            write3(&mut self.v, nx, ny, cv, vel[1]);
            write3(&mut self.share_v, nx, ny, cv, 1.0);

            let cw = corners3(x - 0.5, y - 0.5, z, nx, ny, nz);
            write3(&mut self.w, nx, ny, cw, vel[2]);
            write3(&mut self.share_w, nx, ny, cw, 1.0);

            let cc = corners3(x - 0.5, y - 0.5, z - 0.5, nx, ny, nz);
            write3(&mut self.crowd, nx, ny, cc, 0.125);

            let ix = (x as usize).clamp(1, nx - 2);
            let iy = (y as usize).clamp(1, ny - 2);
            let iz = (z as usize).clamp(1, nz - 2);
            self.outflow[idx3(ix, iy, iz, nx, ny)] = 1.0;
        }

        for (speeds, shares) in [
            (&mut self.u, &self.share_u),
            (&mut self.v, &self.share_v),
            (&mut self.w, &self.share_w),
        ] {
            for (s, &wt) in speeds.iter_mut().zip(shares) {
                if wt > 0.0 {
                    *s /= wt;
                }
            }
        }

        self.water.clear();
        for z in 1..nz - 1 {
            for y in 1..ny - 1 {
                for x in 1..nx - 1 {
                    let i = idx3(x, y, z, nx, ny);
                    if self.outflow[i] > 0.0 {
                        let open = 6
                            - usize::from(x == 1)
                            - usize::from(x + 2 == nx)
                            - usize::from(y == 1)
                            - usize::from(y + 2 == ny)
                            - usize::from(z == 1)
                            - usize::from(z + 2 == nz);
                        self.water.push((i as u32, open as f32));
                    } else {
                        self.pressure[i] = 0.0;
                    }
                }
            }
        }

        self.stop_at_walls();
        self.old_u.copy_from_slice(&self.u);
        self.old_v.copy_from_slice(&self.v);
        self.old_w.copy_from_slice(&self.w);
    }

    /// Solves the 3D Poisson pressure system using SOR over active wet cells.
    pub fn solve_pressure(&mut self, dt: f32, rounds: usize) {
        let (nx, ny, _) = (self.nx, self.ny, self.nz);
        let slice = nx * ny;
        self.stop_at_walls();
        let push = self.firmness * self.cell / dt.max(1e-9);
        self.outflow.clear();
        for &(i, _) in &self.water {
            let i = i as usize;
            let div = (self.u[i + 1] - self.u[i])
                + (self.v[i + nx] - self.v[i])
                + (self.w[i + slice] - self.w[i]);
            self.outflow
                .push(div - push * (self.crowd[i] - 1.0).max(0.0));
        }

        // Rescale warm-started pressure if it worsens the residual energy.
        let (mut work, mut size) = (0.0_f32, 0.0_f32);
        for (&(i, open), &out) in self.water.iter().zip(&self.outflow) {
            let i = i as usize;
            let p = &self.pressure;
            let sum = p[i - 1] + p[i + 1] + p[i - nx] + p[i + nx] + p[i - slice] + p[i + slice];
            work -= p[i] * out;
            size += p[i] * (open * p[i] - sum);
        }
        if size > 2.0 * work {
            let scale = (work / size).max(0.0);
            for p in &mut self.pressure {
                *p *= scale;
            }
        }

        let p = &mut self.pressure;
        for _ in 0..rounds {
            for (&(i, open), &out) in self.water.iter().zip(&self.outflow) {
                let i = i as usize;
                let sum = p[i - 1] + p[i + 1] + p[i - nx] + p[i + nx] + p[i - slice] + p[i + slice];
                p[i] += self.over_relaxation * ((sum - out) / open - p[i]);
            }
        }

        for z in 1..self.nz {
            for y in 1..self.ny {
                for x in 1..self.nx {
                    let i = idx3(x, y, z, nx, ny);
                    self.u[i] -= p[i] - p[i - 1];
                    self.v[i] -= p[i] - p[i - nx];
                    self.w[i] -= p[i] - p[i - slice];
                }
            }
        }
        self.stop_at_walls();
    }

    fn stop_at_walls(&mut self) {
        let (nx, ny, nz) = (self.nx, self.ny, self.nz);
        for z in 0..nz {
            for y in 0..ny {
                self.u[idx3(0, y, z, nx, ny)] = 0.0;
                self.u[idx3(1, y, z, nx, ny)] = 0.0;
                self.u[idx3(nx - 1, y, z, nx, ny)] = 0.0;
            }
        }
        for z in 0..nz {
            for x in 0..nx {
                self.v[idx3(x, 0, z, nx, ny)] = 0.0;
                self.v[idx3(x, 1, z, nx, ny)] = 0.0;
                self.v[idx3(x, ny - 1, z, nx, ny)] = 0.0;
            }
        }
        for y in 0..ny {
            for x in 0..nx {
                self.w[idx3(x, y, 0, nx, ny)] = 0.0;
                self.w[idx3(x, y, 1, nx, ny)] = 0.0;
                self.w[idx3(x, y, nz - 1, nx, ny)] = 0.0;
            }
        }
    }

    /// Reads the blended FLIP/PIC velocities back onto particles.
    pub fn read_grid(&mut self) {
        let (nx, ny, nz) = (self.nx, self.ny, self.nz);
        let scale = 1.0 / self.cell;
        for (p, vel) in self.positions.iter().zip(&mut self.velocities) {
            let [x, y, z] = p.map(|c| c * scale);
            let cu = corners3(x, y - 0.5, z - 0.5, nx, ny, nz);
            let cv = corners3(x - 0.5, y, z - 0.5, nx, ny, nz);
            let cw = corners3(x - 0.5, y - 0.5, z, nx, ny, nz);
            let new = [
                read3(&self.u, nx, ny, cu),
                read3(&self.v, nx, ny, cv),
                read3(&self.w, nx, ny, cw),
            ];
            let old = [
                read3(&self.old_u, nx, ny, cu),
                read3(&self.old_v, nx, ny, cv),
                read3(&self.old_w, nx, ny, cw),
            ];
            for k in 0..3 {
                vel[k] = new[k] + self.flip * (vel[k] - old[k]);
            }
        }
    }

    /// Largest normalized divergence across wet cells.
    #[must_use]
    pub fn largest_divergence(&self) -> f32 {
        let (nx, ny) = (self.nx, self.ny);
        let slice = nx * ny;
        self.water
            .iter()
            .map(|&(i, _)| {
                let i = i as usize;
                ((self.u[i + 1] - self.u[i])
                    + (self.v[i + nx] - self.v[i])
                    + (self.w[i + slice] - self.w[i]))
                    .abs()
            })
            .fold(0.0_f32, f32::max)
            / self.cell
    }

    /// Number of interior cells currently containing water.
    #[must_use]
    pub fn wet_cells(&self) -> usize {
        self.water.len()
    }

    /// Kinetic and potential energy per kilogram of water.
    #[must_use]
    pub fn energy(&self) -> [f32; 2] {
        let n = self.positions.len().max(1) as f32;
        let ke: f32 = self
            .velocities
            .iter()
            .map(|v| 0.5 * (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]))
            .sum();
        let pe: f32 = self
            .positions
            .iter()
            .map(|p| -self.gravity[1] * (p[1] - self.cell))
            .sum();
        [ke / n, pe / n]
    }

    /// Tank dimensions in cells including walls.
    #[must_use]
    pub const fn size(&self) -> [usize; 3] {
        [self.nx, self.ny, self.nz]
    }
}
