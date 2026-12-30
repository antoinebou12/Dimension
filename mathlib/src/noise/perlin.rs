//! 2D Perlin gradient noise (deterministic, fixed permutation table).

/// Permutation table (256 entries, doubled for wrapping). Fixed seed for reproducibility.
const PERM: [u8; 256] = [
    151, 160, 137, 91, 90, 15, 131, 13, 201, 95, 96, 53, 194, 233, 7, 225, 140, 36, 103, 30, 69,
    142, 8, 99, 37, 240, 21, 10, 23, 190, 6, 148, 247, 120, 234, 75, 0, 26, 197, 62, 94, 252, 219,
    203, 117, 35, 11, 32, 57, 177, 33, 88, 237, 149, 56, 87, 174, 20, 125, 136, 171, 168, 68, 175,
    74, 165, 71, 134, 139, 48, 27, 166, 77, 146, 158, 231, 83, 111, 229, 122, 60, 211, 133, 230,
    220, 105, 92, 41, 55, 46, 245, 40, 244, 102, 143, 54, 65, 25, 63, 161, 1, 216, 80, 73, 209, 76,
    132, 187, 208, 89, 18, 169, 200, 196, 135, 130, 116, 188, 159, 86, 164, 100, 109, 198, 173,
    186, 3, 64, 52, 217, 226, 250, 124, 123, 5, 202, 38, 147, 118, 126, 255, 82, 85, 212, 207, 206,
    59, 227, 47, 16, 58, 17, 182, 189, 28, 42, 223, 183, 170, 213, 119, 248, 152, 2, 44, 154, 163,
    70, 221, 153, 101, 155, 167, 43, 172, 9, 129, 22, 39, 253, 19, 98, 108, 110, 79, 113, 224, 232,
    178, 185, 112, 104, 218, 246, 97, 228, 251, 34, 242, 193, 238, 210, 144, 12, 191, 179, 162,
    241, 81, 51, 145, 235, 249, 14, 239, 107, 49, 192, 214, 31, 181, 199, 106, 157, 184, 84, 204,
    176, 115, 121, 50, 45, 127, 4, 150, 254, 138, 236, 205, 93, 222, 114, 67, 29, 24, 72, 243, 141,
    128, 195, 78, 66, 215, 61, 156, 180,
];

#[inline]
fn perm(i: i32) -> u8 {
    #[allow(clippy::cast_sign_loss)]
    PERM[(i & 0xff) as usize]
}

/// The arrow at a corner of the grid. It has the length 1 and points right, left, up or down, as the
/// permutation table says. The same corner always has the same arrow.
#[inline]
#[must_use]
pub fn perlin_arrow(column: i32, row: i32) -> [f64; 2] {
    match perm(i32::from(perm(column)) + row) & 3 {
        0 => [1.0, 0.0],
        1 => [-1.0, 0.0],
        2 => [0.0, 1.0],
        _ => [0.0, -1.0],
    }
}

/// The smooth step 6t⁵ − 15t⁴ + 10t³ from 0 to 1. Its slope and its bend are 0 at both ends.
#[inline]
#[must_use]
pub fn perlin_fade(t: f64) -> f64 {
    t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
}

/// Everything that [`perlin_2d`] works out on the way to one value. The corners of a square come in the
/// order lower left, lower right, upper left, upper right.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PerlinSteps {
    /// Column and row of the lower left corner.
    pub cell: [i32; 2],
    /// The place inside of the square, from 0 to 1 in both directions.
    pub place: [f64; 2],
    /// The arrow at each corner.
    pub arrows: [[f64; 2]; 4],
    /// The dot product of each arrow with the way from its corner to the place.
    pub products: [f64; 4],
    /// How much the right and the upper side count, after [`perlin_fade`].
    pub blend: [f64; 2],
    /// The blend of the two lower corners, and of the two upper ones.
    pub sides: [f64; 2],
    /// The noise.
    pub value: f64,
}

/// Perlin noise with its steps, for any choice of arrows. [`perlin_2d`] runs this with [`perlin_arrow`].
///
/// # Examples
///
/// ```
/// use mathlib::noise::perlin_2d_steps;
///
/// let steps = perlin_2d_steps(2.25, 7.5, |_, _| [1.0, 0.0]);
/// assert_eq!(steps.cell, [2, 7]);
/// assert_eq!(steps.products, [0.25, -0.75, 0.25, -0.75]);
/// ```
#[inline]
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn perlin_2d_steps(x: f64, y: f64, arrow: impl Fn(i32, i32) -> [f64; 2]) -> PerlinSteps {
    let (column, row) = (x.floor() as i32, y.floor() as i32);
    let place = [x - f64::from(column), y - f64::from(row)];
    let corner = |i: i32, j: i32| {
        let [a, b] = arrow(column + i, row + j);
        let product = a * (place[0] - f64::from(i)) + b * (place[1] - f64::from(j));
        ([a, b], product)
    };
    let corners = [corner(0, 0), corner(1, 0), corner(0, 1), corner(1, 1)];
    let products = corners.map(|(_, product)| product);
    let [u, v] = place.map(perlin_fade);
    let sides = [
        (1.0 - u) * products[0] + u * products[1],
        (1.0 - u) * products[2] + u * products[3],
    ];
    PerlinSteps {
        cell: [column, row],
        place,
        arrows: corners.map(|(arrow, _)| arrow),
        products,
        blend: [u, v],
        sides,
        value: (1.0 - v) * sides[0] + v * sides[1],
    }
}

/// 2D Perlin noise at (x, y). It is 0 at every corner of the grid, where x and y are whole numbers.
///
/// With the four directions of [`perlin_arrow`], it stays between about −0.54 and 0.54. Rescale it if you
/// need another range.
#[inline]
#[must_use]
pub fn perlin_2d(x: f64, y: f64) -> f64 {
    perlin_2d_steps(x, y, perlin_arrow).value
}
