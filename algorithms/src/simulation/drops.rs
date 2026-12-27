//! Water at the size of a drop, where surface tension is stronger than gravity.
//!
//! This is the lattice Boltzmann method. Each cell stores nine numbers: how much fluid rests, and
//! how much moves towards each one of the eight neighbors. A step has two parts. In the collision,
//! the nine numbers of a cell come closer to their balance, and in the streaming, each one moves to
//! its neighbor. No equation for the pressure has to be solved, and each cell only looks at its
//! direct neighbors. A step costs a fixed time per cell.
//!
//! Drops need one more rule: dense cells attract each other. Then the fluid separates by itself
//! into a dense and a thin part, like water and its vapor. In the middle of a drop, the attraction
//! from all sides cancels. At its edge it does not, and this is the surface tension. Nobody has to
//! know where the surface is, so drops can merge and split.
//!
//! All lengths are in cells, all times in steps, and the vapor is much denser than real vapor.
//!
//! Sources:
//! - Shan and Chen, "Lattice Boltzmann model for simulating flows with multiple phases and
//!   components", 1993, for the attraction.
//! - Kupershtokh, Medvedev and Karpov, "On equations of state in a lattice Boltzmann method",
//!   2009, for the way in which a force changes the nine numbers.

/// The directions of the nine parts, as columns and rows. The first one rests.
pub const MOVES: [[i32; 2]; 9] = [
    [0, 0],
    [1, 0],
    [0, 1],
    [-1, 0],
    [0, -1],
    [1, 1],
    [-1, 1],
    [-1, -1],
    [1, -1],
];

/// The part that moves the other way.
const BACK: [usize; 9] = [0, 3, 4, 1, 2, 7, 8, 5, 6];

/// How a fluid at rest divides into the nine parts.
pub const SHARES: [f32; 9] = [
    4.0 / 9.0,
    1.0 / 9.0,
    1.0 / 9.0,
    1.0 / 9.0,
    1.0 / 9.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
    1.0 / 36.0,
];

/// The nine parts of a fluid in balance, with this density and velocity.
#[inline]
#[must_use]
pub fn balance(density: f32, [x, y]: [f32; 2]) -> [f32; 9] {
    let rest = 1.0 - 1.5 * (x * x + y * y);
    std::array::from_fn(|k| {
        let along = 3.0 * (MOVES[k][0] as f32 * x + MOVES[k][1] as f32 * y);
        SHARES[k] * density * (rest + along + 0.5 * along * along)
    })
}

/// How strongly a cell with this density attracts others. It levels off, so that a drop does not
/// collapse into one cell.
#[inline]
fn charm(density: f32) -> f32 {
    1.0 - (-density).exp()
}

/// The pressure in a fluid with this density and [`Drops::pull`].
#[must_use]
pub fn pressure(density: f32, pull: f32) -> f32 {
    let charm = charm(density);
    density / 3.0 - pull / 6.0 * charm * charm
}

/// The densities of vapor and water that stay side by side at a flat surface, or `None` if the
/// pull is too weak (4 or less) and everything mixes.
///
/// Across a flat surface at rest, the density `d` changes, but the pressure plus the forces inside
/// of the surface stay the same. For the rules of [`Drops`], with `c` for the attraction
/// `1 − e⁻ᵈ`, this means that
///
/// ```text
/// pressure(d) − pull / 12 · c · c″ + (pull · c · c′)² / (36 d) = the same everywhere
/// ```
///
/// This is an equation for `c′²`, which is 0 on both sides, and only one pressure allows that.
/// Shan and Chen found the pressure in this way in "Simulation of nonideal gases and liquid-gas
/// phase transitions by the lattice Boltzmann equation", 1994.
#[must_use]
pub fn phases(pull: f32) -> Option<(f32, f32)> {
    if pull <= 4.0 || !pull.is_finite() {
        return None;
    }
    let pull = f64::from(pull);
    let pressure = |density: f64| density / 3.0 - pull / 6.0 * (1.0 - (-density).exp()).powi(2);
    // The pressure rises, falls and rises again. It turns where e⁻ᵈ (1 − e⁻ᵈ) = 1 / pull.
    let root = (0.25 - 1.0 / pull).sqrt();
    let (peak, dip) = (-(0.5 + root).ln(), -(0.5 - root).ln());
    // Halves a range on which the pressure only rises.
    let find = |goal: f64, mut low: f64, mut high: f64| {
        for _ in 0..60 {
            let middle = 0.5 * (low + high);
            if pressure(middle) < goal {
                low = middle;
            } else {
                high = middle;
            }
        }
        0.5 * (low + high)
    };
    let sides = |goal: f64| (find(goal, 0.0, peak), find(goal, dip, 2.0 * pull));
    let (mut low, mut high) = (pressure(dip).max(0.0), pressure(peak));
    for _ in 0..50 {
        let goal = 0.5 * (low + high);
        let (vapor, water) = sides(goal);
        let width = (water - vapor) / 400.0;
        let (mut excess, mut fade) = (0.0, 0.0);
        for i in 0..400 {
            let density = vapor + (f64::from(i) + 0.5) * width;
            let thin = (-density).exp();
            let half = pull / 3.0 * (1.0 - thin) * thin / density * width;
            fade += half;
            excess += (goal - pressure(density)) * thin / (1.0 - thin) * f64::exp(-fade);
            fade += half;
        }
        if excess < 0.0 {
            low = goal;
        } else {
            high = goal;
        }
    }
    let (vapor, water) = sides(0.5 * (low + high));
    Some((vapor as f32, water as f32))
}

/// Water and vapor on `columns` × `rows` cells.
///
/// Cell number `row * columns + column` counts from the lower left corner. What leaves on one side
/// comes back on the other, unless there are [solid](Self::set_solid) cells.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::drops::Drops;
///
/// // A square of water becomes a round drop.
/// let mut fluid = Drops::new(48, 48);
/// fluid.fill(|x, y| x.abs_diff(24) < 9 && y.abs_diff(24) < 9);
/// for _ in 0..1500 {
///     fluid.step();
/// }
/// let wet = |x: usize, y: usize| fluid.density()[y * 48 + x] > 1.0;
/// assert!(wet(24, 24) && wet(24, 33));
/// assert!(!wet(32, 32), "the corner of the square is dry");
/// ```
#[derive(Debug, Clone)]
pub struct Drops {
    columns: usize,
    rows: usize,
    flows: Vec<[f32; 9]>,
    /// Where the parts go while they stream.
    arrived: Vec<[f32; 9]>,
    density: Vec<f32>,
    velocity: Vec<[f32; 2]>,
    charm: Vec<f32>,
    /// How much the forces speed up each cell in one step.
    push: Vec<[f32; 2]>,
    solid: Vec<bool>,
    /// How strongly dense cells attract each other. Above 4, water and vapor separate. Up to
    /// about 6, the simulation is stable.
    pub pull: f32,
    /// The density that the fluid sees in solid cells. Close to the density of water, water
    /// spreads on them, and close to that of vapor, it rolls off.
    pub wetting: f32,
    /// Acceleration of the whole fluid.
    pub gravity: [f32; 2],
    /// How many steps the nine parts need to come into balance, more than 0.5. The viscosity is a
    /// third of what is above 0.5.
    pub settling: f32,
}

impl Drops {
    /// A box full of vapor, without any solid.
    ///
    /// # Panics
    ///
    /// If there is no cell.
    #[must_use]
    pub fn new(columns: usize, rows: usize) -> Self {
        assert!(columns > 0 && rows > 0, "an empty box");
        let cells = columns * rows;
        let mut fluid = Self {
            columns,
            rows,
            flows: vec![[0.0; 9]; cells],
            arrived: vec![[0.0; 9]; cells],
            density: vec![0.0; cells],
            velocity: vec![[0.0; 2]; cells],
            charm: vec![0.0; cells],
            push: vec![[0.0; 2]; cells],
            solid: vec![false; cells],
            pull: 5.5,
            wetting: 1.0,
            gravity: [0.0; 2],
            settling: 0.8,
        };
        fluid.fill(|_, _| false);
        fluid
    }

    /// The number of columns.
    #[must_use]
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// The number of rows.
    #[must_use]
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// The density of each cell. In solid cells it is 0.
    #[must_use]
    pub fn density(&self) -> &[f32] {
        &self.density
    }

    /// The velocity in each cell, in cells per step.
    #[must_use]
    pub fn velocity(&self) -> &[[f32; 2]] {
        &self.velocity
    }

    /// The nine parts of each cell, in the order of [`MOVES`].
    #[must_use]
    pub fn flows(&self) -> &[[f32; 9]] {
        &self.flows
    }

    /// Which cells are solid.
    #[must_use]
    pub fn solid(&self) -> &[bool] {
        &self.solid
    }

    /// Makes cells solid or open. New open cells are full of vapor.
    pub fn set_solid(&mut self, solid: impl Fn(usize, usize) -> bool) {
        let vapor = phases(self.pull).map_or(1.0, |(vapor, _)| vapor);
        for i in 0..self.solid.len() {
            let now = solid(i % self.columns, i / self.columns);
            if self.solid[i] && !now {
                self.flows[i] = balance(vapor, [0.0; 2]);
            }
            self.solid[i] = now;
        }
        self.measure();
    }

    /// Starts again with water where `wet` says so, and vapor elsewhere, all at rest.
    pub fn fill(&mut self, wet: impl Fn(usize, usize) -> bool) {
        let (vapor, water) = phases(self.pull).unwrap_or((1.0, 1.0));
        self.set_density(|x, y| if wet(x, y) { water } else { vapor });
    }

    /// Starts again with a density for each cell, all at rest.
    pub fn set_density(&mut self, density: impl Fn(usize, usize) -> f32) {
        for (i, flows) in self.flows.iter_mut().enumerate() {
            *flows = balance(density(i % self.columns, i / self.columns), [0.0; 2]);
        }
        self.measure();
    }

    /// Puts a drop of water with a velocity on top of what is there. Its middle is in cells from
    /// the lower left corner.
    pub fn add_drop(&mut self, [cx, cy]: [f32; 2], radius: f32, velocity: [f32; 2]) {
        let Some((_, water)) = phases(self.pull) else {
            return;
        };
        for i in 0..self.flows.len() {
            let x = (i % self.columns) as f32 + 0.5 - cx;
            let y = (i / self.columns) as f32 + 0.5 - cy;
            // The edge of a drop is a few cells wide.
            let part = 0.5 - 0.5 * ((x.hypot(y) - radius) / 1.5).tanh();
            if part > 0.01 {
                let density = self.density[i] + part * (water - self.density[i]).max(0.0);
                // Without the push, so that no drop starts to move by itself.
                let (old, push) = (self.velocity[i], self.push[i]);
                let mixed = std::array::from_fn(|k| {
                    let own = old[k] - 0.5 * push[k];
                    own + part * (velocity[k] - own)
                });
                self.flows[i] = balance(density, mixed);
            }
        }
        self.measure();
    }

    /// Goes on by one step.
    pub fn step(&mut self) {
        self.collide();
        self.stream();
    }

    /// The first part of a step: forces act, and the nine parts of each cell come closer to their
    /// balance.
    pub fn collide(&mut self) {
        let keep = 1.0 - 1.0 / self.settling;
        for (i, flows) in self.flows.iter_mut().enumerate() {
            if self.solid[i] {
                continue;
            }
            // The mean velocity during the step has half of the push in it.
            let ([vx, vy], [px, py]) = (self.velocity[i], self.push[i]);
            let old = balance(self.density[i], [vx - 0.5 * px, vy - 0.5 * py]);
            let new = balance(self.density[i], [vx + 0.5 * px, vy + 0.5 * py]);
            for (k, flow) in flows.iter_mut().enumerate() {
                *flow = keep * (*flow - old[k]) + new[k];
            }
        }
    }

    /// The second part of a step: each part moves to its neighbor. In front of a solid cell, it
    /// turns around.
    pub fn stream(&mut self) {
        let (columns, rows) = (self.columns, self.rows);
        for y in 0..rows {
            let row = y * columns;
            let above = if y + 1 == rows { 0 } else { row + columns };
            let below = if y == 0 {
                (rows - 1) * columns
            } else {
                row - columns
            };
            for x in 0..columns {
                let i = row + x;
                if self.solid[i] {
                    continue;
                }
                let right = if x + 1 == columns { 0 } else { x + 1 };
                let left = if x == 0 { columns - 1 } else { x - 1 };
                // Where each part comes from: one cell against its direction.
                let from = [
                    i,
                    row + left,
                    below + x,
                    row + right,
                    above + x,
                    below + left,
                    below + right,
                    above + right,
                    above + left,
                ];
                self.arrived[i] = std::array::from_fn(|k| {
                    if self.solid[from[k]] {
                        self.flows[i][BACK[k]]
                    } else {
                        self.flows[from[k]][k]
                    }
                });
            }
        }
        std::mem::swap(&mut self.flows, &mut self.arrived);
        self.measure();
    }

    /// Adds up the nine parts of each cell, and finds the forces.
    fn measure(&mut self) {
        let wetting = charm(self.wetting);
        for (i, flows) in self.flows.iter().enumerate() {
            if self.solid[i] {
                (self.density[i], self.charm[i]) = (0.0, wetting);
            } else {
                self.density[i] = flows.iter().sum();
                self.charm[i] = charm(self.density[i]);
            }
        }
        let (columns, rows) = (self.columns, self.rows);
        for y in 0..rows {
            let row = y * columns;
            let above = if y + 1 == rows { 0 } else { row + columns };
            let below = if y == 0 {
                (rows - 1) * columns
            } else {
                row - columns
            };
            for x in 0..columns {
                let i = row + x;
                if self.solid[i] {
                    self.velocity[i] = [0.0; 2];
                    continue;
                }
                let right = if x + 1 == columns { 0 } else { x + 1 };
                let left = if x == 0 { columns - 1 } else { x - 1 };
                // The attraction of the neighbors, each with the share of its direction.
                let charm = &self.charm;
                let rising = charm[above + right] - charm[below + left];
                let falling = charm[below + right] - charm[above + left];
                let across = charm[row + right] - charm[row + left];
                let upward = charm[above + x] - charm[below + x];
                let pull = self.pull * charm[i] / self.density[i];
                let push = [
                    pull * (across / 9.0 + (rising + falling) / 36.0) + self.gravity[0],
                    pull * (upward / 9.0 + (rising - falling) / 36.0) + self.gravity[1],
                ];
                let [_, e, n, w, s, ne, nw, sw, se] = self.flows[i];
                let flow = [e - w + ne - nw - sw + se, n - s + ne + nw - sw - se];
                self.push[i] = push;
                self.velocity[i] =
                    std::array::from_fn(|k| flow[k] / self.density[i] + 0.5 * push[k]);
            }
        }
    }
}
