//! Capsule: line segment plus radius; ray intersection.

use crate::vec3::{closest_on_segment, dot, len_sq, sub};
use crate::Aabb;

/// Ray–capsule intersection. Returns the smallest non-negative `t` or `None`.
#[must_use]
pub fn ray_capsule(origin: &[f32; 3], dir: &[f32; 3], capsule: &Capsule) -> Option<f32> {
    capsule.ray_intersect(origin, dir)
}

/// Capsule: segment from `a` to `b` with radius.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule {
    /// Segment start (x, y, z).
    pub a: [f32; 3],
    /// Segment end (x, y, z).
    pub b: [f32; 3],
    /// Radius (non-negative).
    pub radius: f32,
}

impl Capsule {
    /// Creates a capsule from segment endpoints and radius.
    #[must_use]
    pub const fn new(a: [f32; 3], b: [f32; 3], radius: f32) -> Self {
        Self { a, b, radius }
    }

    /// Returns an AABB that bounds this capsule.
    #[must_use]
    pub fn aabb(&self) -> Aabb {
        let min = [
            self.a[0].min(self.b[0]) - self.radius,
            self.a[1].min(self.b[1]) - self.radius,
            self.a[2].min(self.b[2]) - self.radius,
        ];
        let max = [
            self.a[0].max(self.b[0]) + self.radius,
            self.a[1].max(self.b[1]) + self.radius,
            self.a[2].max(self.b[2]) + self.radius,
        ];
        Aabb::new(min, max)
    }

    /// Ray–capsule intersection. Returns the smallest non-negative `t` or `None`.
    ///
    /// Returns `Some(0.0)` when the origin is inside. The ray is tested against the infinite
    /// cylinder first; if that hit lies past an end of the segment, the cap sphere decides.
    #[must_use]
    pub fn ray_intersect(&self, origin: &[f32; 3], dir: &[f32; 3]) -> Option<f32> {
        let r_sq = self.radius * self.radius;
        let (closest, _) = closest_on_segment(*origin, self.a, self.b);
        if len_sq(sub(*origin, closest)) <= r_sq {
            return Some(0.0);
        }
        let ba = sub(self.b, self.a);
        let oa = sub(*origin, self.a);
        let baba = len_sq(ba);
        let bard = dot(ba, *dir);
        let baoa = dot(ba, oa);
        let a = baba * len_sq(*dir) - bard * bard;
        // Skip the cylinder when the ray runs along the axis or the segment has no length.
        if a > 1e-12 * baba {
            let b = baba * dot(*dir, oa) - baoa * bard;
            let c = baba * len_sq(oa) - baoa * baoa - r_sq * baba;
            let h = b * b - a * c;
            if h < 0.0 {
                return None;
            }
            let t = (-b - h.sqrt()) / a;
            let y = baoa + t * bard;
            if y > 0.0 && y < baba {
                return (t >= 0.0).then_some(t);
            }
        }
        let cap = |center| crate::Sphere::new(center, self.radius).ray_intersect(origin, dir);
        match (cap(self.a), cap(self.b)) {
            (Some(x), Some(y)) => Some(x.min(y)),
            (x, y) => x.or(y),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Capsule;
    use crate::ray_capsule;

    #[test]
    fn capsule_aabb() {
        let c = Capsule::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.5);
        let a = c.aabb();
        assert_eq!(a.min[0], -0.5);
        assert_eq!(a.max[0], 1.5);
    }

    #[test]
    fn ray_capsule_hit() {
        let cap = Capsule::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.5);
        let origin = [0.5, 0.0, 2.0];
        let dir = [0.0, 0.0, -1.0];
        let t = ray_capsule(&origin, &dir, &cap).unwrap();
        assert!(t > 0.0 && t < 3.0);
    }

    #[test]
    fn ray_capsule_miss() {
        let cap = Capsule::new([0.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.1);
        let origin = [5.0, 5.0, 1.0];
        let dir = [0.0, 0.0, -1.0];
        assert!(ray_capsule(&origin, &dir, &cap).is_none());
    }
}
