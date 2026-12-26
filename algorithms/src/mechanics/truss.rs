//! Forces in the bars of a truss, for example a bridge.
//!
//! The bars of a truss can turn at their joints, so a bar only pulls or pushes along its own
//! direction. A structure at rest has no force left over at any joint. That gives two equations
//! for each joint, one for x and one for y, and the unknowns are the forces in the bars and in the
//! supports. Solving all of them together costs O(n³) for n joints.

use crate::linear::solve_in_place;
use std::fmt;

/// How the ground holds a joint.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    /// Holds the joint in both directions.
    Pin,
    /// Carries the joint from below, and lets it roll to the side.
    Roller,
}

/// Joints, the bars between them, and the joints that stand on the ground.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Truss {
    /// Place of each joint in meters, with y up.
    pub joints: Vec<[f64; 2]>,
    /// The two joints of each bar.
    pub bars: Vec<[usize; 2]>,
    /// The joints that the ground holds.
    pub supports: Vec<(usize, Support)>,
}

/// All forces of a truss at rest.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Forces {
    /// Force in each bar. A positive bar is pulled (tension), a negative one pushed (compression).
    pub bars: Vec<f64>,
    /// Force of the ground on each support.
    pub reactions: Vec<[f64; 2]>,
}

/// Why a truss has no single answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrussError {
    /// A bar, a support or the list of loads does not fit to the joints.
    NoSuchJoint(usize),
    /// The two ends of a bar are at the same place.
    NoLength {
        /// Index of the bar.
        bar: usize,
    },
    /// There are too few bars and supports, so the truss falls over or folds.
    Loose {
        /// How many bars are missing at least.
        missing: usize,
    },
    /// There are more bars and supports than equations. The forces then depend on how stiff each
    /// bar is.
    Overdetermined {
        /// How many bars could go.
        extra: usize,
    },
    /// The number of bars is right, but they are at the wrong places, so a part can still move.
    Unstable,
}

impl fmt::Display for TrussError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoSuchJoint(joint) => write!(f, "joint {joint} does not exist"),
            Self::NoLength { bar } => write!(f, "bar {bar} has no length"),
            Self::Loose { missing } => write!(f, "the truss moves: {missing} bars are missing"),
            Self::Overdetermined { extra } => {
                write!(f, "{extra} bars too many for the equations of equilibrium")
            }
            Self::Unstable => write!(f, "the truss moves: a bar is at the wrong place"),
        }
    }
}

impl std::error::Error for TrussError {}

/// Where a force on a joint comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// The load from outside.
    Load,
    /// The ground.
    Support,
    /// The bar with this index.
    Bar(usize),
}

impl Truss {
    /// Finds the force in every bar and support for one load on each joint.
    ///
    /// Forces have any unit you like, and the answer has the same. The bars have no weight.
    ///
    /// # Errors
    ///
    /// [`TrussError`] if the truss can move, or has more bars than equilibrium can tell apart.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::mechanics::truss::{Support, Truss};
    ///
    /// // A roof with two rafters and a tie beam, and 10 kN on its top.
    /// let roof = Truss {
    ///     joints: vec![[0.0, 0.0], [8.0, 0.0], [4.0, 3.0]],
    ///     bars: vec![[0, 1], [0, 2], [1, 2]],
    ///     supports: vec![(0, Support::Pin), (1, Support::Roller)],
    /// };
    /// let forces = roof.solve(&[[0.0, 0.0], [0.0, 0.0], [0.0, -10.0]])?;
    /// assert!((forces.reactions[0][1] - 5.0).abs() < 1e-12); // each side carries a half
    /// assert!((forces.bars[1] + 25.0 / 3.0).abs() < 1e-12); // the rafters are pushed
    /// assert!((forces.bars[0] - 20.0 / 3.0).abs() < 1e-12); // the beam is pulled
    /// # Ok::<(), algorithms::mechanics::truss::TrussError>(())
    /// ```
    pub fn solve(&self, loads: &[[f64; 2]]) -> Result<Forces, TrussError> {
        let equations = 2 * self.joints.len();
        let (mut matrix, unknowns) = self.equations()?;
        if loads.len() != self.joints.len() {
            return Err(TrussError::NoSuchJoint(loads.len().min(self.joints.len())));
        }
        if unknowns < equations {
            let missing = equations - unknowns;
            return Err(TrussError::Loose { missing });
        }
        if unknowns > equations {
            let extra = unknowns - equations;
            return Err(TrussError::Overdetermined { extra });
        }
        // Bars and supports together take away the load.
        let mut forces: Vec<f64> = loads.iter().flat_map(|[x, y]| [-x, -y]).collect();
        solve_in_place(&mut matrix, &mut forces).map_err(|_| TrussError::Unstable)?;

        let mut ground = forces.split_off(self.bars.len()).into_iter();
        let mut next = || ground.next().unwrap_or(0.0);
        let reactions = self.supports.iter().map(|(_, support)| match support {
            Support::Pin => [next(), next()],
            Support::Roller => [0.0, next()],
        });
        Ok(Forces {
            reactions: reactions.collect(),
            bars: forces,
        })
    }

    /// How a loose truss starts to move under a load, or `None` if it stands.
    ///
    /// The answer has one step for each joint, and the longest of them has the length 1. No bar
    /// changes its length at first. A truss that could move, but not because of this load, also
    /// gives `None`.
    ///
    /// Each bar becomes a stiff spring, and the ground gives every joint a very weak one. Where
    /// the stiff springs hold, almost nothing moves. Where they do not, only the weak ones are left
    /// and the step is huge.
    ///
    /// # Errors
    ///
    /// [`TrussError::NoSuchJoint`] and [`TrussError::NoLength`] for wrong input.
    pub fn collapse(&self, loads: &[[f64; 2]]) -> Result<Option<Vec<[f64; 2]>>, TrussError> {
        const WEAK: f64 = 1e-9;
        let n = 2 * self.joints.len();
        let (matrix, unknowns) = self.equations()?;
        if loads.len() != self.joints.len() {
            return Err(TrussError::NoSuchJoint(loads.len().min(self.joints.len())));
        }
        let row = |i: usize| &matrix[i * unknowns..][..unknowns];
        let mut stiffness = vec![0.0; n * n];
        for i in 0..n {
            for k in 0..n {
                stiffness[i * n + k] = row(i).iter().zip(row(k)).map(|(a, b)| a * b).sum();
            }
            stiffness[i * n + i] += WEAK;
        }
        let mut steps: Vec<f64> = loads.iter().flatten().copied().collect();
        if solve_in_place(&mut stiffness, &mut steps).is_err() {
            return Ok(None);
        }
        let (steps, _) = steps.as_chunks::<2>();
        let size = |v: &[[f64; 2]]| v.iter().fold(0.0_f64, |m, [x, y]| m.max(x.hypot(*y)));
        let longest = size(steps);
        if longest <= 1e-3 * size(loads) / WEAK {
            return Ok(None);
        }
        let shorter = |[x, y]: &[f64; 2]| [x / longest, y / longest];
        Ok(Some(steps.iter().map(shorter).collect()))
    }

    /// Every force that acts on one joint. At rest, they add up to zero.
    #[must_use]
    pub fn forces_at(
        &self,
        joint: usize,
        loads: &[[f64; 2]],
        forces: &Forces,
    ) -> Vec<(Cause, [f64; 2])> {
        let mut out = Vec::new();
        if let Some(&load) = loads.get(joint).filter(|l| **l != [0.0, 0.0]) {
            out.push((Cause::Load, load));
        }
        for ((at, _), &reaction) in self.supports.iter().zip(&forces.reactions) {
            if *at == joint {
                out.push((Cause::Support, reaction));
            }
        }
        for (bar, (&[a, b], &force)) in self.bars.iter().zip(&forces.bars).enumerate() {
            let other = match joint {
                j if j == a => b,
                j if j == b => a,
                _ => continue,
            };
            let [x, y] = direction(self.joints[joint], self.joints[other]);
            out.push((Cause::Bar(bar), [x * force, y * force]));
        }
        out
    }

    /// The matrix of the equilibrium, row by row, and its number of columns.
    ///
    /// Joint `j` has the rows `2j` for x and `2j + 1` for y. A column says what one unit of force
    /// in a bar or in a support does to each joint.
    fn equations(&self) -> Result<(Vec<f64>, usize), TrussError> {
        let holds = |support: &Support| match support {
            Support::Pin => 2,
            Support::Roller => 1,
        };
        let columns = self.bars.len() + self.supports.iter().map(|(_, s)| holds(s)).sum::<usize>();
        let ends = self.bars.iter().flatten();
        let feet = self.supports.iter().map(|(joint, _)| joint);
        if let Some(&wrong) = ends.chain(feet).find(|j| **j >= self.joints.len()) {
            return Err(TrussError::NoSuchJoint(wrong));
        }

        let mut matrix = vec![0.0; 2 * self.joints.len() * columns];
        for (bar, &[a, b]) in self.bars.iter().enumerate() {
            let [x, y] = direction(self.joints[a], self.joints[b]);
            if !(x.is_finite() && y.is_finite()) {
                return Err(TrussError::NoLength { bar });
            }
            // A bar that is pulled drags both of its ends towards its middle.
            matrix[2 * a * columns + bar] = x;
            matrix[(2 * a + 1) * columns + bar] = y;
            matrix[2 * b * columns + bar] = -x;
            matrix[(2 * b + 1) * columns + bar] = -y;
        }
        let mut column = self.bars.len();
        for &(joint, support) in &self.supports {
            if support == Support::Pin {
                matrix[2 * joint * columns + column] = 1.0;
                column += 1;
            }
            matrix[(2 * joint + 1) * columns + column] = 1.0;
            column += 1;
        }
        Ok((matrix, columns))
    }
}

/// Direction from one place to another, with length 1. Not a number if both are the same.
fn direction(from: [f64; 2], to: [f64; 2]) -> [f64; 2] {
    let (x, y) = (to[0] - from[0], to[1] - from[1]);
    let length = x.hypot(y);
    [x / length, y / length]
}

/// Ways to fill a bridge with bars. All three were invented between 1840 and 1848.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bridge {
    /// A zigzag of diagonals, without vertical bars.
    Warren,
    /// Vertical bars, and diagonals that go down towards the middle.
    Pratt,
    /// Vertical bars, and diagonals that go up towards the middle.
    Howe,
}

/// Builds a bridge with an even number of `panels`, each of them `panel` meters long.
///
/// The joints of the deck come first, from left to right. The left end has a pin and the right one
/// a roller.
///
/// # Panics
///
/// If `panels` is odd or less than 2.
#[must_use]
pub fn bridge(kind: Bridge, panels: usize, panel: f64, height: f64) -> Truss {
    assert!(
        panels >= 2 && panels.is_multiple_of(2),
        "panels come in pairs"
    );
    let mut joints: Vec<_> = (0..=panels).map(|i| [i as f64 * panel, 0.0]).collect();
    let mut bars: Vec<_> = (0..panels).map(|i| [i, i + 1]).collect();
    if kind == Bridge::Warren {
        let top = |i: usize| panels + 1 + i;
        joints.extend((0..panels).map(|i| [(i as f64 + 0.5) * panel, height]));
        bars.extend((1..panels).map(|i| [top(i - 1), top(i)]));
        bars.extend((0..panels).flat_map(|i| [[i, top(i)], [top(i), i + 1]]));
    } else {
        // The joints at the top stand above the joints of the deck, except the two ends.
        let top = |i: usize| panels + i;
        joints.extend((1..panels).map(|i| [i as f64 * panel, height]));
        bars.extend((2..panels).map(|i| [top(i - 1), top(i)]));
        bars.extend([[0, top(1)], [top(panels - 1), panels]]);
        bars.extend((1..panels).map(|i| [i, top(i)]));
        for i in 1..panels - 1 {
            let down_to_the_right = (i < panels / 2) == (kind == Bridge::Pratt);
            bars.push(if down_to_the_right {
                [top(i), i + 1]
            } else {
                [i, top(i + 1)]
            });
        }
    }
    Truss {
        joints,
        bars,
        supports: vec![(0, Support::Pin), (panels, Support::Roller)],
    }
}

/// Loads on all joints for a weight that stands on the deck at the place `x`.
///
/// The deck is the first `deck` joints, from left to right. A plank between two of them carries the
/// weight to both ends, and the nearer end gets more (the law of the lever).
///
/// # Panics
///
/// If the deck has less than two joints, or more than the truss.
#[must_use]
pub fn weight_on_deck(joints: &[[f64; 2]], deck: usize, x: f64, weight: f64) -> Vec<[f64; 2]> {
    let places = &joints[..deck];
    let left = places[1..deck - 1].iter().filter(|j| j[0] <= x).count();
    let (a, b) = (places[left][0], places[left + 1][0]);
    let share = ((x - a) / (b - a)).clamp(0.0, 1.0);
    let mut loads = vec![[0.0, 0.0]; joints.len()];
    loads[left][1] = -weight * (1.0 - share);
    loads[left + 1][1] = -weight * share;
    loads
}
