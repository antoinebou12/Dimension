//! Two questions about points in the plane, with answers that are always right.
//!
//! On which side of a line is a point? Is it inside of a circle? Both answers are the sign of a
//! sum of products. An `f64` rounds each step, so the sign can be wrong if the sum is almost zero.
//! The functions first compute with rounding and compare the result with an upper limit for its
//! error. Only if it is smaller than the limit, they do it again without any rounding.
//!
//! Source: J. R. Shewchuk, "Adaptive Precision Floating-Point Arithmetic and Fast Robust Geometric
//! Predicates", 1997. The limits are from its tables 1 and 5, the exact sums and products from
//! sections 2.2 to 2.5. This version goes straight from the first step to the exact one and leaves
//! out the two steps between them.
//!
//! The answers are exact as long as each coordinate is zero or between 10⁻⁶⁰ and 10⁶⁰.

/// Half the distance from 1 to the next `f64`.
const ROUNDING: f64 = 0.5 * f64::EPSILON;

/// Positive if the way from `a` over `b` to `c` turns left, negative if it turns right, and zero
/// if the three points are on one line.
///
/// Its size is twice the area of the triangle, up to rounding. Only the sign is exact.
///
/// # Examples
///
/// ```
/// use algorithms::shapes::predicates::turn;
///
/// assert!(turn([0.0, 0.0], [1.0, 0.0], [1.0, 1.0]) > 0.0);
/// // With rounding, these two products are the same, and the point would be on the line.
/// let above = [0.5, 0.5 + f64::EPSILON / 2.0];
/// assert!(turn([12.0, 12.0], [24.0, 24.0], above) > 0.0);
/// ```
#[inline]
#[must_use]
pub fn turn(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    let left = (a[0] - c[0]) * (b[1] - c[1]);
    let right = (a[1] - c[1]) * (b[0] - c[0]);
    let area = left - right;
    let limit = (3.0 + 16.0 * ROUNDING) * ROUNDING * (left.abs() + right.abs());
    if area.abs() >= limit {
        return area;
    }
    exact_turn(a, b, c)
}

/// Positive if `d` is inside of the circle through `a`, `b` and `c`, negative if it is outside,
/// and zero if it is on the circle.
///
/// The way from `a` over `b` to `c` must turn left. If it turns right, the sign is the opposite.
///
/// # Examples
///
/// ```
/// use algorithms::shapes::predicates::in_circle;
///
/// let [a, b, c] = [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]];
/// assert!(in_circle(a, b, c, [0.0, -0.9]) > 0.0);
/// assert!(in_circle(a, b, c, [0.0, -1.0]) == 0.0);
/// ```
#[inline]
#[must_use]
pub fn in_circle(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> f64 {
    // The circle moves so that d is at zero. Then the square of the distance is a third
    // coordinate, and the question is on which side of a plane the zero is.
    let [[ax, ay], [bx, by], [cx, cy]] = [a, b, c].map(|p| [p[0] - d[0], p[1] - d[1]]);
    let [a2, b2, c2] = [ax * ax + ay * ay, bx * bx + by * by, cx * cx + cy * cy];
    let inside = a2 * (bx * cy - by * cx) + b2 * (cx * ay - cy * ax) + c2 * (ax * by - ay * bx);
    let size = a2 * ((bx * cy).abs() + (by * cx).abs())
        + b2 * ((cx * ay).abs() + (cy * ax).abs())
        + c2 * ((ax * by).abs() + (ay * bx).abs());
    if inside.abs() >= (10.0 + 96.0 * ROUNDING) * ROUNDING * size {
        return inside;
    }
    exact_in_circle(a, b, c, d)
}

#[cold]
fn exact_turn(a: [f64; 2], b: [f64; 2], c: [f64; 2]) -> f64 {
    let [ax, ay, bx, by] = [(a[0], c[0]), (a[1], c[1]), (b[0], c[0]), (b[1], c[1])].map(difference);
    let mut area = Exact::default();
    area.add_product(&ax, &by, 1.0);
    area.add_product(&ay, &bx, -1.0);
    area.sign()
}

#[cold]
fn exact_in_circle(a: [f64; 2], b: [f64; 2], c: [f64; 2], d: [f64; 2]) -> f64 {
    let from_d = |p: [f64; 2]| [(p[0], d[0]), (p[1], d[1])].map(difference);
    let points = [a, b, c].map(from_d);
    let mut inside = Exact::default();
    for i in 0..3 {
        let [x, y] = &points[i];
        let [next_x, next_y] = &points[(i + 1) % 3];
        let [last_x, last_y] = &points[(i + 2) % 3];
        let mut square = Exact::default();
        square.add_product(x, x, 1.0);
        square.add_product(y, y, 1.0);
        let mut area = Exact::default();
        area.add_product(next_x, last_y, 1.0);
        area.add_product(next_y, last_x, -1.0);
        inside.add_product(&square, &area, 1.0);
    }
    inside.sign()
}

/// A number that is never rounded, as a sum of `f64` numbers from small to large.
///
/// The digits of two parts never overlap, so the last part has the sign of the whole sum.
#[derive(Default)]
struct Exact(Vec<f64>);

impl Exact {
    fn add(&mut self, mut number: f64) {
        let mut kept = 0;
        for i in 0..self.0.len() {
            let (sum, rest) = sum(number, self.0[i]);
            number = sum;
            if rest != 0.0 {
                self.0[kept] = rest;
                kept += 1;
            }
        }
        self.0.truncate(kept);
        if number != 0.0 {
            self.0.push(number);
        }
    }

    /// Adds a · b · sign. The sign is 1 or −1.
    fn add_product(&mut self, a: &Self, b: &Self, sign: f64) {
        for &x in &a.0 {
            for &y in &b.0 {
                let (product, rest) = product(sign * x, y);
                self.add(rest);
                self.add(product);
            }
        }
    }

    fn sign(&self) -> f64 {
        self.0.last().copied().unwrap_or(0.0)
    }
}

fn difference((a, b): (f64, f64)) -> Exact {
    let mut out = Exact::default();
    out.add(a);
    out.add(-b);
    out
}

/// The rounded sum, and exactly what the rounding took away.
#[inline]
fn sum(a: f64, b: f64) -> (f64, f64) {
    let sum = a + b;
    let from_b = sum - a;
    let from_a = sum - from_b;
    (sum, (a - from_a) + (b - from_b))
}

/// The rounded product, and exactly what the rounding took away.
#[inline]
fn product(a: f64, b: f64) -> (f64, f64) {
    let product = a * b;
    let ([a_high, a_low], [b_high, b_low]) = (halves(a), halves(b));
    let missing = ((product - a_high * b_high) - a_low * b_high) - a_high * b_low;
    (product, a_low * b_low - missing)
}

/// Cuts the 53 digits into two halves, so that products of halves are not rounded.
#[inline]
fn halves(a: f64) -> [f64; 2] {
    let large = 134_217_729.0 * a; // 2²⁷ + 1
    let high = large - (large - a);
    [high, a - high]
}
