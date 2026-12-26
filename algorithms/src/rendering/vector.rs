//! Points, directions and colors as three numbers, for the renderers of this module.

use std::ops::{Add, AddAssign, Mul, MulAssign, Neg, Sub};

/// A point, a direction, or a color as red, green and blue.
///
/// Colors are amounts of light, so twice the number is twice the light, and there is no largest
/// number. `*` multiplies a color with a color channel by channel, as a surface does with light.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Vec3 {
    /// First coordinate, or red.
    pub x: f64,
    /// Second coordinate, or green.
    pub y: f64,
    /// Third coordinate, or blue.
    pub z: f64,
}

/// Short form for `Vec3 { x, y, z }`.
#[inline]
#[must_use]
pub const fn vec3(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

impl Vec3 {
    /// The origin, or black.
    pub const ZERO: Self = vec3(0.0, 0.0, 0.0);
    /// Three ones, or white.
    pub const ONE: Self = vec3(1.0, 1.0, 1.0);

    /// The dot product: the product of the lengths and the cosine between both directions.
    #[inline]
    #[must_use]
    pub fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    /// The cross product: a direction at a right angle to both.
    #[inline]
    #[must_use]
    pub fn cross(self, other: Self) -> Self {
        vec3(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    /// The length.
    #[inline]
    #[must_use]
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }

    /// The same direction with length 1. The length must not be zero.
    #[inline]
    #[must_use]
    pub fn unit(self) -> Self {
        self * (1.0 / self.length())
    }

    /// The direction of a mirror image. `normal` must have length 1.
    #[inline]
    #[must_use]
    pub fn reflect(self, normal: Self) -> Self {
        self - normal * (2.0 * self.dot(normal))
    }

    /// The largest of the three numbers.
    #[inline]
    #[must_use]
    pub fn largest(self) -> f64 {
        self.x.max(self.y).max(self.z)
    }

    /// How bright a color looks. The eye is most sensitive to green (ITU-R BT.709).
    #[inline]
    #[must_use]
    pub fn brightness(self) -> f64 {
        0.2126 * self.x + 0.7152 * self.y + 0.0722 * self.z
    }

    /// Two directions that form a right-handed system together with this one, all with length 1.
    ///
    /// Duff and others, *Building an Orthonormal Basis, Revisited*, 2017.
    #[inline]
    #[must_use]
    pub fn frame(self) -> (Self, Self) {
        let sign = 1.0_f64.copysign(self.z);
        let a = -1.0 / (sign + self.z);
        let b = self.x * self.y * a;
        (
            vec3(1.0 + sign * self.x * self.x * a, sign * b, -sign * self.x),
            vec3(b, sign + self.y * self.y * a, -self.y),
        )
    }

    /// The color for a screen. Screens expect the sRGB curve, which gives dark tones more of the
    /// 256 steps. Everything above 1 becomes the largest value.
    #[must_use]
    pub fn to_srgb(self) -> [u8; 3] {
        [self.x, self.y, self.z].map(|light| {
            let light = light.clamp(0.0, 1.0);
            let shown = if light <= 0.003_130_8 {
                12.92 * light
            } else {
                1.055 * light.powf(1.0 / 2.4) - 0.055
            };
            (255.0 * shown + 0.5) as u8
        })
    }
}

impl Add for Vec3 {
    type Output = Self;
    #[inline]
    fn add(self, o: Self) -> Self {
        vec3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;
    #[inline]
    fn sub(self, o: Self) -> Self {
        vec3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Neg for Vec3 {
    type Output = Self;
    #[inline]
    fn neg(self) -> Self {
        vec3(-self.x, -self.y, -self.z)
    }
}

impl Mul<f64> for Vec3 {
    type Output = Self;
    #[inline]
    fn mul(self, s: f64) -> Self {
        vec3(self.x * s, self.y * s, self.z * s)
    }
}

impl Mul for Vec3 {
    type Output = Self;
    #[inline]
    fn mul(self, o: Self) -> Self {
        vec3(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}

impl AddAssign for Vec3 {
    #[inline]
    fn add_assign(&mut self, o: Self) {
        *self = *self + o;
    }
}

impl MulAssign<f64> for Vec3 {
    #[inline]
    fn mul_assign(&mut self, s: f64) {
        *self = *self * s;
    }
}

impl MulAssign for Vec3 {
    #[inline]
    fn mul_assign(&mut self, o: Self) {
        *self = *self * o;
    }
}

impl From<Vec3> for [f64; 3] {
    fn from(v: Vec3) -> Self {
        [v.x, v.y, v.z]
    }
}
