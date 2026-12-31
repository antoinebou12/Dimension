//! A shaft that turns in a round hole with oil in it: the journal bearing of every car engine.
//!
//! The hole is a little larger than the shaft. The load pushes the shaft off the middle, so the gap gets
//! narrow on one side. The shaft drags the oil into this wedge, and the pressure there carries the load.
//! It is the equation of Reynolds as in [`super::lubrication`], on a film that is bent into a ring:
//!
//! `∂/∂s (h³ ∂p/∂s) + ∂/∂z (h³ ∂p/∂z) = 6 η U ∂h/∂s + 12 η ∂h/∂t`
//!
//! The shaft has no fixed place. In each step, it moves as fast as it must so that the oil and the bumps
//! that touch carry the load. So it swims to its place by itself, and not straight down but to the side.
//!
//! Left out: the oil gets neither warm nor thinner, shaft and hole do not bend, and their mass does not
//! count. Oil can not pull, so where the pressure would fall below the one of the air, it is 0.
//!
//! Sources: O. Reynolds, *On the theory of lubrication*, 1886; F. W. Ocvirk and G. B. DuBois, *Analytical
//! derivation and experimental evaluation of short-bearing approximation for full journal bearings*, 1953;
//! J. A. Greenwood and J. H. Tripp, *The contact of two nominally flat rough surfaces*, 1970.

use super::lubrication::{DRY_FRICTION, contact_pressure};
use std::f64::consts::{PI, TAU};

/// The shaft, the hole and the oil. All numbers are in SI units.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Journal {
    /// Radius of the shaft in meters.
    pub radius: f64,
    /// Length of the bearing along the shaft in meters.
    pub width: f64,
    /// Gap all around when the shaft is in the middle, in meters.
    pub clearance: f64,
    /// Viscosity of the oil in Pa·s.
    pub viscosity: f64,
    /// Radians per second, to the left.
    pub spin: f64,
    /// Roughness of both surfaces together, as a standard deviation in meters.
    pub roughness: f64,
}

/// Places around the shaft, and waves along it.
const AROUND: usize = 96;
const WAVES: usize = 5;
/// The shaft never gets closer than this part of the clearance. Real bumps would be flat before.
const CLOSEST: f64 = 2e-4;

/// A journal with a load, which finds its place by itself.
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::journal::{Bearing, Journal};
///
/// let journal = Journal {
///     radius: 0.025, width: 0.03, clearance: 50e-6, viscosity: 0.05, spin: 120.0, roughness: 1e-6,
/// };
/// // 2000 newtons push it down.
/// let mut bearing = Bearing::new(journal, [0.0, -2000.0]);
/// for _ in 0..200 {
///     bearing.step(1.0 / 60.0);
/// }
/// let [x, y] = bearing.center();
/// // It turns to the left, and swims down and to the right.
/// assert!(y < 0.0 && x > 0.0);
/// assert!(bearing.film_ratio() > 5.0, "nothing touches");
/// ```
#[derive(Debug, Clone, PartialEq)]
pub struct Bearing {
    /// The shaft, the hole and the oil.
    pub journal: Journal,
    /// The force on the shaft in newtons.
    pub load: [f64; 2],
    /// Where the middle of the shaft is, in meters from the middle of the hole.
    center: [f64; 2],
    /// Pressure at each place around the shaft, for each wave along it.
    waves: Vec<[f64; WAVES]>,
}

/// The film for one place of the shaft: the pressure because it turns, and because it moves along x or y
/// by one meter per second.
struct Film {
    gaps: [f64; AROUND],
    parts: [Vec<[f64; WAVES]>; 3],
}

fn direction(i: usize) -> [f64; 2] {
    let (sine, cosine) = (TAU * i as f64 / AROUND as f64).sin_cos();
    [cosine, sine]
}

/// Number of half waves along the shaft. The others are 0, because both halves are alike.
const fn number(wave: usize) -> f64 {
    (2 * wave + 1) as f64
}

impl Journal {
    /// The gap at an angle in radians, if the middle of the shaft is at `center`.
    #[must_use]
    pub fn gap(&self, center: [f64; 2], angle: f64) -> f64 {
        self.clearance - center[0] * angle.cos() - center[1] * angle.sin()
    }

    fn film(&self, center: [f64; 2]) -> Film {
        let gaps = std::array::from_fn(|i| {
            let [x, y] = direction(i);
            self.clearance - center[0] * x - center[1] * y
        });
        // What drives the oil at each place: the wedge, and the shaft that moves away from the wall.
        let slide = 6.0 * self.viscosity * self.spin;
        let sources: [[f64; AROUND]; 3] = [
            std::array::from_fn(|i| {
                let [x, y] = direction(i);
                slide * (center[0] * y - center[1] * x)
            }),
            std::array::from_fn(|i| -12.0 * self.viscosity * direction(i)[0]),
            std::array::from_fn(|i| -12.0 * self.viscosity * direction(i)[1]),
        ];
        let mut parts = std::array::from_fn(|_| vec![[0.0; WAVES]; AROUND]);
        for wave in 0..WAVES {
            // A number that is the same along the whole shaft, as a sum of waves.
            let share = 4.0 / (PI * number(wave));
            let leak = (number(wave) * PI / self.width).powi(2);
            let ring = Ring::new(&gaps, self.radius, leak);
            for (part, source) in parts.iter_mut().zip(&sources) {
                let part: &mut Vec<[f64; WAVES]> = part;
                for (to, p) in part.iter_mut().zip(ring.solve(source)) {
                    to[wave] = share * p;
                }
            }
        }
        Film { gaps, parts }
    }
}

/// The equations `(h³ p′)′ − leak h³ p = source` around the ring, ready for any source.
struct Ring {
    square: f64,
    before: [f64; AROUND],
    pivot: [f64; AROUND],
    next: [f64; AROUND],
    /// The answer to the two entries that close the ring.
    closing: [f64; AROUND],
}

impl Ring {
    fn new(gaps: &[f64; AROUND], radius: f64, leak: f64) -> Self {
        let square = (TAU * radius / AROUND as f64).powi(2);
        // `before[i]` connects the places i − 1 and i.
        let before: [f64; AROUND] =
            std::array::from_fn(|i| (0.5 * (gaps[(i + AROUND - 1) % AROUND] + gaps[i])).powi(3));
        let middle =
            |i: usize| before[i] + before[(i + 1) % AROUND] + leak * square * gaps[i].powi(3);
        // Without the entries in both corners, it is a chain. They come back with the formula of Sherman
        // and Morrison, which needs one more solution.
        let corner = before[0];
        let last = AROUND - 1;
        let mut ring = Self {
            square,
            before,
            pivot: [0.0; AROUND],
            next: [0.0; AROUND],
            closing: [0.0; AROUND],
        };
        for i in 0..AROUND {
            let own = middle(i) + if i == 0 || i == last { corner } else { 0.0 };
            ring.pivot[i] = match i {
                0 => own,
                _ => own - before[i] * ring.next[i - 1],
            };
            if i < last {
                ring.next[i] = before[i + 1] / ring.pivot[i];
            }
        }
        let mut ends = [0.0; AROUND];
        (ends[0], ends[last]) = (-corner, -corner);
        ring.closing = ring.chain(ends);
        ring
    }

    /// Solves the chain: own · p − neighbors · p = right.
    fn chain(&self, mut p: [f64; AROUND]) -> [f64; AROUND] {
        p[0] /= self.pivot[0];
        for i in 1..AROUND {
            p[i] = (p[i] + self.before[i] * p[i - 1]) / self.pivot[i];
        }
        for i in (0..AROUND - 1).rev() {
            p[i] += self.next[i] * p[i + 1];
        }
        p
    }

    fn solve(&self, source: &[f64; AROUND]) -> [f64; AROUND] {
        let p = self.chain(source.map(|s| -s * self.square));
        let last = AROUND - 1;
        let factor = (p[0] + p[last]) / (1.0 + self.closing[0] + self.closing[last]);
        std::array::from_fn(|i| p[i] - factor * self.closing[i])
    }
}

/// Places along half of the shaft where the pressure is added up.
const ALONG: usize = 8;

impl Film {
    /// Pressure at a place around the shaft and along it (0 at a side, 1 at the other one).
    fn sum(waves: &[f64; WAVES], along: f64) -> f64 {
        let one = |(wave, p): (usize, &f64)| p * (number(wave) * PI * along).sin();
        waves.iter().enumerate().map(one).sum()
    }

    /// The force of the oil on the shaft if it moves with a speed, and how it changes with that speed.
    fn force(&self, journal: &Journal, speed: [f64; 2]) -> ([f64; 2], [[f64; 2]; 2]) {
        let mut force = [0.0; 2];
        let mut change = [[0.0; 2]; 2];
        let area = TAU * journal.radius / AROUND as f64 * journal.width / ALONG as f64;
        let sines: [[f64; WAVES]; ALONG] = std::array::from_fn(|k| {
            let along = 0.5 * (k as f64 + 0.5) / ALONG as f64;
            std::array::from_fn(|wave| (number(wave) * PI * along).sin())
        });
        let sum = |waves: &[f64; WAVES], sines: &[f64; WAVES]| -> f64 {
            waves.iter().zip(sines).map(|(p, sine)| p * sine).sum()
        };
        let [slides, xs, ys] = &self.parts;
        for (i, ((slide, x), y)) in slides.iter().zip(xs).zip(ys).enumerate() {
            let way = direction(i);
            for sines in &sines {
                let [slide, x, y] = [slide, x, y].map(|waves| sum(waves, sines));
                let pressure = slide + speed[0] * x + speed[1] * y;
                if pressure <= 0.0 {
                    continue;
                }
                for axis in 0..2 {
                    force[axis] -= area * pressure * way[axis];
                    change[axis][0] -= area * x * way[axis];
                    change[axis][1] -= area * y * way[axis];
                }
            }
        }
        (force, change)
    }

    /// The force of the bumps that touch.
    fn bumps(&self, journal: &Journal) -> [f64; 2] {
        let area = TAU * journal.radius / AROUND as f64 * journal.width;
        let mut force = [0.0; 2];
        for (i, gap) in self.gaps.iter().enumerate() {
            let push = area * contact_pressure(gap / journal.roughness);
            let [x, y] = direction(i);
            force = [force[0] - push * x, force[1] - push * y];
        }
        force
    }

    /// The speed at which oil and bumps carry the load.
    fn speed(&self, journal: &Journal, load: [f64; 2]) -> [f64; 2] {
        let bumps = self.bumps(journal);
        let load = [load[0] + bumps[0], load[1] + bumps[1]];
        let error = |speed| {
            let (oil, change) = self.force(journal, speed);
            ([oil[0] + load[0], oil[1] + load[1]], change)
        };
        let mut speed = [0.0; 2];
        let (mut missing, mut change) = error(speed);
        for _ in 0..30 {
            let size = missing[0].hypot(missing[1]);
            if size < 1e-9 * (1.0 + load[0].hypot(load[1])) {
                break;
            }
            let [[a, b], [c, d]] = change;
            // A little more than the matrix, in case no oil has a pressure in one direction.
            let extra = 1e-9 * (a.abs() + d.abs()) + 1e-12;
            let (a, d) = (a - extra, d - extra);
            let det = a * d - b * c;
            let way = [
                (b * missing[1] - d * missing[0]) / det,
                (c * missing[0] - a * missing[1]) / det,
            ];
            // Half of the way, if the whole one makes it worse.
            let mut part = 1.0;
            loop {
                let next = [speed[0] + part * way[0], speed[1] + part * way[1]];
                let (left, slope) = error(next);
                if left[0].hypot(left[1]) < size || part < 1e-3 {
                    (speed, missing, change) = (next, left, slope);
                    break;
                }
                part *= 0.5;
            }
        }
        speed
    }
}

impl Bearing {
    /// A shaft that starts in the middle of the hole.
    #[must_use]
    pub fn new(journal: Journal, load: [f64; 2]) -> Self {
        let mut bearing = Self {
            journal,
            load,
            center: [0.0; 2],
            waves: vec![[0.0; WAVES]; AROUND],
        };
        bearing.keep(&journal.film([0.0; 2]), [0.0; 2]);
        bearing
    }

    fn keep(&mut self, film: &Film, speed: [f64; 2]) {
        let [slide, x, y] = &film.parts;
        for (i, waves) in self.waves.iter_mut().enumerate() {
            *waves = std::array::from_fn(|w| slide[i][w] + speed[0] * x[i][w] + speed[1] * y[i][w]);
        }
    }

    /// Where the middle of the shaft is, in meters from the middle of the hole.
    #[must_use]
    pub const fn center(&self) -> [f64; 2] {
        self.center
    }

    /// Smallest gap in meters.
    #[must_use]
    pub fn lowest(&self) -> f64 {
        self.journal.clearance - self.center[0].hypot(self.center[1])
    }

    /// The smallest gap divided by the roughness. The bumps touch below about 3.
    #[must_use]
    pub fn film_ratio(&self) -> f64 {
        self.lowest() / self.journal.roughness
    }

    /// Goes on by `time` seconds, and takes over changes of the journal and of the load.
    pub fn step(&mut self, time: f64) {
        const PARTS: usize = 3;
        let part = time / PARTS as f64;
        for _ in 0..PARTS {
            let speed_at = |center| {
                let film = self.journal.film(center);
                let speed = film.speed(&self.journal, self.load);
                (film, speed)
            };
            let most = self.journal.clearance * (1.0 - CLOSEST);
            let (_, speed) = speed_at(self.center);
            // Close to its place, the shaft reacts fast. So the step uses the speed at its end, which
            // follows from how the speed changes with the place.
            let nudge = 1e-3 * self.lowest().max(CLOSEST * self.journal.clearance);
            let inward = self.center.map(|c| if c > 0.0 { -nudge } else { nudge });
            let mut slope = [[0.0; 2]; 2];
            for axis in 0..2 {
                let mut near = self.center;
                near[axis] += inward[axis];
                let (_, other) = speed_at(near);
                for (row, slope) in slope.iter_mut().enumerate() {
                    slope[axis] = (other[row] - speed[row]) / inward[axis];
                }
            }
            let (a, b) = (1.0 - part * slope[0][0], -part * slope[0][1]);
            let (c, d) = (-part * slope[1][0], 1.0 - part * slope[1][1]);
            let det = a * d - b * c;
            let way = if det > 0.0 {
                [
                    part * (d * speed[0] - b * speed[1]) / det,
                    part * (a * speed[1] - c * speed[0]) / det,
                ]
            } else {
                speed.map(|v| part * v)
            };
            // Not more than half of the gap at once.
            let far = way[0].hypot(way[1]);
            let room = 0.5 * self.lowest();
            let share = if far > room { room / far } else { 1.0 };
            let mut center = [0, 1].map(|k| self.center[k] + share * way[k]);
            let out = center[0].hypot(center[1]);
            if out > most {
                center = center.map(|c| c * most / out);
            }
            self.center = center;
        }
        let film = self.journal.film(self.center);
        let speed = film.speed(&self.journal, self.load);
        self.keep(&film, speed);
    }

    /// Goes on until the shaft rests at its place, or gives up after a while.
    pub fn settle(&mut self) {
        for _ in 0..200 {
            let before = self.center;
            self.step(0.05);
            let moved = (self.center[0] - before[0]).hypot(self.center[1] - before[1]);
            if moved < 1e-5 * self.lowest() {
                break;
            }
        }
    }

    /// Pressure in pascals at an angle in radians, and along the shaft from 0 to 1.
    #[must_use]
    pub fn pressure(&self, angle: f64, along: f64) -> f64 {
        let at = (angle / TAU).rem_euclid(1.0) * AROUND as f64;
        let i = at as usize % AROUND;
        let part = at.fract();
        let [a, b] = [i, (i + 1) % AROUND].map(|i| Film::sum(&self.waves[i], along));
        (a + part * (b - a)).max(0.0)
    }

    /// Newtons of the load that the touching bumps carry.
    #[must_use]
    pub fn contact_load(&self) -> f64 {
        let [x, y] = self.journal.film(self.center).bumps(&self.journal);
        x.hypot(y)
    }

    /// Newtons that brake the surface of the shaft: the oil that is sheared, and the bumps that rub.
    #[must_use]
    pub fn friction(&self) -> f64 {
        let journal = &self.journal;
        let step = TAU * journal.radius / AROUND as f64;
        let mut force = 0.0;
        for i in 0..AROUND {
            let [x, y] = direction(i);
            let gap = journal.clearance - self.center[0] * x - self.center[1] * y;
            let slide = journal.viscosity * journal.spin.abs() * journal.radius / gap;
            force += slide * step * journal.width;
            let rubs = contact_pressure(gap / journal.roughness) * step * journal.width;
            force += DRY_FRICTION * rubs * (journal.spin.abs() / 0.01).min(1.0);
        }
        // The pressure pushes the oil back, so the shaft has to shear it more: h/2 · ∂p/∂s, added up over
        // the ring, is the load times its lever from the middle of the hole.
        let twist = self.center[0] * self.load[1] - self.center[1] * self.load[0];
        force + (0.5 * twist * journal.spin.signum() / journal.radius).abs()
    }

    /// Friction compared to the load.
    #[must_use]
    pub fn coefficient(&self) -> f64 {
        self.friction() / self.load[0].hypot(self.load[1]).max(1e-9)
    }
}

/// How a very short bearing lies, by the formula of Ocvirk: the load in newtons and the angle between the
/// load and the shift of the shaft in radians, if the shaft is off the middle by `shift` times the clearance.
///
/// # Panics
///
/// If `shift` is not between 0 and 1.
#[must_use]
pub fn short_bearing(journal: &Journal, shift: f64) -> [f64; 2] {
    assert!(
        (0.0..1.0).contains(&shift),
        "the shaft has to be in the hole"
    );
    let rest = 1.0 - shift * shift;
    let root = (16.0 * shift * shift + PI * PI * rest).sqrt();
    let speed = journal.spin.abs() * journal.radius;
    let load = journal.viscosity * speed * journal.width.powi(3) * shift * root
        / (4.0 * journal.clearance.powi(2) * rest * rest);
    [load, (PI * rest.sqrt() / (4.0 * shift)).atan()]
}
