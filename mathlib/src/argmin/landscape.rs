//! Classic functions of two numbers to try a search on, with their slopes.
//!
//! Sources: Rosenbrock, *An Automatic Method for Finding the Greatest or Least Value of a
//! Function*, 1960, for the banana. Himmelblau, *Applied Nonlinear Programming*, 1972, for the four
//! valleys. Rastrigin, *Systems of Extremal Control*, 1974, for the egg box.

use std::f64::consts::TAU;

/// A function of two numbers, seen as the height of the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Landscape {
    /// `½ (x − bottom) · A (x − bottom)`. `A` is 1 along the long way and `stretch` across it.
    Bowl {
        /// How much steeper it is across the long way than along it.
        stretch: f64,
        /// Angle of the long way, in radians.
        tilt: f64,
        /// The lowest point.
        bottom: [f64; 2],
    },
    /// `(1 − x)² + 10 (y − x²)²`, a bent valley with its lowest point at (1, 1). Rosenbrock has 100
    /// in the place of 10.
    Banana,
    /// A wide bowl with three dips of different depth.
    Hills,
    /// `(x² + y − 11)² + (x + y² − 7)²`, with four lowest points at height 0.
    FourValleys,
    /// A bowl full of dips, with the lowest one at (1.8, −1.2). Searches that drift to the middle
    /// for no reason get no help here.
    EggBox,
}

/// Dips of [`Landscape::Hills`]: the middle, the depth and the width.
const DIPS: [([f64; 2], f64, f64); 3] = [
    ([-1.1, -0.7], 1.0, 0.8),
    ([1.2, 0.9], 1.6, 0.7),
    ([1.1, -1.1], 0.7, 0.6),
];
const EGG: [f64; 2] = [1.8, -1.2];

impl Landscape {
    /// The height at a place.
    #[must_use]
    pub fn height(&self, place: [f64; 2]) -> f64 {
        self.at(place).0
    }

    /// The height and the slope, which points uphill.
    #[must_use]
    pub fn at(&self, [x, y]: [f64; 2]) -> (f64, [f64; 2]) {
        match *self {
            Self::Bowl {
                stretch,
                tilt,
                bottom,
            } => {
                let (s, c) = tilt.sin_cos();
                let [u, v] = [x - bottom[0], y - bottom[1]];
                let [along, across] = [c * u + s * v, c * v - s * u];
                (
                    0.5 * (along * along + stretch * across * across),
                    [
                        c * along - s * stretch * across,
                        s * along + c * stretch * across,
                    ],
                )
            }
            Self::Banana => {
                let off = y - x * x;
                (
                    (1.0 - x).powi(2) + 10.0 * off * off,
                    [-2.0 * (1.0 - x) - 40.0 * x * off, 20.0 * off],
                )
            }
            Self::Hills => {
                let mut height = 0.1 * (x * x + y * y);
                let mut slope = [0.2 * x, 0.2 * y];
                for (middle, depth, width) in DIPS {
                    let [u, v] = [(x - middle[0]) / width, (y - middle[1]) / width];
                    let dip = depth * (-0.5 * (u * u + v * v)).exp();
                    height -= dip;
                    slope[0] += dip / width * u;
                    slope[1] += dip / width * v;
                }
                (height, slope)
            }
            Self::FourValleys => {
                let (a, b) = (x * x + y - 11.0, x + y * y - 7.0);
                (
                    a * a + b * b,
                    [4.0 * x * a + 2.0 * b, 2.0 * a + 4.0 * y * b],
                )
            }
            Self::EggBox => {
                let away = [x - EGG[0], y - EGG[1]];
                let each = |u: f64| u * u + 10.0 * (1.0 - (TAU * u).cos());
                (
                    each(away[0]) + each(away[1]),
                    away.map(|u| 2.0 * u + 10.0 * TAU * (TAU * u).sin()),
                )
            }
        }
    }
}
