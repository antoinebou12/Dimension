//! Half-space: everything on one side of an infinite plane (the usual ground collider).

use crate::vec3::dot;

/// Solid half-space `{ p : normal · p <= offset }`.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct HalfSpace {
    /// Unit normal pointing out of the solid side.
    pub normal: [f32; 3],
    /// Distance of the surface from the origin along `normal`.
    pub offset: f32,
}

impl HalfSpace {
    /// Creates a half-space from a unit normal and an offset.
    #[must_use]
    pub const fn new(normal: [f32; 3], offset: f32) -> Self {
        Self { normal, offset }
    }

    /// Signed distance from `p` to the surface: negative inside the solid.
    #[must_use]
    pub fn signed_distance(&self, p: [f32; 3]) -> f32 {
        dot(self.normal, p) - self.offset
    }
}
