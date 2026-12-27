//! Landscapes to try a search for the lowest point on, with their slope and curvature.
//!
//! The slope of a function of two numbers is an arrow that points uphill. The curvature is a table
//! that tells how the slope changes for a small step in each direction. All of them are written out
//! here by hand, as somebody who wants to use a fast method has to do.

/// A function at one place: how high it is, how steep, and how it bends.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Local<const N: usize> {
    /// Height.
    pub value: f64,
    /// Change of the height for a small step along each axis (the gradient).
    pub slope: [f64; N],
    /// Change of each slope for a small step along each axis (the Hessian matrix).
    pub curvature: [[f64; N]; N],
}

/// Curves over one number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    /// `eˣ − 2x`, with one lowest point at ln 2. It bends up everywhere, on the left only a little.
    Slide,
    /// `√(1 + x²)`, a round bottom with almost straight sides.
    Funnel,
    /// `x⁴/4 − x² + x/4`, two valleys with a hill between them.
    TwoValleys,
}

impl Curve {
    /// Height, slope and curvature.
    #[must_use]
    pub fn at(self, [x]: [f64; 1]) -> Local<1> {
        let [value, slope, bend] = match self {
            Self::Slide => [x.exp() - 2.0 * x, x.exp() - 2.0, x.exp()],
            Self::Funnel => {
                let root = x.hypot(1.0);
                [root, x / root, root.powi(-3)]
            }
            Self::TwoValleys => [
                (0.25 * x * x - 1.0) * x * x + 0.25 * x,
                (x * x - 2.0) * x + 0.25,
                3.0 * x * x - 2.0,
            ],
        };
        Local {
            value,
            slope: [slope],
            curvature: [[bend]],
        }
    }
}

/// Dips in the ground of [`Landscape::Hills`]: the middle, the depth and the width.
const DIPS: [([f64; 2], f64, f64); 3] = [
    ([-1.1, -0.7], 1.0, 0.8),
    ([1.2, 0.9], 1.6, 0.7),
    ([1.1, -1.1], 0.7, 0.6),
];

/// Landscapes over two numbers.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Landscape {
    /// `(x² + narrow · y²) / 2`, a valley with straight sides. Its curvature is 1 along the valley
    /// and `narrow` across it, everywhere the same.
    Valley {
        /// How much steeper it is across the valley than along it.
        narrow: f64,
    },
    /// `(1 − x)² + 10 (y − x²)²`, a bent valley with its lowest point at (1, 1).
    ///
    /// Rosenbrock, *An Automatic Method for Finding the Greatest or Least Value of a Function*,
    /// 1960, has 100 in the place of 10.
    Banana,
    /// `(x² + y − 11)² + (x + y² − 7)²`, with four lowest points at height 0, a peak between them
    /// and a pass between neighbors.
    ///
    /// Himmelblau, *Applied Nonlinear Programming*, 1972.
    FourValleys,
    /// A wide bowl with three dips of different depth.
    Hills,
}

impl Landscape {
    /// Height, slope and curvature.
    #[must_use]
    pub fn at(self, [x, y]: [f64; 2]) -> Local<2> {
        match self {
            Self::Valley { narrow } => Local {
                value: 0.5 * (x * x + narrow * y * y),
                slope: [x, narrow * y],
                curvature: [[1.0, 0.0], [0.0, narrow]],
            },
            Self::Banana => {
                let off = y - x * x;
                let mixed = -40.0 * x;
                Local {
                    value: (1.0 - x).powi(2) + 10.0 * off * off,
                    slope: [-2.0 * (1.0 - x) - 40.0 * x * off, 20.0 * off],
                    curvature: [[2.0 - 40.0 * off + 80.0 * x * x, mixed], [mixed, 20.0]],
                }
            }
            Self::FourValleys => {
                let (a, b) = (x * x + y - 11.0, x + y * y - 7.0);
                let mixed = 4.0 * (x + y);
                Local {
                    value: a * a + b * b,
                    slope: [4.0 * x * a + 2.0 * b, 2.0 * a + 4.0 * y * b],
                    curvature: [
                        [4.0 * a + 8.0 * x * x + 2.0, mixed],
                        [mixed, 4.0 * b + 8.0 * y * y + 2.0],
                    ],
                }
            }
            Self::Hills => {
                let mut local = Local {
                    value: 0.1 * (x * x + y * y),
                    slope: [0.2 * x, 0.2 * y],
                    curvature: [[0.2, 0.0], [0.0, 0.2]],
                };
                for (middle, depth, width) in DIPS {
                    let [u, v] = [(x - middle[0]) / width, (y - middle[1]) / width];
                    let dip = depth * (-0.5 * (u * u + v * v)).exp();
                    let [slope, bend] = [dip / width, dip / (width * width)];
                    local.value -= dip;
                    local.slope[0] += slope * u;
                    local.slope[1] += slope * v;
                    local.curvature[0][0] += bend * (1.0 - u * u);
                    local.curvature[1][1] += bend * (1.0 - v * v);
                    local.curvature[0][1] -= bend * u * v;
                    local.curvature[1][0] -= bend * u * v;
                }
                local
            }
        }
    }
}
