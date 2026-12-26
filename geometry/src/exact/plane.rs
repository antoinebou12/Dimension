//! Planes with whole numbers, points where three planes cross, and the one question that the kernel
//! asks: on which side of a plane is a point?

use super::Int256;
use std::cmp::Ordering;

/// Largest coordinate of the grid that holds the corners of all solids.
pub const LARGEST: i32 = 1 << 26;

/// How many bits the numbers of the kernel need, without their sign, if the coordinates of the grid
/// have `grid` bits. In the order of the table at [`Plane`]: coordinate, normal, offset, two normals
/// multiplied, `w` of a point, its other three numbers, and the sum that tells the side.
///
/// # Examples
///
/// ```
/// use geometry::exact::bits_needed;
/// assert_eq!(bits_needed(26)[6], 251); // fits, with the sign as the 252nd bit
/// assert_eq!(bits_needed(27)[6], 260); // does not
/// ```
#[must_use]
pub const fn bits_needed(grid: u32) -> [u32; 7] {
    [
        grid,
        2 * grid + 2,
        3 * grid + 4,
        4 * grid + 7,
        6 * grid + 11,
        7 * grid + 13,
        9 * grid + 17,
    ]
}

/// The limits that a debug build checks.
const BITS: [u32; 7] = bits_needed(LARGEST.trailing_zeros());

/// A plane with whole numbers: all points `p` with `normal · p + offset = 0`.
///
/// # Why nothing overflows
///
/// Let c = 2²⁶ be the largest coordinate and N the largest number in a normal. The kernel also
/// subtracts planes from each other (for a point inside of a face), so two of the three planes
/// that make a point can have twice the size.
///
/// | number | largest size | at most | type |
/// |---|---|---|---|
/// | coordinate | c | 2²⁶ | `i32` |
/// | normal, N | 4c², twice the area of a triangle seen along an axis | 2⁵⁴ | `i64` |
/// | offset | 3cN | 2⁸² | `i128` |
/// | normals of two planes multiplied | 2 · 2N · 2N | 2¹¹¹ | `i128` |
/// | `w` of a point | 24N³ | 2¹⁶⁷ | [`Int256`] |
/// | `x`, `y`, `z` of a point | 72cN³ | 2¹⁹⁵ | [`Int256`] |
/// | the sum that tells the side | 3N · 72cN³ + 3cN · 24N³ | 2²⁵¹ | [`Int256`] |
///
/// An `Int256` holds everything below 2²⁵⁵. One more bit for the coordinates would make the last
/// line 2⁹ times larger, so 26 bits are the most that fit. With an `i128` for the last line, only
/// 12 bits would be left for the coordinates.
#[derive(Clone, Copy, Debug)]
pub struct Plane {
    normal: [i64; 3],
    offset: i128,
    /// The same four numbers, rounded.
    near: [f64; 4],
}

impl Plane {
    fn new(normal: [i64; 3], offset: i128) -> Self {
        let [a, b, c] = normal.map(|v| v as f64);
        Self {
            normal,
            offset,
            near: [a, b, c, offset as f64],
        }
    }

    /// The plane through three points of the grid. Seen from its front, they run counter-clockwise.
    ///
    /// Returns `None` if they are on one line, or if a coordinate is larger than [`LARGEST`].
    #[must_use]
    pub fn through([a, b, c]: [[i32; 3]; 3]) -> Option<Self> {
        let allowed = -LARGEST..=LARGEST;
        if [a, b, c].iter().flatten().any(|v| !allowed.contains(v)) {
            return None;
        }
        let [a, b, c] = [a, b, c].map(|p| p.map(i64::from));
        let normal = cross(minus(b, a), minus(c, a));
        (normal != [0; 3]).then(|| Self::with_point(normal, a))
    }

    /// The plane through the edge from `a` to `b` of a face that lies in this plane. Its front is
    /// where the face is, if the corners of the face run counter-clockwise.
    ///
    /// It also runs along the axis that is closest to the normal of the face. That keeps its
    /// numbers small.
    pub(crate) fn beside_edge(&self, a: [i32; 3], b: [i32; 3]) -> Self {
        let [a, b] = [a, b].map(|p| p.map(i64::from));
        let size = self.normal.map(i64::abs);
        let axis = (0..3).max_by_key(|&k| size[k]).unwrap_or(0);
        let mut along = [0; 3];
        along[axis] = self.normal[axis].signum();
        Self::with_point(cross(along, minus(b, a)), a)
    }

    fn with_point(normal: [i64; 3], point: [i64; 3]) -> Self {
        let sum: i128 = (0..3)
            .map(|k| i128::from(normal[k]) * i128::from(point[k]))
            .sum();
        Self::new(normal, -sum)
    }

    /// The same plane, seen from its back.
    #[must_use]
    pub fn turned(&self) -> Self {
        Self::new(self.normal.map(|v| -v), -self.offset)
    }

    /// The plane of all points for which both planes give the same number.
    pub(crate) fn between(&self, other: &Self) -> Self {
        Self::new(minus(self.normal, other.normal), self.offset - other.offset)
    }

    /// The direction in which the plane looks. It is not scaled to the length 1.
    #[must_use]
    pub fn normal(&self) -> [i64; 3] {
        self.normal
    }

    /// 1 if the point is in front of the plane, 0 if it is on it, and -1 if it is behind it.
    ///
    /// Most points are far away from most planes. Then numbers of type `f64` are enough to be sure.
    #[must_use]
    pub fn side(&self, point: &Point) -> i32 {
        // The relative error is below 10 times 2⁻⁵³: 5 for a rounded coordinate of a point, 1 for a
        // rounded number of a plane, 1 for the product and 3 for the sums.
        const ERROR: f64 = 16.0 / (1_u64 << 53) as f64;
        let [a, b, c, d] = self.near;
        let [x, y, z] = point.near;
        let (ax, by, cz) = (a * x, b * y, c * z);
        let sum = ax + by + cz + d;
        if sum.abs() > ERROR * (ax.abs() + by.abs() + cz.abs() + d.abs()) {
            return if sum > 0.0 { 1 } else { -1 };
        }
        self.exact_sum(point).sign()
    }

    /// `normal · (x, y, z) + offset · w` without any rounding. Its sign is the side.
    #[must_use]
    pub fn exact_sum(&self, point: &Point) -> Int256 {
        let [x, y, z] = [0, 1, 2].map(|k| point.at[k].times(i128::from(self.normal[k])));
        let sum = x + y + z + point.w.times(self.offset);
        debug_assert!(sum.bits() <= BITS[6]);
        sum
    }
}

/// A point with fractions as coordinates: `(x / w, y / w, z / w)`, where `w` is above zero.
#[derive(Clone, Copy, Debug)]
pub struct Point {
    at: [Int256; 3],
    w: Int256,
    /// The coordinates, rounded.
    near: [f64; 3],
}

impl Point {
    /// A point of the grid.
    #[must_use]
    pub fn on_grid(point: [i32; 3]) -> Self {
        Self {
            at: point.map(|v| Int256::from(i128::from(v))),
            w: Int256::from(1),
            near: point.map(f64::from),
        }
    }

    /// The point where three planes cross (Cramer's rule). `None` if they have no point in common,
    /// or more than one.
    #[must_use]
    pub fn crossing([p, q, r]: [&Plane; 3]) -> Option<Self> {
        let [qr, rp, pq] = [(q, r), (r, p), (p, q)].map(|(a, b)| cross_wide(a.normal, b.normal));
        let mut w = dot_wide(p.normal, qr);
        if w.sign() == 0 {
            return None;
        }
        let mut at = [0, 1, 2].map(|k| {
            -(Int256::product(p.offset, qr[k])
                + Int256::product(q.offset, rp[k])
                + Int256::product(r.offset, pq[k]))
        });
        if w.sign() < 0 {
            w = -w;
            at = at.map(|v| -v);
        }
        debug_assert!(w.bits() <= BITS[4] && at.iter().all(|v| v.bits() <= BITS[5]));
        let size = w.to_f64();
        Some(Self {
            at,
            w,
            near: at.map(|v| v.to_f64() / size),
        })
    }

    /// The exact numbers `[x, y, z, w]`.
    #[must_use]
    pub fn numbers(&self) -> [Int256; 4] {
        [self.at[0], self.at[1], self.at[2], self.w]
    }

    /// The rounded coordinates.
    #[must_use]
    pub fn near(&self) -> [f64; 3] {
        self.near
    }

    /// Compares one coordinate of two points.
    pub(crate) fn compare(&self, other: &Self, axis: usize) -> Ordering {
        Int256::compare_fractions([self.at[axis], self.w], [other.at[axis], other.w])
    }

    /// `true` if both are the same point, also if they come from different planes.
    #[must_use]
    pub fn is_same(&self, other: &Self) -> bool {
        (0..3).all(|axis| self.compare(other, axis).is_eq())
    }

    /// The coordinates rounded down to whole numbers, without an error. So two points that are the
    /// same always get the same numbers here. Only for points inside of the grid.
    pub(crate) fn cell(&self) -> [i64; 3] {
        [0, 1, 2].map(|k| {
            // The rounded coordinate is wrong by one at most.
            let mut down = self.near[k].floor() as i64;
            let mut rest = self.at[k] - self.w.times(i128::from(down));
            while rest.sign() < 0 {
                down -= 1;
                rest = rest + self.w;
            }
            while rest >= self.w {
                down += 1;
                rest = rest - self.w;
            }
            down
        })
    }
}

/// On which side of the line from `a` to `b` is `p`? 1 for left, -1 for right and 0 for on the line.
///
/// The same idea with two dimensions. Here an `i128` holds everything, for all coordinates.
///
/// # Examples
///
/// ```
/// use geometry::exact::side_of_line;
/// let (a, b) = ([0, 0], [2_000_000_000, 1_999_999_999]);
/// assert_eq!(side_of_line(a, b, [1_000_000_000, 1_000_000_000]), 1);
/// assert_eq!(side_of_line(a, b, b), 0);
/// ```
#[must_use]
pub fn side_of_line(a: [i32; 2], b: [i32; 2], p: [i32; 2]) -> i32 {
    let from_a = |q: [i32; 2]| [0, 1].map(|k| i128::from(q[k]) - i128::from(a[k]));
    let ([bx, by], [px, py]) = (from_a(b), from_a(p));
    (bx * py - by * px).signum() as i32
}

/// 1 if the normals of three planes stand like the axes x, y and z, -1 if they stand like their
/// mirror image, and 0 if they lie in one plane.
pub(crate) fn turn([p, q, r]: [&Plane; 3]) -> i32 {
    dot_wide(p.normal, cross_wide(q.normal, r.normal)).sign()
}

pub(crate) fn cross_wide(a: [i64; 3], b: [i64; 3]) -> [i128; 3] {
    let [a, b] = [a, b].map(|v| v.map(i128::from));
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn dot_wide(a: [i64; 3], b: [i128; 3]) -> Int256 {
    let [x, y, z] = [0, 1, 2].map(|k| Int256::product(i128::from(a[k]), b[k]));
    x + y + z
}

fn cross(a: [i64; 3], b: [i64; 3]) -> [i64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn minus(a: [i64; 3], b: [i64; 3]) -> [i64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
