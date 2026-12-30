//! Shallow water: dams that break, floods in a valley, and tsunamis that run up a beach.
//!
//! The area is cut into square cells. Each one stores how deep its water is and how much of it flows
//! in both directions. At every edge between two cells, a formula says how much water and how much
//! momentum go through. What leaves one cell arrives in the next one, so no water is ever lost.
//!
//! In contrast to a [`height_field`](super::height_field), the water really flows here, deep water
//! is faster than shallow water, waves can become steep fronts, and the ground can be dry.
//!
//! The method is a finite volume method with the flux of Harten, Lax and van Leer. The ground is
//! treated as in Audusse, Bouchut, Bristeau, Klein and Perthame, *A fast and stable well-balanced
//! scheme with hydrostatic reconstruction for shallow water flows*, 2004. A step costs O(n) for n
//! cells.

use std::error::Error;
use std::fmt;

/// Less water than this does not flow, in meters.
const THIN: f64 = 1e-5;

/// Why some water is impossible.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Impossible(pub &'static str);

impl fmt::Display for Impossible {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} is not possible", self.0)
    }
}

impl Error for Impossible {}

/// What is at one side of the area.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Side {
    /// Waves bounce back.
    #[default]
    Wall,
    /// Water can leave, and waves do not come back.
    Open,
    /// This much water comes in, in m² per second, which is m³ per second for each meter of the
    /// side.
    Inflow(f64),
    /// A lake whose surface always stays at this height.
    Lake(f64),
}

/// Water over uneven ground.
///
/// Cell number `row * columns + column` has its middle at x = (`column` + ½) · `spacing` and z =
/// (`row` + ½) · `spacing`.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::shallow_water::Water;
///
/// // A dam in the middle of a channel breaks.
/// let mut water = Water::new(vec![0.0; 100], 100, 1.0).unwrap();
/// water.depth[..50].fill(2.0);
/// let before = water.volume();
/// water.advance(5.0);
/// assert!(water.depth[60] > 0.1);
/// assert!((water.volume() - before).abs() < 1e-9);
/// ```
#[derive(Debug, Clone)]
pub struct Water {
    /// How deep the water in each cell is, in meters. Never negative.
    pub depth: Vec<f64>,
    /// Depth times speed for each cell, along x and along z.
    pub flow: Vec<[f64; 2]>,
    /// Acceleration downwards.
    pub gravity: f64,
    /// How rough the ground is: the number n of Manning's formula. 0 is without friction, 0.03 is a
    /// river and 0.1 a forest.
    pub roughness: f64,
    /// What is at the sides: at the start and end of x, and at the start and end of z.
    pub sides: [Side; 4],
    /// Uses a straight line in each cell and not one value, and two half steps. Fronts and small
    /// waves stay much sharper, for four times the work.
    pub sharp: bool,
    /// Treats the ground so that a calm lake stays calm. Only turn this off to see what happens
    /// without it.
    pub balanced: bool,
    ground: Vec<f64>,
    columns: usize,
    spacing: f64,
    rates: Vec<[f64; 3]>,
    before: Vec<[f64; 3]>,
    line: Vec<Cell>,
}

/// A cell, or the water at its edge, as seen along one direction.
#[derive(Debug, Clone, Copy, Default)]
struct Cell {
    ground: f64,
    depth: f64,
    /// Speed along the direction, and to its side.
    along: f64,
    across: f64,
}

/// The smaller slope, or 0 if both have different signs. So a line in a cell never goes above or
/// below the neighbors.
#[inline]
fn gentle(a: f64, b: f64) -> f64 {
    if a * b <= 0.0 {
        0.0
    } else if a.abs() < b.abs() {
        a
    } else {
        b
    }
}

impl Cell {
    /// The water at both ends of a cell, from straight lines through the cell and its neighbors.
    #[inline(always)]
    fn ends(&self, before: &Self, after: &Self) -> [Self; 2] {
        if before.depth <= THIN || self.depth <= THIN || after.depth <= THIN {
            return [*self; 2]; // no line at the edge of the water
        }
        let depth = 0.5 * gentle(self.depth - before.depth, after.depth - self.depth);
        let level = 0.5
            * gentle(
                self.depth + self.ground - before.depth - before.ground,
                after.depth + after.ground - self.depth - self.ground,
            );
        let along = 0.5 * gentle(self.along - before.along, after.along - self.along);
        let across = 0.5 * gentle(self.across - before.across, after.across - self.across);
        let tilt = depth / self.depth;
        let end = |side: f64| {
            let here = self.depth + side * depth;
            // The deeper end changes its speed less, so that the momentum of the cell stays the same.
            let share = side - tilt;
            Self {
                ground: self.depth + self.ground + side * level - here,
                depth: here,
                along: self.along + share * along,
                across: self.across + share * across,
            }
        };
        [end(-1.0), end(1.0)]
    }
}

/// The third root, exact enough for friction, where nobody knows the roughness that well. In
/// WebAssembly, the one with 64 bits would make a whole step 15 % slower.
#[inline]
fn third_root(x: f64) -> f64 {
    f64::from((x as f32).cbrt())
}

/// Water and momentum that go through an edge per second and meter, from depth and speed on the
/// left and on the right.
///
/// Harten, Lax and van Leer (1983) take the slowest and the fastest wave that start at the edge, and
/// one average state between them.
#[inline(always)]
fn through(gravity: f64, [h, u]: [f64; 2], [k, v]: [f64; 2]) -> [f64; 2] {
    if h <= 0.0 && k <= 0.0 {
        return [0.0; 2];
    }
    let [c, d] = [(gravity * h).sqrt(), (gravity * k).sqrt()];
    // The front of water on dry ground has twice the speed of a wave.
    let (slow, fast) = if h <= 0.0 {
        (v - 2.0 * d, v + d)
    } else if k <= 0.0 {
        (u - c, u + 2.0 * c)
    } else {
        ((u - c).min(v - d), (u + c).max(v + d))
    };
    let left = [h * u, h * u * u + 0.5 * gravity * h * h];
    let right = [k * v, k * v * v + 0.5 * gravity * k * k];
    if slow >= 0.0 {
        return left;
    }
    if fast <= 0.0 {
        return right;
    }
    let part = 1.0 / (fast - slow);
    let mix = |a: f64, b: f64, jump: f64| part * (fast * a - slow * b + slow * fast * jump);
    [
        mix(left[0], right[0], k - h),
        mix(left[1], right[1], k * v - h * u),
    ]
}

impl Water {
    /// Dry ground with walls around it. `ground` has the height of each cell, row by row.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if there are no cells, if the last row is not complete, or if a number is not
    /// finite.
    pub fn new(ground: Vec<f64>, columns: usize, spacing: f64) -> Result<Self, Impossible> {
        if ground.is_empty() || columns == 0 || !ground.len().is_multiple_of(columns) {
            return Err(Impossible("this number of cells"));
        }
        if !(spacing.is_finite() && spacing > 0.0) {
            return Err(Impossible("this size of a cell"));
        }
        if !ground.iter().all(|z| z.is_finite()) {
            return Err(Impossible("this ground"));
        }
        let count = ground.len();
        Ok(Self {
            depth: vec![0.0; count],
            flow: vec![[0.0; 2]; count],
            gravity: 9.81,
            roughness: 0.0,
            sides: [Side::Wall; 4],
            sharp: true,
            balanced: true,
            ground,
            columns,
            spacing,
            rates: vec![[0.0; 3]; count],
            before: Vec::new(),
            line: Vec::new(),
        })
    }

    /// Height of the ground in each cell.
    #[must_use]
    pub fn ground(&self) -> &[f64] {
        &self.ground
    }

    /// Changes the ground of one cell, for example because a dam breaks. The water stays on it.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if there is no such cell, or if the height is not finite.
    pub fn set_ground(&mut self, cell: usize, height: f64) -> Result<(), Impossible> {
        match self.ground.get_mut(cell) {
            Some(ground) if height.is_finite() => *ground = height,
            _ => return Err(Impossible("this ground")),
        }
        Ok(())
    }

    /// Number of columns and rows.
    #[must_use]
    pub fn size(&self) -> [usize; 2] {
        [self.columns, self.ground.len() / self.columns]
    }

    /// Fills all places below `level` with calm water.
    pub fn fill(&mut self, level: f64) {
        for ((depth, flow), ground) in self.depth.iter_mut().zip(&mut self.flow).zip(&self.ground) {
            *depth = (level - ground).max(0.0);
            *flow = [0.0; 2];
        }
    }

    /// The cells around a place with their weights, which are 1 in the middle and 0 at `radius`.
    #[must_use]
    pub fn cells_around(&self, [x, z]: [f64; 2], radius: f64) -> Vec<(usize, f64)> {
        let [columns, rows] = self.size();
        let range = |middle: f64, count: usize| {
            let first = ((middle - radius) / self.spacing).floor().max(0.0) as usize;
            let last = ((middle + radius) / self.spacing).ceil().max(0.0) as usize;
            first.min(count)..last.min(count)
        };
        let mut cells = Vec::new();
        for row in range(z, rows) {
            for column in range(x, columns) {
                let dx = (column as f64 + 0.5) * self.spacing - x;
                let dz = (row as f64 + 0.5) * self.spacing - z;
                let part = 1.0 - (dx * dx + dz * dz) / (radius * radius);
                if part > 0.0 {
                    cells.push((row * columns + column, part * part));
                }
            }
        }
        cells
    }

    /// Adds this many cubic meters of water around a place.
    pub fn pour(&mut self, place: [f64; 2], radius: f64, volume: f64) {
        let cells = self.cells_around(place, radius);
        let all: f64 = cells.iter().map(|(_, part)| part).sum();
        for (cell, part) in cells {
            self.depth[cell] += volume * part / (all * self.spacing * self.spacing);
        }
    }

    /// Raises the ground around a place, or digs a hole if the height is negative. Answers with the
    /// cells that changed.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if the height is not finite.
    pub fn raise(
        &mut self,
        place: [f64; 2],
        radius: f64,
        height: f64,
    ) -> Result<Vec<usize>, Impossible> {
        let cells = self.cells_around(place, radius);
        for (cell, part) in &cells {
            self.set_ground(*cell, self.ground[*cell] + height * part)?;
        }
        Ok(cells.into_iter().map(|(cell, _)| cell).collect())
    }

    /// Height of the surface in each cell for a picture. Only a depth of more than `wet` counts as
    /// water.
    ///
    /// A dry cell beside the water gets the level of its neighbors, so that the water ends where it
    /// meets the ground. Other dry cells are a little below the ground.
    #[must_use]
    pub fn levels(&self, wet: f64) -> Vec<f64> {
        let [columns, rows] = self.size();
        let level = |i: usize| self.ground[i] + self.depth[i];
        let mut levels = Vec::with_capacity(self.depth.len());
        for row in 0..rows {
            for column in 0..columns {
                let i = row * columns + column;
                if self.depth[i] > wet {
                    levels.push(level(i));
                    continue;
                }
                let (mut sum, mut count) = (0.0, 0.0);
                for z in row.saturating_sub(1)..(row + 2).min(rows) {
                    for x in column.saturating_sub(1)..(column + 2).min(columns) {
                        let k = z * columns + x;
                        if self.depth[k] > wet {
                            sum += level(k);
                            count += 1.0;
                        }
                    }
                }
                let below = self.ground[i] - wet;
                levels.push(if count > 0.0 {
                    below.min(sum / count)
                } else {
                    below
                });
            }
        }
        levels
    }

    /// Cubic meters of water.
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.depth.iter().sum::<f64>() * self.spacing * self.spacing
    }

    /// Speed of the water in a cell, along x and along z.
    #[inline]
    #[must_use]
    pub fn speed(&self, cell: usize) -> [f64; 2] {
        let depth = self.depth[cell];
        if depth <= THIN {
            return [0.0; 2];
        }
        let part = 1.0 / depth;
        [part * self.flow[cell][0], part * self.flow[cell][1]]
    }

    /// Speed of the water divided by the speed of waves on it, which is called the Froude number.
    ///
    /// Above 1, no wave can go upstream, and the water does not know what comes next.
    #[must_use]
    pub fn froude(&self, cell: usize) -> f64 {
        let depth = self.depth[cell];
        if depth <= THIN {
            return 0.0;
        }
        let [u, v] = self.speed(cell);
        u.hypot(v) / (self.gravity * depth).sqrt()
    }

    /// The longest step that is safe: no wave gets through more than a part of a cell. In such a
    /// step, no cell can lose more water than it has.
    #[must_use]
    pub fn step_limit(&self) -> f64 {
        let two = self.size()[1] > 1;
        let mut fastest = 0.0_f64;
        for (depth, flow) in self.depth.iter().zip(&self.flow) {
            if *depth > THIN {
                let wave = (self.gravity * depth).sqrt();
                let along = flow[0].abs() / depth + wave;
                let across = flow[1].abs() / depth + wave;
                fastest = fastest.max(if two { along + across } else { along });
            }
        }
        // Water that comes in from the side can be faster than all that is there.
        for side in &self.sides {
            if let Side::Inflow(flow) = side {
                fastest = fastest.max(2.0 * (self.gravity * flow.abs()).cbrt());
            }
        }
        let part = if self.sharp { 0.24 } else { 0.48 };
        part * self.spacing / fastest.max(1e-9)
    }

    /// Moves the water by `time` seconds, in as many steps as it needs. Returns their number.
    pub fn advance(&mut self, time: f64) -> usize {
        let mut left = time;
        let mut steps = 0;
        while left > 1e-12 * time {
            let step = self.step_limit().min(left);
            self.step(step);
            left -= step;
            steps += 1;
        }
        steps
    }

    /// One step, which should not be longer than the [`step_limit`](Self::step_limit).
    pub fn step(&mut self, time: f64) {
        if self.sharp {
            // Two steps, and the mean of the start and the end (Heun).
            let mut before = std::mem::take(&mut self.before);
            before.clear();
            before.extend(
                self.depth
                    .iter()
                    .zip(&self.flow)
                    .map(|(h, q)| [*h, q[0], q[1]]),
            );
            self.half_step(time);
            self.half_step(time);
            for (cell, [h, p, q]) in before.iter().enumerate() {
                self.depth[cell] = 0.5 * (self.depth[cell] + h);
                self.flow[cell][0] = 0.5 * (self.flow[cell][0] + p);
                self.flow[cell][1] = 0.5 * (self.flow[cell][1] + q);
            }
            self.before = before;
        } else {
            self.half_step(time);
        }
        self.rub(time);
    }

    fn half_step(&mut self, time: f64) {
        self.rates.fill([0.0; 3]);
        let [columns, rows] = self.size();
        for row in 0..rows {
            self.sweep(row * columns, 1, columns, 0);
        }
        if rows > 1 {
            for column in 0..columns {
                self.sweep(column, columns, rows, 1);
            }
        }
        for ((depth, flow), rate) in self.depth.iter_mut().zip(&mut self.flow).zip(&self.rates) {
            *depth = (*depth + time * rate[0]).max(0.0);
            flow[0] += time * rate[1];
            flow[1] += time * rate[2];
            if *depth <= THIN {
                *flow = [0.0; 2];
            }
        }
    }

    /// Adds what flows along one row or column to the rates of its cells.
    fn sweep(&mut self, first: usize, stride: usize, count: usize, along: usize) {
        let across = 1 - along;
        let sides = [self.sides[2 * along], self.sides[2 * along + 1]];
        // Only the part with water in it, and two dry cells at each end of it.
        let wet = |i: &usize| self.depth[first + i * stride] > 0.0;
        let comes_in = |side: &Side| matches!(side, Side::Inflow(_) | Side::Lake(_));
        let (start, end) = if sides.iter().any(comes_in) {
            (0, count)
        } else if let Some(start) = (0..count).find(wet) {
            let end = (start..count).rfind(wet).unwrap_or(start);
            (start.saturating_sub(2), (end + 3).min(count))
        } else {
            return;
        };
        let first = first + start * stride;
        let count = end - start;
        let mut line = std::mem::take(&mut self.line);
        line.resize(count + 4, Cell::default());
        for i in 0..count {
            let cell = first + i * stride;
            let speed = self.speed(cell);
            line[i + 2] = Cell {
                ground: self.ground[cell],
                depth: self.depth[cell],
                along: speed[along],
                across: speed[across],
            };
        }
        // Two cells outside of each end.
        let last = count - 1;
        line[1] = self.outside(sides[0], line[2], 1.0);
        line[0] = self.outside(sides[0], line[2 + 1.min(last)], 1.0);
        line[count + 2] = self.outside(sides[1], line[count + 1], -1.0);
        line[count + 3] = self.outside(sides[1], line[count + 1 - 1.min(last)], -1.0);

        let g = self.gravity;
        let scale = 1.0 / self.spacing;
        // Both ends of the cell before, and what it got from its other edge and from its slope.
        let mut here = [Cell::default(); 2];
        let mut gain = [0.0; 3];
        for i in 1..count + 3 {
            let next = if self.sharp {
                line[i].ends(&line[i - 1], &line[i + 1])
            } else {
                [line[i]; 2]
            };
            let [a, b] = [here[1], next[0]];
            here = next;
            if i == 1 {
                continue;
            }
            // The ground between two cells is as high as the higher one, and only the water above
            // it can flow. What the step in the ground carries is added to the lower cell.
            let ground = a.ground.max(b.ground);
            let [mut h, mut k] = [a.depth, b.depth];
            if self.balanced {
                h = (h + a.ground - ground).max(0.0);
                k = (k + b.ground - ground).max(0.0);
            }
            let [mut water, push] = through(g, [h, a.along], [k, b.along]);
            // What comes in is given, and must not depend on the waves at the side.
            match sides {
                [Side::Inflow(flow), _] if i == 2 => water = flow,
                [_, Side::Inflow(flow)] if i == count + 2 => water = -flow,
                _ => {}
            }
            let side = water * if water > 0.0 { a.across } else { b.across };
            if i > 2 {
                let rate = &mut self.rates[first + (i - 3) * stride];
                let lost = push + 0.5 * g * (a.depth * a.depth - h * h);
                rate[0] += scale * (gain[0] - water);
                rate[1 + along] += scale * (gain[1] - lost);
                rate[1 + across] += scale * (gain[2] - side);
            }
            // The slope of the ground inside of the next cell.
            let [start, end] = next;
            let (depth, rise) = if self.balanced {
                (0.5 * (start.depth + end.depth), end.ground - start.ground)
            } else {
                (
                    line[i].depth,
                    0.5 * (line[i + 1].ground - line[i - 1].ground),
                )
            };
            let pushed = push + 0.5 * g * (b.depth * b.depth - k * k);
            gain = [water, pushed - g * depth * rise, side];
        }
        self.line = line;
    }

    /// The cell outside of a side, from the one inside. `inward` is 1 if the inside comes after it.
    fn outside(&self, side: Side, inside: Cell, inward: f64) -> Cell {
        match side {
            Side::Wall => Cell {
                along: -inside.along,
                ..inside
            },
            Side::Open => inside,
            Side::Inflow(flow) => {
                // At least as deep as water that is as fast as its waves.
                let depth = inside.depth.max((flow * flow / self.gravity).cbrt());
                Cell {
                    depth,
                    along: if depth > 0.0 {
                        inward * flow / depth
                    } else {
                        0.0
                    },
                    across: 0.0,
                    ..inside
                }
            }
            Side::Lake(level) => Cell {
                depth: (level - inside.ground).max(0.0),
                ..inside
            },
        }
    }

    /// Friction on the ground, with Manning's formula. The new speed is on both sides of the
    /// equation, so even very thin water only stops and never turns around.
    fn rub(&mut self, time: f64) {
        if self.roughness <= 0.0 {
            return;
        }
        let factor = time * self.gravity * self.roughness * self.roughness;
        for (depth, flow) in self.depth.iter().zip(&mut self.flow) {
            if *depth > THIN {
                let size = (flow[0] * flow[0] + flow[1] * flow[1]).sqrt();
                let slower = 1.0 / (1.0 + factor * size / (depth * depth * third_root(*depth)));
                flow[0] *= slower;
                flow[1] *= slower;
            }
        }
    }
}

/// The exact answer for a dam that breaks: deep water on the left, shallow water or dry ground on
/// the right.
///
/// Ritter found it for dry ground in 1892 and Stoker for wet ground in 1957. The picture only
/// depends on x / t, so it always looks the same and only gets wider.
///
/// # Examples
///
/// ```
/// use algorithms::simulation::shallow_water::DamBreak;
///
/// let dry = DamBreak::new(1.0, 0.0, 9.81).unwrap();
/// // At the place of the dam, the water is 4/9 as deep as before, for all times.
/// assert!((dry.at(0.0)[0] - 4.0 / 9.0).abs() < 1e-12);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamBreak {
    left: f64,
    right: f64,
    gravity: f64,
    /// Depth and speed between the falling water and the front.
    pub middle: [f64; 2],
    /// Speed of the front.
    pub front: f64,
}

impl DamBreak {
    /// The dam with these two depths.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if the left side is not deeper than the right one, or if a number is negative.
    pub fn new(left: f64, right: f64, gravity: f64) -> Result<Self, Impossible> {
        let fine = left.is_finite() && gravity.is_finite() && gravity > 0.0;
        if !(fine && right >= 0.0 && left > right) {
            return Err(Impossible("this dam"));
        }
        let wave = |h: f64| (gravity * h).sqrt();
        if right == 0.0 {
            return Ok(Self {
                left,
                right,
                gravity,
                middle: [0.0, 2.0 * wave(left)],
                front: 2.0 * wave(left),
            });
        }
        // The falling water gives one speed for each depth in the middle, and the front another one.
        let falling = |h: f64| 2.0 * (wave(left) - wave(h));
        let pushed = |h: f64| (h - right) * (0.5 * gravity * (h + right) / (h * right)).sqrt();
        let [mut low, mut high] = [right, left];
        for _ in 0..100 {
            let half = 0.5 * (low + high);
            if falling(half) > pushed(half) {
                low = half;
            } else {
                high = half;
            }
        }
        let [depth, speed] = [low, falling(low)];
        Ok(Self {
            left,
            right,
            gravity,
            middle: [depth, speed],
            front: depth * speed / (depth - right),
        })
    }

    /// Depth and speed at a place, given as its distance from the dam divided by the time.
    #[must_use]
    pub fn at(&self, place: f64) -> [f64; 2] {
        let wave = (self.gravity * self.left).sqrt();
        let [depth, speed] = self.middle;
        if place <= -wave {
            [self.left, 0.0]
        } else if place < speed - (self.gravity * depth).sqrt() {
            // The water that falls: a parabola.
            let c = (2.0 * wave - place) / 3.0;
            [c * c / self.gravity, 2.0 / 3.0 * (wave + place)]
        } else if place < self.front {
            [depth, speed]
        } else {
            [self.right, 0.0]
        }
    }
}
