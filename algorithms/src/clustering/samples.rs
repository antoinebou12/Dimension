//! Random points in 2D to try clustering on, from easy groups to hard ones.

use crate::statistic::Pcg32;
use crate::statistic::distributions::normal;
use std::f64::consts::PI;

/// The corner opposite to (0, 0) of the rectangle that all samples lie in.
pub const AREA: [f64; 2] = [12.0, 8.0];

/// How the points of a sample lie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sample {
    /// Three round groups of the same size, far from each other.
    Groups,
    /// A large group next to two small ones with few points.
    Uneven,
    /// Two half circles that reach into each other.
    Moons,
    /// Points everywhere, without any groups.
    None,
    /// Twelve small groups.
    Many,
    /// Two long groups next to each other that lean to the side.
    Tilted,
    /// A small group in the middle of a wide one.
    Nested,
    /// Two long groups in different directions, and a round one.
    Crossed,
}

impl Sample {
    /// Draws the points. There are from 180 to 480, depending on the sample.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::clustering::{kmeans, samples::Sample};
    /// use algorithms::statistic::Pcg32;
    ///
    /// let mut random = Pcg32::new(1);
    /// let points = Sample::Groups.draw(&mut random).into_flattened();
    /// let start = kmeans::plus_plus(&points, 2, 3, &mut random)?;
    /// let found = kmeans::lloyd(&points, 2, start, 100)?;
    /// // All three groups have 60 points.
    /// let first = found.labels.iter().filter(|&&label| label == 0).count();
    /// assert!((55..=65).contains(&first));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    #[must_use]
    pub fn draw(self, random: &mut Pcg32) -> Vec<[f64; 2]> {
        let mut points = Vec::new();
        let mut add = |random: &mut Pcg32, count: u32, middle: [f64; 2], axes: [[f64; 2]; 2]| {
            points.extend((0..count).map(|_| bell(random, middle, axes)));
        };
        let upright = |x: f64, y: f64| [[x, 0.0], [0.0, y]];
        match self {
            Self::Groups => {
                for middle in [[3.0, 5.6], [8.6, 5.9], [6.4, 2.2]] {
                    add(random, 60, middle, upright(0.85, 0.75));
                }
            }
            Self::Uneven => {
                add(random, 150, [4.0, 4.0], upright(1.45, 1.35));
                add(random, 25, [9.3, 5.7], upright(0.28, 0.28));
                add(random, 25, [9.3, 2.3], upright(0.28, 0.28));
            }
            Self::Moons => {
                for i in 0..180 {
                    let angle = PI * random.unit();
                    let place = match i % 2 {
                        0 => [4.5 + 2.9 * angle.cos(), 3.4 + 2.9 * angle.sin()],
                        _ => [7.4 - 2.9 * angle.cos(), 4.6 - 2.9 * angle.sin()],
                    };
                    add(random, 1, place, upright(0.17, 0.17));
                }
            }
            Self::None => {
                for _ in 0..200 {
                    let place = [0.4 + 11.2 * random.unit(), 0.4 + 7.2 * random.unit()];
                    add(random, 1, place, upright(0.0, 0.0));
                }
            }
            Self::Many => {
                for i in 0..12 {
                    let shift = [0.7 * random.unit() - 0.35, 0.6 * random.unit() - 0.3];
                    let (x, y) = (1.6 + 2.9 * f64::from(i % 4), 1.4 + 2.6 * f64::from(i / 4));
                    let place = [x + shift[0], y + shift[1]];
                    add(random, 40, place, upright(0.27, 0.27));
                }
            }
            Self::Tilted => {
                for middle in [[5.1, 4.7], [7.0, 3.0]] {
                    add(random, 100, middle, [[1.9, 1.0], [-0.25, 0.45]]);
                }
            }
            Self::Nested => {
                add(random, 110, [6.0, 4.0], upright(2.1, 1.75));
                add(random, 70, [6.0, 4.0], upright(0.42, 0.38));
            }
            Self::Crossed => {
                add(random, 90, [4.6, 4.2], [[1.6, 1.2], [-0.3, 0.38]]);
                add(random, 80, [8.2, 4.0], [[0.7, 1.4], [0.32, -0.18]]);
                add(random, 50, [6.5, 6.2], upright(0.45, 0.42));
            }
        }
        points
    }
}

/// A random point of one bell. The arrows `a` and `b` are its two half-axes. Points outside of the
/// rectangle move to its border.
fn bell(random: &mut Pcg32, middle: [f64; 2], [a, b]: [[f64; 2]; 2]) -> [f64; 2] {
    let (u, v) = (normal(random, 0.0, 1.0), normal(random, 0.0, 1.0));
    [0, 1].map(|k| (middle[k] + a[k] * u + b[k] * v).clamp(0.1, AREA[k] - 0.1))
}
