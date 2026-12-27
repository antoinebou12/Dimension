//! Terrains in any number of dimensions, to compare searches that only know heights.
//!
//! They are classic test functions, moved so that the lowest point is not in the middle. Otherwise
//! a method that drifts to the middle would look good for no reason.
//!
//! Sources:
//! - L. Rastrigin, "Systems of Extremal Control", 1974, for the egg box.
//! - H. Rosenbrock, "An Automatic Method for Finding the Greatest or Least Value of a Function",
//!   1960, for the banana.
//! - H.-P. Schwefel, "Numerical Optimization of Computer Models", 1981, for the decoy.
//! - J. Kudela, "A Critical Problem in Benchmarking and Analysis of Evolutionary Computation
//!   Methods", 2022, about methods that prefer the middle.

use std::f64::consts::TAU;

/// Where the lowest point is along each axis, as a part of the half width.
const SHIFT: [f64; 4] = [0.36, -0.24, 0.12, -0.42];
/// Half the width of the hole of [`Terrain::Needle`].
const HOLE: f64 = 0.25;

/// A function of a list of numbers. Each number goes from `−half` to `half`, and the lowest value
/// is 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Terrain {
    /// A round bowl, the easiest of all.
    Bowl,
    /// A long and narrow valley that runs diagonally, so it helps little to change one number alone.
    Canyon,
    /// A bent valley with a flat floor (Rosenbrock).
    Banana,
    /// A bowl full of dips of almost the same depth (Rastrigin).
    EggBox,
    /// Many dips, and the second best is far away from the best (Schwefel).
    Decoy,
    /// Flat, with one small hole. No height tells where it is.
    Needle,
}

impl Terrain {
    /// All of them.
    pub const ALL: [Self; 6] = [
        Self::Bowl,
        Self::Canyon,
        Self::Banana,
        Self::EggBox,
        Self::Decoy,
        Self::Needle,
    ];

    /// The largest value of each number.
    #[must_use]
    pub fn half(self) -> f64 {
        match self {
            Self::Banana => 2.5,
            Self::Decoy => 500.0,
            _ => 5.0,
        }
    }

    /// The coordinate of the lowest point along an axis.
    #[must_use]
    pub fn lowest(self, axis: usize) -> f64 {
        match self {
            Self::Decoy => 420.968_746_359_982,
            // Particles of a swarm often fly through the middle and would find it there by luck.
            Self::Needle => 2.0 * self.half() * SHIFT[axis % SHIFT.len()],
            _ => self.half() * SHIFT[axis % SHIFT.len()],
        }
    }

    /// Below this height, a search has found the right valley and is close to its lowest point.
    #[must_use]
    pub fn goal(self) -> f64 {
        match self {
            // The next dip of the egg box has the height 1, and that of the decoy 118.
            Self::EggBox | Self::Needle => 0.5,
            Self::Decoy => 50.0,
            _ => 0.01,
        }
    }

    /// The height at a place.
    #[must_use]
    pub fn at(self, place: &[f64]) -> f64 {
        let away = place
            .iter()
            .enumerate()
            .map(|(axis, x)| x - self.lowest(axis));
        let pairs = || away.clone().zip(away.clone().skip(1));
        match self {
            Self::Bowl => away.map(|u| u * u).sum(),
            Self::Canyon => {
                let across: f64 = pairs().map(|(u, v)| (u - v).powi(2)).sum();
                away.map(|u| u * u).sum::<f64>() + 100.0 * across
            }
            // The usual formula has its lowest point at 1.
            Self::Banana => pairs()
                .map(|(u, v)| 100.0 * (v + 1.0 - (u + 1.0).powi(2)).powi(2) + u * u)
                .sum(),
            Self::EggBox => away.map(|u| u * u + 10.0 * (1.0 - (TAU * u).cos())).sum(),
            Self::Decoy => place
                .iter()
                .map(|x| 418.982_887_272_433_8 - x * x.abs().sqrt().sin())
                .sum(),
            Self::Needle => {
                let far: f64 = away.map(|u| u * u).sum();
                (far / (HOLE * HOLE)).min(1.0)
            }
        }
    }
}
