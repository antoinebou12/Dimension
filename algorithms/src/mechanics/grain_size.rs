//! What the size of grains does, and how large they may be in a simulation.
//!
//! Three small experiments with the grains of [`dem`](super::dem). In a shaken box, large grains
//! climb to the top. In a box that is filled with two sizes, small grains fill the gaps between
//! large ones. And from a silo with a hole in its floor, less comes out per second when the grains
//! are larger, although the hole and the material stay the same.
//!
//! The last one matters for every simulation. Grains of half the size are four times as many in the
//! plane and eight times as many in space, and each of them needs steps of half the length. So
//! nobody computes real sand grain by grain, and larger grains take its place. The law of Beverloo,
//! Leniger and van de Velde, *The flow of granular solids through orifices*, 1961, tells how wrong
//! the flow is then: a border of the hole, about as wide as a grain, lets nothing through.

use super::dem::{Grain, Grains, Hopper, Impossible, Material};
use crate::more_statistic::Pcg32;
use std::collections::VecDeque;
use std::f64::consts::{PI, TAU};

const GRAVITY: f64 = 9.81;

/// Very soft rubber: the hopper of the module `dem` with a quarter of the stiffness, which halves
/// the number of steps.
pub const SOFT_RUBBER: Material = Material {
    young: 5e5,
    ..Hopper::RUBBER
};

/// A floor and two upright walls around x = 0.
fn tub(width: f64, height: f64) -> [[[f64; 2]; 2]; 3] {
    let half = 0.5 * width;
    let side = |x: f64| [[x, 0.0], [x, height]];
    [[[-half, 0.0], [half, 0.0]], side(-half), side(half)]
}

/// A shaken box with a few large grains that start below many small ones.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::grain_size::ShakenBox;
///
/// let mut shaken = ShakenBox::new(0.008, 2.5, 7)?;
/// let start = shaken.climb();
/// for _ in 0..120 {
///     shaken.advance(1.0 / 60.0);
/// }
/// assert!(start < 0.1 && shaken.climb() > start);
/// # Ok::<(), algorithms::mechanics::dem::Impossible>(())
/// ```
#[derive(Debug, Clone)]
pub struct ShakenBox {
    /// The grains and the walls. The large ones come first.
    pub inside: Grains,
    /// Largest acceleration of the box, divided by that of gravity. Below about 1, the pile stays
    /// in one piece.
    pub shaking: f64,
    large: usize,
    starts: Vec<f64>,
    clock: f64,
}

impl ShakenBox {
    /// Width of the box in meters.
    pub const WIDTH: f64 = 0.24;
    /// Height of the lid. Only single grains jump that high.
    pub const HEIGHT: f64 = 0.36;
    /// How often it goes up and down per second.
    pub const FREQUENCY: f64 = 10.0;
    /// Number of large grains.
    pub const LARGE: usize = 5;

    /// Fills the box to about 20 cm. `small` is the radius of the small grains in meters, and the
    /// large ones have `ratio` times this radius. All sizes vary by a tenth, or the grains would
    /// form a crystal.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if the grains do not fit.
    pub fn new(small: f64, ratio: f64, seed: u64) -> Result<Self, Impossible> {
        let large = small * ratio;
        if !(1.0..=4.0).contains(&ratio) || !(0.004..=0.012).contains(&small) || large > 0.022 {
            return Err(Impossible("this size of grains"));
        }
        let mut random = Pcg32::new(seed);
        let mut vary = |radius: f64| radius * (0.9 + 0.2 * random.unit());
        let mut grains = Vec::new();
        for i in 0..Self::LARGE {
            let x = Self::WIDTH * ((i as f64 + 0.5) / Self::LARGE as f64 - 0.5);
            grains.push(Grain::new([x, 1.1 * large], vary(large)));
        }
        let free = 0.5 * Self::WIDTH - 1.1 * small;
        let mut row = 0;
        loop {
            let y = 2.2 * large + (1.1 + 2.0 * f64::from(row)) * small;
            if y > 0.22 {
                break;
            }
            let mut x = -free + f64::from(row % 2) * small;
            while x <= free {
                grains.push(Grain::new([x, y], vary(small)));
                x += 2.25 * small;
            }
            row += 1;
        }
        let mut walls = tub(Self::WIDTH, Self::HEIGHT).to_vec();
        let half = 0.5 * Self::WIDTH;
        walls.push([[-half, Self::HEIGHT], [half, Self::HEIGHT]]);
        let mut inside = Grains::new(SOFT_RUBBER, grains, walls)?;
        // Everything falls into place before the shaking begins.
        inside.advance(0.7);
        let starts = inside.grains.iter().map(|g| g.place[1]).collect();
        Ok(Self {
            inside,
            shaking: 3.0,
            large: Self::LARGE,
            starts,
            clock: 0.0,
        })
    }

    /// Shakes for `time` seconds.
    pub fn advance(&mut self, time: f64) {
        // Short pieces, because the push of the shaking changes 48 times in each swing.
        let pieces = (time * 48.0 * Self::FREQUENCY).ceil().max(1.0);
        for _ in 0..pieces as usize {
            let phase = TAU * Self::FREQUENCY * self.clock;
            // The box stands still in this picture. For the grains, a floor that speeds up is the
            // same as stronger gravity.
            self.inside.gravity[1] = -GRAVITY * (1.0 + self.shaking * phase.sin());
            self.inside.advance(time / pieces);
            self.clock += time / pieces;
        }
    }

    /// How far up the box is now, in meters.
    #[must_use]
    pub fn shift(&self) -> f64 {
        let turn = TAU * Self::FREQUENCY;
        -self.shaking * GRAVITY / (turn * turn) * (turn * self.clock).sin()
    }

    /// Number of large grains, which come first.
    #[must_use]
    pub fn large(&self) -> usize {
        self.large
    }

    /// Height of each grain when the shaking began.
    #[must_use]
    pub fn starts(&self) -> &[f64] {
        &self.starts
    }

    /// Seconds of shaking.
    #[must_use]
    pub fn clock(&self) -> f64 {
        self.clock
    }

    /// Part of the small grains that lie below a large one, on average. 0 is the floor, 1 is the
    /// top, and a good mixture has 1/2.
    #[must_use]
    pub fn climb(&self) -> f64 {
        let (large, small) = self.inside.grains.split_at(self.large);
        let below = |g: &Grain| small.iter().filter(|s| s.place[1] < g.place[1]).count();
        let count: usize = large.iter().map(below).sum();
        count as f64 / (large.len() * small.len()) as f64
    }
}

/// A box that is filled with a mixture of two sizes and then tapped, to see how dense it gets.
#[derive(Debug, Clone)]
pub struct FilledBox {
    /// The grains and the walls.
    pub inside: Grains,
    large: f64,
    clock: f64,
}

impl FilledBox {
    /// Width of the box in meters.
    pub const WIDTH: f64 = 0.24;
    /// Seconds until everything has fallen, been tapped and come to rest.
    pub const DONE: f64 = 5.0;
    /// Seconds in which the grains fall.
    const FALL: f64 = 1.0;
    /// Seconds from one tap to the next.
    const PAUSE: f64 = 0.25;

    /// Mixes grains with a radius of `large` and others that are `ratio` times smaller. `share` is
    /// the part of the small ones, measured by the area that they cover in the picture.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if a number is out of range.
    pub fn new(large: f64, ratio: f64, share: f64, seed: u64) -> Result<Self, Impossible> {
        if !(0.0..=1.0).contains(&share) || !(1.0..=6.0).contains(&ratio) {
            return Err(Impossible("this mixture"));
        }
        if !(0.01..=0.02).contains(&large) {
            return Err(Impossible("this size of grains"));
        }
        const AREA: f64 = 0.024;
        let mut random = Pcg32::new(seed);
        // The next grain is always of the size that is missing the most.
        let (mut radii, mut areas) = (Vec::new(), [0.0; 2]);
        while areas[0] + areas[1] < AREA {
            let is_small = areas[1] < share * (areas[0] + areas[1]) || share == 1.0;
            let middle = if is_small { large / ratio } else { large };
            let radius = middle * (0.95 + 0.1 * random.unit());
            areas[usize::from(is_small)] += PI * radius * radius;
            radii.push(radius);
        }
        for i in (1..radii.len()).rev() {
            radii.swap(i, random.below(i as u32 + 1) as usize);
        }
        // Each grain gets a random free place in a band that moves up when it is full.
        let mut grains: Vec<Grain> = Vec::with_capacity(radii.len());
        let (mut band, mut tries) = (0.0, 0);
        for radius in radii {
            loop {
                let free = 0.5 * Self::WIDTH - 1.05 * radius;
                let x = free * (2.0 * random.unit() - 1.0);
                let y = band + 1.05 * radius + 0.06 * random.unit();
                let near = |g: &Grain| (g.place[0] - x).hypot(g.place[1] - y) < g.radius + radius;
                if !grains.iter().any(near) {
                    grains.push(Grain::new([x, y], radius));
                    break;
                }
                tries += 1;
                if tries % 40 == 0 {
                    band += 0.01;
                }
            }
        }
        // Smooth grains find their places faster.
        let smooth = Material {
            friction: 0.1,
            ..SOFT_RUBBER
        };
        Ok(Self {
            inside: Grains::new(smooth, grains, tub(Self::WIDTH, 2.0).to_vec())?,
            large,
            clock: 0.0,
        })
    }

    /// Lets the grains fall, and then taps the box a few times.
    pub fn advance(&mut self, time: f64) {
        const TAP: f64 = 0.05;
        let pieces = (time * 240.0).ceil().max(1.0);
        for _ in 0..pieces as usize {
            let since = (self.clock - Self::FALL).max(0.0) % Self::PAUSE;
            let taps = self.clock < Self::DONE - 1.0 && since < TAP;
            let push = if taps { (TAU * since / TAP).sin() } else { 0.0 };
            self.inside.gravity[1] = -GRAVITY * (1.0 + 1.8 * push);
            self.inside.advance(time / pieces);
            self.clock += time / pieces;
        }
    }

    /// Whether the box has come to rest.
    #[must_use]
    pub fn is_done(&self) -> bool {
        self.clock >= Self::DONE
    }

    /// The part of the box that the density is measured in: its lower left and upper right corner.
    /// Close to the walls and the surface, the gaps are larger, so they do not count.
    #[must_use]
    pub fn window(&self) -> [[f64; 2]; 2] {
        let border = 2.0 * self.large;
        let area: f64 = self.inside.grains.iter().map(|g| g.radius.powi(2)).sum();
        // The pile would be this high if its density were 0.9.
        let level = PI * area / (0.9 * Self::WIDTH);
        let half = 0.5 * Self::WIDTH - border;
        [[-half, border], [half, level - border]]
    }

    /// Part of the window that grains cover, from 0 to 1.
    #[must_use]
    pub fn density(&self) -> f64 {
        const SIDE: usize = 160;
        let [low, high] = self.window();
        let mut covered = vec![false; SIDE * SIDE];
        let step = [0, 1].map(|k| (high[k] - low[k]) / SIDE as f64);
        // Which points of a grid lie in a grain?
        for grain in &self.inside.grains {
            let first = [0, 1].map(|k| {
                let from = (grain.place[k] - grain.radius - low[k]) / step[k] - 0.5;
                (from.ceil().max(0.0) as usize).min(SIDE)
            });
            for row in first[1]..SIDE {
                let y = low[1] + (row as f64 + 0.5) * step[1] - grain.place[1];
                if y > grain.radius {
                    break;
                }
                for column in first[0]..SIDE {
                    let x = low[0] + (column as f64 + 0.5) * step[0] - grain.place[0];
                    if x > grain.radius {
                        break;
                    }
                    covered[row * SIDE + column] |= x * x + y * y < grain.radius * grain.radius;
                }
            }
        }
        covered.iter().filter(|c| **c).count() as f64 / covered.len() as f64
    }
}

/// The densest mixture if the small grains were endlessly small. `alone` is the density of one size
/// alone, and `share` the part of the small ones.
///
/// Up to some share, the small grains fit into the gaps and the large ones do not notice. Above it,
/// the large grains swim in the small ones, and each replaces a piece with gaps by a piece without.
#[must_use]
pub fn best_density(alone: f64, share: f64) -> f64 {
    let gaps_filled = alone / (1.0 - share).max(1e-9);
    let large_swim = 1.0 / (share / alone + 1.0 - share);
    gaps_filled.min(large_swim)
}

/// A silo with a hole in its flat floor. What falls out comes back in at the top.
#[derive(Debug, Clone)]
pub struct Silo {
    /// The grains and the walls.
    pub inside: Grains,
    grain: f64,
    hole: f64,
    random: Pcg32,
    clock: f64,
    /// When grains came out, and how much of the picture each covers.
    out: VecDeque<[f64; 2]>,
}

impl Silo {
    /// Width of the silo in meters.
    pub const WIDTH: f64 = 0.3;
    /// Grains that come back start at this height.
    pub const TOP: f64 = 0.42;
    /// Below this height, a grain has left.
    pub const BOTTOM: f64 = -0.06;
    /// How long it remembers what came out, in seconds.
    const MEMORY: f64 = 30.0;

    /// Fills a silo up to `level` meters with grains that are `grain` meters wide, give or take a
    /// tenth. The hole is closed for the first 0.4 s, which have passed when this returns.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if a size is out of range.
    pub fn new(grain: f64, hole: f64, level: f64, seed: u64) -> Result<Self, Impossible> {
        if !(0.002..=0.04).contains(&grain) || !(0.1..=0.38).contains(&level) {
            return Err(Impossible("this filling"));
        }
        let floor = floor(hole)?;
        let mut random = Pcg32::new(seed);
        let radius = 0.5 * grain;
        let free = 0.5 * Self::WIDTH - 1.12 * radius;
        let mut grains = Vec::new();
        let mut row = 0;
        loop {
            let y = (1.1 + 1.95 * f64::from(row)) * radius;
            if y > level {
                break;
            }
            let mut x = -free + f64::from(row % 2) * radius;
            while x <= free {
                let size = radius * (0.9 + 0.2 * random.unit());
                grains.push(Grain::new([x, y], size));
                x += 2.24 * radius;
            }
            row += 1;
        }
        let [closed, left, right] = tub(Self::WIDTH, Self::TOP + 0.1);
        let mut inside = Grains::new(SOFT_RUBBER, grains, vec![closed, closed, left, right])?;
        inside.advance(0.4);
        inside.walls[..2].copy_from_slice(&floor);
        Ok(Self {
            inside,
            grain,
            hole,
            random,
            clock: 0.0,
            out: VecDeque::new(),
        })
    }

    /// Makes the hole wider or narrower.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if the hole does not fit.
    pub fn set_hole(&mut self, hole: f64) -> Result<(), Impossible> {
        self.inside.walls[..2].copy_from_slice(&floor(hole)?);
        self.hole = hole;
        Ok(())
    }

    /// Moves everything by `time` seconds, and puts grains that fell out back in at the top.
    pub fn advance(&mut self, time: f64) {
        self.inside.advance(time);
        self.clock += time;
        for i in 0..self.inside.grains.len() {
            if self.inside.grains[i].place[1] < Self::BOTTOM {
                self.bring_back(i);
            }
        }
        while self
            .out
            .front()
            .is_some_and(|o| o[0] < self.clock - Self::MEMORY)
        {
            self.out.pop_front();
        }
    }

    /// Puts a grain in at the top, where it touches nothing. If there is no place, it falls on
    /// below the picture and tries again next time.
    fn bring_back(&mut self, index: usize) {
        let grains = &mut self.inside.grains;
        let radius = grains[index].radius;
        for try_number in 0..30 {
            let x = (0.5 * Self::WIDTH - 1.1 * radius) * (2.0 * self.random.unit() - 1.0);
            let y = Self::TOP + 0.02 * f64::from(try_number % 5);
            let near = |g: &Grain| (g.place[0] - x).hypot(g.place[1] - y) < g.radius + radius;
            if !grains.iter().any(near) {
                let angle = grains[index].angle;
                grains[index] = Grain::new([x, y], radius);
                grains[index].angle = angle;
                grains[index].speed[1] = -0.5;
                self.out.push_back([self.clock, PI * radius * radius]);
                return;
            }
        }
        grains[index].speed = [0.0; 2];
    }

    /// How much came out during the last `seconds`, at most 30: square meters of the picture that
    /// grains cover, per second.
    #[must_use]
    pub fn flow(&self, seconds: f64) -> f64 {
        let seconds = seconds.min(Self::MEMORY).min(self.clock.max(0.1));
        let recent = self
            .out
            .iter()
            .rev()
            .take_while(|o| o[0] > self.clock - seconds);
        recent.map(|o| o[1]).sum::<f64>() / seconds
    }

    /// Whether nothing came out for a second.
    #[must_use]
    pub fn is_blocked(&self) -> bool {
        self.clock > 1.0 && self.out.back().is_none_or(|o| o[0] < self.clock - 1.0)
    }

    /// Seconds since the hole opened.
    #[must_use]
    pub fn clock(&self) -> f64 {
        self.clock
    }

    /// Width of a grain and of the hole.
    #[must_use]
    pub fn sizes(&self) -> [f64; 2] {
        [self.grain, self.hole]
    }
}

/// Both parts of the floor beside a hole.
fn floor(hole: f64) -> Result<[[[f64; 2]; 2]; 2], Impossible> {
    if !(0.0..=0.6 * Silo::WIDTH).contains(&hole) {
        return Err(Impossible("this hole"));
    }
    let part = |side: f64| [[side * 0.5 * Silo::WIDTH, 0.0], [side * 0.5 * hole, 0.0]];
    Ok([part(-1.0), part(1.0)])
}

/// The law of Beverloo for a slit: flow = factor · √g · (hole − border · grain)^1.5.
///
/// Above the hole, grains fall freely from an arch that is about as high as the hole is wide. So
/// they arrive with a speed that grows with √(g · hole), and more of them fit through a wider hole.
/// For a round hole in space, the exponent is 2.5.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Beverloo {
    /// Flow without the border, compared to √g · hole^1.5.
    pub factor: f64,
    /// How much of the hole lets nothing through, in widths of a grain.
    pub border: f64,
}

impl Beverloo {
    /// Finds both numbers from runs, each given as the width of the hole, the width of a grain and
    /// the flow. `None` if they do not determine the law.
    ///
    /// The flow to the power 2/3 is a straight line, a · hole − b · grain, so least squares gives
    /// two equations for a and b.
    #[must_use]
    pub fn fit(runs: &[[f64; 3]]) -> Option<Self> {
        let sum = |f: &dyn Fn(f64, f64, f64) -> f64| -> f64 {
            runs.iter()
                .map(|&[hole, grain, flow]| f(hole, -grain, flow.powf(2.0 / 3.0)))
                .sum()
        };
        let (hh, hg, gg) = (
            sum(&|h, _, _| h * h),
            sum(&|h, g, _| h * g),
            sum(&|_, g, _| g * g),
        );
        let (hq, gq) = (sum(&|h, _, q| h * q), sum(&|_, g, q| g * q));
        let size = hh * gg - hg * hg;
        if size.is_nan() || size <= 1e-9 * hh * gg {
            return None;
        }
        let a = (hq * gg - gq * hg) / size;
        let b = (gq * hh - hq * hg) / size;
        (a > 0.0).then(|| Self {
            factor: a.powf(1.5) / GRAVITY.sqrt(),
            border: b / a,
        })
    }

    /// Flow through a hole, in square meters per second.
    #[must_use]
    pub fn flow(&self, hole: f64, grain: f64) -> f64 {
        self.factor * GRAVITY.sqrt() * (hole - self.border * grain).max(0.0).powf(1.5)
    }

    /// The flow compared to that of dust, for a grain that has this part of the width of the hole.
    #[must_use]
    pub fn share(&self, part: f64) -> f64 {
        (1.0 - self.border * part).max(0.0).powf(1.5)
    }

    /// The hole that lets as much of `simulated` grains through as `hole` does of `real` ones.
    #[must_use]
    pub fn hole_for(&self, hole: f64, real: f64, simulated: f64) -> f64 {
        hole + self.border * (simulated - real)
    }
}

/// How much work grains of one size are.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Work {
    /// Number of grains.
    pub grains: f64,
    /// Steps for each second.
    pub steps: f64,
}

impl Work {
    /// The work for a pile that covers `area` square meters of the picture, with grains that are
    /// `grain` meters wide.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if the material or the size is out of range.
    pub fn plane(material: Material, grain: f64, area: f64) -> Result<Self, Impossible> {
        let one = Grains::new(
            material,
            vec![Grain::new([0.0; 2], 0.5 * grain)],
            Vec::new(),
        )?;
        Ok(Self {
            grains: 0.84 * area / (0.25 * PI * grain * grain),
            steps: 1.0 / one.time_step(),
        })
    }

    /// The same for a pile in space with a volume in cubic meters.
    ///
    /// # Errors
    ///
    /// [`Impossible`] if the material or the size is out of range.
    pub fn space(material: Material, grain: f64, volume: f64) -> Result<Self, Impossible> {
        let steps = Self::plane(material, grain, 0.0)?.steps;
        let grains = 0.6 * volume / (PI / 6.0 * grain.powi(3));
        Ok(Self { grains, steps })
    }

    /// Moves of a grain for each second.
    #[must_use]
    pub fn moves(&self) -> f64 {
        self.grains * self.steps
    }
}

/// Fills a silo, lets the flow settle for 1 s and measures it for 12 s.
///
/// # Errors
///
/// [`Impossible`] if a size is out of range.
pub fn measure_flow(hole: f64, grain: f64) -> Result<f64, Impossible> {
    let mut silo = Silo::new(grain, hole, 0.36, 1)?;
    for _ in 0..13 * 60 {
        silo.advance(1.0 / 60.0);
    }
    Ok(silo.flow(12.0))
}

/// Fills five boxes with the same mixture and returns their mean density.
///
/// # Errors
///
/// [`Impossible`] if a number is out of range.
pub fn measure_density(ratio: f64, share: f64) -> Result<f64, Impossible> {
    let mut sum = 0.0;
    for seed in 1..=5 {
        let mut filled = FilledBox::new(0.012, ratio, share, seed)?;
        while !filled.is_done() {
            filled.advance(1.0 / 60.0);
        }
        sum += filled.density();
    }
    Ok(sum / 5.0)
}

/// Results of [`measure_flow`]: width of the hole, width of a grain, and flow.
pub const FLOWS: [[f64; 3]; 14] = [
    [0.06, 0.006, 0.0354],
    [0.06, 0.008, 0.0311],
    [0.06, 0.01, 0.0273],
    [0.06, 0.012, 0.025],
    [0.08, 0.006, 0.0599],
    [0.08, 0.008, 0.0534],
    [0.08, 0.01, 0.0488],
    [0.08, 0.013, 0.0424],
    [0.08, 0.016, 0.0375],
    [0.1, 0.008, 0.0817],
    [0.1, 0.01, 0.0744],
    [0.1, 0.013, 0.0659],
    [0.1, 0.016, 0.0596],
    [0.1, 0.02, 0.0525],
];

/// Results of [`measure_density`]: how many times smaller the small grains are, their share, and the
/// density.
pub const DENSITIES: [[f64; 3]; 21] = [
    [2.0, 0.0, 0.8938],
    [2.0, 0.1, 0.8701],
    [2.0, 0.2, 0.8684],
    [2.0, 0.3, 0.8799],
    [2.0, 0.45, 0.882],
    [2.0, 0.7, 0.881],
    [2.0, 1.0, 0.9019],
    [3.5, 0.0, 0.8938],
    [3.5, 0.1, 0.885],
    [3.5, 0.2, 0.903],
    [3.5, 0.3, 0.9053],
    [3.5, 0.45, 0.9035],
    [3.5, 0.7, 0.8971],
    [3.5, 1.0, 0.9002],
    [5.0, 0.0, 0.8938],
    [5.0, 0.1, 0.9015],
    [5.0, 0.2, 0.9225],
    [5.0, 0.3, 0.918],
    [5.0, 0.45, 0.914],
    [5.0, 0.7, 0.895],
    [5.0, 1.0, 0.9024],
];
