//! Where something is and how it is turned.
//!
//! A pose is a place and a rotation matrix. The columns of the matrix are the three axes of the
//! thing, seen from outside. Poses can be chained: if the hand is described from the arm, and the
//! arm from the table, then [`Pose::then`] describes the hand from the table. A robot is a tree of
//! such chains. One link in the chain costs 36 multiplications.
//!
//! Source: K. Lynch and F. Park, "Modern Robotics", 2017, chapter 3, and the description of `rpy`
//! in the specification of URDF.

use std::ops::Range;

/// Three rows of three numbers.
pub type Matrix = [[f64; 3]; 3];

const AXES: Range<usize> = 0..3;

/// A place and a rotation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Where the origin is, in meters.
    pub place: [f64; 3],
    /// The rotation. Its columns are the axes x, y and z of the turned thing.
    pub turn: Matrix,
}

impl Pose {
    /// At the origin and not turned.
    pub const IDENTITY: Self = Self {
        place: [0.0; 3],
        turn: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
    };

    /// A place, and the three angles roll, pitch and yaw in radians, as in URDF.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::robots::pose::Pose;
    ///
    /// // One meter up, and a quarter turn to the left around z.
    /// let shelf = Pose::new([0.0, 0.0, 1.0], [0.0, 0.0, std::f64::consts::FRAC_PI_2]);
    /// // Two meters straight ahead of the shelf, which is to the left from outside.
    /// let [x, y, z] = shelf.point([2.0, 0.0, 0.0]);
    /// assert!(x.abs() < 1e-12 && (y - 2.0).abs() < 1e-12 && z == 1.0);
    /// ```
    #[must_use]
    pub fn new(place: [f64; 3], rpy: [f64; 3]) -> Self {
        Self {
            place,
            turn: roll_pitch_yaw(rpy),
        }
    }

    /// First this pose, then `next`, which is described from this one.
    #[must_use]
    pub fn then(&self, next: &Self) -> Self {
        Self {
            place: self.point(next.place),
            turn: product(&self.turn, &next.turn),
        }
    }

    /// Where a point of the thing is, seen from outside.
    #[must_use]
    pub fn point(&self, point: [f64; 3]) -> [f64; 3] {
        add(self.place, self.direction(point))
    }

    /// Where a direction of the thing points, seen from outside. The place does not matter here.
    #[must_use]
    pub fn direction(&self, direction: [f64; 3]) -> [f64; 3] {
        self.turn.map(|row| dot(row, direction))
    }
}

impl Default for Pose {
    fn default() -> Self {
        Self::IDENTITY
    }
}

/// The rotation of `rpy="roll pitch yaw"`: first around x, then around y, then around z.
///
/// All three axes stay where they are, they do not turn with the thing. What happens last stands
/// on the left of a product, so this is the matrix of yaw times that of pitch times that of roll,
/// here already multiplied. The same matrix also comes out if you start with yaw, and turn each
/// time around the axes that have turned already.
#[must_use]
pub fn roll_pitch_yaw([roll, pitch, yaw]: [f64; 3]) -> Matrix {
    let (sr, cr) = roll.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let (sy, cy) = yaw.sin_cos();
    [
        [cy * cp, cy * sp * sr - sy * cr, cy * sp * cr + sy * sr],
        [sy * cp, sy * sp * sr + cy * cr, sy * sp * cr - cy * sr],
        [-sp, cp * sr, cp * cr],
    ]
}

/// The rotation by an angle around an axis of length 1 (formula of Rodrigues).
#[must_use]
pub fn turn_around(axis: [f64; 3], angle: f64) -> Matrix {
    let (sin, cos) = angle.sin_cos();
    let [x, y, z] = axis;
    let rest = 1.0 - cos;
    [
        [
            cos + x * x * rest,
            x * y * rest - z * sin,
            x * z * rest + y * sin,
        ],
        [
            y * x * rest + z * sin,
            cos + y * y * rest,
            y * z * rest - x * sin,
        ],
        [
            z * x * rest - y * sin,
            z * y * rest + x * sin,
            cos + z * z * rest,
        ],
    ]
}

/// The product of two matrices: first the turn `b`, then `a`.
#[must_use]
pub fn product(a: &Matrix, b: &Matrix) -> Matrix {
    a.map(|row| std::array::from_fn(|column| AXES.map(|k| row[k] * b[k][column]).sum()))
}

/// Rows become columns. For a rotation, this is the way back.
#[must_use]
pub fn transposed(a: &Matrix) -> Matrix {
    std::array::from_fn(|row| std::array::from_fn(|column| a[column][row]))
}

/// The sum of two vectors.
#[must_use]
pub fn add(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

/// A vector times a number.
#[must_use]
pub fn scaled(a: [f64; 3], by: f64) -> [f64; 3] {
    a.map(|x| x * by)
}

/// The dot product.
#[must_use]
pub fn dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// The cross product. For a point at `b` that turns around the origin, it is the speed.
#[must_use]
pub fn cross(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// The turn that leads from one rotation to another, as its axis times its angle in radians, seen
/// from outside.
#[must_use]
pub fn turn_from(from: &Matrix, to: &Matrix) -> [f64; 3] {
    let way = product(to, &transposed(from));
    // The part of the matrix that changes its sign on the diagonal is the axis times the sine.
    let axis = [
        0.5 * (way[2][1] - way[1][2]),
        0.5 * (way[0][2] - way[2][0]),
        0.5 * (way[1][0] - way[0][1]),
    ];
    let sin = dot(axis, axis).sqrt();
    let cos = 0.5 * (way[0][0] + way[1][1] + way[2][2] - 1.0);
    if sin > 1e-9 {
        return scaled(axis, sin.atan2(cos) / sin);
    }
    if cos > 0.0 {
        return axis;
    }
    // Half a turn: the matrix is 2 a aᵀ − I.
    let k = AXES
        .max_by(|a, b| way[*a][*a].total_cmp(&way[*b][*b]))
        .unwrap_or(0);
    let length = (0.5 * (way[k][k] + 1.0)).sqrt();
    let half = std::f64::consts::PI * 0.5 / length;
    std::array::from_fn(|i| half * (way[i][k] + if i == k { 1.0 } else { 0.0 }))
}
