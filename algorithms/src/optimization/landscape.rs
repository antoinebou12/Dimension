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
    /// `(1 − x)² + 100 (y − x²)²`, the banana with the numbers of Rosenbrock. Across the valley, the
    /// curvature at the lowest point is about 2500 times as large as along it.
    Rosenbrock,
    /// `(x² + y − 11)² + (x + y² − 7)²`, with four lowest points at height 0, a peak between them
    /// and a pass between neighbors.
    ///
    /// Himmelblau, *Applied Nonlinear Programming*, 1972.
    FourValleys,
    /// A wide bowl with three dips of different depth.
    Hills,
    /// `x⁴/4 − x²/2 + y²/2`, two valleys at (−1, 0) and (1, 0) with a pass between them at (0, 0).
    ///
    /// On the pass the ground is flat, and it goes down to both sides.
    Pass,
    /// `y + y² + 6x²`, but 60 times as steep on the side of the negative `x`. It bends up everywhere
    /// and has only one lowest point, at (0, −1/2).
    ///
    /// McKinnon, *Convergence of the Nelder–Mead Simplex Method to a Nonstationary Point*, 1998,
    /// made such functions as a trap for the method of Nelder and Mead. This is the one with
    /// `τ = 2`, `θ = 6` and `φ = 60`.
    Trap,
}

/// Lowest points of [`Landscape::FourValleys`]. The first one is exact.
const FOUR: [[f64; 2]; 4] = [
    [3.0, 2.0],
    [-2.805_118_086_952_745, 3.131_312_518_250_573],
    [-3.779_310_253_377_747, -3.283_185_991_286_17],
    [3.584_428_340_330_492, -1.848_126_526_964_404],
];

/// Lowest points of [`Landscape::Hills`], next to the middles of its dips. The second is the
/// deepest.
const HILLS: [[f64; 2]; 3] = [
    [-0.965_270_148_770_302, -0.617_957_066_628_502],
    [1.126_751_831_891_195, 0.839_412_980_338_436],
    [0.941_491_985_517_918, -0.866_735_240_246_316],
];

/// `(1 − x)² + steep · (y − x²)²`.
fn bent_valley(steep: f64, x: f64, y: f64) -> Local<2> {
    let off = y - x * x;
    let mixed = -4.0 * steep * x;
    Local {
        value: (1.0 - x).powi(2) + steep * off * off,
        slope: [-2.0 * (1.0 - x) - 4.0 * steep * x * off, 2.0 * steep * off],
        curvature: [
            [2.0 - 4.0 * steep * off + 8.0 * steep * x * x, mixed],
            [mixed, 2.0 * steep],
        ],
    }
}

impl Landscape {
    /// The lowest point of each valley, with all digits of a number.
    #[must_use]
    pub const fn valleys(self) -> &'static [[f64; 2]] {
        match self {
            Self::Valley { .. } => &[[0.0, 0.0]],
            Self::Banana | Self::Rosenbrock => &[[1.0, 1.0]],
            Self::FourValleys => &FOUR,
            Self::Hills => &HILLS,
            Self::Pass => &[[-1.0, 0.0], [1.0, 0.0]],
            Self::Trap => &[[0.0, -0.5]],
        }
    }

    /// Distance from a place to the closest lowest point of a valley.
    #[must_use]
    pub fn distance(self, [x, y]: [f64; 2]) -> f64 {
        let distances = self.valleys().iter().map(|[a, b]| (x - a).hypot(y - b));
        distances.fold(f64::INFINITY, f64::min)
    }

    /// Height, slope and curvature.
    #[must_use]
    pub fn at(self, [x, y]: [f64; 2]) -> Local<2> {
        match self {
            Self::Valley { narrow } => Local {
                value: 0.5 * (x * x + narrow * y * y),
                slope: [x, narrow * y],
                curvature: [[1.0, 0.0], [0.0, narrow]],
            },
            Self::Banana => bent_valley(10.0, x, y),
            Self::Rosenbrock => bent_valley(100.0, x, y),
            Self::Pass => Local {
                value: (0.25 * x * x - 0.5) * x * x + 0.5 * y * y,
                slope: [(x * x - 1.0) * x, y],
                curvature: [[3.0 * x * x - 1.0, 0.0], [0.0, 1.0]],
            },
            Self::Trap => {
                let steep = if x < 0.0 { 360.0 } else { 6.0 };
                Local {
                    value: steep * x * x + y + y * y,
                    slope: [2.0 * steep * x, 1.0 + 2.0 * y],
                    curvature: [[2.0 * steep, 0.0], [0.0, 2.0]],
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

/// Beads on springs that hang between two nails at (0, 0) and (1, 0), for searches with many
/// unknowns.
///
/// The unknowns are x and y of each bead. The function is the energy of all springs plus the energy
/// of the beads in gravity, and nature looks for its lowest point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HangingChain {
    /// Number of beads, each with two unknowns.
    pub beads: usize,
    /// Length of the whole chain without a load.
    pub length: f64,
    /// Force that would make the whole chain longer by 1.
    pub stiffness: f64,
    /// Weight of all beads together.
    pub weight: f64,
}

/// Two ends of a spring: number of the bead, or nothing for a nail, and the place.
type End = (Option<usize>, [f64; 2]);

impl HangingChain {
    /// All beads in a row between the nails.
    #[must_use]
    pub fn start(&self) -> Vec<f64> {
        let parts = (self.beads + 1) as f64;
        (1..=self.beads)
            .flat_map(|i| [i as f64 / parts, 0.0])
            .collect()
    }

    /// Both ends of each spring, from the left nail to the right one.
    fn springs<'a>(&self, places: &'a [f64]) -> impl Iterator<Item = [End; 2]> + 'a {
        let beads = self.beads;
        let end = move |i: usize| -> End {
            if i == 0 {
                (None, [0.0, 0.0])
            } else if i > beads {
                (None, [1.0, 0.0])
            } else {
                (Some(i - 1), [places[2 * i - 2], places[2 * i - 1]])
            }
        };
        (0..=beads).map(move |i| [end(i), end(i + 1)])
    }

    /// Stiffness and length without a load of one spring.
    fn spring(&self) -> [f64; 2] {
        let parts = (self.beads + 1) as f64;
        [self.stiffness * parts, self.length / parts]
    }

    /// Pull of each spring, from the left to the right. Negative numbers push.
    #[must_use]
    pub fn pulls(&self, places: &[f64]) -> Vec<f64> {
        let [stiffness, rest] = self.spring();
        self.springs(places)
            .map(|[(_, a), (_, b)]| stiffness * ((b[0] - a[0]).hypot(b[1] - a[1]) - rest))
            .collect()
    }

    /// Energy of the chain, and its slope for each unknown.
    ///
    /// # Panics
    /// If there are not two numbers for each bead.
    pub fn energy(&self, places: &[f64], slope: &mut [f64]) -> f64 {
        assert!(places.len() == 2 * self.beads && slope.len() == places.len());
        let [stiffness, rest] = self.spring();
        let each = self.weight / self.beads as f64;
        let mut energy = 0.0;
        let (heights, _) = places.as_chunks::<2>();
        for ([_, y], slope) in heights.iter().zip(slope.as_chunks_mut::<2>().0) {
            energy += each * y;
            *slope = [0.0, each];
        }
        for [(first, a), (second, b)] in self.springs(places) {
            let way = [b[0] - a[0], b[1] - a[1]];
            let length = way[0].hypot(way[1]);
            energy += 0.5 * stiffness * (length - rest).powi(2);
            let pull = if length > 0.0 {
                stiffness * (1.0 - rest / length)
            } else {
                0.0
            };
            for i in 0..2 {
                if let Some(bead) = first {
                    slope[2 * bead + i] -= pull * way[i];
                }
                if let Some(bead) = second {
                    slope[2 * bead + i] += pull * way[i];
                }
            }
        }
        energy
    }

    /// Energy, slope and curvature, for Newton's method. `N` is twice the number of beads.
    #[must_use]
    pub fn at<const N: usize>(&self, places: [f64; N]) -> Local<N> {
        let mut local = Local {
            value: 0.0,
            slope: [0.0; N],
            curvature: [[0.0; N]; N],
        };
        local.value = self.energy(&places, &mut local.slope);
        let [stiffness, rest] = self.spring();
        for [(first, a), (second, b)] in self.springs(&places) {
            let way = [b[0] - a[0], b[1] - a[1]];
            let length = way[0].hypot(way[1]).max(f64::MIN_POSITIVE);
            let part = rest / length;
            let ends = [(first, 1.0), (second, -1.0)];
            for (i, j) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                // Along the spring its full stiffness, and across it only what it pulls.
                let across = if i == j { 1.0 - part } else { 0.0 };
                let bend = stiffness * (across + part * way[i] / length * (way[j] / length));
                for (one, sign) in ends {
                    for (other, mirrored) in ends {
                        if let (Some(one), Some(other)) = (one, other) {
                            local.curvature[2 * one + i][2 * other + j] += sign * mirrored * bend;
                        }
                    }
                }
            }
        }
        local
    }
}
