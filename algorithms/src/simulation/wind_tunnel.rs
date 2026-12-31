//! A wind tunnel: air that flows around a shape, computed on a grid.
//!
//! The equations of Navier and Stokes say that air keeps its momentum, that neighbors rub against each
//! other, and that no air gets lost. Each step of the solver takes them one by one:
//!
//! 1. [`Tunnel::carry`]: each bit of air takes its speed along, and shares it with its neighbors.
//! 2. [`Tunnel::stop`]: air inside of the shape stands still. The momentum that the shape takes away is
//!    the force of the wind on it.
//! 3. [`Tunnel::press`]: now some cells get more air than they lose. The pressure that sends it away
//!    solves one equation for each cell, all of them at once.
//!
//! After A. J. Chorin, *Numerical Solution of the Navier-Stokes Equations*, 1968. The speeds sit on the
//! sides of the cells (F. H. Harlow and J. E. Welch, 1965). The shape is a part of the grid that holds
//! the air (P. Angot, C.-H. Bruneau and P. Fabrie, *A penalization method to take into account obstacles
//! in incompressible viscous flows*, 1999), so it can have any form and direction.
//!
//! All lengths are in cells, and the wind has the speed 1 and the density 1. One number describes the
//! flow, the one of O. Reynolds: speed · size / viscosity. A wire in a breeze and a chimney in a storm
//! have the same picture if this number is the same.

use std::collections::VecDeque;
use std::f32::consts::PI;

/// Cells beyond each side of the box, which hold what the air does there.
const GHOST: usize = 2;

/// How the air takes its speed along.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Method {
    /// From the cell where the air comes from. This is simple and never goes wild, but it rubs out small
    /// whirls, as if the air had more viscosity: half a cell times its speed.
    OneCell,
    /// From four cells in a row, more of it from where the air comes from. The error is much smaller.
    #[default]
    FourCells,
}

/// The box with the air in it. The wind comes from the left. Air slides along the lower and the upper side.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::wind_tunnel::Tunnel;
///
/// let mut tunnel = Tunnel::new(48, 32);
/// tunnel.viscosity = 0.2;
/// // A square of 6 by 6 cells.
/// tunnel.set_shape(&[[12.0, 13.0], [18.0, 13.0], [18.0, 19.0], [12.0, 19.0]]);
/// for _ in 0..200 {
///     tunnel.step(0.25);
/// }
/// // The wind pushes it to the right.
/// assert!(tunnel.force()[0] > 3.0);
/// // Air has to go around it, so it is faster next to it, and slow behind it.
/// assert!(tunnel.velocity([15.0, 22.0])[0] > 1.0);
/// assert!(tunnel.velocity([22.0, 16.0])[0] < 0.5);
/// ```
#[derive(Debug, Clone)]
pub struct Tunnel {
    columns: usize,
    rows: usize,
    stride: usize,
    /// How strongly neighbors rub against each other.
    pub viscosity: f32,
    /// How [`carry`](Self::carry) finds the speed that goes through a side of a cell.
    pub method: Method,
    /// Speed to the right at the left side of each cell, and up at its lower side.
    speeds: [Vec<f32>; 2],
    /// How fast these speeds change, now and one step before.
    rates: [[Vec<f32>; 2]; 2],
    /// The part of the shape around each speed.
    solid: [Vec<f32>; 2],
    /// What flows through a side of a cell.
    flow: [Vec<f32>; 2],
    pressure: Vec<f32>,
    force: [f32; 2],
    solver: Balance,
    fresh: bool,
}

/// What goes from one place to the next: the average of four places in a row, more of it from where the
/// air comes from, and what the viscosity passes on.
#[inline]
fn passes<const SIMPLE: bool>(carrier: f32, [a, b, c, d]: [f32; 4], viscosity: f32) -> f32 {
    if SIMPLE {
        return 0.5 * (carrier * (b + c) + carrier.abs() * (b - c)) - viscosity * (c - b);
    }
    let even = 7.0 * (b + c) - (a + d);
    let odd = 3.0 * (b - c) + (d - a);
    (carrier * even + carrier.abs() * odd) / 12.0 - viscosity * (c - b)
}

impl Tunnel {
    /// A box full of wind.
    ///
    /// # Panics
    ///
    /// If `rows` is no power of two, or if one of the numbers is below 8.
    #[must_use]
    pub fn new(columns: usize, rows: usize) -> Self {
        assert!(columns >= 8 && rows >= 8, "the box is too small");
        assert!(
            rows.is_power_of_two(),
            "{rows} rows, but it has to be a power of two"
        );
        let stride = columns + 1 + 2 * GHOST;
        let empty = || vec![0.0; stride * (rows + 1 + 2 * GHOST)];
        let mut tunnel = Self {
            columns,
            rows,
            stride,
            viscosity: 0.1,
            method: Method::default(),
            speeds: [vec![1.0; empty().len()], empty()],
            rates: [[empty(), empty()], [empty(), empty()]],
            solid: [empty(), empty()],
            flow: [empty(), empty()],
            pressure: empty(),
            force: [0.0; 2],
            solver: Balance::new(columns, rows),
            fresh: true,
        };
        tunnel.restart();
        tunnel
    }

    /// Lets the wind start again. A small gust from below comes with it, because in a perfectly even wind
    /// it takes long until the first vortex leaves a shape.
    pub fn restart(&mut self) {
        self.speeds[0].fill(1.0);
        self.speeds[1].fill(0.12);
        self.pressure.fill(0.0);
        self.force = [0.0; 2];
        self.fresh = true;
        self.borders();
    }

    /// Columns and rows of the grid.
    #[must_use]
    pub const fn size(&self) -> [usize; 2] {
        [self.columns, self.rows]
    }

    const fn at(&self, i: usize, j: usize) -> usize {
        (j + GHOST) * self.stride + i + GHOST
    }

    /// Puts a shape into the wind, instead of the one before. The points are its corners in cells, one
    /// after the other around it. Less than three of them take it away.
    pub fn set_shape(&mut self, outline: &[[f32; 2]]) {
        let stride = self.stride;
        let edge = |axis: usize, pick: fn(f32, f32) -> f32, from: f32| {
            outline.iter().map(|p| p[axis]).fold(from, pick)
        };
        let least = [0, 1].map(|axis| edge(axis, f32::min, f32::INFINITY) - 1.0);
        let most = [0, 1].map(|axis| edge(axis, f32::max, f32::NEG_INFINITY) + 1.0);
        // The place of the first number in both lists.
        for (part, from) in self.solid.iter_mut().zip([[0.0, 0.5], [0.5, 0.0]]) {
            for (k, share) in part.iter_mut().enumerate() {
                let place = [
                    (k % stride) as f32 - GHOST as f32 + from[0],
                    (k / stride) as f32 - GHOST as f32 + from[1],
                ];
                let near = (0..2).all(|a| (least[a]..most[a]).contains(&place[a]));
                *share = if near && outline.len() > 2 {
                    (0.5 - distance(outline, place)).clamp(0.0, 1.0)
                } else {
                    0.0
                };
            }
        }
    }

    /// The part of a cell that the shape fills, from 0 to 1.
    #[must_use]
    pub fn filled(&self, i: usize, j: usize) -> f32 {
        let k = self.at(i, j);
        let [u, v] = &self.solid;
        0.25 * (u[k] + u[k + 1] + v[k] + v[k + self.stride])
    }

    /// Goes on by a time. With 0.25, air at twice the speed of the wind moves by half a cell.
    ///
    /// This takes more than one step if `time` is longer than [`longest_step`](Self::longest_step).
    pub fn step(&mut self, time: f32) {
        let parts = (time / self.longest_step() - 1e-3).ceil().max(1.0);
        let time = time / parts;
        for _ in 0..parts as usize {
            self.carry(time);
            self.stop(time);
            self.press(time);
        }
    }

    /// The longest time for one step. In a longer one, a cell gives its neighbors more speed than it has,
    /// and the numbers grow without an end.
    #[must_use]
    pub fn longest_step(&self) -> f32 {
        let blur = match self.method {
            Method::OneCell => 3.6,
            Method::FourCells => 2.4,
        };
        1.0 / (8.0 * self.viscosity + blur)
    }

    /// What the air does beyond the sides of the box.
    fn borders(&mut self) {
        let (columns, rows, stride) = (self.columns, self.rows, self.stride);
        let [u, v] = &mut self.speeds;
        for j in 0..=rows {
            let row = (j + GHOST) * stride;
            // On the left, the wind comes in. On the right, it leaves as it comes.
            u[row..=row + GHOST].fill(1.0);
            let last = u[row + GHOST + columns];
            u[row + GHOST + columns + 1..row + stride].fill(last);
            v[row..row + GHOST].fill(0.0);
            let last = v[row + GHOST + columns - 1];
            v[row + GHOST + columns..row + stride].fill(last);
        }
        let row = |j: usize| j * stride..(j + 1) * stride;
        let (first, end) = (GHOST, GHOST + rows);
        // Air slides along the lower and the upper side, and none goes through.
        v[row(first)].fill(0.0);
        v[row(end)].fill(0.0);
        for k in 0..GHOST {
            u.copy_within(row(first + k), (first - 1 - k) * stride);
            u.copy_within(row(end - 1 - k), (end + k) * stride);
            for (from, to) in [(first + 1 + k, first - 1 - k), (end - 1 - k, end + 1 + k)] {
                for i in 0..stride {
                    v[to * stride + i] = -v[from * stride + i];
                }
            }
        }
    }

    /// The first part of a step: the air takes its speed along, and neighbors share it.
    pub fn carry(&mut self, time: f32) {
        match self.method {
            Method::OneCell => self.carry_with::<true>(time),
            Method::FourCells => self.carry_with::<false>(time),
        }
    }

    fn carry_with<const SIMPLE: bool>(&mut self, time: f32) {
        self.borders();
        self.rates.swap(0, 1);
        let (columns, rows, stride, thick) = (self.columns, self.rows, self.stride, self.viscosity);
        for part in 0..2 {
            // `along` is one step in the direction of this speed, and `beside` one across.
            let speed = &self.speeds[part];
            let [to_right, up] = &self.speeds;
            let [first, second] = &mut self.flow;
            for j in 0..=rows {
                let row = (j + GHOST) * stride + GHOST;
                for k in row..=row + columns {
                    let near = |step: usize| {
                        [
                            speed[k - 2 * step],
                            speed[k - step],
                            speed[k],
                            speed[k + step],
                        ]
                    };
                    // Through the left and through the lower side of the area around this speed.
                    let back = if part == 0 { 1 } else { stride };
                    let [right, rise] = [
                        0.5 * (to_right[k] + to_right[k - back]),
                        0.5 * (up[k] + up[k - back]),
                    ];
                    first[k] = passes::<SIMPLE>(right, near(1), thick);
                    second[k] = passes::<SIMPLE>(rise, near(stride), thick);
                }
            }
            let rate = &mut self.rates[0][part];
            let (from_i, from_j) = if part == 0 { (1, 0) } else { (0, 1) };
            for j in from_j..rows {
                let row = (j + GHOST) * stride + GHOST;
                for k in row + from_i..row + columns {
                    rate[k] = first[k] - first[k + 1] + second[k] - second[k + stride];
                }
            }
        }
        // The change now and the one before tell the change in the middle of the step.
        let [now, before] = if self.fresh { [1.0, 0.0] } else { [1.5, -0.5] };
        self.fresh = false;
        let [new, old] = &self.rates;
        // At the right end, everything drifts out with the wind.
        let ends: Vec<f32> = (0..rows)
            .map(|j| {
                let k = (j + GHOST) * stride + GHOST + columns;
                let u = &self.speeds[0];
                u[k] - time * (u[k] - u[k - 1])
            })
            .collect();
        for part in 0..2 {
            let rates = new[part].iter().zip(&old[part]);
            for (speed, (a, b)) in self.speeds[part].iter_mut().zip(rates) {
                *speed += time * (now * a + before * b);
            }
        }
        for (j, end) in ends.into_iter().enumerate() {
            let k = self.at(columns, j);
            self.speeds[0][k] = end;
        }
    }

    /// The second part: the shape holds the air inside of it.
    pub fn stop(&mut self, time: f32) {
        for part in 0..2 {
            let mut taken = 0.0;
            for (speed, share) in self.speeds[part].iter_mut().zip(&self.solid[part]) {
                taken += share * *speed;
                *speed *= 1.0 - share;
            }
            self.force[part] = taken / time;
        }
    }

    /// How much more air leaves a cell than comes in.
    #[must_use]
    pub fn excess(&self, i: usize, j: usize) -> f32 {
        let k = self.at(i, j);
        let [u, v] = &self.speeds;
        u[k + 1] - u[k] + v[k + self.stride] - v[k]
    }

    /// The third part: a pressure that lets as much air out of each cell as comes in.
    pub fn press(&mut self, time: f32) {
        let (columns, rows, stride) = (self.columns, self.rows, self.stride);
        for i in 0..columns {
            for j in [0, rows] {
                let k = self.at(i, j);
                self.speeds[1][k] = 0.0;
            }
        }
        for j in 0..rows {
            for i in 0..columns {
                self.solver.values[j * columns + i] = self.excess(i, j) / time;
            }
        }
        self.solver.solve();
        for j in 0..rows {
            let from = &self.solver.values[j * columns..(j + 1) * columns];
            let row = self.at(0, j);
            self.pressure[row..row + columns].copy_from_slice(from);
        }
        // Air goes to where the pressure is lower. Outside on the right, it is 0.
        let (p, [u, v]) = (&self.pressure, &mut self.speeds);
        for j in 0..rows {
            let row = (j + GHOST) * stride + GHOST;
            for k in row + 1..row + columns {
                u[k] -= time * (p[k] - p[k - 1]);
            }
            u[row + columns] += time * 2.0 * p[row + columns - 1];
            if j > 0 {
                for k in row..row + columns {
                    v[k] -= time * (p[k] - p[k - stride]);
                }
            }
        }
    }

    /// The force of the wind on the shape: to the right (drag) and up (lift), for a depth of one cell.
    #[must_use]
    pub const fn force(&self) -> [f32; 2] {
        self.force
    }

    /// The pressure in a cell. It is 0.5 where the wind comes to a stop.
    #[must_use]
    pub fn pressure(&self, i: usize, j: usize) -> f32 {
        self.pressure[self.at(i, j)]
    }

    /// Speed through the left and through the lower side of a cell.
    #[must_use]
    pub fn sides(&self, i: usize, j: usize) -> [f32; 2] {
        let k = self.at(i, j);
        [self.speeds[0][k], self.speeds[1][k]]
    }

    /// The velocity in the middle of a cell.
    #[must_use]
    pub fn middle(&self, i: usize, j: usize) -> [f32; 2] {
        let k = self.at(i, j);
        let [u, v] = &self.speeds;
        [0.5 * (u[k] + u[k + 1]), 0.5 * (v[k] + v[k + self.stride])]
    }

    /// How fast the air turns in a cell. Positive numbers turn to the left.
    #[must_use]
    pub fn swirl(&self, i: usize, j: usize) -> f32 {
        let k = self.at(i, j);
        let ([u, v], s) = (&self.speeds, self.stride);
        let across = u[k + s] + u[k + s + 1] - u[k - s] - u[k - s + 1];
        let along = v[k + 1] + v[k + s + 1] - v[k - 1] - v[k + s - 1];
        0.25 * (along - across)
    }

    /// The velocity at any place in the box.
    #[must_use]
    pub fn velocity(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let x = x.clamp(0.0, self.columns as f32);
        let y = y.clamp(0.0, self.rows as f32);
        let mix = |list: &[f32], x: f32, y: f32| {
            let (x, y) = (x + GHOST as f32, y + GHOST as f32);
            let (i, j) = (x as usize, y as usize);
            let (s, t) = (x - i as f32, y - j as f32);
            let k = j * self.stride + i;
            let low = list[k] + s * (list[k + 1] - list[k]);
            let high =
                list[k + self.stride] + s * (list[k + self.stride + 1] - list[k + self.stride]);
            low + t * (high - low)
        };
        [
            mix(&self.speeds[0], x.min(self.columns as f32 - 0.01), y - 0.5),
            mix(&self.speeds[1], x - 0.5, y.min(self.rows as f32 - 0.01)),
        ]
    }

    /// The place where the air at `place` is after a time, if the picture of the flow stays as it is now.
    #[must_use]
    pub fn drift(&self, place: [f32; 2], time: f32) -> [f32; 2] {
        let [u, v] = self.velocity(place);
        let half = [place[0] + 0.5 * time * u, place[1] + 0.5 * time * v];
        let [u, v] = self.velocity(half);
        [place[0] + time * u, place[1] + time * v]
    }

    /// The line that follows the arrows of the flow from a place, until it leaves the box or gets stuck.
    #[must_use]
    pub fn streamline(&self, start: [f32; 2], points: usize) -> Vec<[f32; 2]> {
        let mut line = vec![start];
        while line.len() < points {
            let place = line[line.len() - 1];
            let [u, v] = self.velocity(place);
            let speed = u.hypot(v);
            if speed < 0.02 || !(0.0..=self.columns as f32).contains(&place[0]) {
                break;
            }
            line.push(self.drift(place, 1.5 / speed));
        }
        line
    }
}

/// How far a place is from the outline of a shape. It is negative inside.
fn distance(outline: &[[f32; 2]], [x, y]: [f32; 2]) -> f32 {
    let mut nearest = f32::INFINITY;
    let mut inside = false;
    let mut from = outline[outline.len() - 1];
    for &to in outline {
        let ([ax, ay], [bx, by]) = (from, to);
        let (dx, dy) = (bx - ax, by - ay);
        let part = ((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(1e-12);
        let part = part.clamp(0.0, 1.0);
        nearest = nearest.min((x - ax - part * dx).hypot(y - ay - part * dy));
        if (ay > y) != (by > y) && x < ax + (y - ay) * dx / dy {
            inside = !inside;
        }
        from = to;
    }
    if inside { -nearest } else { nearest }
}

/// Finds the pressure in all cells at once.
///
/// The equation says: the four neighbors minus four times the cell give the known number. Written as a sum
/// of waves from the lower to the upper side, each wave has an equation of its own, in which a cell only
/// depends on its left and its right neighbor. The waves come from the fast transform of B. G. Lee,
/// *A New Algorithm to Compute the Discrete Cosine Transform*, 1984.
#[derive(Debug, Clone)]
struct Balance {
    columns: usize,
    rows: usize,
    values: Vec<f32>,
    work: Vec<f32>,
    /// For each wave and column: what is left of the right neighbor.
    right: Vec<f32>,
}

impl Balance {
    fn new(columns: usize, rows: usize) -> Self {
        let mut right = vec![0.0; columns * rows];
        for (wave, row) in right.chunks_exact_mut(columns).enumerate() {
            let bend = 2.0 * (f64::from(PI) * wave as f64 / rows as f64).cos() - 2.0;
            let mut before = 0.0;
            for (i, entry) in row.iter_mut().enumerate() {
                // Nothing comes from the left of the first cell, and right of the last one it is 0.
                let own = match i {
                    0 => -1.0,
                    _ if i + 1 == columns => -3.0,
                    _ => -2.0,
                };
                before = 1.0 / (own + bend - before);
                *entry = before as f32;
            }
        }
        Self {
            columns,
            rows,
            values: vec![0.0; columns * rows],
            work: vec![0.0; columns * rows],
            right,
        }
    }

    /// Turns the numbers on the right side of the equations into the pressure.
    fn solve(&mut self) {
        let wide = self.columns;
        to_waves(&mut self.values, &mut self.work, wide);
        let scale = 2.0 / self.rows as f32;
        for (row, right) in self
            .values
            .chunks_exact_mut(wide)
            .zip(self.right.chunks_exact(wide))
        {
            let mut before = 0.0;
            for (value, factor) in row.iter_mut().zip(right) {
                before = (scale * *value - before) * factor;
                *value = before;
            }
            for i in (0..wide - 1).rev() {
                row[i] -= right[i] * row[i + 1];
            }
        }
        for value in &mut self.values[..wide] {
            *value *= 0.5;
        }
        from_waves(&mut self.values, &mut self.work, wide);
    }
}

/// The cosine transform of all columns. Each row of `wide` numbers is one entry.
fn to_waves(data: &mut [f32], work: &mut [f32], wide: usize) {
    let count = data.len() / wide;
    if count == 1 {
        return;
    }
    let half = count / 2;
    let (low, high) = work.split_at_mut(half * wide);
    for j in 0..half {
        let factor = 0.5 / ((j as f32 + 0.5) * PI / count as f32).cos();
        let ends = data[j * wide..].iter().zip(&data[(count - 1 - j) * wide..]);
        let sums = low[j * wide..(j + 1) * wide].iter_mut();
        for ((sum, rest), (a, b)) in sums.zip(&mut high[j * wide..]).zip(ends) {
            *sum = a + b;
            *rest = factor * (a - b);
        }
    }
    let (one, two) = data.split_at_mut(half * wide);
    to_waves(low, one, wide);
    to_waves(high, two, wide);
    for j in 0..half {
        data[2 * j * wide..(2 * j + 1) * wide].copy_from_slice(&low[j * wide..(j + 1) * wide]);
        let odd = &mut data[(2 * j + 1) * wide..(2 * j + 2) * wide];
        odd.copy_from_slice(&high[j * wide..(j + 1) * wide]);
        if j + 1 < half {
            for (value, next) in odd.iter_mut().zip(&high[(j + 1) * wide..]) {
                *value += next;
            }
        }
    }
}

/// The way back, up to a factor.
fn from_waves(data: &mut [f32], work: &mut [f32], wide: usize) {
    let count = data.len() / wide;
    if count == 1 {
        return;
    }
    let half = count / 2;
    let (low, high) = work.split_at_mut(half * wide);
    for j in 0..half {
        low[j * wide..(j + 1) * wide].copy_from_slice(&data[2 * j * wide..(2 * j + 1) * wide]);
        let odd = &mut high[j * wide..(j + 1) * wide];
        odd.copy_from_slice(&data[(2 * j + 1) * wide..(2 * j + 2) * wide]);
        if j > 0 {
            for (value, before) in odd.iter_mut().zip(&data[(2 * j - 1) * wide..]) {
                *value += before;
            }
        }
    }
    let (one, two) = data.split_at_mut(half * wide);
    from_waves(low, one, wide);
    from_waves(high, two, wide);
    for j in 0..half {
        let factor = 0.5 / ((j as f32 + 0.5) * PI / count as f32).cos();
        for i in 0..wide {
            let (a, b) = (low[j * wide + i], factor * high[j * wide + i]);
            data[j * wide + i] = a + b;
            data[(count - 1 - j) * wide + i] = a - b;
        }
    }
}

/// Lines of smoke that come out of a row of thin pipes.
#[derive(Debug, Clone)]
pub struct Smoke {
    pipes: Vec<[f32; 2]>,
    /// For each pipe, the places of its smoke. The newest one is the first.
    pub lines: Vec<VecDeque<[f32; 2]>>,
}

impl Smoke {
    /// Pipes with their openings at these places.
    #[must_use]
    pub fn new(pipes: Vec<[f32; 2]>) -> Self {
        let lines = vec![VecDeque::new(); pipes.len()];
        Self { pipes, lines }
    }

    /// Moves all smoke with the air. If `puff`, a new bit comes out of each pipe.
    pub fn advance(&mut self, tunnel: &Tunnel, time: f32, puff: bool) {
        let end = tunnel.columns as f32;
        for (line, pipe) in self.lines.iter_mut().zip(&self.pipes) {
            for place in line.iter_mut() {
                *place = tunnel.drift(*place, time);
            }
            while line.back().is_some_and(|place| place[0] >= end) {
                line.pop_back();
            }
            if puff {
                line.push_front(*pipe);
            }
        }
    }
}

/// Finds how often a number goes up and down, such as the lift of a shape that sends out vortices.
#[derive(Debug, Clone, Default)]
pub struct Beat {
    time: f32,
    value: f32,
    mean: f32,
    /// The moments at which the number went up through its mean.
    ups: VecDeque<f32>,
    /// The largest distance from the mean, which fades away.
    swing: f32,
}

impl Beat {
    /// Periods that count for the average.
    const PERIODS: usize = 4;

    /// The number after some more time. `slow` is a time that is longer than a period.
    pub fn add(&mut self, value: f32, time: f32, slow: f32) {
        let fade = (-time / slow).exp();
        self.mean = value + (self.mean - value) * fade;
        let (before, now) = (self.value, value - self.mean);
        self.swing = (self.swing * fade).max(now.abs());
        if before < 0.0 && now >= 0.0 {
            self.ups
                .push_back(self.time + time * before / (before - now));
            if self.ups.len() > Self::PERIODS + 1 {
                self.ups.pop_front();
            }
        }
        self.time += time;
        self.value = now;
    }

    /// Periods for each unit of time, after two of them. `None` if the number hardly changes by more
    /// than `least`, or not evenly.
    #[must_use]
    pub fn frequency(&self, least: f32) -> Option<f32> {
        let (first, last) = (self.ups.front()?, self.ups.back()?);
        let count = self.ups.len() - 1;
        if count < 2 || self.swing < least {
            return None;
        }
        let period = (last - first) / count as f32;
        let steady = self
            .ups
            .iter()
            .zip(self.ups.iter().skip(1))
            .all(|(a, b)| ((b - a) / period - 1.0).abs() < 0.2);
        (steady && self.time - last < 1.5 * period).then_some(1.0 / period)
    }
}

/// How often vortices leave a round rod, as measured by C. H. K. Williamson, *Defining a universal and
/// continuous Strouhal-Reynolds number relationship for the laminar vortex shedding of a circular
/// cylinder*, 1988. The result is the number of V. Strouhal: frequency · thickness / speed. It holds for
/// Reynolds numbers from 49 to 180.
///
/// # Examples
///
/// ```
/// let measured = algorithms::simulation::wind_tunnel::measured_beat(100.0);
/// assert!((measured - 0.164).abs() < 0.001);
/// ```
#[must_use]
pub fn measured_beat(reynolds: f32) -> f32 {
    -3.3265 / reynolds + 0.1816 + 1.6e-4 * reynolds
}
