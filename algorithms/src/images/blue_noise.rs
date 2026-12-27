//! Blue noise: points and pixels that are random, but evenly spread.
//!
//! Points by pure chance form clumps and leave holes. A grid has neither, but the eye sees its
//! rows at once. Blue noise lies between them: every point has some space of its own, and there is
//! no pattern. The name comes from sound: such points have only short waves in them, and light
//! with short waves is blue.
//!
//! [`Darts`] finds such points one by one, [`mask`] sorts all pixels of a tile in such an order,
//! and [`dither`] uses the tile to draw a picture with two colors.
//!
//! Sources: R. Bridson, *Fast Poisson Disk Sampling in Arbitrary Dimensions*, 2007; R. Ulichney,
//! *The void-and-cluster method for dither array generation*, 1993; R. W. Floyd and L. Steinberg,
//! *An Adaptive Algorithm for Spatial Greyscale*, 1976; B. E. Bayer, 1973, for the ordered grid.

use crate::more_statistic::random::Pcg32;
use std::f64::consts::{SQRT_2, TAU};

/// How often to try next to a point before giving up on it.
pub const TRIES: usize = 30;

const NONE: u32 = u32::MAX;

/// One try to place a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Try {
    /// The place, from 0 to 1 in both directions.
    pub place: [f64; 2],
    /// Whether it was far enough from all other points.
    pub free: bool,
}

/// Random points in a square with a smallest distance between them (Poisson disk sampling).
///
/// The square has the size 1, and it continues at the opposite side. So copies of it fit together
/// without a seam.
#[derive(Debug, Clone)]
pub struct Darts {
    distance: f64,
    /// Cells of the grid in one direction.
    side: usize,
    /// The point in each cell. The cells are so small that there is never a second one.
    cells: Vec<u32>,
    points: Vec<[f64; 2]>,
    active: Vec<u32>,
    random: Pcg32,
}

impl Darts {
    /// A square with its first point.
    ///
    /// # Panics
    ///
    /// Panics if the distance is not between 0.001 and 0.5.
    #[must_use]
    pub fn new(distance: f64, seed: u64) -> Self {
        assert!((0.001..=0.5).contains(&distance));
        let side = (SQRT_2 / distance).ceil() as usize;
        let mut random = Pcg32::new(seed);
        let first = [random.unit(), random.unit()];
        let mut darts = Self {
            distance,
            side,
            cells: vec![NONE; side * side],
            points: Vec::new(),
            active: Vec::new(),
            random,
        };
        darts.add(first);
        darts
    }

    /// All points so far.
    #[must_use]
    pub fn points(&self) -> &[[f64; 2]] {
        &self.points
    }

    /// The points that may still have room next to them.
    #[must_use]
    pub fn active(&self) -> &[u32] {
        &self.active
    }

    fn cell(&self, place: [f64; 2]) -> [usize; 2] {
        place.map(|x| ((x * self.side as f64) as usize).min(self.side - 1))
    }

    fn add(&mut self, place: [f64; 2]) {
        let [i, j] = self.cell(place);
        let index = self.points.len() as u32;
        self.cells[j * self.side + i] = index;
        self.points.push(place);
        self.active.push(index);
    }

    /// Whether no point is closer than the smallest distance. Only 25 cells have to be checked.
    fn free(&self, place: [f64; 2]) -> bool {
        let [i, j] = self.cell(place);
        let side = self.side;
        (0..25).all(|k| {
            let (a, b) = ((i + side + k % 5 - 2) % side, (j + side + k / 5 - 2) % side);
            let other = self.cells[b * side + a];
            other == NONE || distance(place, self.points[other as usize]) >= self.distance
        })
    }

    /// Picks an active point and tries up to [`TRIES`] places around it, between one and two times
    /// the smallest distance away. The first free place becomes a point. If there is none, the
    /// active point is finished.
    ///
    /// Returns the point and appends all tries, or returns nothing if no point is active.
    pub fn step(&mut self, tries: &mut Vec<Try>) -> Option<usize> {
        if self.active.is_empty() {
            return None;
        }
        let pick = self.random.below(self.active.len() as u32) as usize;
        let from = self.active[pick] as usize;
        let [x, y] = self.points[from];
        for _ in 0..TRIES {
            // The root gives every part of the ring the same chance, because outer rings are longer.
            let far = self.distance * (1.0 + 3.0 * self.random.unit()).sqrt();
            let (sin, cos) = (TAU * self.random.unit()).sin_cos();
            let place = [x + far * cos, y + far * sin].map(|x| x.rem_euclid(1.0));
            let free = self.free(place);
            tries.push(Try { place, free });
            if free {
                self.add(place);
                return Some(from);
            }
        }
        self.active.swap_remove(pick);
        Some(from)
    }

    /// Fills the square and returns the points.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::images::blue_noise::{Darts, distance};
    ///
    /// let points = Darts::new(0.1, 1).fill();
    /// // About 0.6 divided by the square of the distance.
    /// assert!((50..70).contains(&points.len()));
    /// assert!(points[1..].iter().all(|&p| distance(p, points[0]) >= 0.1));
    /// ```
    #[must_use]
    pub fn fill(mut self) -> Vec<[f64; 2]> {
        let mut tries = Vec::with_capacity(TRIES);
        while self.step(&mut tries).is_some() {
            tries.clear();
        }
        self.points
    }
}

/// The distance between two places in a square of the size 1 that continues at the opposite side.
#[must_use]
pub fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    let [x, y] = [0, 1].map(|k| {
        let d = (a[k] - b[k]).abs();
        d.min(1.0 - d)
    });
    x.hypot(y)
}

/// Which waves a set of points has in it: `side` × `side` numbers, row by row.
///
/// The number in the middle belongs to the wave without any repetition. The one that is `i` columns
/// and `j` rows away from it belongs to the wave with `i` and `j` repetitions across the square.
/// Points by pure chance have about 1 everywhere, apart from the middle.
#[must_use]
pub fn waves(points: &[[f64; 2]], side: usize) -> Vec<f64> {
    let mut sums = vec![[0.0; 2]; side * side];
    let middle = (side / 2) as f64;
    // The turns of all waves at one place, one step after the other.
    let turns = |x: f64, row: &mut [[f64; 2]]| {
        let (sin, cos) = (-TAU * x).sin_cos();
        let (mut im, mut re) = (TAU * middle * x).sin_cos();
        for turn in row {
            *turn = [re, im];
            (re, im) = (re * cos - im * sin, re * sin + im * cos);
        }
    };
    let (mut across, mut down) = (vec![[0.0; 2]; side], vec![[0.0; 2]; side]);
    for &[x, y] in points {
        turns(x, &mut across);
        turns(y, &mut down);
        for (row, b) in sums.chunks_exact_mut(side).zip(&down) {
            for (sum, a) in row.iter_mut().zip(&across) {
                sum[0] += a[0] * b[0] - a[1] * b[1];
                sum[1] += a[0] * b[1] + a[1] * b[0];
            }
        }
    }
    let count = points.len().max(1) as f64;
    let power = |[re, im]: [f64; 2]| (re * re + im * im) / count;
    sums.into_iter().map(power).collect()
}

/// The mean of [`waves`] over all directions, for 0, 1, 2 and more repetitions.
///
/// # Panics
///
/// Panics if the numbers do not form a square of this size.
#[must_use]
pub fn rings(waves: &[f64], side: usize) -> Vec<f64> {
    assert_eq!(waves.len(), side * side);
    let middle = (side / 2) as f64;
    let mut rings = vec![(0.0, 0.0); side / 2];
    for (i, wave) in waves.iter().enumerate() {
        let far = ((i % side) as f64 - middle).hypot((i / side) as f64 - middle);
        if let Some((sum, count)) = rings.get_mut(far.round() as usize) {
            *sum += wave;
            *count += 1.0;
        }
    }
    rings.into_iter().map(|(sum, count)| sum / count).collect()
}

/// A tile of `side` × `side` pixels, each with its place in an order. Whatever part of the order you
/// take from its start, those pixels are spread evenly (the void-and-cluster method).
///
/// It costs O(n²) for n pixels. That is about 20 ms for 64 × 64, and 256 times as much for
/// 256 × 256, so large tiles are better kept in a file.
///
/// # Panics
///
/// Panics if the side is less than 8 or more than 256.
#[must_use]
pub fn mask(side: usize, seed: u64) -> Vec<u16> {
    assert!((8..=256).contains(&side));
    let count = side * side;
    let mut crowd = Crowd::new(side);

    // Start with a tenth of the pixels by chance. Then move the pixel in the tightest cluster to the
    // largest hole, until it would go back to where it came from.
    let mut order: Vec<usize> = (0..count).collect();
    Pcg32::new(seed).shuffle(&mut order);
    let first = count / 10;
    order[..first].iter().for_each(|&i| crowd.put(i, true));
    loop {
        let tight = crowd.tightest();
        crowd.put(tight, false);
        let hole = crowd.emptiest();
        crowd.put(hole, true);
        if hole == tight {
            break;
        }
    }

    // The first tenth in order: the tightest pixel is the last one, and so on.
    let mut ranks = vec![0; count];
    let start = crowd.clone();
    for rank in (0..first).rev() {
        let tight = crowd.tightest();
        crowd.put(tight, false);
        ranks[tight] = rank as u16;
    }
    // All others go into the largest hole that is left.
    crowd = start;
    for rank in first..count {
        let hole = crowd.emptiest();
        crowd.put(hole, true);
        ranks[hole] = rank as u16;
    }
    ranks
}

/// Which pixels are taken, and how crowded it is around each pixel.
#[derive(Clone)]
struct Crowd {
    side: usize,
    taken: Vec<bool>,
    crowded: Vec<f32>,
    /// How much a pixel adds at each distance across and down.
    bell: Vec<f32>,
}

impl Crowd {
    fn new(side: usize) -> Self {
        // The paper recommends this width of the bell curve.
        const WIDTH: f32 = 1.5;
        let away = |i: usize| i.min(side - i) as f32;
        let bell = |i: usize| {
            let far = away(i % side).powi(2) + away(i / side).powi(2);
            (-far / (2.0 * WIDTH * WIDTH)).exp()
        };
        Self {
            side,
            taken: vec![false; side * side],
            crowded: vec![0.0; side * side],
            bell: (0..side * side).map(bell).collect(),
        }
    }

    fn put(&mut self, pixel: usize, taken: bool) {
        self.taken[pixel] = taken;
        let sign = if taken { 1.0 } else { -1.0 };
        let (x, y) = (pixel % self.side, pixel / self.side);
        for (j, row) in self.crowded.chunks_exact_mut(self.side).enumerate() {
            let start = (j + self.side - y) % self.side * self.side;
            let bell = &self.bell[start..start + self.side];
            // The tile continues at the opposite side.
            let (before, after) = row.split_at_mut(x);
            let (near, far) = bell.split_at(self.side - x);
            after.iter_mut().zip(near).for_each(|(c, b)| *c += sign * b);
            before.iter_mut().zip(far).for_each(|(c, b)| *c += sign * b);
        }
    }

    fn tightest(&self) -> usize {
        let taken = (0..self.taken.len()).filter(|&i| self.taken[i]);
        taken
            .max_by(|&a, &b| self.crowded[a].total_cmp(&self.crowded[b]))
            .unwrap_or(0)
    }

    fn emptiest(&self) -> usize {
        let free = (0..self.taken.len()).filter(|&i| !self.taken[i]);
        free.min_by(|&a, &b| self.crowded[a].total_cmp(&self.crowded[b]))
            .unwrap_or(0)
    }
}

/// How [`dither`] decides between black and white.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dither {
    /// Everything above half of the brightness is white.
    Half,
    /// Each pixel has a random limit.
    Chance,
    /// The limits come from a regular pattern of 8 × 8 pixels.
    Grid,
    /// The limits come from a [`mask`].
    Blue,
    /// Each pixel hands its error on to its neighbors (Floyd and Steinberg).
    Handing,
}

/// Turns brightness from 0 to 1 into black (`false`) and white (`true`), row by row.
///
/// The `tile` is a [`mask`] and is needed for [`Dither::Blue`] only.
///
/// # Panics
///
/// Panics if the rows are not complete or the tile is not a square.
#[must_use]
pub fn dither(brightness: &[f32], width: usize, how: Dither, tile: &[u16]) -> Vec<bool> {
    assert!(brightness.len().is_multiple_of(width));
    let side = tile.len().isqrt();
    assert_eq!(side * side, tile.len());
    if how == Dither::Handing {
        return hand_on(brightness, width);
    }
    let mut random = Pcg32::new(1);
    let mut limit = |x: usize, y: usize| match how {
        Dither::Chance => random.unit_f32(),
        Dither::Grid => (bayer(x, y) as f32 + 0.5) / 64.0,
        Dither::Blue if side > 0 => {
            (f32::from(tile[y % side * side + x % side]) + 0.5) / tile.len() as f32
        }
        _ => 0.5,
    };
    let pixels = brightness.iter().enumerate();
    pixels
        .map(|(i, &b)| b > limit(i % width, i / width))
        .collect()
}

/// The order of the pixels in a square of 8 × 8, from 0 to 63: each step fills the largest gaps.
fn bayer(x: usize, y: usize) -> usize {
    (0..3).fold(0, |order, bit| {
        let (a, b) = (x >> bit & 1, y >> bit & 1);
        order << 2 | (a ^ b) << 1 | b
    })
}

fn hand_on(brightness: &[f32], width: usize) -> Vec<bool> {
    // The errors for this row and the next one, with a spare pixel on both sides.
    let (mut now, mut next) = (vec![0.0; width + 2], vec![0.0; width + 2]);
    let mut white = Vec::with_capacity(brightness.len());
    for row in brightness.chunks_exact(width) {
        for (x, b) in row.iter().enumerate() {
            let wanted = b + now[x + 1];
            let bright = wanted > 0.5;
            let error = (wanted - f32::from(u8::from(bright))) / 16.0;
            now[x + 2] += 7.0 * error;
            next[x] += 3.0 * error;
            next[x + 1] += 5.0 * error;
            next[x + 2] += error;
            white.push(bright);
        }
        std::mem::swap(&mut now, &mut next);
        next.fill(0.0);
    }
    white
}

/// How far the picture is off when seen from a distance: the usual difference between the mean
/// brightness of blocks of `block` × `block` pixels before and after, from 0 to 1.
///
/// # Panics
///
/// Panics if both pictures do not have the same size or if no block fits.
#[must_use]
pub fn blurred_error(brightness: &[f32], white: &[bool], width: usize, block: usize) -> f64 {
    assert_eq!(brightness.len(), white.len());
    let (columns, rows) = (width / block, brightness.len() / width / block);
    assert!(columns * rows > 0);
    let mut sum = 0.0;
    for i in 0..columns * rows {
        let (left, top) = (i % columns * block, i / columns * block);
        let mut difference = 0.0;
        for y in top..top + block {
            for x in left..left + block {
                let k = y * width + x;
                difference += f64::from(brightness[k]) - f64::from(u8::from(white[k]));
            }
        }
        sum += (difference / (block * block) as f64).powi(2);
    }
    (sum / (columns * rows) as f64).sqrt()
}
