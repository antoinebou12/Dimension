//! Newton restitution and paintable spatial restitution maps (`e(x, y)`).
//!
//! Models bouncing rigid balls against a floor whose coefficient of restitution `e` varies across
//! space, comparing simulated rebound heights `h_n` against the analytic formula `h_0 * e^(2n)`.
//!
//! Zero external dependencies.

/// 2D grid storing local coefficients of restitution `e in [0, 0.99]`.
#[derive(Debug, Clone)]
pub struct RestitutionMap {
    /// Horizontal cells across the arena.
    pub cols: usize,
    /// Vertical cells (for texture export and future 2D pads).
    pub rows: usize,
    /// Row-major restitution values in `[0, 0.99]`.
    pub values: Vec<f64>,
}

impl RestitutionMap {
    /// Creates a preset restitution map (`"zones"`, `"checker"`, `"gradient"`, or `"target"`).
    #[must_use]
    pub fn new_preset(name: &str, cols: usize, rows: usize) -> Self {
        let cols = cols.clamp(8, 96);
        let rows = rows.clamp(1, 24);
        let mut values = vec![0.6; cols * rows];
        for r in 0..rows {
            for c in 0..cols {
                let u = (c as f64 + 0.5) / cols as f64;
                let e = match name {
                    "checker" => {
                        let a = (c / (cols / 8).max(1)) % 2;
                        let b = (r / (rows / 4).max(1)) % 2;
                        if (a + b).is_multiple_of(2) {
                            0.90
                        } else {
                            0.25
                        }
                    }
                    "gradient" => 0.12 + 0.83 * u,
                    "target" => {
                        let d = (u - 0.5).abs() * 2.0;
                        if d < 0.22 {
                            0.94
                        } else if d < 0.52 {
                            0.65
                        } else {
                            0.20
                        }
                    }
                    _ => {
                        // Four distinct material zones: Rubber / Steel / Wood / Clay.
                        if u < 0.25 {
                            0.92
                        } else if u < 0.50 {
                            0.78
                        } else if u < 0.75 {
                            0.55
                        } else {
                            0.10
                        }
                    }
                };
                values[r * cols + c] = e;
            }
        }
        Self { cols, rows, values }
    }

    /// Samples the map at normalized coordinates `(u, v) in [0, 1]^2`.
    #[must_use]
    pub fn sample(&self, u: f64, v: f64) -> f64 {
        let cx = ((u.clamp(0.0, 0.9999)) * self.cols as f64) as usize;
        let ry = ((v.clamp(0.0, 0.9999)) * self.rows as f64) as usize;
        self.values[ry * self.cols + cx]
    }

    /// Paints a circular brush of restitution `e` onto the map at normalized `(u, v)`.
    pub fn paint(&mut self, u: f64, v: f64, radius: f64, e: f64) {
        let val = e.clamp(0.0, 0.98);
        let rad = radius.clamp(0.02, 0.4);
        for r in 0..self.rows {
            let cy = (r as f64 + 0.5) / self.rows as f64;
            for c in 0..self.cols {
                let cx = (c as f64 + 0.5) / self.cols as f64;
                if (cx - u).hypot(cy - v) <= rad || (cx - u).abs() <= rad && self.rows == 1 {
                    self.values[r * self.cols + c] = val;
                }
            }
        }
    }
}

/// One bouncing ball tracked inside [`RestitutionWorld`].
#[derive(Debug, Clone)]
pub struct BounceBall {
    /// Position `(x, y)` in meters (`x in [0, 8]`, `y >= radius`).
    pub pos: [f64; 2],
    /// Velocity `(vx, vy)` in m/s.
    pub vel: [f64; 2],
    /// Radius in meters.
    pub radius: f64,
    /// Number of floor impacts so far.
    pub bounces: u32,
    /// Most recent restitution coefficient sampled from the map.
    pub last_e: f64,
    /// Remaining mechanical energy as a fraction of initial energy (`0..=1`).
    pub energy_ratio: f64,
    /// Initial mechanical energy per unit mass (`g * h_0 + 0.5 * v_0^2`).
    pub initial_energy: f64,
    /// Short trail of recent positions for drawing arcs.
    pub trail: Vec<[f64; 2]>,
}

/// 2D arena with bouncing balls over a paintable spatial restitution map.
#[derive(Debug, Clone)]
pub struct RestitutionWorld {
    /// Arena width in meters.
    pub width: f64,
    /// Arena height in meters.
    pub height: f64,
    /// Floor restitution map sampled at impact `u = x / width`.
    pub map: RestitutionMap,
    /// Active balls.
    pub balls: Vec<BounceBall>,
    /// Downward gravity magnitude (m/s^2).
    pub gravity: f64,
    /// Elapsed simulation time in seconds.
    pub time: f64,
}

impl RestitutionWorld {
    /// Creates a new arena populated with 4 balls dropped over the preset map.
    #[must_use]
    pub fn new(preset: &str) -> Self {
        let mut world = Self {
            width: 8.0,
            height: 4.2,
            map: RestitutionMap::new_preset(preset, 64, 1),
            balls: Vec::new(),
            gravity: 9.81,
            time: 0.0,
        };
        world.drop_row();
        world
    }

    /// Drops 4 balls evenly across the 4 material zones.
    pub fn drop_row(&mut self) {
        self.balls.clear();
        for i in 0..4 {
            let x = (i as f64 + 0.5) * (self.width / 4.0);
            self.launch_ball(x, 3.4, 0.0, 0.0);
        }
    }

    /// Spawns a new ball at `(x, y)` with initial velocity `(vx, vy)` (capped at 16 balls).
    pub fn launch_ball(&mut self, x: f64, y: f64, vx: f64, vy: f64) {
        if self.balls.len() >= 16 {
            self.balls.remove(0);
        }
        let r = 0.22;
        let px = x.clamp(r, self.width - r);
        let py = y.clamp(r + 0.1, self.height - r);
        let e0 = (self.gravity * (py - r) + 0.5 * (vx * vx + vy * vy)).max(1e-4);
        let last_e = self.map.sample(px / self.width, 0.5);
        self.balls.push(BounceBall {
            pos: [px, py],
            vel: [vx, vy],
            radius: r,
            bounces: 0,
            last_e,
            energy_ratio: 1.0,
            initial_energy: e0,
            trail: vec![[px, py]],
        });
    }

    /// Advances all balls by `dt` seconds using semi-implicit Euler + map-sampled restitution.
    pub fn step(&mut self, dt: f64) {
        let h = dt.clamp(0.001, 0.02);
        self.time += h;
        let g = self.gravity;
        for b in &mut self.balls {
            b.vel[1] -= g * h;
            b.pos[0] += b.vel[0] * h;
            b.pos[1] += b.vel[1] * h;

            // Side wall bounces.
            if b.pos[0] < b.radius {
                b.pos[0] = b.radius;
                b.vel[0] = b.vel[0].abs() * 0.85;
            } else if b.pos[0] > self.width - b.radius {
                b.pos[0] = self.width - b.radius;
                b.vel[0] = -b.vel[0].abs() * 0.85;
            }

            // Floor bounce using local restitution map sample.
            if b.pos[1] <= b.radius {
                b.pos[1] = b.radius;
                if b.vel[1] < 0.0 {
                    let e = self.map.sample(b.pos[0] / self.width, 0.5);
                    b.last_e = e;
                    let v_rebound = -e * b.vel[1];
                    if v_rebound < 0.08 || e <= 0.001 {
                        b.vel[1] = 0.0;
                        b.vel[0] *= 0.85;
                    } else {
                        b.vel[1] = v_rebound;
                        b.bounces += 1;
                    }
                }
            }

            let energy =
                g * (b.pos[1] - b.radius) + 0.5 * (b.vel[0] * b.vel[0] + b.vel[1] * b.vel[1]);
            b.energy_ratio = (energy / b.initial_energy).clamp(0.0, 1.0);
            if b.trail.len() >= 36 {
                b.trail.remove(0);
            }
            b.trail.push(b.pos);
        }
    }
}

/// Analytic peak rebound heights `h_n = h_0 * e^(2n)` for `n = 0..count`.
#[must_use]
pub fn theoretical_heights(h0: f64, e: f64, count: usize) -> Vec<f64> {
    let e2 = e.clamp(0.0, 1.0).powi(2);
    let mut h = h0.max(0.0);
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        out.push(h);
        h *= e2;
    }
    out
}
