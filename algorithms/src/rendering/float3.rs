//! Three `f32` numbers for the tracer of large scenes, where speed counts more than digits.

use std::ops::{Add, AddAssign, Mul, Neg, Sub};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct F3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[inline]
pub(crate) const fn f3(x: f32, y: f32, z: f32) -> F3 {
    F3 { x, y, z }
}

/// Sine and cosine of a part of a full turn, from 0 to 1. The error is below 10⁻⁶, and it is much
/// faster than the exact functions.
#[inline]
pub(crate) fn circle(part: f32) -> (f32, f32) {
    let quarters = (4.0 * part + 0.5).floor();
    let x = (part - 0.25 * quarters) * std::f32::consts::TAU;
    let s = x * x;
    let sin = x * (1.0 + s * (-1.0 / 6.0 + s * (1.0 / 120.0 - s * (1.0 / 5040.0))));
    let cos = 1.0 + s * (-0.5 + s * (1.0 / 24.0 + s * (-1.0 / 720.0 + s * (1.0 / 40320.0))));
    match quarters as i32 & 3 {
        0 => (sin, cos),
        1 => (cos, -sin),
        2 => (-sin, -cos),
        _ => (-cos, sin),
    }
}

impl F3 {
    pub const ZERO: Self = f3(0.0, 0.0, 0.0);
    pub const ONE: Self = f3(1.0, 1.0, 1.0);

    #[inline]
    pub fn dot(self, o: Self) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    #[inline]
    pub fn cross(self, o: Self) -> Self {
        f3(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    #[inline]
    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    #[inline]
    pub fn unit(self) -> Self {
        self * (1.0 / self.length())
    }

    /// Length 1, or `other` for a vector that is too short to have a direction.
    #[inline]
    pub fn unit_or(self, other: Self) -> Self {
        let square = self.dot(self);
        if square > 1e-30 && square.is_finite() {
            self * (1.0 / square.sqrt())
        } else {
            other
        }
    }

    #[inline]
    pub fn min(self, o: Self) -> Self {
        f3(self.x.min(o.x), self.y.min(o.y), self.z.min(o.z))
    }

    #[inline]
    pub fn max(self, o: Self) -> Self {
        f3(self.x.max(o.x), self.y.max(o.y), self.z.max(o.z))
    }

    #[inline]
    pub fn largest(self) -> f32 {
        self.x.max(self.y).max(self.z)
    }

    #[inline]
    pub fn brightness(self) -> f32 {
        0.2126 * self.x + 0.7152 * self.y + 0.0722 * self.z
    }

    #[inline]
    pub fn mix(self, o: Self, t: f32) -> Self {
        self * (1.0 - t) + o * t
    }

    #[inline]
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    /// Two directions that form a right-handed system with this one (Duff and others, 2017).
    #[inline]
    pub fn frame(self) -> (Self, Self) {
        let sign = 1.0_f32.copysign(self.z);
        let a = -1.0 / (sign + self.z);
        let b = self.x * self.y * a;
        (
            f3(1.0 + sign * self.x * self.x * a, sign * b, -sign * self.x),
            f3(b, sign + self.y * self.y * a, -self.y),
        )
    }
}

impl Add for F3 {
    type Output = Self;
    #[inline]
    fn add(self, o: Self) -> Self {
        f3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for F3 {
    type Output = Self;
    #[inline]
    fn sub(self, o: Self) -> Self {
        f3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Neg for F3 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        f3(-self.x, -self.y, -self.z)
    }
}

impl Mul<f32> for F3 {
    type Output = Self;
    #[inline]
    fn mul(self, s: f32) -> Self {
        f3(self.x * s, self.y * s, self.z * s)
    }
}

impl Mul for F3 {
    type Output = Self;
    #[inline]
    fn mul(self, o: Self) -> Self {
        f3(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}

impl AddAssign for F3 {
    #[inline]
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}

impl From<[f32; 3]> for F3 {
    #[inline]
    fn from([x, y, z]: [f32; 3]) -> Self {
        f3(x, y, z)
    }
}

impl From<F3> for [f32; 3] {
    #[inline]
    fn from(v: F3) -> Self {
        [v.x, v.y, v.z]
    }
}
