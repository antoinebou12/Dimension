//! Bresenham's line: the pixels between two points, with additions of whole numbers only.
//!
//! The line should pass each column in the middle of a pixel, but it does not. So keep the distance
//! to the true line as a whole number, and go one row further when it gets too large.
//!
//! Bresenham, *Algorithm for Computer Control of a Digital Plotter*, 1965.

/// Calls `visit` for each pixel from one point to the other, with the error before the next step.
///
/// The error says on which side of the true line the diagonal neighbor lies, and how far away. It is
/// its distance along y, times the width of the line, so it is a whole number. Each step goes to one
/// of the eight neighbors, and the number of pixels is the longer side plus one.
///
/// # Examples
///
/// ```
/// use algorithms::rendering::line::draw_line;
///
/// let mut pixels = Vec::new();
/// draw_line([0, 0], [5, 2], |x, y, _| pixels.push((x, y)));
/// assert_eq!(pixels, [(0, 0), (1, 0), (2, 1), (3, 1), (4, 2), (5, 2)]);
/// ```
pub fn draw_line(from: [i32; 2], to: [i32; 2], mut visit: impl FnMut(i32, i32, i64)) {
    let [mut x, mut y] = from;
    let width = i64::from(to[0].abs_diff(x));
    let height = i64::from(to[1].abs_diff(y));
    let right = if to[0] < x { -1 } else { 1 };
    let down = if to[1] < y { -1 } else { 1 };
    let mut error = width - height;
    loop {
        visit(x, y, error);
        if [x, y] == to {
            return;
        }
        // Both tests use the error from before the step. A diagonal step passes both.
        let twice = 2 * error;
        if twice > -height {
            error -= height;
            x += right;
        }
        if twice < width {
            error += width;
            y += down;
        }
    }
}
