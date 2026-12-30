//! A pad that floats on a film of oil, because it drags the oil into a wedge.
//!
//! A flat runner slides below a pad that is a little tilted. The oil sticks to the runner and goes
//! with it into a gap that gets narrower. It can not get thinner on its way, so a pressure builds up
//! that pushes the rest of it out, and this pressure carries the pad. Osborne Reynolds put this into
//! one equation for the pressure `p` in a thin film of height `h`:
//!
//! `∂/∂x (h³ ∂p/∂x) + ∂/∂z (h³ ∂p/∂z) = 6 η U ∂h/∂x + 12 η ∂h/∂t`
//!
//! The first term on the right is the wedge, and the second one is the pad that sinks and squeezes
//! the oil. Both are here, so [`FloatingPad`] rises and sinks in real time until the oil carries the
//! load. When the gap gets as small as the bumps of both surfaces, the bumps touch and carry a part
//! of it. This gives the Stribeck curve of friction, without any formula that was fitted to it.
//!
//! The gap only changes along the motion. So a sine transform across the width splits the grid into
//! independent rows, and each of them is a tridiagonal system. This solves the equations of the grid
//! directly and not in rounds.
//!
//! Left out: the oil gets neither warm nor thinner, the pad does not bend or turn, and its mass does
//! not count, because the oil brakes it at once. Oil can not pull, so where the pressure would fall
//! below the one of the air, it is 0 (the half-Sommerfeld condition). The bumps change the flow of
//! the oil in truth, but not here.
//!
//! Sources: O. Reynolds, *On the theory of lubrication*, 1886; B. J. Hamrock, S. R. Schmid and
//! B. O. Jacobson, *Fundamentals of Fluid Film Lubrication*, 2004; J. A. Greenwood and J. H. Tripp,
//! *The contact of two nominally flat rough surfaces*, 1970.

use std::f64::consts::FRAC_PI_2;

/// Friction of two steel surfaces with a trace of oil between them.
pub const DRY_FRICTION: f64 = 0.12;

/// Pascal for the bumps in [`contact_pressure`]: `16 √2 π / 15 · (n β σ)² √(σ / β) · E′`, with
/// `n β σ` = 0.04 and `σ / β` = 0.01 for ground surfaces, and `E′` = 115 GPa for steel on steel.
const BUMPS: f64 = 4.739 * 0.04 * 0.04 * 0.1 * 115e9;

/// The pad, the runner below it and the oil between them. All numbers are in SI units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pad {
    /// Meters along the motion.
    pub length: f64,
    /// Meters across the motion.
    pub width: f64,
    /// How much larger the gap is where the oil enters than where it leaves, in meters. A negative
    /// number tilts the pad the wrong way.
    pub wedge: f64,
    /// Viscosity of the oil in Pa·s. Water has 0.001, motor oil in a cold engine about 0.1.
    pub viscosity: f64,
    /// Speed of the runner in m/s.
    pub speed: f64,
    /// Roughness of both surfaces together, as a standard deviation in meters.
    pub roughness: f64,
}

impl Pad {
    /// Height of the gap at a place `along` the pad, from 0 where the oil enters to 1. `lowest` is
    /// the smallest height of all.
    #[must_use]
    pub fn gap(&self, lowest: f64, along: f64) -> f64 {
        lowest
            + if self.wedge > 0.0 {
                self.wedge * (1.0 - along)
            } else {
                -self.wedge * along
            }
    }

    /// Newtons per meter of width that a pad of endless width carries, from the exact solution.
    ///
    /// ```
    /// use algorithms::mechanics::lubrication::Pad;
    ///
    /// let mut pad = Pad {
    ///     length: 0.1, width: 1.0, wedge: 24e-6, viscosity: 0.05, speed: 2.0, roughness: 1e-6,
    /// };
    /// // No tilt carries more than the one with a gap that is 2.2 times as high at the entry.
    /// let best = pad.endless_load(20e-6);
    /// pad.wedge = 20e-6;
    /// assert!(pad.endless_load(20e-6) < best);
    /// pad.wedge = 28e-6;
    /// assert!(pad.endless_load(20e-6) < best);
    /// ```
    #[must_use]
    pub fn endless_load(&self, lowest: f64) -> f64 {
        let t = self.wedge / lowest;
        if t <= 0.0 {
            return 0.0;
        }
        // Rounding would spoil the difference below for a small wedge, and a series does not.
        let shape = if t < 1e-3 {
            t / 12.0
        } else {
            (t.ln_1p() - 2.0 * t / (2.0 + t)) / (t * t)
        };
        6.0 * self.viscosity * self.speed * (self.length / lowest).powi(2) * shape
    }
}

/// Pressure in pascals with which the bumps of two rough surfaces hold them apart.
///
/// `ratio` is the height of the gap divided by the roughness. This is the model of Greenwood and
/// Tripp for steel, with the fit `4.4086e-5 (4 − ratio)^6.804` for its integral.
///
/// ```
/// use algorithms::mechanics::lubrication::contact_pressure;
///
/// assert_eq!(contact_pressure(4.0), 0.0);
/// assert!(contact_pressure(1.0) > 1e6);
/// ```
#[must_use]
pub fn contact_pressure(ratio: f64) -> f64 {
    BUMPS * 4.4086e-5 * (4.0 - ratio).clamp(0.0, 4.0).powf(6.804)
}

/// What carries the load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Regime {
    /// The gap is smaller than the roughness, so the bumps rub on each other.
    Boundary,
    /// The gap is 1 to 3 times as high as the roughness. Oil and bumps share the load.
    Mixed,
    /// The oil separates both surfaces.
    Full,
}

impl Regime {
    /// The regime for a gap that is `ratio` times as high as the roughness.
    #[must_use]
    pub fn of(ratio: f64) -> Self {
        match ratio {
            r if r < 1.0 => Self::Boundary,
            r if r < 3.0 => Self::Mixed,
            _ => Self::Full,
        }
    }

    /// Its usual name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Boundary => "Boundary",
            Self::Mixed => "Mixed",
            Self::Full => "Full film",
        }
    }
}

/// The oil below a pad at one height, on a grid of nodes that includes all edges.
#[derive(Debug, Clone)]
pub struct Film {
    pad: Pad,
    columns: usize,
    rows: usize,
    lowest: f64,
    gaps: Vec<f64>,
    /// Pressure because the runner moves, row by row.
    slide: Vec<f64>,
    /// Pressure if the pad sinks by one meter per second.
    squeeze: Vec<f64>,
    /// How fast the pad sinks in m/s.
    sinks: f64,
}

impl Film {
    /// Solves Reynolds' equation for a pad that neither rises nor sinks.
    ///
    /// The grid has `columns` nodes along the motion and `rows` across it. A single row is a pad of
    /// endless width, where no oil leaves at the sides, and all forces are then for one meter of it.
    ///
    /// # Panics
    ///
    /// If there are fewer than 3 columns, or 2 rows, or if `lowest` is not positive.
    #[must_use]
    pub fn new(pad: Pad, lowest: f64, columns: usize, rows: usize) -> Self {
        assert!(
            columns > 2 && rows != 0 && rows != 2,
            "the grid is too small"
        );
        assert!(lowest > 0.0, "the gap must be open");
        let gaps: Vec<f64> = (0..columns)
            .map(|i| pad.gap(lowest, i as f64 / (columns - 1) as f64))
            .collect();
        let mut film = Self {
            pad,
            columns,
            rows,
            lowest,
            slide: Vec::new(),
            squeeze: Vec::new(),
            sinks: 0.0,
            gaps,
        };
        let slope = (film.gaps[columns - 1] - film.gaps[0]) / pad.length;
        film.slide = film.solve(6.0 * pad.viscosity * pad.speed * slope);
        film.squeeze = film.solve(-12.0 * pad.viscosity);
        film
    }

    /// Distance of two nodes along the motion.
    fn dx(&self) -> f64 {
        self.pad.length / (self.columns - 1) as f64
    }

    /// Distance of two nodes across the motion. An endless pad has one row that is a meter wide.
    fn dz(&self) -> f64 {
        match self.rows {
            1 => 1.0,
            rows => self.pad.width / (rows - 1) as f64,
        }
    }

    /// The pressure on all nodes for a right side of the equation that is the same everywhere.
    fn solve(&self, source: f64) -> Vec<f64> {
        if self.rows == 1 {
            return self.solve_row(source, 0.0);
        }
        // Across the width, the constant source is a sum of sine waves. The oil that leaves at the
        // sides mixes different places, but it never mixes two waves. By symmetry, only odd waves count.
        let parts = (self.rows - 1) as f64;
        let mut all = vec![0.0; self.columns * self.rows];
        for wave in (1..self.rows - 1).step_by(2) {
            let half = FRAC_PI_2 * wave as f64 / parts;
            let height = 2.0 / (parts * half.tan());
            let leak = (2.0 * half.sin() / self.dz()).powi(2);
            let line = self.solve_row(source * height, leak);
            for (row, nodes) in all.chunks_exact_mut(self.columns).enumerate().skip(1) {
                let share = (2.0 * half * row as f64).sin();
                for (p, one) in nodes.iter_mut().zip(&line) {
                    *p += share * one;
                }
            }
        }
        all[self.columns * (self.rows - 1)..].fill(0.0);
        all
    }

    /// Solves `(h³ p′)′ − leak h³ p = source` with `p = 0` at both ends by elimination.
    fn solve_row(&self, source: f64, leak: f64) -> Vec<f64> {
        let n = self.columns;
        let square = self.dx().powi(2);
        let cube = |i: usize| (0.5 * (self.gaps[i] + self.gaps[i + 1])).powi(3);
        // After the elimination, `p[i] = given[i] + next[i] p[i + 1]`.
        let (mut given, mut next) = (vec![0.0; n], vec![0.0; n]);
        for i in 1..n - 1 {
            let (before, after) = (cube(i - 1), cube(i));
            let middle = before + after + leak * square * self.gaps[i].powi(3);
            let pivot = middle - before * next[i - 1];
            next[i] = after / pivot;
            given[i] = (before * given[i - 1] - source * square) / pivot;
        }
        for i in (1..n - 1).rev() {
            given[i] += next[i] * given[i + 1];
        }
        given
    }

    /// Nodes along the motion.
    #[must_use]
    pub const fn columns(&self) -> usize {
        self.columns
    }

    /// Nodes across the motion.
    #[must_use]
    pub const fn rows(&self) -> usize {
        self.rows
    }

    /// Height of the gap at each column in meters.
    #[must_use]
    pub fn gaps(&self) -> &[f64] {
        &self.gaps
    }

    /// Meters per second with which the pad comes down. A negative number means that it rises.
    #[must_use]
    pub const fn sinks(&self) -> f64 {
        self.sinks
    }

    fn at(&self, node: usize) -> f64 {
        (self.slide[node] + self.sinks * self.squeeze[node]).max(0.0)
    }

    /// Pressure above the one of the air on all nodes, row by row, in pascals.
    #[must_use]
    pub fn pressures(&self) -> Vec<f64> {
        (0..self.slide.len()).map(|node| self.at(node)).collect()
    }

    /// Newtons that the oil carries. For an endless pad, this is for one meter of width.
    #[must_use]
    pub fn oil_load(&self) -> f64 {
        let sum: f64 = (0..self.slide.len()).map(|node| self.at(node)).sum();
        sum * self.dx() * self.dz()
    }

    /// Newtons that the touching bumps carry.
    #[must_use]
    pub fn contact_load(&self) -> f64 {
        let across = if self.rows == 1 { 1.0 } else { self.pad.width };
        let one = |h: &f64| contact_pressure(h / self.pad.roughness);
        let ends = 0.5 * (one(&self.gaps[0]) + one(&self.gaps[self.columns - 1]));
        (self.gaps.iter().map(one).sum::<f64>() - ends) * self.dx() * across
    }

    /// Newtons that brake the runner: the oil that is sheared, and the bumps that rub.
    #[must_use]
    pub fn friction(&self) -> f64 {
        let across = if self.rows == 1 { 1.0 } else { self.pad.width };
        let dx = self.dx();
        let shear: f64 = self
            .gaps
            .windows(2)
            .map(|h| self.pad.viscosity * self.pad.speed * dx * across / (0.5 * (h[0] + h[1])))
            .sum();
        // The pressure also pushes the oil back or forward, which changes the shear by h/2 ∂p/∂x.
        let mut push = 0.0;
        for row in 0..self.rows {
            for i in 0..self.columns - 1 {
                let node = row * self.columns + i;
                let middle = 0.5 * (self.gaps[i] + self.gaps[i + 1]);
                push += 0.5 * middle * (self.at(node + 1) - self.at(node)) * self.dz();
            }
        }
        let rubs = if self.pad.speed > 0.0 {
            DRY_FRICTION
        } else {
            0.0
        };
        shear + push + rubs * self.contact_load()
    }

    /// Lets the pad sink or rise as fast as it must, so that oil and bumps carry `load` newtons.
    ///
    /// Oil can not pull, so a pad that the bumps throw up rises by at most one gap in a hundredth of
    /// a second. The answer is [`sinks`](Self::sinks).
    pub fn carry(&mut self, load: f64) {
        let cell = self.dx() * self.dz();
        let missing = (load - self.contact_load()) / cell;
        let fastest = 100.0 * self.lowest;
        // The load grows with the speed, and its curve only bends upward where more nodes get a
        // pressure above 0. So Newton's method can not jump over the answer more than once.
        let mut sinks = f64::INFINITY;
        for _ in 0..50 {
            let (mut slide, mut squeeze) = (0.0, 0.0);
            for (s, q) in self.slide.iter().zip(&self.squeeze) {
                if sinks == f64::INFINITY || s + sinks * q > 0.0 {
                    slide += s;
                    squeeze += q;
                }
            }
            let better = if squeeze > 0.0 {
                (missing - slide) / squeeze
            } else {
                -fastest
            };
            let done = (better - sinks).abs() <= 1e-12 * better.abs();
            sinks = better;
            if done || sinks <= -fastest {
                break;
            }
        }
        self.sinks = sinks.max(-fastest);
    }

    /// Speed of the oil in m/s in the direction of the motion, in the middle row.
    ///
    /// `up` goes from 0 at the runner to 1 at the pad. The runner pulls the oil along, and the slope
    /// of the pressure pushes it back before the peak and forward behind it.
    #[must_use]
    pub fn oil_speed(&self, column: usize, up: f64) -> f64 {
        let row = self.columns * (self.rows / 2);
        let (left, right) = (column.max(1) - 1, (column + 1).min(self.columns - 1));
        let slope =
            (self.at(row + right) - self.at(row + left)) / ((right - left) as f64 * self.dx());
        let h = self.gaps[column];
        let pushed = slope * h * h * up * (1.0 - up) / (2.0 * self.pad.viscosity);
        self.pad.speed * (1.0 - up) - pushed
    }

    /// Oil that leaves at one side for each column, in m³/s for each meter of the edge.
    #[must_use]
    pub fn side_leak(&self) -> Vec<f64> {
        if self.rows == 1 {
            return vec![0.0; self.columns];
        }
        (0..self.columns)
            .map(|i| {
                let slope = self.at(self.columns + i) / self.dz();
                self.gaps[i].powi(3) * slope / (12.0 * self.pad.viscosity)
            })
            .collect()
    }
}

/// A pad with a load on it, which finds its height by itself.
///
/// ```
/// use algorithms::mechanics::lubrication::{FloatingPad, Pad};
///
/// let pad = Pad {
///     length: 0.08, width: 0.08, wedge: 30e-6, viscosity: 0.05, speed: 3.0, roughness: 1e-6,
/// };
/// let mut floating = FloatingPad::new(pad, 4000.0, 100e-6, 33, 17);
/// for _ in 0..600 {
///     floating.step(1.0 / 60.0);
/// }
/// assert!((floating.film().oil_load() / 4000.0 - 1.0).abs() < 1e-6);
/// ```
#[derive(Debug, Clone)]
pub struct FloatingPad {
    /// The pad and the oil.
    pub pad: Pad,
    /// Newtons on the pad. For an endless pad, this is for one meter of width.
    pub load: f64,
    film: Film,
}

/// No pad comes closer than this, in meters. The bumps of real surfaces would be flat before.
const CLOSEST: f64 = 1e-8;

impl FloatingPad {
    /// A pad that starts at a height. `columns` and `rows` are for [`Film::new`].
    ///
    /// # Panics
    ///
    /// As [`Film::new`].
    #[must_use]
    pub fn new(pad: Pad, load: f64, lowest: f64, columns: usize, rows: usize) -> Self {
        let mut film = Film::new(pad, lowest.max(CLOSEST), columns, rows);
        film.carry(load);
        Self { pad, load, film }
    }

    /// The oil below the pad now.
    #[must_use]
    pub const fn film(&self) -> &Film {
        &self.film
    }

    /// Smallest height of the gap in meters.
    #[must_use]
    pub const fn lowest(&self) -> f64 {
        self.film.lowest
    }

    /// The gap divided by the roughness, for [`Regime::of`].
    #[must_use]
    pub fn film_ratio(&self) -> f64 {
        self.lowest() / self.pad.roughness
    }

    fn film_at(&self, lowest: f64) -> Film {
        let mut film = Film::new(self.pad, lowest, self.film.columns, self.film.rows);
        film.carry(self.load);
        film
    }

    /// Goes on by `time` seconds, and takes over changes of the pad and of the load.
    pub fn step(&mut self, time: f64) {
        const PARTS: usize = 4;
        let part = time / PARTS as f64;
        for _ in 0..PARTS {
            let lowest = self.film.lowest;
            let here = self.film_at(lowest);
            // Close to its place, the pad reacts fast. So the step uses the speed at its end, which
            // follows from the slope of the speed here.
            let nudge = 1e-4 * lowest;
            let slope = (self.film_at(lowest + nudge).sinks - here.sinks) / nudge;
            let way = -part * here.sinks / (1.0 + part * slope.max(0.0));
            let way = way.clamp(-0.4 * lowest, 0.6 * lowest);
            self.film = self.film_at((lowest + way).max(CLOSEST));
        }
    }

    /// Goes to the height where oil and bumps carry the load, without the way there.
    pub fn settle(&mut self) {
        let (mut low, mut high) = (CLOSEST, 1e-2_f64);
        for _ in 0..40 {
            let middle = (low * high).sqrt();
            if self.film_at(middle).sinks > 0.0 {
                high = middle;
            } else {
                low = middle;
            }
        }
        self.film = self.film_at((low * high).sqrt());
    }
}

/// One point of a Stribeck curve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StribeckPoint {
    /// Speed of the runner in m/s.
    pub speed: f64,
    /// Friction divided by the load.
    pub friction: f64,
    /// Smallest gap divided by the roughness.
    pub film_ratio: f64,
    /// Part of the load that the bumps carry, from 0 to 1.
    pub contact: f64,
}

/// Friction of an endless pad with a load per meter of width, for speeds that grow by the same factor.
///
/// Each point is a pad that has found its height. So the curve needs no more than Reynolds' equation
/// for the oil and [`contact_pressure`] for the bumps.
///
/// # Panics
///
/// If there are fewer than two points.
#[must_use]
pub fn stribeck_curve(pad: Pad, load: f64, speeds: [f64; 2], points: usize) -> Vec<StribeckPoint> {
    assert!(points > 1, "a curve needs two points");
    let factor = (speeds[1] / speeds[0]).powf(1.0 / (points - 1) as f64);
    (0..points)
        .map(|i| {
            let speed = speeds[0] * factor.powi(i as i32);
            let mut floating = FloatingPad::new(Pad { speed, ..pad }, load, 1e-5, 65, 1);
            floating.settle();
            StribeckPoint {
                speed,
                friction: floating.film.friction() / load,
                film_ratio: floating.film_ratio(),
                contact: floating.film.contact_load() / load,
            }
        })
        .collect()
}

/// How much of the load of an equally large piece of an endless pad a pad with a width carries, for
/// each of the `ratios` of width to length. `entry` is the ratio of the gaps where the oil enters and
/// where it leaves.
#[must_use]
pub fn width_curve(entry: f64, ratios: &[f64]) -> Vec<f64> {
    let lowest = 1e-5;
    let load = |ratio: f64, rows| {
        let pad = Pad {
            length: 0.1,
            width: 0.1 * ratio,
            wedge: lowest * (entry - 1.0),
            viscosity: 0.05,
            speed: 1.0,
            roughness: 1e-7,
        };
        Film::new(pad, lowest, 65, rows).oil_load()
    };
    let endless = load(1.0, 1);
    ratios
        .iter()
        .map(|&ratio| load(ratio, 65) / (0.1 * ratio * endless))
        .collect()
}

/// Newtons that a very narrow pad carries, from the exact solution for a width close to 0.
///
/// All oil leaves at the sides, so the pressure is a parabola across the width everywhere.
#[must_use]
pub fn narrow_load(pad: &Pad, lowest: f64) -> f64 {
    let (entry, exit) = (pad.gap(lowest, 0.0), pad.gap(lowest, 1.0));
    0.25 * pad.viscosity * pad.speed * pad.width.powi(3) * (exit.powi(-2) - entry.powi(-2)).max(0.0)
}

/// Newtons per meter of width that shear the oil below an endless pad, from the exact solution.
#[must_use]
pub fn endless_friction(pad: &Pad, lowest: f64) -> f64 {
    let (entry, exit) = (pad.gap(lowest, 0.0), pad.gap(lowest, 1.0));
    let wedge = entry - exit;
    let scale = pad.viscosity * pad.speed * pad.length;
    if wedge.abs() < 1e-6 * exit {
        return scale / exit;
    }
    scale / wedge * (4.0 * (entry / exit).ln() - 6.0 * wedge / (entry + exit))
}
