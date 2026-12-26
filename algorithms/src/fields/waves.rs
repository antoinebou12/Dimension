//! Waves on a string and in a flat tank, with the wave equation on a grid.
//!
//! The wave equation says: a place that is lower than its neighbors is pulled up, and the pull
//! changes its speed. On a grid, the next height of a cell follows from its last two heights and
//! from its neighbors. That is one line of code per cell, and bending, mirrors, lenses and shadows
//! come out of it without any extra rule.

use std::f64::consts::PI;
use std::fmt;

/// Longest step of a [`Tank`], as the number of cells that a wave crosses in one step. The exact
/// limit is √3 / 2.
///
/// In one step, a cell only hears from its direct neighbors. A wave that is faster than that cannot
/// be computed, and the heights explode (Courant, Friedrichs and Lewy, 1928).
pub const MAX_STEP: f32 = 0.866;

/// The step is not between 0 and [`MAX_STEP`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WrongStep(pub f32);

impl fmt::Display for WrongStep {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a step of {} cells is not between 0 and {MAX_STEP}",
            self.0
        )
    }
}

impl std::error::Error for WrongStep {}

/// Waves in a flat tank with walls, places with slower waves, and beaches at all four edges.
///
/// The tank only keeps two pictures, now and one step before, and writes the next one over the
/// older one.
///
/// # Examples
///
/// ```
/// use algorithms::fields::waves::Tank;
///
/// let mut tank = Tank::new(100, 100, 0.5)?;
/// tank.push(50, 50, 1.0);
/// (0..40).for_each(|_| tank.step());
/// // After 40 steps of half a cell, the front of the wave is 20 cells away.
/// assert!(tank.height_at(70, 50).abs() > 1e-3);
/// assert!(tank.height_at(80, 50).abs() < 1e-3);
/// # Ok::<(), algorithms::fields::waves::WrongStep>(())
/// ```
#[derive(Debug, Clone)]
pub struct Tank {
    width: usize,
    /// Cells that a wave crosses in one step, where it is as fast as possible.
    reach: f32,
    now: Vec<f32>,
    before: Vec<f32>,
    /// Square of the cells that a wave crosses in one step, for each cell.
    pull: Vec<f32>,
    /// Part of the motion that each cell keeps. Less than 1 on the beaches.
    keep: Vec<f32>,
}

impl Tank {
    /// How many cells at each edge are a beach, where waves run out instead of coming back. The
    /// outermost cells are a wall.
    pub const BEACH: usize = 50;

    /// An empty tank with calm water. A wave crosses `reach` cells in one step.
    ///
    /// # Errors
    ///
    /// [`WrongStep`] if `reach` is not between 0 and [`MAX_STEP`].
    ///
    /// # Panics
    ///
    /// If the tank is less than 3 cells wide or high.
    pub fn new(width: usize, height: usize, reach: f32) -> Result<Self, WrongStep> {
        assert!(width >= 3 && height >= 3, "the tank is too small");
        if !(reach > 0.0 && reach <= MAX_STEP) {
            return Err(WrongStep(reach));
        }
        let cells = width * height;
        let edge = |i: usize| {
            let (x, y) = (i % width, i / width);
            x.min(width - 1 - x).min(y).min(height - 1 - y)
        };
        let keep = |i: usize| {
            // The sand starts gently. A sudden change would send waves back.
            let depth = 1.0 - edge(i).min(Self::BEACH) as f32 / Self::BEACH as f32;
            1.0 - 0.8 * reach * depth.powi(3)
        };
        let pull = |i: usize| if edge(i) == 0 { 0.0 } else { reach * reach };
        Ok(Self {
            width,
            reach,
            now: vec![0.0; cells],
            before: vec![0.0; cells],
            pull: (0..cells).map(pull).collect(),
            keep: (0..cells).map(keep).collect(),
        })
    }

    /// The height of the water now, row by row.
    #[must_use]
    pub fn heights(&self) -> &[f32] {
        &self.now
    }

    /// The height of one cell.
    #[must_use]
    pub fn height_at(&self, x: usize, y: usize) -> f32 {
        self.now[y * self.width + x]
    }

    /// Speed of the waves in a cell, from 0 to 1, where 1 is as fast as possible. A cell with the
    /// speed 0 is a wall, which sends all waves back. The wall around the tank stays.
    pub fn set_speed(&mut self, x: usize, y: usize, speed: f32) {
        let i = y * self.width + x;
        let inside = (1..self.width - 1).contains(&x) && y > 0 && i + self.width < self.now.len();
        let reach = self.reach * speed.clamp(0.0, 1.0);
        if inside {
            self.pull[i] = reach * reach;
        }
        if self.is_wall(x, y) {
            self.now[i] = 0.0;
            self.before[i] = 0.0;
        }
    }

    /// Whether a cell is a wall.
    #[must_use]
    pub fn is_wall(&self, x: usize, y: usize) -> bool {
        self.pull[y * self.width + x] == 0.0
    }

    /// Makes the water calm again. The walls and the speeds stay.
    pub fn calm(&mut self) {
        self.now.fill(0.0);
        self.before.fill(0.0);
    }

    /// Adds water to a cell. Pushing it up and down in turns, like a cosine, makes waves.
    pub fn push(&mut self, x: usize, y: usize, amount: f32) {
        if !self.is_wall(x, y) {
            self.now[y * self.width + x] += amount;
        }
    }

    /// One step of time, in O(cells).
    ///
    /// The neighbors at the corners also count, a quarter as much as the ones at the edges. Without
    /// them, waves are a bit faster along the diagonals, and rings do not stay round.
    pub fn step(&mut self) {
        let w = self.width;
        for start in (w..self.now.len() - w).step_by(w) {
            let cells = start + 1..start + w - 1;
            let up = &self.now[start - w..start];
            let row = &self.now[start..start + w];
            let down = &self.now[start + w..start + 2 * w];
            let pull = &self.pull[cells.clone()];
            let keep = &self.keep[cells.clone()];
            let next = &mut self.before[cells];
            let around = up.windows(3).zip(row.windows(3)).zip(down.windows(3));
            for (i, ((up, row), down)) in around.enumerate() {
                let edges = up[1] + row[0] + row[2] + down[1];
                let corners = up[0] + up[2] + down[0] + down[2];
                let motion = keep[i] * (row[1] - next[i]);
                let force = (4.0 * edges + corners - 20.0 * row[1]) / 6.0;
                // Friction takes a part of the pull as well. Without that, the longest step would
                // be too long on a beach.
                next[i] = row[1] + motion + 0.5 * (1.0 + keep[i]) * pull[i] * force;
            }
        }
        std::mem::swap(&mut self.now, &mut self.before);
    }

    /// Energy that flows through a rectangle now, in x and in y. Both corners belong to it.
    ///
    /// The sum over whole periods points in the direction in which the wave travels.
    ///
    /// # Panics
    ///
    /// If the rectangle is less than two cells away from the edge of the tank.
    #[must_use]
    pub fn flow(&self, min: [usize; 2], max: [usize; 2]) -> [f32; 2] {
        // Slope between two steps, exact for all curves up to the fourth order.
        let slope = |i: usize, next: usize| {
            let rise = |d: usize| {
                self.now[i + d] + self.before[i + d] - self.now[i - d] - self.before[i - d]
            };
            (8.0 * rise(next) - rise(2 * next)) / 24.0
        };
        let mut sum = [0.0; 2];
        for y in min[1]..=max[1] {
            for x in min[0]..=max[0] {
                let i = y * self.width + x;
                let rate = self.now[i] - self.before[i];
                sum[0] -= rate * slope(i, 1);
                sum[1] -= rate * slope(i, self.width);
            }
        }
        sum
    }
}

/// A string between two fixed ends.
///
/// In one direction, a wave may cross exactly one cell per step, and then the grid has no error at
/// all: the string moves like the exact solution. After as many steps as twice its number of
/// pieces, it is back in its first shape.
///
/// # Examples
///
/// ```
/// use algorithms::fields::waves::TightString;
///
/// let mut string = TightString::pluck(100, 0.25, 1.0);
/// let start = string.heights().to_vec();
/// (0..200).for_each(|_| string.step());
/// let far = string.heights().iter().zip(&start).map(|(a, b)| (a - b).abs());
/// assert!(far.fold(0.0, f64::max) < 1e-12);
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct TightString {
    now: Vec<f64>,
    before: Vec<f64>,
}

impl TightString {
    /// A string that starts at rest in any shape. The two ends are moved to zero.
    ///
    /// # Panics
    ///
    /// If there are less than 3 heights.
    #[must_use]
    pub fn at_rest(mut heights: Vec<f64>) -> Self {
        let last = heights.len() - 1;
        assert!(last >= 2, "the string needs a point that can move");
        heights[0] = 0.0;
        heights[last] = 0.0;
        // At rest, the step before looks like the step after, so both are half of their sum.
        let mut before = heights.clone();
        for i in 1..last {
            before[i] = 0.5 * (heights[i - 1] + heights[i + 1]);
        }
        Self {
            now: heights,
            before,
        }
    }

    /// A string with `pieces` pieces that a finger pulls up at one place, from 0 to 1.
    #[must_use]
    pub fn pluck(pieces: usize, place: f64, height: f64) -> Self {
        let shape = |i: usize| {
            let x = i as f64 / pieces as f64;
            height * (x / place).min((1.0 - x) / (1.0 - place)).max(0.0)
        };
        Self::at_rest((0..=pieces).map(shape).collect())
    }

    /// A string in the shape of one mode: a sine with `mode` arcs.
    #[must_use]
    pub fn mode(pieces: usize, mode: usize, height: f64) -> Self {
        let shape = |i: usize| height * (PI * (i * mode) as f64 / pieces as f64).sin();
        Self::at_rest((0..=pieces).map(shape).collect())
    }

    /// The heights now.
    #[must_use]
    pub fn heights(&self) -> &[f64] {
        &self.now
    }

    /// One step of time. A wave moves by one point.
    pub fn step(&mut self) {
        for i in 1..self.now.len() - 1 {
            self.before[i] = self.now[i - 1] + self.now[i + 1] - self.before[i];
        }
        std::mem::swap(&mut self.now, &mut self.before);
    }

    /// How much of each of the first `count` modes is in the shape now. The sum of the modes with
    /// these heights gives the string again.
    #[must_use]
    pub fn modes(&self, count: usize) -> Vec<f64> {
        let pieces = self.now.len() - 1;
        let part = |mode: usize| {
            let sine = |i: usize| (PI * (i * mode) as f64 / pieces as f64).sin();
            let heights = self.now.iter().enumerate();
            heights.map(|(i, h)| h * sine(i)).sum::<f64>() * 2.0 / pieces as f64
        };
        (1..=count).map(part).collect()
    }
}

/// Where the waves of two sources meet as mountain and mountain, on a line beside them.
///
/// The line is parallel to the line between the sources, at a `distance`. The answers are the
/// places on one side of the middle, which is the first one. There, one way is longer by a whole
/// number of wavelengths.
#[must_use]
pub fn bright_places(distance: f64, spacing: f64, wavelength: f64) -> Vec<f64> {
    // The places with the same difference of the two ways lie on a hyperbola.
    let place = |order: usize| {
        let a = 0.5 * order as f64 * wavelength;
        let b = (0.25 * spacing * spacing - a * a).sqrt();
        a * (distance / b).hypot(1.0)
    };
    let orders = 0..;
    orders
        .take_while(|&order| order as f64 * wavelength < spacing)
        .map(place)
        .collect()
}

/// Angle of a wave behind a border where its speed changes, with the law of Snell. `None` if the
/// border sends all of the wave back.
///
/// Both angles are in radians, measured from the line that is at right angles to the border.
#[must_use]
pub fn refracted_angle(angle: f64, speed_before: f64, speed_behind: f64) -> Option<f64> {
    let sine = angle.sin() * speed_behind / speed_before;
    (sine.abs() <= 1.0).then(|| sine.asin())
}

/// Wavelength in front of a source that moves, with the law of Doppler. A negative
/// `source_speed` gives the wavelength behind it. Both speeds have the same unit.
#[must_use]
pub fn doppler_wavelength(wavelength: f64, source_speed: f64, wave_speed: f64) -> f64 {
    wavelength * (1.0 - source_speed / wave_speed)
}

/// Places of the local maxima of a curve, between its points, from left to right.
///
/// A parabola through the highest point and its two neighbors gives the exact place. Maxima that
/// are lower than `threshold` do not count.
#[must_use]
pub fn peaks(values: &[f32], threshold: f32) -> Vec<f32> {
    let peak = |(i, v): (usize, &[f32])| {
        let (a, b, c) = (v[0], v[1], v[2]);
        let is_peak = b >= threshold && b > a && b >= c;
        is_peak.then(|| (i + 1) as f32 + 0.5 * (a - c) / (a - 2.0 * b + c))
    };
    values.windows(3).enumerate().filter_map(peak).collect()
}

/// Mean wavelength of a curve that goes up and down around zero, or `None` if it does not have a
/// whole wave.
#[must_use]
pub fn wavelength(values: &[f32]) -> Option<f32> {
    let crossing = |(i, v): (usize, &[f32])| {
        (v[0] <= 0.0 && v[1] > 0.0).then(|| i as f32 + v[0] / (v[0] - v[1]))
    };
    let mut crossings = values.windows(2).enumerate().filter_map(crossing);
    let first = crossings.next()?;
    let (count, last) = crossings.enumerate().last()?;
    Some((last - first) / (count + 1) as f32)
}
