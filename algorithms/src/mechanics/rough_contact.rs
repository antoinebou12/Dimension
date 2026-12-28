//! Rough surfaces touch only on their highest peaks, and the area that really touches grows almost
//! in proportion to the load.
//!
//! Each peak is a small elastic ball, and Hertz calculated how such a ball gets flat on a plate. For
//! one ball, eight times the load gives only four times the area. Greenwood and Williamson looked at
//! many balls with random heights. More load makes the old spots larger, but it also brings new,
//! small spots. So the mean spot and the mean pressure hardly change, and twice the load needs
//! nearly twice the area. This is a reason why friction is proportional to the load, and why the
//! visible size of a contact does not matter.
//!
//! [`RoughSurface`] holds real peaks at random places, and [`Theory`] is the integral over the bell
//! curve of their heights. Both leave out the same two things: the peaks do not feel each other, and
//! they spring back completely, however large the pressure is. A press looks only at the peaks that
//! touch, a few times over.
//!
//! All lengths have the same unit, and a force is a modulus times a length squared. With micrometers
//! and MPa, that is a millionth of a newton.
//!
//! Sources:
//! - J. A. Greenwood, J. B. P. Williamson, "Contact of nominally flat surfaces", Proceedings of the
//!   Royal Society A, 1966.
//! - K. L. Johnson, "Contact Mechanics", 1985, section 3.4 for the shape around a spot, section 4.2
//!   for the contact of a ball, and chapter 13 for rough surfaces.
//! - B. N. J. Persson, "Contact mechanics for randomly rough surfaces", 2006, sections 3.1 and 3.2.

use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

use crate::more_statistic::Pcg32;
use crate::more_statistic::distributions::{normal, normal_density};

/// Input that is not a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum RoughError {
    /// There is no peak.
    Empty,
    /// A number is infinite, not a number, or not positive where it has to be.
    Value(&'static str),
}

impl fmt::Display for RoughError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(f, "a surface needs at least one peak"),
            Self::Value(name) => write!(f, "{name} is out of range"),
        }
    }
}

impl Error for RoughError {}

fn positive(value: f64, name: &'static str) -> Result<f64, RoughError> {
    if value.is_finite() && value > 0.0 {
        Ok(value)
    } else {
        Err(RoughError::Value(name))
    }
}

/// An elastic ball that touches a hard and flat plate, by Hertz (1882).
///
/// `depth` is the distance by which the plate has pushed the top of the ball down. The formulas hold
/// while it is much smaller than the radius.
///
/// # Examples
/// ```
/// use algorithms::mechanics::rough_contact::Tip;
///
/// let ball = Tip { radius: 10.0, modulus: 4.0 };
/// let [once, eight_times] = [1.0, 8.0].map(|load| ball.area(ball.depth(load)));
/// assert!((eight_times / once - 4.0).abs() < 1e-12);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tip {
    /// Radius of the ball.
    pub radius: f64,
    /// Contact modulus `E / (1 − ν²)`, with Young's modulus `E` and Poisson's ratio `ν`. If the plate
    /// is elastic too, the inverse moduli of both add up.
    pub modulus: f64,
}

impl Tip {
    /// Area of the contact, `π R w`. The plate cuts a circle with twice this area out of the ball
    /// before it gives way, because the material around the contact goes down as well.
    #[must_use]
    pub fn area(&self, depth: f64) -> f64 {
        PI * self.radius * depth.max(0.0)
    }

    /// Force that is needed, `4/3 E √R w^(3/2)`.
    #[must_use]
    pub fn load(&self, depth: f64) -> f64 {
        let depth = depth.max(0.0);
        4.0 / 3.0 * self.modulus * self.radius.sqrt() * depth * depth.sqrt()
    }

    /// How much more force each bit of depth needs: the slope of [`Tip::load`].
    #[must_use]
    pub fn stiffness(&self, depth: f64) -> f64 {
        2.0 * self.modulus * (self.radius * depth.max(0.0)).sqrt()
    }

    /// Depth under a force.
    #[must_use]
    pub fn depth(&self, load: f64) -> f64 {
        (0.75 * load.max(0.0) / (self.modulus * self.radius.sqrt())).powf(2.0 / 3.0)
    }

    /// Pressure in the middle of the contact, `2/π E √(w / R)`. The mean is 2/3 of it.
    #[must_use]
    pub fn highest_pressure(&self, depth: f64) -> f64 {
        2.0 / PI * self.modulus * (depth.max(0.0) / self.radius).sqrt()
    }

    /// Pressure at a distance from the middle. It falls to 0 like the outline of half an ellipse.
    #[must_use]
    pub fn pressure(&self, depth: f64, distance: f64) -> f64 {
        let edge = self.radius * depth.max(0.0);
        if edge == 0.0 {
            return 0.0;
        }
        self.highest_pressure(depth) * (1.0 - distance * distance / edge).max(0.0).sqrt()
    }

    /// Height of the pressed ball at a distance from the middle, measured from its top before.
    ///
    /// Inside of the contact, it is flat. Outside, the pressure still pulls the surface down, a bit
    /// less with each step away.
    #[must_use]
    pub fn height(&self, depth: f64, distance: f64) -> f64 {
        let depth = depth.max(0.0);
        let square = distance * distance;
        let edge = self.radius * depth;
        if square <= edge {
            return -depth;
        }
        let round = -square / (2.0 * self.radius);
        if depth == 0.0 {
            return round;
        }
        let down =
            (2.0 * edge - square) * (edge / square).sqrt().asin() + (edge * (square - edge)).sqrt();
        round - down / (PI * self.radius)
    }
}

/// The top of a peak, seen from above, and its height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peak {
    /// Place in the plane.
    pub at: [f64; 2],
    /// Height above the mean height of all peaks.
    pub height: f64,
}

/// What a plate touches.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Contact {
    /// Number of peaks that touch. The theory gives a mean, which need not be a whole number.
    pub peaks: f64,
    /// Sum of the areas that touch.
    pub area: f64,
    /// Sum of the forces.
    pub load: f64,
}

/// Points in rows, for pictures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// The first point.
    pub start: [f64; 2],
    /// Distance between two points in a row, and between two rows.
    pub step: [f64; 2],
    /// Points in a row, and rows. A cut through the surface has one row.
    pub size: [usize; 2],
}

/// Peaks with the same round tips and different heights.
#[derive(Debug, Clone, PartialEq)]
pub struct RoughSurface {
    tip: Tip,
    /// From the highest to the lowest, so that a press can stop at the first one that is too low.
    peaks: Vec<Peak>,
}

impl RoughSurface {
    /// Takes peaks in any order.
    ///
    /// # Errors
    /// [`RoughError`] if there is no peak, or if a number is out of range.
    pub fn new(tip: Tip, mut peaks: Vec<Peak>) -> Result<Self, RoughError> {
        positive(tip.radius, "the radius of the tips")?;
        positive(tip.modulus, "the modulus")?;
        if peaks.is_empty() {
            return Err(RoughError::Empty);
        }
        let numbers = |peak: &Peak| peak.at[0].is_finite() && peak.at[1].is_finite();
        if !peaks.iter().all(|p| numbers(p) && p.height.is_finite()) {
            return Err(RoughError::Value("a peak"));
        }
        peaks.sort_by(|a, b| b.height.total_cmp(&a.height));
        Ok(Self { tip, peaks })
    }

    /// Puts one peak into each square of a grid, at a random place in it. The heights follow the bell
    /// curve with the standard deviation `spread`.
    ///
    /// # Errors
    /// [`RoughError`] if there is no square, or if a number is out of range.
    ///
    /// # Examples
    /// ```
    /// use algorithms::more_statistic::Pcg32;
    /// use algorithms::mechanics::rough_contact::{RoughSurface, Tip};
    ///
    /// let tip = Tip { radius: 10.0, modulus: 4.0 };
    /// let surface = RoughSurface::random(tip, [40, 40], 10.0, 0.5, &mut Pcg32::new(1))?;
    /// let [once, twice] = [200.0, 400.0].map(|load| surface.contact(surface.press(load)).area);
    /// // A single ball would give 2^(2/3) = 1.59.
    /// assert!(twice / once > 1.85 && twice / once < 2.0);
    /// # Ok::<(), algorithms::mechanics::rough_contact::RoughError>(())
    /// ```
    pub fn random(
        tip: Tip,
        [columns, rows]: [usize; 2],
        spacing: f64,
        spread: f64,
        random: &mut Pcg32,
    ) -> Result<Self, RoughError> {
        positive(spacing, "the distance between peaks")?;
        if !(spread.is_finite() && spread >= 0.0) {
            return Err(RoughError::Value("the spread of the heights"));
        }
        let mut peaks = Vec::with_capacity(columns * rows);
        for row in 0..rows {
            for column in 0..columns {
                // Not at the border of the square, so that two peaks never share a place.
                let mut inside = |cell: usize| spacing * (cell as f64 + 0.15 + 0.7 * random.unit());
                peaks.push(Peak {
                    at: [inside(column), inside(row)],
                    height: normal(random, 0.0, spread),
                });
            }
        }
        Self::new(tip, peaks)
    }

    /// The tip that all peaks have.
    #[must_use]
    pub fn tip(&self) -> Tip {
        self.tip
    }

    /// All peaks, from the highest to the lowest.
    #[must_use]
    pub fn peaks(&self) -> &[Peak] {
        &self.peaks
    }

    /// The peaks under a smaller plate, which reaches from the left side to `width`.
    ///
    /// # Errors
    /// [`RoughError::Empty`] if there is no peak under it.
    pub fn under(&self, width: f64) -> Result<Self, RoughError> {
        let peaks = self.peaks.iter().filter(|peak| peak.at[0] < width);
        Self::new(self.tip, peaks.copied().collect())
    }

    /// The peaks that touch a plate at this height, from the highest on, and how deep each is pressed.
    pub fn touching(&self, plate: f64) -> impl Iterator<Item = (Peak, f64)> {
        let depths = self.peaks.iter().map(move |peak| peak.height - plate);
        let all = self.peaks.iter().copied().zip(depths);
        all.take_while(|(_, depth)| *depth > 0.0)
    }

    /// What a plate at this height touches.
    #[must_use]
    pub fn contact(&self, plate: f64) -> Contact {
        let mut sum = Contact::default();
        for (_, depth) in self.touching(plate) {
            sum.peaks += 1.0;
            sum.area += self.tip.area(depth);
            sum.load += self.tip.load(depth);
        }
        sum
    }

    /// Height at which the peaks carry the load.
    #[must_use]
    pub fn press(&self, load: f64) -> f64 {
        let highest = self.peaks[0].height;
        // If the highest peak were alone, the plate would go this deep. All together carry more.
        lower_plate(highest - self.tip.depth(load), load, |plate| {
            let depths = || self.touching(plate).map(|(_, depth)| depth);
            (
                depths().map(|depth| self.tip.load(depth)).sum(),
                depths().map(|depth| self.tip.stiffness(depth)).sum(),
            )
        })
    }

    /// Number of separate spots. Peaks whose circles overlap count as one spot.
    ///
    /// This compares every two peaks that touch.
    #[must_use]
    pub fn spots(&self, plate: f64) -> usize {
        let touching: Vec<_> = self.touching(plate).collect();
        let mut group: Vec<usize> = (0..touching.len()).collect();
        let mut count = touching.len();
        for i in 0..touching.len() {
            for j in 0..i {
                let [(a, deep_a), (b, deep_b)] = [touching[i], touching[j]];
                let apart = (a.at[0] - b.at[0]).hypot(a.at[1] - b.at[1]);
                let reach = (self.tip.radius * deep_a).sqrt() + (self.tip.radius * deep_b).sqrt();
                if apart < reach {
                    let [from, to] = [i, j].map(|k| first(&mut group, k));
                    if from != to {
                        group[from] = to;
                        count -= 1;
                    }
                }
            }
        }
        count
    }

    /// Pressure of the plate at one place. Where two spots overlap, it is the larger one.
    #[must_use]
    pub fn pressure(&self, plate: f64, at: [f64; 2]) -> f64 {
        self.touching(plate)
            .map(|(peak, depth)| {
                let (x, y) = (at[0] - peak.at[0], at[1] - peak.at[1]);
                (depth, x * x + y * y)
            })
            // Most spots are somewhere else.
            .filter(|(depth, squared)| *squared < self.tip.radius * depth)
            .map(|(depth, squared)| self.tip.pressure(depth, squared.sqrt()))
            .fold(0.0, f64::max)
    }

    /// Heights of the pressed surface at the points of a grid. Valleys below `floor` are filled up.
    ///
    /// Each point belongs to the peak that is highest there.
    #[must_use]
    pub fn heights(&self, plate: f64, floor: f64, grid: &Grid) -> Vec<f64> {
        let mut heights = vec![floor; grid.size[0] * grid.size[1]];
        for peak in &self.peaks {
            if peak.height <= floor {
                break;
            }
            // Beyond this distance, the peak is lower than the floor.
            let reach = (2.0 * self.tip.radius * (peak.height - floor)).sqrt();
            let depth = peak.height - plate;
            let [columns, rows] = [0, 1].map(|k| grid.near(k, peak.at[k], reach));
            for row in rows {
                let y = grid.start[1] + row as f64 * grid.step[1] - peak.at[1];
                for column in columns.clone() {
                    let x = grid.start[0] + column as f64 * grid.step[0] - peak.at[0];
                    let old = &mut heights[row * grid.size[0] + column];
                    // The plate only pushes the surface down. So where the free ball is lower than
                    // another peak, the pressed one is too. That saves most of the work.
                    let squared = x * x + y * y;
                    if peak.height - squared / (2.0 * self.tip.radius) > *old {
                        *old = old.max(peak.height + self.tip.height(depth, squared.sqrt()));
                    }
                }
            }
        }
        heights
    }
}

impl Grid {
    /// Numbers of the columns (or rows) that are not farther than `reach` from a place.
    fn near(&self, axis: usize, place: f64, reach: f64) -> std::ops::Range<usize> {
        let number = |place: f64| (place - self.start[axis]) / self.step[axis];
        // Negative numbers become 0.
        let first = number(place - reach).ceil() as usize;
        let end = (number(place + reach).floor() + 1.0) as usize;
        first.min(self.size[axis])..end.min(self.size[axis])
    }
}

/// The first peak of the group of `i`. Shortens the way for the next search.
fn first(group: &mut [usize], mut i: usize) -> usize {
    while group[i] != i {
        group[i] = group[group[i]];
        i = group[i];
    }
    i
}

/// Finds the height of the plate for a load. `at` gives the load at a height and how fast it grows
/// when the plate goes down.
///
/// The load falls with the height, and ever more slowly. From a start that is too low, Newton's
/// method therefore goes up and never past the answer.
fn lower_plate(start: f64, load: f64, at: impl Fn(f64) -> (f64, f64)) -> f64 {
    let mut plate = start;
    for _ in 0..200 {
        let (carried, stiffness) = at(plate);
        let up = (carried - load) / stiffness;
        // Without a load, nothing touches at the end, and the division gives no number.
        if up.is_nan() || up <= 1e-15 * (1.0 + plate.abs()) {
            break;
        }
        plate += up;
    }
    plate
}

/// A surface without end, by Greenwood and Williamson: the heights of its peaks follow the bell curve.
///
/// # Examples
/// ```
/// use algorithms::mechanics::rough_contact::{Theory, Tip};
///
/// let tip = Tip { radius: 10.0, modulus: 4.0 };
/// let theory = Theory { tip, density: 0.01, spread: 0.5 };
/// // A plate at the mean height touches half of the peaks.
/// assert!((theory.contact(0.0).peaks - 0.005).abs() < 1e-12);
/// ```
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Theory {
    /// The tip that all peaks have.
    pub tip: Tip,
    /// Peaks per area.
    pub density: f64,
    /// Standard deviation of the heights.
    pub spread: f64,
}

impl Theory {
    /// What a plate at this height touches, for each visible area of 1. So `load` is the pressure on
    /// the plate, and `area` is the share that really touches.
    #[must_use]
    pub fn contact(&self, plate: f64) -> Contact {
        let Self { tip, density, .. } = *self;
        Contact {
            peaks: density * self.mean(plate, 0.0),
            // Area and load of a tip are powers of the depth, so the size at a depth of 1 is enough.
            area: density * tip.area(1.0) * self.mean(plate, 1.0),
            load: self.load(plate),
        }
    }

    fn load(&self, plate: f64) -> f64 {
        self.density * self.tip.load(1.0) * self.mean(plate, 1.5)
    }

    /// Height of the plate for a pressure on its visible area.
    #[must_use]
    pub fn press(&self, pressure: f64) -> f64 {
        let Self { tip, density, .. } = *self;
        // If all peaks had the mean height, the plate would go this deep. The bell curve carries more.
        lower_plate(-tip.depth(pressure / density), pressure, |plate| {
            (
                self.load(plate),
                density * tip.stiffness(1.0) * self.mean(plate, 0.5),
            )
        })
    }

    /// Mean of `depth^power` over all peaks, where peaks that do not touch count as 0.
    fn mean(&self, plate: f64, power: f64) -> f64 {
        if self.spread == 0.0 {
            // All peaks have the same height.
            return if plate < 0.0 {
                (-plate).powf(power)
            } else {
                0.0
            };
        }
        self.spread.powf(power) * above(plate / self.spread, power)
    }
}

/// The integral of `(s − height)^power` over the part of the bell curve above `height`.
///
/// With `s = height + u²` there is no corner at the lower end, and Simpson's rule is exact to about
/// eight digits.
fn above(height: f64, power: f64) -> f64 {
    const STEPS: usize = 240;
    // Farther out on both sides, the bell curve is smaller by a factor of e⁴⁰.
    let far = 80f64.sqrt();
    let start = (-far - height).max(0.0).sqrt();
    let end = (height.max(0.0).hypot(far) - height).sqrt();
    let step = (end - start) / STEPS as f64;
    let at = |i: usize| {
        let u = start + i as f64 * step;
        2.0 * u.powf(2.0 * power + 1.0) * normal_density(height + u * u)
    };
    let inner: f64 = (1..STEPS).map(|i| [2.0, 4.0][i % 2] * at(i)).sum();
    (at(0) + inner + at(STEPS)) * step / 3.0
}
