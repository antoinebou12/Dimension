//! Vectors and matrices as plain arrays, without a heap. Matrices are lists of columns.

pub(crate) type Vec3 = [f32; 3];
pub(crate) type Mat4 = [[f32; 4]; 4];

pub(crate) const IDENTITY: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

pub(crate) fn add(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

pub(crate) fn sub(a: Vec3, b: Vec3) -> Vec3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn scale(a: Vec3, s: f32) -> Vec3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub(crate) fn dot(a: Vec3, b: Vec3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn cross(a: Vec3, b: Vec3) -> Vec3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

pub(crate) fn length(a: Vec3) -> f32 {
    dot(a, a).sqrt()
}

/// The unit vector, or `fallback` if there is no direction.
pub(crate) fn unit_or(a: Vec3, fallback: Vec3) -> Vec3 {
    let size = length(a);
    if size > 1e-12 && size.is_finite() {
        scale(a, 1.0 / size)
    } else {
        fallback
    }
}

/// Two unit vectors that stand on `forward` and on each other: right and up.
pub(crate) fn frame(forward: Vec3, up: Vec3) -> (Vec3, Vec3) {
    let mut side = cross(forward, up);
    if length(side) < 1e-4 {
        let other = if forward[1].abs() > 0.9 {
            [0.0, 0.0, forward[1].signum()]
        } else {
            [0.0, 1.0, 0.0]
        };
        side = cross(forward, other);
    }
    let right = unit_or(side, [1.0, 0.0, 0.0]);
    (right, cross(right, forward))
}

pub(crate) fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    std::array::from_fn(|column| transform(a, b[column]))
}

pub(crate) fn transform(m: &Mat4, v: [f32; 4]) -> [f32; 4] {
    std::array::from_fn(|row| (0..4).map(|k| m[k][row] * v[k]).sum())
}

pub(crate) fn point(p: Vec3) -> [f32; 4] {
    [p[0], p[1], p[2], 1.0]
}

/// World to eye: x to the right, y up, -z forward.
pub(crate) fn look(eye: Vec3, forward: Vec3, right: Vec3, up: Vec3) -> Mat4 {
    [
        [right[0], up[0], -forward[0], 0.0],
        [right[1], up[1], -forward[1], 0.0],
        [right[2], up[2], -forward[2], 0.0],
        [-dot(right, eye), -dot(up, eye), dot(forward, eye), 1.0],
    ]
}

/// Perspective with depth 1 at `near` and 0 at `far`, which keeps far distances exact.
pub(crate) fn perspective(half: [f32; 2], near: f32, far: f32) -> Mat4 {
    let depth = near / (far - near);
    [
        [1.0 / half[0], 0.0, 0.0, 0.0],
        [0.0, 1.0 / half[1], 0.0, 0.0],
        [0.0, 0.0, depth, -1.0],
        [0.0, 0.0, depth * far, 0.0],
    ]
}

/// Parallel projection with depth 1 at `near` and 0 at `far`.
pub(crate) fn orthographic(half: [f32; 2], near: f32, far: f32) -> Mat4 {
    let depth = 1.0 / (far - near);
    [
        [1.0 / half[0], 0.0, 0.0, 0.0],
        [0.0, 1.0 / half[1], 0.0, 0.0],
        [0.0, 0.0, depth, 0.0],
        [0.0, 0.0, depth * far, 1.0],
    ]
}

/// A box along the axes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Default for Bounds {
    fn default() -> Self {
        Self::EMPTY
    }
}

impl Bounds {
    pub const EMPTY: Self = Self {
        min: [f32::INFINITY; 3],
        max: [f32::NEG_INFINITY; 3],
    };

    pub fn of(points: impl Iterator<Item = Vec3>) -> Self {
        points.fold(Self::EMPTY, |bounds, p| {
            bounds.with(Self { min: p, max: p })
        })
    }

    pub fn with(self, other: Self) -> Self {
        Self {
            min: std::array::from_fn(|i| self.min[i].min(other.min[i])),
            max: std::array::from_fn(|i| self.max[i].max(other.max[i])),
        }
    }

    pub fn is_empty(&self) -> bool {
        !(0..3).all(|i| self.min[i] <= self.max[i])
    }

    pub fn center(&self) -> Vec3 {
        scale(add(self.min, self.max), 0.5)
    }

    /// Radius of the ball around the box.
    pub fn radius(&self) -> f32 {
        0.5 * length(sub(self.max, self.min))
    }

    pub fn transformed(&self, m: &Mat4) -> Self {
        let half = scale(sub(self.max, self.min), 0.5);
        let center = transform(m, point(self.center()));
        let reach: Vec3 =
            std::array::from_fn(|row| (0..3).map(|k| m[k][row].abs() * half[k]).sum());
        let center = [center[0], center[1], center[2]];
        Self {
            min: sub(center, reach),
            max: add(center, reach),
        }
    }
}

/// The six planes around what a camera or a lamp sees.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Frustum([[f32; 4]; 6]);

impl Frustum {
    pub fn new(view_projection: &Mat4) -> Self {
        let row = |i: usize| -> [f32; 4] { std::array::from_fn(|k| view_projection[k][i]) };
        let w = row(3);
        let plane = |sign: f32, i: usize, base: [f32; 4]| -> [f32; 4] {
            let r = row(i);
            let p: [f32; 4] = std::array::from_fn(|k| base[k] + sign * r[k]);
            let size = length([p[0], p[1], p[2]]).max(1e-20);
            p.map(|v| v / size)
        };
        Self([
            plane(1.0, 0, w),
            plane(-1.0, 0, w),
            plane(1.0, 1, w),
            plane(-1.0, 1, w),
            plane(1.0, 2, [0.0; 4]),
            plane(-1.0, 2, w),
        ])
    }

    pub fn sees(&self, center: Vec3, radius: f32) -> bool {
        self.0
            .iter()
            .all(|p| dot([p[0], p[1], p[2]], center) + p[3] >= -radius)
    }
}
