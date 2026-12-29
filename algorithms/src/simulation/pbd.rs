//! Side-by-side PBD vs XPBD hanging-chain comparison.
//!
//! Demonstrates why classic Position-Based Dynamics (PBD) changes effective stiffness when the
//! iteration count or time step varies, while Extended PBD (XPBD) accumulates Lagrange multipliers
//! with scaled compliance `alpha / dt^2` and stays physically invariant.
//!
//! Macklin, Muller, Chentanez, *XPBD: Position-Based Simulation of Compliant Constrained Dynamics*, 2016.
//!
//! Zero external dependencies.

/// One node in a 2D hanging chain.
#[derive(Debug, Clone, Copy)]
pub struct ChainNode {
    /// Current position `[x, y]`.
    pub pos: [f64; 2],
    /// Previous position before the step.
    pub prev: [f64; 2],
    /// Velocity `[vx, vy]`.
    pub vel: [f64; 2],
    /// Inverse mass (`0` for pinned anchor).
    pub inv_mass: f64,
}

/// Side-by-side PBD and XPBD chain simulation with live metrics.
#[derive(Debug, Clone)]
pub struct PbdComparison {
    /// Nodes for classic PBD chain.
    pub pbd: Vec<ChainNode>,
    /// Nodes for compliant XPBD chain.
    pub xpbd: Vec<ChainNode>,
    /// Rest length of each link (meters).
    pub rest_len: f64,
    /// Solver constraint iterations per step.
    pub iterations: usize,
    /// Step size (seconds).
    pub dt: f64,
    /// PBD raw stiffness coefficient in `(0, 1]`.
    pub pbd_stiffness: f64,
    /// XPBD physical compliance `alpha = 1 / k` (m/N).
    pub compliance: f64,
    /// Accumulated Lagrange multipliers for XPBD links.
    lambda: Vec<f64>,
    /// Elapsed simulation time.
    pub time: f64,
}

impl PbdComparison {
    /// Creates two identical 10-node horizontal chains pinned at `(0, 0)`.
    #[must_use]
    pub fn new(nodes: usize) -> Self {
        let count = nodes.clamp(4, 24);
        let rest_len = 0.28;
        let init: Vec<ChainNode> = (0..count)
            .map(|i| ChainNode {
                pos: [i as f64 * rest_len, 0.0],
                prev: [i as f64 * rest_len, 0.0],
                vel: [0.0, 0.0],
                inv_mass: if i == 0 { 0.0 } else { 1.0 },
            })
            .collect();
        Self {
            pbd: init.clone(),
            xpbd: init,
            rest_len,
            iterations: 4,
            dt: 1.0 / 60.0,
            pbd_stiffness: 0.35,
            compliance: 0.00018,
            lambda: vec![0.0; count - 1],
            time: 0.0,
        }
    }

    /// Resets both chains back to horizontal rest.
    pub fn reset(&mut self) {
        let count = self.pbd.len();
        for i in 0..count {
            let p = [i as f64 * self.rest_len, 0.0];
            self.pbd[i].pos = p;
            self.pbd[i].prev = p;
            self.pbd[i].vel = [0.0, 0.0];
            self.xpbd[i].pos = p;
            self.xpbd[i].prev = p;
            self.xpbd[i].vel = [0.0, 0.0];
        }
        self.lambda.fill(0.0);
        self.time = 0.0;
    }

    /// Updates solver knobs live.
    pub fn set_params(&mut self, iterations: usize, dt: f64, stiffness: f64, compliance: f64) {
        self.iterations = iterations.clamp(1, 40);
        self.dt = dt.clamp(1.0 / 240.0, 1.0 / 20.0);
        self.pbd_stiffness = stiffness.clamp(0.05, 1.0);
        self.compliance = compliance.clamp(0.00001, 0.005);
    }

    /// Applies an identical sideways swing impulse to both chain tips.
    pub fn poke(&mut self) {
        if let Some(last) = self.pbd.last_mut() {
            last.vel[0] += 3.5;
            last.vel[1] += 2.2;
        }
        if let Some(last) = self.xpbd.last_mut() {
            last.vel[0] += 3.5;
            last.vel[1] += 2.2;
        }
    }

    /// Advances both chains by one physics step using `self.dt` and `self.iterations`.
    pub fn step(&mut self) {
        let dt = self.dt;
        let g = -9.81;
        let links = self.pbd.len() - 1;
        self.time += dt;

        // Predict positions.
        for chain in [&mut self.pbd, &mut self.xpbd] {
            for node in chain.iter_mut() {
                if node.inv_mass == 0.0 {
                    continue;
                }
                node.prev = node.pos;
                node.vel[1] += g * dt;
                node.vel[0] *= 0.992;
                node.vel[1] *= 0.992;
                node.pos[0] += node.vel[0] * dt;
                node.pos[1] += node.vel[1] * dt;
            }
        }

        // Classic PBD: applies raw stiffness per iteration (iteration-dependent!).
        for _ in 0..self.iterations {
            for i in 0..links {
                let a = self.pbd[i];
                let b = self.pbd[i + 1];
                let wsum = a.inv_mass + b.inv_mass;
                if wsum == 0.0 {
                    continue;
                }
                let dx = b.pos[0] - a.pos[0];
                let dy = b.pos[1] - a.pos[1];
                let dist = dx.hypot(dy).max(1e-9);
                let err = dist - self.rest_len;
                let corr = self.pbd_stiffness * err / (wsum * dist);
                self.pbd[i].pos[0] += a.inv_mass * corr * dx;
                self.pbd[i].pos[1] += a.inv_mass * corr * dy;
                self.pbd[i + 1].pos[0] -= b.inv_mass * corr * dx;
                self.pbd[i + 1].pos[1] -= b.inv_mass * corr * dy;
            }
        }

        // XPBD: resets multipliers per step and scales compliance by 1 / dt^2 (iteration-invariant!).
        self.lambda.fill(0.0);
        let alpha_tilde = self.compliance / (dt * dt);
        for _ in 0..self.iterations {
            for i in 0..links {
                let a = self.xpbd[i];
                let b = self.xpbd[i + 1];
                let wsum = a.inv_mass + b.inv_mass;
                if wsum == 0.0 {
                    continue;
                }
                let dx = b.pos[0] - a.pos[0];
                let dy = b.pos[1] - a.pos[1];
                let dist = dx.hypot(dy).max(1e-9);
                let c = dist - self.rest_len;
                let dl = (-c - alpha_tilde * self.lambda[i]) / (wsum + alpha_tilde);
                self.lambda[i] += dl;
                let nx = dx / dist;
                let ny = dy / dist;
                self.xpbd[i].pos[0] -= a.inv_mass * dl * nx;
                self.xpbd[i].pos[1] -= a.inv_mass * dl * ny;
                self.xpbd[i + 1].pos[0] += b.inv_mass * dl * nx;
                self.xpbd[i + 1].pos[1] += b.inv_mass * dl * ny;
            }
        }

        // Update velocities from position deltas.
        let inv_dt = 1.0 / dt;
        for chain in [&mut self.pbd, &mut self.xpbd] {
            for node in chain.iter_mut() {
                if node.inv_mass == 0.0 {
                    continue;
                }
                node.vel[0] = (node.pos[0] - node.prev[0]) * inv_dt;
                node.vel[1] = (node.pos[1] - node.prev[1]) * inv_dt;
            }
        }
    }

    /// Total percentage stretch beyond rest length for a chain (`0` = inextensible).
    #[must_use]
    pub fn stretch_pct(&self, xpbd: bool) -> f64 {
        let chain = if xpbd { &self.xpbd } else { &self.pbd };
        let mut total = 0.0_f64;
        for i in 0..(chain.len() - 1) {
            total += (chain[i + 1].pos[0] - chain[i].pos[0])
                .hypot(chain[i + 1].pos[1] - chain[i].pos[1]);
        }
        let rest = self.rest_len * (chain.len() - 1) as f64;
        ((total / rest) - 1.0) * 100.0
    }

    /// Vertical tip sag in meters below the anchor.
    #[must_use]
    pub fn tip_sag(&self, xpbd: bool) -> f64 {
        let chain = if xpbd { &self.xpbd } else { &self.pbd };
        -chain.last().map_or(0.0, |n| n.pos[1])
    }
}
