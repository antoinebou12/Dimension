//! Vectors of the plane. An angle is one number here, and a cross product too.

use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

/// A point or a direction in the plane.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Vec2 {
    /// To the right.
    pub x: f32,
    /// Up.
    pub y: f32,
}

/// Short for [`Vec2`].
#[inline]
pub const fn vec2(x: f32, y: f32) -> Vec2 {
    Vec2 { x, y }
}

impl Vec2 {
    /// The origin.
    pub const ZERO: Self = vec2(0.0, 0.0);

    /// Dot product.
    #[inline]
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y
    }

    /// Cross product: positive if `o` lies counterclockwise of `self`.
    #[inline]
    pub fn cross(self, o: Self) -> f32 {
        self.x * o.y - self.y * o.x
    }

    /// Turned by 90° counterclockwise.
    #[inline]
    pub fn left(self) -> Self {
        vec2(-self.y, self.x)
    }

    /// Turned by 90° clockwise. For an edge of a counterclockwise polygon this points outside.
    #[inline]
    pub fn right(self) -> Self {
        vec2(self.y, -self.x)
    }

    /// Length.
    #[inline]
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    /// Unit vector, or zero for a vector without a direction.
    #[inline]
    pub fn unit(self) -> Self {
        let length = self.length();
        if length > 1e-12 {
            self * (1.0 / length)
        } else {
            Self::ZERO
        }
    }

    /// Smaller coordinates of both.
    #[inline]
    pub fn min(self, o: Self) -> Self {
        vec2(self.x.min(o.x), self.y.min(o.y))
    }

    /// Larger coordinates of both.
    #[inline]
    pub fn max(self, o: Self) -> Self {
        vec2(self.x.max(o.x), self.y.max(o.y))
    }

    /// Point between both.
    #[inline]
    pub fn lerp(self, o: Self, t: f32) -> Self {
        self + (o - self) * t
    }

    /// Whether both numbers are finite.
    #[inline]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }
}

/// Speed of a point at `r` from the center of something that turns with `spin`.
#[inline]
pub fn turning(spin: f32, r: Vec2) -> Vec2 {
    vec2(-spin * r.y, spin * r.x)
}

impl From<[f32; 2]> for Vec2 {
    fn from([x, y]: [f32; 2]) -> Self {
        vec2(x, y)
    }
}

impl From<Vec2> for [f32; 2] {
    fn from(v: Vec2) -> Self {
        [v.x, v.y]
    }
}

impl Add for Vec2 {
    type Output = Self;
    #[inline]
    fn add(self, o: Self) -> Self {
        vec2(self.x + o.x, self.y + o.y)
    }
}

impl Sub for Vec2 {
    type Output = Self;
    #[inline]
    fn sub(self, o: Self) -> Self {
        vec2(self.x - o.x, self.y - o.y)
    }
}

impl Mul<f32> for Vec2 {
    type Output = Self;
    #[inline]
    fn mul(self, k: f32) -> Self {
        vec2(self.x * k, self.y * k)
    }
}

impl Neg for Vec2 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        vec2(-self.x, -self.y)
    }
}

impl AddAssign for Vec2 {
    #[inline]
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}

impl SubAssign for Vec2 {
    #[inline]
    fn sub_assign(&mut self, o: Self) {
        *self = *self - o;
    }
}

/// Sine and cosine from basic operations only, so that every computer gets the same bits.
pub fn sin_cos(angle: f32) -> (f32, f32) {
    use std::f64::consts::FRAC_PI_2;
    let turns = (f64::from(angle) / FRAC_PI_2).round();
    let r = f64::from(angle) - turns * FRAC_PI_2;
    let q = r * r;
    let sin = r * (1.0 - q / 6.0 * (1.0 - q / 20.0 * (1.0 - q / 42.0 * (1.0 - q / 72.0))));
    let cos = 1.0 - q / 2.0 * (1.0 - q / 12.0 * (1.0 - q / 30.0 * (1.0 - q / 56.0)));
    let (sin, cos) = match turns.rem_euclid(4.0) as u8 {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    };
    (sin as f32, cos as f32)
}

/// A rotation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rot {
    /// Cosine of the angle.
    pub cos: f32,
    /// Sine of the angle.
    pub sin: f32,
}

impl Default for Rot {
    fn default() -> Self {
        Self { cos: 1.0, sin: 0.0 }
    }
}

impl Rot {
    /// Rotation by an angle in radians.
    #[inline]
    pub fn new(angle: f32) -> Self {
        let (sin, cos) = sin_cos(angle);
        Self { cos, sin }
    }

    /// Turns a vector.
    #[inline]
    pub fn apply(self, v: Vec2) -> Vec2 {
        vec2(
            self.cos * v.x - self.sin * v.y,
            self.sin * v.x + self.cos * v.y,
        )
    }

    /// Turns a vector back.
    #[inline]
    pub fn undo(self, v: Vec2) -> Vec2 {
        vec2(
            self.cos * v.x + self.sin * v.y,
            self.cos * v.y - self.sin * v.x,
        )
    }
}

/// Place and rotation.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Place {
    /// Where the origin goes.
    pub position: Vec2,
    /// How far it is turned.
    pub rotation: Rot,
}

impl Place {
    /// From a position and an angle.
    pub fn new(position: Vec2, angle: f32) -> Self {
        Self {
            position,
            rotation: Rot::new(angle),
        }
    }

    /// Local point to world.
    #[inline]
    pub fn apply(self, p: Vec2) -> Vec2 {
        self.position + self.rotation.apply(p)
    }

    /// World point to local.
    #[inline]
    pub fn undo(self, p: Vec2) -> Vec2 {
        self.rotation.undo(p - self.position)
    }

    /// The place `other` as seen from this one.
    #[inline]
    pub fn relative(self, other: Self) -> Self {
        let (a, b) = (self.rotation, other.rotation);
        Self {
            position: self.undo(other.position),
            rotation: Rot {
                cos: a.cos * b.cos + a.sin * b.sin,
                sin: a.cos * b.sin - a.sin * b.cos,
            },
        }
    }
}

/// Box around something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bounds {
    /// Lower left corner.
    pub min: Vec2,
    /// Upper right corner.
    pub max: Vec2,
}

impl Bounds {
    /// Contains nothing.
    pub const EMPTY: Self = Self {
        min: vec2(f32::INFINITY, f32::INFINITY),
        max: vec2(f32::NEG_INFINITY, f32::NEG_INFINITY),
    };

    /// Around some points.
    pub fn of(points: impl IntoIterator<Item = Vec2>) -> Self {
        points
            .into_iter()
            .fold(Self::EMPTY, |b, p| b.union(Self { min: p, max: p }))
    }

    /// Around both.
    #[inline]
    pub fn union(self, o: Self) -> Self {
        Self {
            min: self.min.min(o.min),
            max: self.max.max(o.max),
        }
    }

    /// Larger on all sides.
    #[inline]
    pub fn grow(self, by: f32) -> Self {
        Self {
            min: self.min - vec2(by, by),
            max: self.max + vec2(by, by),
        }
    }

    /// Whether both have a common point.
    #[inline]
    pub fn touches(self, o: Self) -> bool {
        self.min.x <= o.max.x
            && o.min.x <= self.max.x
            && self.min.y <= o.max.y
            && o.min.y <= self.max.y
    }
}
