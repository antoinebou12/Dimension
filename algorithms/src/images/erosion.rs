//! Rain that carves valleys into a mountain, one drop at a time.
//!
//! A drop runs downhill. Where it is fast and the way is steep, it can carry much and takes earth
//! along. Where it slows down, it leaves earth behind. After many thousand drops, there are
//! valleys, sharp ridges and flat ground at the foot of the slopes.
//!
//! Source: H. T. Beyer, *Implementation of a method for hydraulic erosion*, 2015.

use super::noise::{Recipe, noise};
use crate::more_statistic::random::Pcg32;

/// Heights of a round mountain made of noise, `size × size` of them, from 0 to 1.
///
/// The ground falls toward all sides, so that water finds a way off the map. In land that is only
/// noise, most water ends in hollows and fills them up.
#[must_use]
pub fn mountain(size: usize, recipe: &Recipe) -> Vec<f64> {
    let at = |k: usize| k as f64 / size as f64;
    let height = |i: usize| {
        let (x, y) = (at(i % size), at(i / size));
        let from_middle = (2.0 * x - 1.0).hypot(2.0 * y - 1.0);
        let dome = (1.0 - from_middle.powi(2) / 1.6).max(0.0);
        dome * (0.35 + 0.65 * noise(recipe, 2.6 * x, 2.6 * y))
    };
    (0..size * size).map(height).collect()
}

/// How drops behave. Heights go from 0 to 1, and lengths count the squares of the map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rain {
    /// How much a drop keeps its direction, from 0 (straight downhill) to almost 1.
    pub inertia: f64,
    /// How much a drop can carry.
    pub capacity: f64,
    /// Drops can still carry a little on ground that is flatter than this.
    pub least_slope: f64,
    /// Share of the free capacity that a drop fills in each step.
    pub erosion: f64,
    /// Share of the load above the capacity that a drop leaves in each step.
    pub deposition: f64,
    /// Share of the water that dries up in each step.
    pub evaporation: f64,
    /// How much a drop speeds up on its way down.
    pub gravity: f64,
    /// A drop takes earth from the ground up to this far away. With 0, valleys get very narrow.
    pub radius: usize,
    /// Most steps of a drop. Each step is as long as a square.
    pub steps: usize,
}

impl Default for Rain {
    fn default() -> Self {
        Self {
            inertia: 0.05,
            capacity: 4.0,
            least_slope: 0.01,
            erosion: 0.3,
            deposition: 0.3,
            evaporation: 0.01,
            gravity: 4.0,
            radius: 2,
            steps: 60,
        }
    }
}

/// One step of a drop, for looking at it closely.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    /// Column and row, with fractions.
    pub at: [f64; 2],
    /// Height of the ground.
    pub height: f64,
    /// How much earth the drop carries when it leaves this place.
    pub load: f64,
    /// How much it could carry.
    pub capacity: f64,
}

/// A map of heights that rain changes.
///
/// ```
/// use algorithms::images::erosion::{Rain, Terrain};
///
/// // A roof that falls to both sides.
/// let heights = (0..32 * 32).map(|i| 1.0 - (i % 32_i32 - 16).abs() as f64 / 16.0).collect();
/// let mut land = Terrain::new(32, 32, heights, 1);
/// let before = land.volume();
/// land.rain(500, &Rain::default());
/// assert!(land.moved() > 0.0);
/// assert!((land.volume() + land.washed_off() - before).abs() < 1e-9);
/// ```
#[derive(Debug, Clone)]
pub struct Terrain {
    width: usize,
    height: usize,
    heights: Vec<f64>,
    first: Vec<f64>,
    water: Vec<f64>,
    moved: f64,
    washed_off: f64,
    drops: usize,
    random: Pcg32,
}

impl Terrain {
    /// A map from `heights`, row by row. `seed` decides where the drops fall.
    ///
    /// # Panics
    ///
    /// If the number of heights is not `width * height`, or a side has fewer than two.
    #[must_use]
    pub fn new(width: usize, height: usize, heights: Vec<f64>, seed: u64) -> Self {
        assert!(width > 1 && height > 1, "the map needs at least one square");
        assert_eq!(heights.len(), width * height, "one height for each corner");
        Self {
            width,
            height,
            first: heights.clone(),
            water: vec![0.0; heights.len()],
            heights,
            moved: 0.0,
            washed_off: 0.0,
            drops: 0,
            random: Pcg32::new(seed),
        }
    }

    /// The heights, row by row.
    #[must_use]
    pub fn heights(&self) -> &[f64] {
        &self.heights
    }

    /// The heights before the rain.
    #[must_use]
    pub fn first_heights(&self) -> &[f64] {
        &self.first
    }

    /// How much water has passed each corner. Rivers have the most.
    #[must_use]
    pub fn water(&self) -> &[f64] {
        &self.water
    }

    /// Number of drops so far.
    #[must_use]
    pub const fn drops(&self) -> usize {
        self.drops
    }

    /// Sum of all heights.
    #[must_use]
    pub fn volume(&self) -> f64 {
        self.heights.iter().sum()
    }

    /// How much earth the drops picked up so far, no matter where they left it.
    #[must_use]
    pub const fn moved(&self) -> f64 {
        self.moved
    }

    /// How much earth has left the map over its edge.
    #[must_use]
    pub const fn washed_off(&self) -> f64 {
        self.washed_off
    }

    /// Height and slope at a place between the corners.
    #[must_use]
    pub fn ground(&self, [x, y]: [f64; 2]) -> (f64, [f64; 2]) {
        let (corner, u, v) = self.square([x, y]);
        let [a, b, c, d] = self.corners(corner).map(|i| self.heights[i]);
        let height = (a * (1.0 - u) + b * u) * (1.0 - v) + (c * (1.0 - u) + d * u) * v;
        let slope = [
            (b - a) * (1.0 - v) + (d - c) * v,
            (c - a) * (1.0 - u) + (d - b) * u,
        ];
        (height, slope)
    }

    /// The first corner of the square around a place, and where in the square the place is.
    fn square(&self, [x, y]: [f64; 2]) -> (usize, f64, f64) {
        let i = (x.max(0.0) as usize).min(self.width - 2);
        let j = (y.max(0.0) as usize).min(self.height - 2);
        (j * self.width + i, x - i as f64, y - j as f64)
    }

    const fn corners(&self, first: usize) -> [usize; 4] {
        [first, first + 1, first + self.width, first + self.width + 1]
    }

    /// Adds to the four corners around a place, the most to the closest one.
    fn spread(map: &mut [f64], corners: [usize; 4], u: f64, v: f64, amount: f64) {
        let shares = [(1.0 - u) * (1.0 - v), u * (1.0 - v), (1.0 - u) * v, u * v];
        for (corner, share) in corners.into_iter().zip(shares) {
            map[corner] += amount * share;
        }
    }

    /// The corners in a circle around a place with their shares, the largest in the middle.
    fn circle(&self, [x, y]: [f64; 2], radius: usize) -> Vec<(usize, f64)> {
        let range = |at: f64, end: usize| {
            let middle = at.round() as usize;
            middle.saturating_sub(radius)..(middle + radius + 1).min(end)
        };
        let mut shares = Vec::with_capacity((2 * radius + 1).pow(2));
        for j in range(y, self.height) {
            for i in range(x, self.width) {
                let share = radius as f64 + 1.0 - (i as f64 - x).hypot(j as f64 - y);
                if share > 0.0 {
                    shares.push((j * self.width + i, share));
                }
            }
        }
        let all: f64 = shares.iter().map(|(_, share)| share).sum();
        shares.iter_mut().for_each(|(_, share)| *share /= all);
        shares
    }

    /// Takes up to `amount` from a circle, but never digs deeper than `lowest`. Returns how much.
    fn dig(&mut self, at: [f64; 2], radius: usize, amount: f64, lowest: f64) -> f64 {
        let mut taken = 0.0;
        for (corner, share) in self.circle(at, radius) {
            let part = (amount * share).min(self.heights[corner] - lowest).max(0.0);
            self.heights[corner] -= part;
            taken += part;
        }
        taken
    }

    /// Lets `count` drops fall at random places.
    pub fn rain(&mut self, count: usize, rain: &Rain) {
        for _ in 0..count {
            let x = self.random.unit() * (self.width - 1) as f64;
            let y = self.random.unit() * (self.height - 1) as f64;
            self.fall([x, y], rain, |_| {});
        }
    }

    /// Lets one drop fall at a place and returns its way.
    pub fn follow(&mut self, at: [f64; 2], rain: &Rain) -> Vec<Step> {
        let mut way = Vec::new();
        let inside = |x: f64, end: usize| x.clamp(0.0, (end - 1) as f64 - 1e-9);
        let start = [inside(at[0], self.width), inside(at[1], self.height)];
        self.fall(start, rain, |step| way.push(step));
        way
    }

    fn fall(&mut self, mut at: [f64; 2], rain: &Rain, mut note: impl FnMut(Step)) {
        let (mut way, mut speed, mut water, mut load) = ([0.0; 2], 1.0_f64, 1.0, 0.0);
        self.drops += 1;
        for _ in 0..rain.steps {
            let (corner, u, v) = self.square(at);
            let corners = self.corners(corner);
            let (height, slope) = self.ground(at);
            for (way, slope) in way.iter_mut().zip(slope) {
                *way = *way * rain.inertia - slope * (1.0 - rain.inertia);
            }
            let length = way[0].hypot(way[1]);
            if length < 1e-9 {
                break;
            }
            way = way.map(|w| w / length);
            Self::spread(&mut self.water, corners, u, v, water);

            let next = [at[0] + way[0], at[1] + way[1]];
            let on_map = |x: f64, end: usize| (0.0..(end - 1) as f64).contains(&x);
            if !on_map(next[0], self.width) || !on_map(next[1], self.height) {
                note(Step {
                    at,
                    height,
                    load,
                    capacity: load,
                });
                self.washed_off += load;
                return;
            }
            let drop = height - self.ground(next).0;
            let capacity = drop.max(rain.least_slope) * speed * water * rain.capacity;
            if drop < 0.0 {
                // Uphill: the drop fills the hole behind it, as far as its load goes.
                let left = load.min(-drop);
                Self::spread(&mut self.heights, corners, u, v, left);
                load -= left;
            } else if load > capacity {
                let left = (load - capacity) * rain.deposition;
                Self::spread(&mut self.heights, corners, u, v, left);
                load -= left;
            } else {
                // Not deeper than the next place. Otherwise, the drop would dig a hole.
                let wanted = ((capacity - load) * rain.erosion).min(drop);
                let taken = self.dig(at, rain.radius, wanted, height - drop);
                self.moved += taken;
                load += taken;
            }
            note(Step {
                at,
                height,
                load,
                capacity,
            });
            speed = (speed * speed + drop * rain.gravity).max(0.0).sqrt();
            water *= 1.0 - rain.evaporation;
            at = next;
        }
        // The drop has dried up or stands still, and all of its load stays here.
        for (corner, share) in self.circle(at, rain.radius.max(1)) {
            self.heights[corner] += load * share;
        }
    }
}
