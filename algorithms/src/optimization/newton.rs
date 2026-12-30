//! Newton's method for the lowest point of a function, a safe version of it, and BFGS.
//!
//! The slope only tells the direction. With the curvature too, there is a bowl that touches the
//! function here and bends in the same way, and the lowest place of a bowl has a formula. The
//! method jumps there and starts again. Close to the answer, each jump doubles the number of right
//! digits. Each jump solves a small system of equations, which costs O(n³) for `n` unknowns.
//!
//! Far away, the plain method can jump to a peak or fly off. The safe version adds curvature until
//! the bowl opens to the top, and halves the jump until the height falls. BFGS never asks for the
//! curvature and learns it from how the slope changes, in O(n²) per jump.
//!
//! Sources:
//! - S. Boyd and L. Vandenberghe, "Convex Optimization", 2004, sections 9.2 and 9.5, for the line
//!   search by halving and for the doubling of the digits.
//! - J. Nocedal and S. Wright, "Numerical Optimization", 2006, sections 3.4 and 6.1, for the added
//!   curvature and for BFGS.

use super::landscape::Local;
use crate::linear::solve_in_place;

/// One stop on the way down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Visit<const N: usize> {
    /// Where it is.
    pub place: [f64; N],
    /// The function at this place.
    pub at: Local<N>,
    /// Curvature of the bowl that the method used here.
    pub bowl: [[f64; N]; N],
    /// From here to the lowest place of the bowl. All zeros at the last stop.
    pub jump: [f64; N],
    /// Part of the jump that was taken. The plain method always takes 1.
    pub part: f64,
}

impl<const N: usize> Visit<N> {
    /// Height of the bowl at any place, to draw it next to the function.
    #[must_use]
    pub fn bowl_height(&self, place: &[f64; N]) -> f64 {
        let away: [f64; N] = std::array::from_fn(|i| place[i] - self.place[i]);
        let mut height = self.at.value;
        for i in 0..N {
            height += self.at.slope[i] * away[i];
            for j in 0..N {
                height += 0.5 * self.bowl[i][j] * away[i] * away[j];
            }
        }
        height
    }
}

fn dot<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

fn times<const N: usize>(matrix: &[[f64; N]; N], x: &[f64; N]) -> [f64; N] {
    std::array::from_fn(|row| dot(&matrix[row], x))
}

fn moved<const N: usize>(place: [f64; N], jump: [f64; N], part: f64) -> [f64; N] {
    std::array::from_fn(|i| place[i] + part * jump[i])
}

/// The jump to the place where the bowl is flat. `None` if there is no such place, or it is too
/// far away for a number.
#[must_use]
pub fn flat_place<const N: usize>(slope: [f64; N], bowl: [[f64; N]; N]) -> Option<[f64; N]> {
    let mut matrix = bowl;
    let mut jump = slope.map(|s| -s);
    solve_in_place(matrix.as_flattened_mut(), &mut jump).ok()?;
    jump.iter().all(|x| x.is_finite()).then_some(jump)
}

/// Whether the bowl bends up in every direction.
///
/// It tries to write the matrix as a triangle times its mirror image (Cholesky), which works for
/// exactly these matrices.
#[must_use]
pub fn opens_up<const N: usize>(bowl: &[[f64; N]; N]) -> bool {
    let largest = bowl
        .as_flattened()
        .iter()
        .fold(0.0, |m: f64, v| m.max(v.abs()));
    let mut triangle = [[0.0; N]; N];
    for row in 0..N {
        for column in 0..=row {
            let known: f64 = (0..column)
                .map(|k| triangle[row][k] * triangle[column][k])
                .sum();
            let rest = bowl[row][column] - known;
            if row != column {
                triangle[row][column] = rest / triangle[column][column];
            } else if rest > 1e-9 * largest {
                triangle[row][row] = rest.sqrt();
            } else {
                return false;
            }
        }
    }
    true
}

/// Adds the same curvature in every direction until the bowl opens to the top.
///
/// A bowl that does already comes back unchanged. More curvature also makes the jump shorter and
/// turns it towards the steepest way down.
#[must_use]
pub fn made_to_open<const N: usize>(mut bowl: [[f64; N]; N]) -> [[f64; N]; N] {
    let largest = bowl
        .as_flattened()
        .iter()
        .fold(0.0, |m: f64, v| m.max(v.abs()));
    let unit = 1e-3 * largest.max(1e-3);
    let lowest = (0..N).fold(f64::INFINITY, |m, i| m.min(bowl[i][i]));
    let mut added = 0.0;
    let mut wanted = if lowest > 0.0 { 0.0 } else { unit - lowest };
    loop {
        for (i, row) in bowl.iter_mut().enumerate() {
            row[i] += wanted - added;
        }
        // Numbers that are not finite never open. Then the search ends at the next check.
        if opens_up(&bowl) || !wanted.is_finite() || !largest.is_finite() {
            return bowl;
        }
        added = wanted;
        wanted = (2.0 * wanted).max(unit);
    }
}

/// Halves the jump until the height falls by a part of what the slope promises.
///
/// Returns the part of the jump to take, or `None` if even a tiny jump does not go down.
fn part_of_jump<const N: usize>(
    function: &impl Fn([f64; N]) -> Local<N>,
    place: [f64; N],
    at: &Local<N>,
    jump: [f64; N],
) -> Option<f64> {
    let promised = dot(&at.slope, &jump);
    if promised >= 0.0 || promised.is_nan() {
        return None;
    }
    // Close to the lowest point, the change of the height drowns in rounding.
    let rounding = 4.0 * f64::EPSILON * at.value.abs();
    let mut part = 1.0;
    for _ in 0..80 {
        let height = function(moved(place, jump, part)).value;
        if height <= at.value + 1e-4 * part * promised + rounding {
            return Some(part);
        }
        part *= 0.5;
    }
    None
}

/// The slope counts as zero here.
const FLAT: f64 = 1e-13;

/// What the methods below share: they only differ in the bowl and in how far they jump.
fn descend<const N: usize>(
    function: &impl Fn([f64; N]) -> Local<N>,
    start: [f64; N],
    most: usize,
    mut bowl_at: impl FnMut(&[f64; N], &Local<N>) -> [[f64; N]; N],
    part_at: impl Fn([f64; N], &Local<N>, [f64; N]) -> Option<f64>,
) -> Vec<Visit<N>> {
    let mut visits = Vec::with_capacity(16);
    let mut place = start;
    loop {
        let at = function(place);
        let bowl = bowl_at(&place, &at);
        let mut visit = Visit {
            place,
            at,
            bowl,
            jump: [0.0; N],
            part: 0.0,
        };
        let steep = at.slope.iter().any(|s| s.abs() > FLAT);
        let jump = if steep && visits.len() < most {
            flat_place(at.slope, bowl)
        } else {
            None
        };
        let step = jump.and_then(|jump| Some((jump, part_at(place, &at, jump)?)));
        let Some((jump, part)) = step else {
            visits.push(visit);
            return visits;
        };
        (visit.jump, visit.part) = (jump, part);
        visits.push(visit);
        place = moved(place, jump, part);
    }
}

/// Newton's method as it is in the books: always the whole jump, whatever the bowl looks like.
///
/// It ends where the slope is zero, which can also be a peak or a pass, or after `most` jumps. If
/// the last stop is far away, the method flew off.
///
/// # Examples
/// ```
/// use algorithms::optimization::landscape::Curve;
/// use algorithms::optimization::newton::newton;
///
/// let visits = newton(&|x| Curve::Slide.at(x), [1.0], 20);
/// let errors: Vec<f64> = visits.iter().map(|v| (v.place[0] - 2_f64.ln()).abs()).collect();
/// // 0.3, 0.04, 0.0009, 0.0000004, and after the fifth jump all digits are right.
/// assert!(errors[3] < 1e-6 && errors[5] < 1e-15);
/// ```
#[must_use]
pub fn newton<const N: usize>(
    function: &impl Fn([f64; N]) -> Local<N>,
    start: [f64; N],
    most: usize,
) -> Vec<Visit<N>> {
    descend(
        function,
        start,
        most,
        |_, at| at.curvature,
        |_, _, _| Some(1.0),
    )
}

/// Newton's method that always goes down: with added curvature and a line search.
///
/// Close to the answer it takes the same jumps as [`newton`], so it is just as fast there.
#[must_use]
pub fn safe_newton<const N: usize>(
    function: &impl Fn([f64; N]) -> Local<N>,
    start: [f64; N],
    most: usize,
) -> Vec<Visit<N>> {
    descend(
        function,
        start,
        most,
        |_, at| made_to_open(at.curvature),
        |place, at, jump| part_of_jump(function, place, at, jump),
    )
}

/// The method of Broyden, Fletcher, Goldfarb and Shanno, which only asks for heights and slopes.
///
/// The first bowl is round. After each jump, the bowl changes as little as possible, so that its
/// slope is right at both ends of the jump.
#[must_use]
pub fn bfgs<const N: usize>(
    function: &impl Fn([f64; N]) -> Local<N>,
    start: [f64; N],
    most: usize,
) -> Vec<Visit<N>> {
    let mut bowl = round_bowl();
    let mut last: Option<([f64; N], [f64; N])> = None;
    descend(
        function,
        start,
        most,
        |place, at| {
            if let Some((from, slope)) = last {
                let way = moved(*place, from, -1.0);
                let change = moved(at.slope, slope, -1.0);
                learn(&mut bowl, way, change);
            }
            last = Some((*place, at.slope));
            bowl
        },
        |place, at, jump| part_of_jump(function, place, at, jump),
    )
}

/// The same walk with a round bowl everywhere, which is gradient descent with a line search.
///
/// It is here to compare. It needs no curvature, but many more jumps in a narrow valley.
#[must_use]
pub fn steepest<const N: usize>(
    function: &impl Fn([f64; N]) -> Local<N>,
    start: [f64; N],
    most: usize,
) -> Vec<Visit<N>> {
    descend(
        function,
        start,
        most,
        |_, _| round_bowl(),
        |place, at, jump| part_of_jump(function, place, at, jump),
    )
}

/// Curvature 1 in every direction.
fn round_bowl<const N: usize>() -> [[f64; N]; N] {
    std::array::from_fn(|i| std::array::from_fn(|j| f64::from(u8::from(i == j))))
}

/// Changes the bowl so that its slope changes by `change` along `way`.
///
/// This is the formula of BFGS for the curvature: take out what the bowl believed along the way,
/// and put in what was measured. If the ground bends down along the way, no bowl that opens to the
/// top fits, and the old one stays.
pub fn learn<const N: usize>(bowl: &mut [[f64; N]; N], way: [f64; N], change: [f64; N]) {
    let measured = dot(&way, &change);
    let believed = times(bowl, &way);
    let sum = dot(&way, &believed);
    if measured <= 1e-10 * dot(&change, &change).sqrt() * dot(&way, &way).sqrt() || sum <= 0.0 {
        return;
    }
    for (i, row) in bowl.iter_mut().enumerate() {
        for (j, bend) in row.iter_mut().enumerate() {
            *bend += change[i] * change[j] / measured - believed[i] * believed[j] / sum;
        }
    }
}
