//! Lines that make a field visible: along it, and across it.
//!
//! A field line starts somewhere and always goes where the field points, which is a differential
//! equation for a path. A contour connects places with the same value, like the lines of equal
//! height on a map. Both work for any field.

use super::vector::{add, length, scale};

/// Follows a field from `start` and returns the places on the way, the start included.
///
/// Before each step, `step_at(place)` says how long the step should be. `None` ends the line there,
/// and a negative length goes against the field. Short steps where the field bends make the line
/// exact. Each step is one step of the classic Runge-Kutta method along the direction of the field.
/// The line also ends where the field is zero, and after `limit` steps.
///
/// # Examples
///
/// ```
/// use algorithms::fields::lines::trace;
///
/// // A field that goes around the origin gives a circle.
/// let around = |[x, y, _]: [f64; 3]| [-y, x, 0.0];
/// let line = trace(around, [1.0, 0.0, 0.0], |_| Some(0.1), 100);
/// assert!(line.iter().all(|[x, y, _]| (x.hypot(*y) - 1.0).abs() < 1e-5));
/// ```
#[must_use]
pub fn trace(
    field: impl Fn([f64; 3]) -> [f64; 3],
    start: [f64; 3],
    step_at: impl Fn([f64; 3]) -> Option<f64>,
    limit: usize,
) -> Vec<[f64; 3]> {
    let direction = |place| {
        let there = field(place);
        let strength = length(there);
        (strength > 0.0 && strength.is_finite()).then(|| scale(there, 1.0 / strength))
    };
    let next = |place| {
        let step = step_at(place)?;
        let a = direction(place)?;
        let b = direction(add(place, scale(a, 0.5 * step)))?;
        let c = direction(add(place, scale(b, 0.5 * step)))?;
        let d = direction(add(place, scale(c, step)))?;
        let sum = add(add(a, d), scale(add(b, c), 2.0));
        Some(add(place, scale(sum, step / 6.0)))
    };
    std::iter::successors(Some(start), |&place| next(place))
        .take(limit + 1)
        .collect()
}

/// Lines where the values of a grid pass through `level` (marching squares).
///
/// `values` holds the grid row by row. Each piece of line goes from (x0, y0) to (x1, y1), measured
/// in cells, so the first value is at (0, 0). A square between four values has a line where some
/// of its corners are above the level and others below. If two opposite corners are above, the mean
/// of all four decides whether they are connected.
///
/// # Panics
///
/// If `values` does not consist of complete rows.
///
/// # Examples
///
/// ```
/// use algorithms::fields::lines::contour;
///
/// // The line cuts off the high corner in the middle of its two edges.
/// let lines = contour(&[2.0, 0.0, 0.0, 0.0], 2, 1.0);
/// assert_eq!(lines, [[0.0, 0.5, 0.5, 0.0]]);
/// ```
#[must_use]
pub fn contour(values: &[f64], width: usize, level: f64) -> Vec<[f64; 4]> {
    assert!(values.len().is_multiple_of(width), "a row is not complete");
    let mut lines = Vec::new();
    for (y, rows) in values.windows(2 * width).step_by(width).enumerate() {
        let (top, bottom) = rows.split_at(width);
        for x in 0..width - 1 {
            // The four corners in the order of a walk around the square.
            let corners = [top[x], top[x + 1], bottom[x + 1], bottom[x]].map(|v| v - level);
            let high = corners.map(|v| v > 0.0);
            if high == [high[0]; 4] || corners.iter().any(|v| !v.is_finite()) {
                continue;
            }
            // Where the level lies on the edge that follows a corner.
            let place = |edge: usize| {
                let (a, b) = (corners[edge], corners[(edge + 1) % 4]);
                let t = a / (a - b);
                let [dx, dy] = [[t, 0.0], [1.0, t], [1.0 - t, 1.0], [0.0, 1.0 - t]][edge];
                (x as f64 + dx, y as f64 + dy)
            };
            let mut connect = |a: usize, b: usize| {
                let ((x0, y0), (x1, y1)) = (place(a), place(b));
                lines.push([x0, y0, x1, y1]);
            };
            if high[0] == high[2] && high[1] == high[3] {
                // Two opposite corners are cut off, each between the edges before and after it.
                let middle = corners.iter().sum::<f64>() > 0.0;
                let first = usize::from(middle == high[0]);
                connect((first + 3) % 4, first);
                connect(first + 1, first + 2);
                continue;
            }
            let mut crossed = (0..4).filter(|&edge| high[edge] != high[(edge + 1) % 4]);
            if let (Some(a), Some(b)) = (crossed.next(), crossed.next()) {
                connect(b, a);
            }
        }
    }
    lines
}
