//! Occupancy grid: a map of cells, and for each the chance that something stands there.
//!
//! A beam says two things: all cells on its way are free, and the one at its end is not. Each cell
//! collects what the beams say. It does not store the chance p itself but `ln(p / (1 − p))`, the *log
//! odds*. Then the rule of Bayes becomes a sum: every beam adds a fixed number or takes one away. 0
//! means that nobody knows. The sum is limited, so that the map can still change its mind if
//! somebody moves a chair.
//!
//! A beam costs one step per cell on its way.
//!
//! Sources:
//! - H. Moravec and A. Elfes, "High Resolution Maps from Wide Angle Sonar", 1985.
//! - J. Amanatides and A. Woo, "A Fast Voxel Traversal Algorithm for Ray Tracing", 1987, for the
//!   walk through the cells.

use super::{Beam, Pose2};

/// What a beam adds to the cell that it hits. This is a chance of 70%.
pub const HIT: f32 = 0.85;
/// What it adds to a cell on its way. This is a chance of 40%.
pub const FREE: f32 = -0.4;
/// No cell is surer than this, which is 97%.
pub const LIMIT: f32 = 3.5;

/// Most cells of a map. What lies farther outside is not drawn.
const MOST: usize = 4_000_000;

/// A map that grows with what the robot sees.
///
/// # Examples
///
/// ```
/// use algorithms::robots::slam::{Beam, Pose2, map::Map};
///
/// let mut map = Map::new(0.1);
/// map.draw(&Pose2::default(), &[Beam { angle: 0.0, range: 2.0, hit: true }]);
/// assert!(map.chance([2.0, 0.0]) > 0.6); // a wall
/// assert!(map.chance([1.0, 0.0]) < 0.5); // free
/// assert_eq!(map.chance([3.0, 0.0]), 0.5); // nobody knows
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Map {
    cell: f64,
    /// The corner with the smallest x and y, in cells.
    low: [i64; 2],
    size: [usize; 2],
    odds: Vec<f32>,
    /// The scan that changed the cell last.
    changed: Vec<u32>,
    scans: u32,
}

impl Map {
    /// An empty map.
    #[must_use]
    pub fn new(cell: f64) -> Self {
        Self {
            cell: cell.max(1e-3),
            low: [0; 2],
            size: [0; 2],
            odds: Vec::new(),
            changed: Vec::new(),
            scans: 0,
        }
    }

    /// Draws what the robot sees from `pose`.
    pub fn draw(&mut self, pose: &Pose2, beams: &[Beam]) {
        let from = [pose.x / self.cell, pose.y / self.cell];
        let ends: Vec<([f64; 2], bool)> = beams
            .iter()
            .map(|beam| {
                let (sin, cos) = (pose.angle + beam.angle).sin_cos();
                let length = beam.range / self.cell;
                ([from[0] + length * cos, from[1] + length * sin], beam.hit)
            })
            .collect();
        self.make_room(from, &ends);
        self.scans += 1;
        // Walls first. A flat beam that just misses a wall must not erase what the others hit.
        for (end, _) in ends.iter().filter(|(_, hit)| *hit) {
            self.add(end.map(|v| v.floor() as i64), HIT);
        }
        for (end, _) in &ends {
            walk(from, *end, |cell| self.add(cell, FREE));
        }
    }

    /// Changes a cell, but only once per scan.
    fn add(&mut self, cell: [i64; 2], by: f32) {
        if let Some(index) = self.index(cell)
            && self.changed[index] != self.scans
        {
            self.changed[index] = self.scans;
            self.odds[index] = (self.odds[index] + by).clamp(-LIMIT, LIMIT);
        }
    }

    fn index(&self, cell: [i64; 2]) -> Option<usize> {
        let x = usize::try_from(cell[0] - self.low[0]).ok()?;
        let y = usize::try_from(cell[1] - self.low[1]).ok()?;
        (x < self.size[0] && y < self.size[1]).then(|| y * self.size[0] + x)
    }

    fn make_room(&mut self, from: [f64; 2], ends: &[([f64; 2], bool)]) {
        let mut low = [i64::MAX; 2];
        let mut high = [i64::MIN; 2];
        for place in ends.iter().map(|(end, _)| *end).chain([from]) {
            for k in 0..2 {
                low[k] = low[k].min(place[k].floor() as i64);
                high[k] = high[k].max(place[k].floor() as i64);
            }
        }
        let old = self.size.map(|n| n as i64);
        let fits = (0..2).all(|k| low[k] >= self.low[k] && high[k] < self.low[k] + old[k]);
        if fits {
            return;
        }
        // Some more than needed, so that this happens rarely.
        let spare = (2.0 / self.cell).ceil() as i64;
        for k in 0..2 {
            (low[k], high[k]) = (low[k] - spare, high[k] + spare);
            if old[k] > 0 {
                low[k] = low[k].min(self.low[k]);
                high[k] = high[k].max(self.low[k] + old[k] - 1);
            }
        }
        let size = [0, 1].map(|k| (high[k] - low[k] + 1) as usize);
        if size[0].saturating_mul(size[1]) > MOST {
            return;
        }
        let mut grown = Self {
            low,
            size,
            odds: vec![0.0; size[0] * size[1]],
            changed: vec![0; size[0] * size[1]],
            ..*self
        };
        for y in 0..self.size[1] {
            let row = y * self.size[0]..(y + 1) * self.size[0];
            let start = grown.index([self.low[0], self.low[1] + y as i64]);
            if let Some(start) = start {
                grown.odds[start..start + self.size[0]].copy_from_slice(&self.odds[row]);
            }
        }
        *self = grown;
    }

    /// The chance that something stands at this place, from 0 to 1.
    #[must_use]
    pub fn chance(&self, place: [f64; 2]) -> f64 {
        let cell = place.map(|v| (v / self.cell).floor() as i64);
        let odds = self.index(cell).map_or(0.0, |index| self.odds[index]);
        1.0 / (1.0 + f64::from(-odds).exp())
    }

    /// The log odds of all cells, row by row from the lowest y.
    #[must_use]
    pub fn odds(&self) -> &[f32] {
        &self.odds
    }

    /// Cells per row, and rows.
    #[must_use]
    pub fn size(&self) -> [usize; 2] {
        self.size
    }

    /// Side of a cell, in meters.
    #[must_use]
    pub fn cell(&self) -> f64 {
        self.cell
    }

    /// The corner with the smallest x and y, in meters.
    #[must_use]
    pub fn corner(&self) -> [f64; 2] {
        self.low.map(|v| v as f64 * self.cell)
    }
}

/// Visits the cells of size 1 on a straight way, without the last one.
pub fn walk(from: [f64; 2], to: [f64; 2], mut visit: impl FnMut([i64; 2])) {
    let mut cell = from.map(|v| v.floor() as i64);
    let end = to.map(|v| v.floor() as i64);
    let along = [to[0] - from[0], to[1] - from[1]];
    // The part of the way at which the next border in x and in y comes, and between two borders.
    let between = along.map(|v| 1.0 / v.abs());
    let mut next = [0, 1].map(|k| {
        let start = from[k] - from[k].floor();
        let left = if along[k] > 0.0 { 1.0 - start } else { start };
        if along[k] == 0.0 {
            f64::INFINITY
        } else {
            left * between[k]
        }
    });
    let steps = (end[0] - cell[0]).abs() + (end[1] - cell[1]).abs();
    for _ in 0..steps {
        visit(cell);
        let k = usize::from(next[1] < next[0]);
        cell[k] += if along[k] > 0.0 { 1 } else { -1 };
        next[k] += between[k];
    }
}
