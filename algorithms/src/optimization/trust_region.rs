//! Trust region: Newton's method on a leash.
//!
//! Slope and curvature give a bowl that fits the function around the present place. Newton's method
//! jumps to the lowest place of that bowl, however far away it is. This method draws a circle first
//! and looks for the lowest place of the bowl inside of the circle. After each step it compares
//! what the bowl promised with what really came out. If the bowl was right, the circle grows. If it
//! was wrong, the circle shrinks, and a bad step is not taken at all.
//!
//! So the direction and the length of a step are found together, and a bowl that opens down is no
//! problem: inside of a circle, it has a lowest place too. Close to the answer, the circle does not
//! touch the jump any more, and the steps are those of Newton.
//!
//! Three functions look for the place in the circle:
//! - [`cauchy`] only goes straight downhill. It is cheap, and good enough to arrive at some point.
//! - [`dogleg`] adds one bend towards the jump of Newton. It costs one system of equations.
//! - [`best_step`] finds the best place, by adding curvature until the jump fits into the circle.
//!
//! Sources:
//! - J. Nocedal and S. Wright, "Numerical Optimization", 2nd edition, 2006, chapter 4, for the rules
//!   of the circle, the three steps and the hard case.
//! - M. Powell, "A Hybrid Method for Nonlinear Equations", 1970, for the path with one bend.
//! - J. Moré and D. Sorensen, "Computing a Trust Region Step", 1983, for the best step.

use super::landscape::Local;
use super::newton::{flat_place, opens_up};

fn dot<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn length<const N: usize>(x: &[f64; N]) -> f64 {
    dot(x, x).sqrt()
}

/// `a + part · b`
fn along<const N: usize>(a: &[f64; N], b: &[f64; N], part: f64) -> [f64; N] {
    std::array::from_fn(|i| a[i] + part * b[i])
}

/// The curvature along `x`, times the square of its length.
fn bend<const N: usize>(matrix: &[[f64; N]; N], x: &[f64; N]) -> f64 {
    matrix.iter().zip(x).map(|(row, v)| dot(row, x) * v).sum()
}

/// How much the height changes along a step, if the bowl is right. Negative numbers go down.
#[must_use]
pub fn change<const N: usize>(slope: &[f64; N], bowl: &[[f64; N]; N], step: &[f64; N]) -> f64 {
    dot(slope, step) + 0.5 * bend(bowl, step)
}

/// The lowest place of the bowl straight downhill, without any circle. `None` if the bowl goes down
/// forever in this direction, or if it is flat here.
#[must_use]
pub fn downhill<const N: usize>(slope: &[f64; N], bowl: &[[f64; N]; N]) -> Option<[f64; N]> {
    let (steep, curved) = (dot(slope, slope), bend(bowl, slope));
    (steep > 0.0 && curved > 0.0).then(|| slope.map(|s| -steep / curved * s))
}

/// The lowest place of the bowl straight downhill and inside of the circle: the Cauchy point.
///
/// If each step promises at least a fixed part of what this one does, the method arrives on flat
/// ground.
#[must_use]
pub fn cauchy<const N: usize>(slope: &[f64; N], bowl: &[[f64; N]; N], radius: f64) -> [f64; N] {
    if let Some(step) = downhill(slope, bowl)
        && length(&step) <= radius
    {
        return step;
    }
    let steep = length(slope);
    if steep > 0.0 {
        slope.map(|s| -radius / steep * s)
    } else {
        [0.0; N]
    }
}

/// From a place inside of the circle along `way` until its edge, as a part of `way`.
fn to_the_edge<const N: usize>(from: &[f64; N], way: &[f64; N], radius: f64) -> f64 {
    // |from + t · way|² = radius² is an equation with t², and its larger answer is ahead.
    let (square, half) = (dot(way, way), dot(from, way));
    let rest = (radius * radius - dot(from, from)).max(0.0);
    let root = (half * half + square * rest).sqrt();
    // Both forms give the same number. The first loses no digits if `half` is positive.
    if half > 0.0 {
        rest / (half + root)
    } else {
        (root - half) / square
    }
}

/// The step along a path with one bend: first straight downhill to the lowest place there, and then
/// towards the jump of Newton. The step ends where the path leaves the circle.
///
/// Along this path, the bowl only goes down and the distance only grows. So the last place inside
/// of the circle is the lowest one of the path. `None` if the bowl does not open to the top, because
/// then the jump of Newton leads nowhere useful.
///
/// # Examples
/// ```
/// use algorithms::optimization::trust_region::dogleg;
///
/// let (slope, bowl) = ([2.0, 2.0], [[1.0, 0.0], [0.0, 4.0]]);
/// // The lowest place of the bowl is at (−2, −0.5), and a large circle holds it.
/// assert_eq!(dogleg(&slope, &bowl, 9.0), Some([-2.0, -0.5]));
/// // In a tiny circle, the step goes straight downhill.
/// let [x, y] = dogleg(&slope, &bowl, 0.1).unwrap();
/// assert!((x - y).abs() < 1e-15 && (x.hypot(y) - 0.1).abs() < 1e-15);
/// ```
#[must_use]
pub fn dogleg<const N: usize>(
    slope: &[f64; N],
    bowl: &[[f64; N]; N],
    radius: f64,
) -> Option<[f64; N]> {
    if !opens_up(bowl) {
        return None;
    }
    let jump = flat_place(*slope, *bowl)?;
    if length(&jump) <= radius {
        return Some(jump);
    }
    let corner = downhill(slope, bowl)?;
    if length(&corner) >= radius {
        return Some(cauchy(slope, bowl, radius));
    }
    let second = along(&jump, &corner, -1.0);
    Some(along(
        &corner,
        &second,
        to_the_edge(&corner, &second, radius),
    ))
}

/// The best step inside of the circle, and the curvature that was added to find it.
///
/// If the jump of Newton does not fit, the same curvature is added in every direction. The more
/// there is, the shorter the jump and the more it turns towards the steepest way down. The right
/// amount makes the jump end exactly on the circle, and halving finds it.
///
/// There is one hard case. On a pass, the slope can be zero in the only direction that leads down.
/// Then no amount fits, and the rest of the way to the circle goes along that direction. Both sides
/// are equally good.
#[must_use]
pub fn best_step<const N: usize>(
    slope: &[f64; N],
    bowl: &[[f64; N]; N],
    radius: f64,
) -> ([f64; N], f64) {
    // A jump that fits, or nothing if the bowl does not open or the jump is too long.
    let fits = |added: f64| {
        let raised = raised(bowl, added);
        let jump = opens_up(&raised).then(|| flat_place(*slope, raised))??;
        (length(&jump) <= radius).then_some(jump)
    };
    if let Some(jump) = fits(0.0) {
        return (jump, 0.0);
    }
    // More than the sum of a row opens every bowl. The slope divided by the radius on top of that
    // makes the jump short enough.
    let sums = bowl.iter().map(|row| row.iter().map(|v| v.abs()).sum());
    let largest = sums.fold(0.0, f64::max);
    let (mut few, mut enough) = (0.0, 2.0 * largest + 2.0 * length(slope) / radius);
    let mut step = fits(enough).unwrap_or([0.0; N]);
    for _ in 0..200 {
        let middle = 0.5 * (few + enough);
        if middle <= few || middle >= enough {
            break;
        }
        if let Some(jump) = fits(middle) {
            (enough, step) = (middle, jump);
        } else {
            few = middle;
        }
    }
    if length(&step) < (1.0 - 1e-6) * radius
        && let Some(way) = softest(&raised(bowl, enough))
    {
        let sides = [way, way.map(|w| -w)];
        let ends = sides.map(|way| along(&step, &way, to_the_edge(&step, &way, radius)));
        let [one, other] = ends.map(|end| change(slope, bowl, &end));
        step = if other < one { ends[1] } else { ends[0] };
    }
    (step, enough)
}

fn raised<const N: usize>(bowl: &[[f64; N]; N], added: f64) -> [[f64; N]; N] {
    let mut raised = *bowl;
    for (i, row) in raised.iter_mut().enumerate() {
        row[i] += added;
    }
    raised
}

/// The direction in which a bowl that hardly opens bends the least, with length 1.
///
/// To divide by the matrix makes this direction much longer than all others. One of the axes always
/// has a part in it.
fn softest<const N: usize>(bowl: &[[f64; N]; N]) -> Option<[f64; N]> {
    let entries = bowl.as_flattened().iter();
    let open = raised(bowl, 1e-10 * entries.fold(0.0, |m: f64, v| m.max(v.abs())));
    let through = |x: [f64; N]| {
        let long = flat_place(x, open)?;
        let size = length(&long);
        (size > 0.0).then(|| (long.map(|v| v / size), size))
    };
    let axes = (0..N).filter_map(|i| through(std::array::from_fn(|j| f64::from(u8::from(i == j)))));
    let (way, _) = axes.max_by(|a, b| a.1.total_cmp(&b.1))?;
    through(way).map(|(way, _)| way)
}

/// Why a step ends where it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// The whole jump of Newton is inside of the circle.
    Jump,
    /// The way straight downhill leaves the circle before its lowest place.
    Slope,
    /// The path leaves the circle after its bend.
    Bend,
    /// The bowl does not open to the top. The step goes to the lowest place on the circle.
    Pass,
    /// Nothing goes down from here, so the method has arrived.
    Arrived,
}

/// One try to make a step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Visit<const N: usize> {
    /// Where it is.
    pub place: [f64; N],
    /// The function at this place. Its slope and curvature make the bowl.
    pub at: Local<N>,
    /// Radius of the circle.
    pub radius: f64,
    /// The step, also if it was not taken.
    pub step: [f64; N],
    /// Why the step ends where it ends.
    pub end: End,
    /// How far down the step goes in the bowl.
    pub promised: f64,
    /// How far down it goes in the function. Negative numbers go up.
    pub real: f64,
    /// The real gain divided by the promised one, which is 1 if the bowl is right.
    pub ratio: f64,
    /// Whether the method went there.
    pub taken: bool,
}

/// The step inside of a circle: along the path with one bend, or the best step where the bowl does
/// not open to the top and there is no such path.
#[must_use]
pub fn step_inside<const N: usize>(at: &Local<N>, radius: f64) -> ([f64; N], End) {
    let (slope, bowl) = (&at.slope, &at.curvature);
    let Some(step) = dogleg(slope, bowl, radius) else {
        return (best_step(slope, bowl, radius).0, End::Pass);
    };
    if length(&step) < (1.0 - 1e-12) * radius {
        return (step, End::Jump);
    }
    let bent = downhill(slope, bowl).is_some_and(|corner| length(&corner) < radius);
    (step, if bent { End::Bend } else { End::Slope })
}

/// A step is taken if it gets more than this part of what the bowl promised.
pub const TAKE: f64 = 0.1;
/// Below this part, the circle shrinks to a quarter of the step.
pub const POOR: f64 = 0.25;
/// Above this part, the circle doubles if the step ended on its edge.
pub const GOOD: f64 = 0.75;

/// Walks to a lowest point with a circle that starts with this `radius` and never gets larger than
/// `largest`.
///
/// It ends where the ground is flat and the bowl opens to the top, or after `most` tries. On a pass
/// the ground is flat too, but the bowl shows a way down, so the walk goes on. Each try costs one
/// height, and a new slope and curvature if the step is taken.
///
/// # Examples
/// ```
/// use algorithms::optimization::landscape::Landscape;
/// use algorithms::optimization::trust_region::trust_region;
///
/// // The ground is flat at this pass between two valleys, and Newton's method would stay there.
/// let visits = trust_region(&|x| Landscape::Pass.at(x), [0.0, 0.0], 0.5, 4.0, 30);
/// let [x, y] = visits.last().unwrap().place;
/// assert!((x.abs() - 1.0).abs() < 1e-9 && y.abs() < 1e-9);
/// ```
#[must_use]
pub fn trust_region<const N: usize>(
    function: &impl Fn([f64; N]) -> Local<N>,
    start: [f64; N],
    radius: f64,
    largest: f64,
    most: usize,
) -> Vec<Visit<N>> {
    let mut visits = Vec::with_capacity(16);
    let (mut place, mut at, mut radius) = (start, function(start), radius.min(largest));
    loop {
        let (step, end) = step_inside(&at, radius);
        let promised = -change(&at.slope, &at.curvature, &step);
        // A step that is too short for the digits of a number does not lead anywhere.
        let useful = promised > 0.0 && length(&step) > 4.0 * f64::EPSILON * (1.0 + length(&place));
        if visits.len() >= most || !useful {
            visits.push(Visit {
                place,
                at,
                radius,
                step: [0.0; N],
                end: End::Arrived,
                promised: 0.0,
                real: 0.0,
                ratio: 1.0,
                taken: false,
            });
            return visits;
        }
        let next = along(&place, &step, 1.0);
        let there = function(next);
        let real = at.value - there.value;
        let ratio = compare(real, promised, at.value);
        let taken = ratio > TAKE;
        visits.push(Visit {
            place,
            at,
            radius,
            step,
            end,
            promised,
            real,
            ratio,
            taken,
        });
        if ratio < POOR {
            radius = 0.25 * length(&step);
        } else if ratio > GOOD && end != End::Jump {
            radius = (2.0 * radius).min(largest);
        }
        if taken {
            (place, at) = (next, there);
        }
    }
}

/// The real gain divided by the promised one.
fn compare(real: f64, promised: f64, height: f64) -> f64 {
    // Close to the lowest point, both gains drown in rounding. This makes their ratio 1 there.
    let rounding = 10.0 * f64::EPSILON * height.abs().max(1.0);
    let ratio = (real + rounding) / (promised + rounding);
    // A height that is no number counts as a bad step.
    if ratio.is_nan() {
        f64::NEG_INFINITY
    } else {
        ratio
    }
}
