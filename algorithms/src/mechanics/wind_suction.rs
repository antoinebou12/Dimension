//! Coupled turbulent wind field (flag + rigid blocks) and elastomeric suction cup physics.
//!
//! Zero external dependencies.

use std::f64::consts::PI;

/// One sliding/tumbling block inside [`WindWorld`].
#[derive(Debug, Clone)]
pub struct WindBlock {
    /// Center position `[x, y]`.
    pub pos: [f64; 2],
    /// Velocity `[vx, vy]`.
    pub vel: [f64; 2],
    /// Half-extents `[hx, hy]`.
    pub half: [f64; 2],
    /// Mass in kg.
    pub mass: f64,
    /// Aerodynamic drag coefficient `C_d`.
    pub drag_coeff: f64,
    /// Display tint index.
    pub label: &'static str,
}

/// One node of the coupled waving cloth ribbon inside [`WindWorld`].
#[derive(Debug, Clone, Copy)]
pub struct FlagNode {
    /// Position `[x, y]`.
    pub pos: [f64; 2],
    /// Velocity `[vx, vy]`.
    pub vel: [f64; 2],
    /// True for pinned flagpole nodes.
    pub pinned: bool,
}

/// Coupled wind field driving a tethered XPBD flag ribbon and three free rigid blocks.
#[derive(Debug, Clone)]
pub struct WindWorld {
    /// Mean horizontal wind speed `U_0` (m/s).
    pub wind_speed: f64,
    /// Sinusoidal gust amplitude (m/s).
    pub gustiness: f64,
    /// Air density `rho` (kg/m^3, ~1.225 at sea level).
    pub air_density: f64,
    /// Flag ribbon nodes pinned to the pole on the left.
    pub flag: Vec<FlagNode>,
    /// Rigid blocks pushed by aerodynamic drag.
    pub blocks: Vec<WindBlock>,
    /// Rest length between consecutive flag nodes.
    pub link_len: f64,
    /// Elapsed simulation time (seconds).
    pub time: f64,
}

impl WindWorld {
    /// Creates a default wind tunnel scene with a flag and light/medium/heavy blocks.
    #[must_use]
    pub fn new() -> Self {
        let mut w = Self {
            wind_speed: 6.5,
            gustiness: 2.4,
            air_density: 1.225,
            flag: Vec::new(),
            blocks: Vec::new(),
            link_len: 0.24,
            time: 0.0,
        };
        w.reset();
        w
    }

    /// Resets flag and blocks to starting coordinates.
    pub fn reset(&mut self) {
        self.time = 0.0;
        self.flag = (0..12)
            .map(|i| FlagNode {
                pos: [-2.6 + i as f64 * self.link_len, 2.75 - i as f64 * 0.03],
                vel: [0.0, 0.0],
                pinned: i == 0,
            })
            .collect();
        self.blocks = vec![
            WindBlock {
                pos: [-1.4, 0.30],
                vel: [0.0, 0.0],
                half: [0.28, 0.30],
                mass: 0.55,
                drag_coeff: 1.35,
                label: "Foam",
            },
            WindBlock {
                pos: [-0.2, 0.34],
                vel: [0.0, 0.0],
                half: [0.34, 0.34],
                mass: 1.4,
                drag_coeff: 1.05,
                label: "Wood",
            },
            WindBlock {
                pos: [1.1, 0.36],
                vel: [0.0, 0.0],
                half: [0.36, 0.36],
                mass: 4.5,
                drag_coeff: 0.85,
                label: "Steel",
            },
        ];
    }

    /// Samples wind velocity `[wx, wy]` at `(x, y)` and current time.
    #[must_use]
    pub fn sample_wind(&self, x: f64, y: f64) -> [f64; 2] {
        let t = self.time;
        let gust = self.gustiness * (2.2 * t + 0.7 * y - 0.35 * x).sin();
        let swirl = 0.55 * self.gustiness * (1.4 * x - 2.6 * t).cos();
        [self.wind_speed + gust, swirl]
    }

    /// Advances flag ribbon, rigid blocks, and aerodynamic drag coupling by `dt`.
    pub fn step(&mut self, dt: f64) {
        let h = dt.clamp(0.002, 0.025);
        self.time += h;
        let g = -9.81;

        // Flag cloth nodes.
        for i in 0..self.flag.len() {
            if self.flag[i].pinned {
                continue;
            }
            let w = self.sample_wind(self.flag[i].pos[0], self.flag[i].pos[1]);
            let rvx = w[0] - self.flag[i].vel[0];
            let rvy = w[1] - self.flag[i].vel[1];
            let rel = rvx.hypot(rvy);
            // Aerodynamic drag force on thin cloth patch.
            let drag = 0.16 * self.air_density * rel;
            self.flag[i].vel[0] += rvx * drag * h;
            self.flag[i].vel[1] += (rvy * drag + g * 0.42) * h;
            self.flag[i].vel[0] *= 0.96;
            self.flag[i].vel[1] *= 0.96;
            self.flag[i].pos[0] += self.flag[i].vel[0] * h;
            self.flag[i].pos[1] += self.flag[i].vel[1] * h;
        }
        // Distance constraint projection (8 iterations keeps flag crisp).
        for _ in 0..8 {
            for i in 0..(self.flag.len() - 1) {
                let a = self.flag[i];
                let b = self.flag[i + 1];
                let dx = b.pos[0] - a.pos[0];
                let dy = b.pos[1] - a.pos[1];
                let d = dx.hypot(dy).max(1e-9);
                let err = (d - self.link_len) / d;
                if a.pinned {
                    self.flag[i + 1].pos[0] -= err * dx;
                    self.flag[i + 1].pos[1] -= err * dy;
                } else {
                    self.flag[i].pos[0] += 0.5 * err * dx;
                    self.flag[i].pos[1] += 0.5 * err * dy;
                    self.flag[i + 1].pos[0] -= 0.5 * err * dx;
                    self.flag[i + 1].pos[1] -= 0.5 * err * dy;
                }
            }
        }

        // Rigid blocks on a rough floor.
        let t = self.time;
        let wind_speed = self.wind_speed;
        let gustiness = self.gustiness;
        let air_density = self.air_density;
        for b in &mut self.blocks {
            let gust = gustiness * (2.2 * t + 0.7 * b.pos[1] - 0.35 * b.pos[0]).sin();
            let swirl = 0.55 * gustiness * (1.4 * b.pos[0] - 2.6 * t).cos();
            let w = [wind_speed + gust, swirl];
            let rvx = w[0] - b.vel[0];
            let area = 2.0 * b.half[1];
            let f_drag = 0.5 * air_density * b.drag_coeff * area * rvx.abs() * rvx;
            let f_normal = b.mass * 9.81;
            let f_fric = 0.28 * f_normal;
            let net_fx = if b.vel[0].abs() < 0.01 && f_drag.abs() <= f_fric {
                0.0
            } else {
                let dir = if b.vel[0].abs() >= 0.01 {
                    b.vel[0].signum()
                } else {
                    f_drag.signum()
                };
                f_drag - dir * f_fric
            };
            b.vel[0] += (net_fx / b.mass) * h;
            b.vel[0] *= 0.99;
            b.pos[0] += b.vel[0] * h;
            if b.pos[0] > 3.55 {
                b.pos[0] = -3.4;
                b.vel[0] = 0.0;
            } else if b.pos[0] < -3.55 {
                b.pos[0] = 3.4;
                b.vel[0] = 0.0;
            }
        }
    }

    /// Horizontal reach of the flag tip from the flagpole (meters).
    #[must_use]
    pub fn flag_reach(&self) -> f64 {
        self.flag[self.flag.len() - 1].pos[0] - self.flag[0].pos[0]
    }
}

impl Default for WindWorld {
    fn default() -> Self {
        Self::new()
    }
}

/// Physical model of an elastomeric suction cup using Boyle's law pressure differential and rim peel.
#[derive(Debug, Clone, Copy)]
pub struct SuctionCupSim {
    /// Cup outer seal radius `R` (meters).
    pub radius: f64,
    /// Applied pull force `F_pull` (Newtons).
    pub pull_force: f64,
    /// Pull angle away from pure normal `theta` (degrees, `0` = straight pull, `90` = pure shear).
    pub peel_angle_deg: f64,
    /// Initial cavity vacuum fraction (`0` = atmospheric, `1` = full vacuum before stretching).
    pub vacuum_seal: f64,
    /// Elastomer-to-surface friction coefficient `mu`.
    pub friction_mu: f64,
    /// Whether the cup is currently attached (`false` after pop-off).
    pub attached: bool,
    /// Current cup dome stretch fraction (`0..=1`).
    pub stretch: f64,
}

/// Instantaneous suction force & seal integrity telemetry.
#[derive(Debug, Clone, Copy)]
pub struct SuctionState {
    /// Pressure difference `Delta P = P_atm - P_in` (kPa).
    pub delta_p_kpa: f64,
    /// Maximum normal suction holding force (N).
    pub hold_force_n: f64,
    /// Normal component of applied pull (N).
    pub normal_pull_n: f64,
    /// Tangential shear component of applied pull (N).
    pub shear_pull_n: f64,
    /// Effective peel-reduced holding capacity (N).
    pub effective_capacity_n: f64,
    /// Remaining seal safety margin `[0, 1]`.
    pub seal_integrity: f64,
    /// True when the suction cup stays sealed.
    pub attached: bool,
}

impl SuctionCupSim {
    /// Creates a standard 4 cm radius silicone suction cup.
    #[must_use]
    pub fn new() -> Self {
        Self {
            radius: 0.04,
            pull_force: 90.0,
            peel_angle_deg: 10.0,
            vacuum_seal: 0.78,
            friction_mu: 0.75,
            attached: true,
            stretch: 0.0,
        }
    }

    /// Evaluates Boyle's law cavity pressure, peel penalty, and pop-off condition.
    #[must_use]
    pub fn evaluate(&self) -> SuctionState {
        let p_atm = 101_325.0; // Pa
        let r = self.radius.clamp(0.015, 0.12);
        let area = PI * r * r;
        let theta = self.peel_angle_deg.clamp(0.0, 90.0).to_radians();
        let normal_pull = (self.pull_force.max(0.0)) * theta.cos();
        let shear_pull = (self.pull_force.max(0.0)) * theta.sin();

        // Boyle expansion lowers vacuum efficiency slightly as the dome stretches.
        let v_ratio = 1.0 + 0.35 * (normal_pull / (p_atm * area).max(1.0)).clamp(0.0, 1.5);
        let p_initial = p_atm * (1.0 - self.vacuum_seal.clamp(0.0, 0.99));
        let p_in = (p_initial / v_ratio).min(p_atm);
        let delta_p = (p_atm - p_in).max(0.0);
        let hold_force = delta_p * area;

        // Off-axis peel angle concentrates force on one edge of the elastomer lip.
        let peel_factor = 1.0 - 0.58 * theta.sin();
        let effective_normal_cap = hold_force * peel_factor;
        let avail_normal = (effective_normal_cap - normal_pull).max(0.0);
        let shear_cap = self.friction_mu * avail_normal + 0.15 * hold_force;

        let normal_ratio = if effective_normal_cap > 1e-4 {
            normal_pull / effective_normal_cap
        } else {
            2.0
        };
        let shear_ratio = if shear_cap > 1e-4 {
            shear_pull / shear_cap
        } else {
            2.0
        };
        let load_ratio = normal_ratio.max(shear_ratio);
        let still_attached = self.attached && load_ratio <= 1.0;

        SuctionState {
            delta_p_kpa: delta_p / 1000.0,
            hold_force_n: hold_force,
            normal_pull_n: normal_pull,
            shear_pull_n: shear_pull,
            effective_capacity_n: effective_normal_cap,
            seal_integrity: if still_attached {
                (1.0 - load_ratio).clamp(0.0, 1.0)
            } else {
                0.0
            },
            attached: still_attached,
        }
    }

    /// Updates dome stretch and pops off if overloaded.
    pub fn step(&mut self) -> SuctionState {
        let state = self.evaluate();
        if !state.attached {
            self.attached = false;
            self.stretch = 0.0;
        } else {
            self.stretch = (1.0 - state.seal_integrity) * 0.85;
        }
        state
    }

    /// Re-attaches and re-seals the suction cup.
    pub fn reattach(&mut self) {
        self.attached = true;
        self.stretch = 0.0;
    }
}

impl Default for SuctionCupSim {
    fn default() -> Self {
        Self::new()
    }
}
