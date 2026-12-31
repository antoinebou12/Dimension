//! Regularized Kelvinlets for an incompressible elastic solid in three dimensions.
//!
//! The grab is the regularized Green function. Its skew and symmetric traceless
//! force derivatives give the twist and pinch. Each brush uses a unit response
//! at the center (displacement for grab, displacement gradient for the others).
//! De Goes and James, *Regularized Kelvinlets: Sculpting Brushes based on
//! Fundamental Solutions of Elasticity*, 2017.

/// A brush centered at a point in an unbounded solid.
#[derive(Clone, Copy, Debug)]
pub enum Brush {
    /// Move the center by this vector.
    Grab([f32; 3]),
    /// Infinitesimal rotation vector in radians.
    Twist([f32; 3]),
    /// Stretch along x and compress along y by the same fraction.
    Pinch(f32),
}

impl Brush {
    /// Returns the displacement at an offset from the brush center.
    /// A nonpositive radius leaves the point alone.
    #[must_use]
    pub fn displacement(self, offset: [f32; 3], radius: f32) -> [f32; 3] {
        if radius <= 0.0 {
            return [0.0; 3];
        }
        let r = offset.map(|d| d / radius);
        let dot = |a: [f32; 3]| a[0] * r[0] + a[1] * r[1] + a[2] * r[2];
        let s = (1.0 + dot(r)).sqrt().recip();
        let cube = s * s * s;
        let fifth = cube * s * s;
        match self {
            Self::Grab(f) => {
                std::array::from_fn(|i| ((s + cube) * f[i] + cube * r[i] * dot(f)) / 2.0)
            }
            Self::Twist([a, b, c]) => {
                let [x, y, z] = offset;
                [b * z - c * y, c * x - a * z, a * y - b * x]
                    .map(|v| v * (4.0 * cube + 3.0 * fifth) / 7.0)
            }
            Self::Pinch(k) => {
                let f = [r[0], -r[1], 0.0];
                std::array::from_fn(|i| k * radius * fifth * (f[i] + r[i] * dot(f)))
            }
        }
    }
}
