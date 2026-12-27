//! Spots and stripes from two substances that react and spread.
//!
//! In 1952, Alan Turing wrote down how a pattern can grow out of an even mix: two substances react
//! with each other, and one of them spreads faster than the other. This file has the model of Gray
//! and Scott. A dish is full of the substance U. Two pieces of V turn one piece of U into a third
//! V, fresh U flows in all the time, and a drain takes a part of everything away. Each step costs a
//! few additions per cell, because a cell only looks at its four neighbors.
//!
//! Sources:
//! - P. Gray and S. Scott, "Autocatalytic reactions in the isothermal, continuous stirred tank
//!   reactor", Chemical Engineering Science 39, 1984, for the reaction.
//! - J. Pearson, "Complex Patterns in a Simple System", Science 261, 1993, for the equations, the
//!   speeds of spreading, the start and the map of patterns.
//! - A. Turing, "The Chemical Basis of Morphogenesis", 1952, for [`growth`].

use crate::more_statistic::Pcg32;

/// The four numbers of the model. All of them are parts per unit of time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// How much of the dish is replaced by fresh U.
    pub feed: f32,
    /// How much of V falls apart, in addition to what the drain takes away.
    pub kill: f32,
    /// How much U each cell gives to each of its neighbors.
    pub spread_u: f32,
    /// The same for V.
    pub spread_v: f32,
}

impl Settings {
    /// Settings with the speeds of Pearson: U spreads twice as fast as V.
    ///
    /// He used 2·10⁻⁵ for U on a square with sides of 2.5 and 256 cells. A cell is 2.5 / 256 wide,
    /// so that is 0.21 for each neighbor.
    #[must_use]
    pub fn new(feed: f32, kill: f32) -> Self {
        Self {
            feed,
            kill,
            spread_u: 0.21,
            spread_v: 0.105,
        }
    }
}

/// How fast U and V change in one cell, and why. Positive numbers mean that there is more.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Changes {
    /// What U and V get from the neighbors, minus what they give away.
    pub spread: [f32; 2],
    /// The amount that the reaction takes from U and adds to V.
    pub reaction: f32,
    /// Fresh U that flows in.
    pub feed: f32,
    /// What leaves of U and V, as positive numbers.
    pub removal: [f32; 2],
}

/// A flat dish with U and V in each cell. What leaves at one edge comes back at the opposite one.
///
/// # Examples
///
/// ```
/// use algorithms::fields::reaction_diffusion::{Dish, Settings};
///
/// let mut dish = Dish::new(40, 40, Settings::new(0.029, 0.057));
/// dish.drop_v(20.0, 20.0, 4.0);
/// let before: f32 = dish.v().sum();
/// (0..2000).for_each(|_| dish.step(0.5));
/// // The drop has grown into a pattern that fills the dish.
/// assert!(dish.v().sum::<f32>() > 5.0 * before);
/// ```
#[derive(Debug, Clone)]
pub struct Dish {
    width: usize,
    height: usize,
    /// Rows from the top, with one more cell on every side that repeats the opposite edge. So the
    /// loop over the cells never asks whether it is at an edge.
    u: Vec<f32>,
    v: Vec<f32>,
    next_u: Vec<f32>,
    next_v: Vec<f32>,
    /// One number for each row.
    feed: Vec<f32>,
    /// One number for each column.
    kill: Vec<f32>,
    spread: [f32; 2],
}

impl Dish {
    /// A dish with nothing but U.
    ///
    /// # Panics
    ///
    /// If the dish has no cells.
    #[must_use]
    pub fn new(width: usize, height: usize, settings: Settings) -> Self {
        assert!(width > 0 && height > 0, "a dish needs at least one cell");
        let cells = (width + 2) * (height + 2);
        Self {
            width,
            height,
            u: vec![1.0; cells],
            v: vec![0.0; cells],
            next_u: vec![1.0; cells],
            next_v: vec![0.0; cells],
            feed: vec![settings.feed; height],
            kill: vec![settings.kill; width],
            spread: [settings.spread_u, settings.spread_v],
        }
    }

    /// Changes the numbers of the model. What is in the dish stays.
    pub fn set(&mut self, settings: Settings) {
        self.feed.fill(settings.feed);
        self.kill.fill(settings.kill);
        self.spread = [settings.spread_u, settings.spread_v];
    }

    /// Gives each row its own feed and each column its own kill, so that one dish shows a whole map
    /// of patterns.
    ///
    /// The feed goes from `feed[0]` in the first row to `feed[1]` in the last one, and the kill from
    /// `kill[0]` in the first column to `kill[1]` in the last one.
    pub fn set_map(&mut self, feed: [f32; 2], kill: [f32; 2]) {
        for (cells, [first, last]) in [(&mut self.feed, feed), (&mut self.kill, kill)] {
            let steps = (cells.len() - 1).max(1) as f32;
            for (i, cell) in cells.iter_mut().enumerate() {
                *cell = first + (last - first) * i as f32 / steps;
            }
        }
    }

    /// Place of a cell in the lists. The first column and row have the number 0.
    fn index(&self, x: usize, y: usize) -> usize {
        (y + 1) * (self.width + 2) + x + 1
    }

    /// U and V in a cell.
    #[must_use]
    pub fn at(&self, x: usize, y: usize) -> [f32; 2] {
        let i = self.index(x, y);
        [self.u[i], self.v[i]]
    }

    /// Puts U and V into a cell.
    pub fn put(&mut self, x: usize, y: usize, [u, v]: [f32; 2]) {
        let i = self.index(x, y);
        (self.u[i], self.v[i]) = (u, v);
    }

    fn cells<'a>(&'a self, field: &'a [f32]) -> impl Iterator<Item = f32> + 'a {
        let rows = field.chunks_exact(self.width + 2).skip(1).take(self.height);
        rows.flat_map(|row| row[1..=self.width].iter().copied())
    }

    /// U in all cells, row by row from the top.
    pub fn u(&self) -> impl Iterator<Item = f32> + '_ {
        self.cells(&self.u)
    }

    /// V in all cells, row by row from the top.
    pub fn v(&self) -> impl Iterator<Item = f32> + '_ {
        self.cells(&self.v)
    }

    /// Puts a round drop into the dish: half as much U as usual, and a quarter of V.
    ///
    /// These are the amounts that Pearson started with.
    pub fn drop_v(&mut self, x: f32, y: f32, radius: f32) {
        self.paint(x, y, radius, [0.5, 0.25]);
    }

    /// Gives all cells in a circle the same U and V. A circle at an edge goes on at the other side.
    pub fn paint(&mut self, x: f32, y: f32, radius: f32, mix: [f32; 2]) {
        // The shorter way between two places, inside or across the edge.
        let far = |a: f32, b: usize, size: usize| {
            let d = (a - b as f32).abs() % size as f32;
            d.min(size as f32 - d)
        };
        for row in 0..self.height {
            let down = far(y, row, self.height);
            if down > radius {
                continue;
            }
            for column in 0..self.width {
                if far(x, column, self.width).hypot(down) <= radius {
                    self.put(column, row, mix);
                }
            }
        }
    }

    /// Fills the whole dish with one mix.
    pub fn fill(&mut self, [u, v]: [f32; 2]) {
        self.u.fill(u);
        self.v.fill(v);
    }

    /// Changes each amount by chance, by up to `part` of it in both directions. No real mix is
    /// perfectly even.
    pub fn shake(&mut self, part: f32, random: &mut Pcg32) {
        for amount in self.u.iter_mut().chain(&mut self.v) {
            *amount *= 1.0 + part * (2.0 * random.unit_f32() - 1.0);
        }
    }

    /// Copies the cells at each edge to the frame at the opposite side.
    fn wrap(&mut self) {
        let (width, height, stride) = (self.width, self.height, self.width + 2);
        for field in [&mut self.u, &mut self.v] {
            for row in field.chunks_exact_mut(stride) {
                row[0] = row[width];
                row[width + 1] = row[1];
            }
            field.copy_within(height * stride..(height + 1) * stride, 0);
            field.copy_within(stride..2 * stride, (height + 1) * stride);
        }
    }

    /// Goes on in time, with all changes as they are at the beginning of the step.
    ///
    /// Take steps of 1/2 or less for the speeds of Pearson. He used 1, which works for most
    /// patterns, but not where V gets dense.
    ///
    /// No setting makes the numbers explode. What leaves a cell is a part of what is there, and all
    /// parts together are never more than the whole. So U stays between 0 and 1, and V never falls
    /// below 0.
    ///
    /// # Panics
    ///
    /// If the step is so long that a cell would lose more than it has, by spreading and by what flows
    /// out or is removed.
    pub fn step(&mut self, time: f32) {
        self.wrap();
        let [spread_u, spread_v] = self.spread.map(|part| part * time);
        let removed = time * self.kill.iter().copied().fold(0.0, f32::max);
        let (width, stride) = (self.width, self.width + 2);
        let rows = self.next_u.chunks_exact_mut(stride);
        let rows = rows.zip(self.next_v.chunks_exact_mut(stride));
        for ((y, (next_u, next_v)), feed) in rows.enumerate().skip(1).zip(&self.feed) {
            let u = Row::new(&self.u, y, width);
            let v = Row::new(&self.v, y, width);
            let (next_u, next_v) = (&mut next_u[1..=width], &mut next_v[1..=width]);
            let fresh = feed * time;
            // The part of U that is left for the reaction. V above 1 would need more than that, but
            // no pattern has so much V.
            let most = 1.0 - 4.0 * spread_u - fresh;
            // The part of V that stays in the column with the highest kill rate.
            let stays = 1.0 - 4.0 * spread_v - fresh - removed;
            assert!(most >= 0.0 && stays >= 0.0, "the time step is too long");
            for (x, kill) in self.kill[..width].iter().enumerate() {
                let (here_u, here_v) = (u.here[x], v.here[x]);
                let reaction = here_u * (time * here_v * here_v).min(most);
                next_u[x] = here_u + spread_u * u.gain(x) - reaction + fresh * (1.0 - here_u);
                next_v[x] =
                    here_v + spread_v * v.gain(x) + reaction - (fresh + kill * time) * here_v;
            }
        }
        std::mem::swap(&mut self.u, &mut self.next_u);
        std::mem::swap(&mut self.v, &mut self.next_v);
    }

    /// Why U and V change in a cell at this moment, per unit of time.
    #[must_use]
    pub fn changes(&self, x: usize, y: usize) -> Changes {
        let left = (x + self.width - 1) % self.width;
        let above = (y + self.height - 1) % self.height;
        let (right, below) = ((x + 1) % self.width, (y + 1) % self.height);
        let around = [[left, y], [right, y], [x, above], [x, below]].map(|[x, y]| self.at(x, y));
        let here = self.at(x, y);
        let [u, v] = here;
        let feed = self.feed[y];
        Changes {
            spread: [0, 1].map(|k| {
                let sum: f32 = around.iter().map(|cell| cell[k]).sum();
                self.spread[k] * (sum - 4.0 * here[k])
            }),
            reaction: u * v * v,
            feed,
            removal: [feed * u, (feed + self.kill[x]) * v],
        }
    }
}

/// A row of a field with its neighbors on all four sides, without the frame.
struct Row<'a> {
    above: &'a [f32],
    left: &'a [f32],
    here: &'a [f32],
    right: &'a [f32],
    below: &'a [f32],
}

impl<'a> Row<'a> {
    fn new(field: &'a [f32], y: usize, width: usize) -> Self {
        // All five have the same length, so the compiler can take several cells at a time.
        let from = |start: usize| &field[start..][..width];
        let (stride, first) = (width + 2, y * (width + 2) + 1);
        Self {
            above: from(first - stride),
            left: from(first - 1),
            here: from(first),
            right: from(first + 1),
            below: from(first + stride),
        }
    }

    /// What the four neighbors have more than this cell, all together.
    #[inline]
    fn gain(&self, x: usize) -> f32 {
        // Opposite neighbors come in pairs, so that a mirrored dish gets exactly the same rounding.
        (self.left[x] + self.right[x]) + (self.above[x] + self.below[x]) - 4.0 * self.here[x]
    }
}

/// The even mixes of U and V that stay as they are, beginning with the one without V.
///
/// There is always the dish with nothing but U. If (F + k)² is less than F / 4, there are two more
/// with V in them. The last one has the most of V.
///
/// # Examples
///
/// ```
/// use algorithms::fields::reaction_diffusion::even_mixes;
///
/// assert_eq!(even_mixes(0.035, 0.065), [[1.0, 0.0]]);
/// assert_eq!(even_mixes(0.04, 0.05).len(), 3);
/// ```
#[must_use]
pub fn even_mixes(feed: f64, kill: f64) -> Vec<[f64; 2]> {
    let mut mixes = vec![[1.0, 0.0]];
    let loss = feed + kill;
    let root = 1.0 - 4.0 * loss * loss / feed;
    if root > 0.0 {
        for sign in [1.0, -1.0] {
            let u = 0.5 * (1.0 + sign * root.sqrt());
            mixes.push([u, loss / u]);
        }
    }
    mixes
}

/// How fast a tiny wave grows on an even mix, per unit of time. It shrinks if this is negative.
///
/// This is Turing's test. `wavelength` counts cells, along the rows of the dish, and an infinite
/// one means that the whole dish changes together. A pattern grows out of almost nothing if the
/// mix is stable as a whole, but some waves grow.
///
/// # Examples
///
/// ```
/// use algorithms::fields::reaction_diffusion::{Settings, even_mixes, growth};
///
/// let slow_v = Settings { spread_v: 0.21 / 4.0, ..Settings::new(0.05, 0.0605) };
/// let mix = *even_mixes(0.05, 0.0605).last().unwrap();
/// assert!(growth(slow_v, mix, f64::INFINITY) < 0.0);
/// assert!(growth(slow_v, mix, 16.0) > 0.0);
/// ```
#[must_use]
pub fn growth(settings: Settings, [u, v]: [f64; 2], wavelength: f64) -> f64 {
    let [feed, kill, spread_u, spread_v] = [
        settings.feed,
        settings.kill,
        settings.spread_u,
        settings.spread_v,
    ]
    .map(f64::from);
    // How much more or less the four neighbors have, as a multiple of the height of the wave.
    let bend = 4.0 * (std::f64::consts::PI / wavelength).sin().powi(2);
    // A little more of U or of V changes the speeds of U and V by these amounts.
    let [a, b] = [-v * v - feed - spread_u * bend, -2.0 * u * v];
    let [c, d] = [v * v, 2.0 * u * v - feed - kill - spread_v * bend];
    // The larger eigenvalue of this matrix, or its real part.
    let (half, product) = (0.5 * (a + d), a * d - b * c);
    half + (half * half - product).max(0.0).sqrt()
}
