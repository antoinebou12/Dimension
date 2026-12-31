//! Contact manifold: the small patch of points where two shapes touch.

use crate::vec3::{add, cross, dot, len_sq, mul_add, neg, scale, sub, V3};

/// Most points a [`Manifold`] keeps. Four corners are enough to support any flat face.
pub const MAX_MANIFOLD_POINTS: usize = 4;

/// One contact point, given on the surface of both shapes (world space).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ManifoldPoint {
    /// Point on the surface of shape A.
    pub on_a: [f32; 3],
    /// Point on the surface of shape B.
    pub on_b: [f32; 3],
    /// Signed gap along the normal: negative when the shapes overlap.
    pub separation: f32,
}

/// Up to four contact points that share one normal. Stored inline, so it never allocates.
///
/// For every point, `on_b - on_a == normal * separation`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Manifold {
    /// Unit contact normal (world space), pointing from A toward B.
    pub normal: [f32; 3],
    points: [ManifoldPoint; MAX_MANIFOLD_POINTS],
    len: usize,
}

impl Manifold {
    /// Creates an empty manifold with the given unit normal (A toward B).
    #[must_use]
    pub fn new(normal: [f32; 3]) -> Self {
        Self {
            normal,
            ..Self::default()
        }
    }

    /// Contact points, at most [`MAX_MANIFOLD_POINTS`].
    #[must_use]
    pub fn points(&self) -> &[ManifoldPoint] {
        &self.points[..self.len]
    }

    /// Deepest penetration over all points; negative when the shapes are still apart.
    #[must_use]
    pub fn depth(&self) -> f32 {
        -self
            .points()
            .iter()
            .map(|p| p.separation)
            .fold(f32::INFINITY, f32::min)
    }

    /// The same contact seen from the other shape: A and B swapped, normal reversed.
    #[must_use]
    pub fn flipped(mut self) -> Self {
        self.normal = neg(self.normal);
        for p in &mut self.points[..self.len] {
            std::mem::swap(&mut p.on_a, &mut p.on_b);
        }
        self
    }

    /// The same contact in another space: its normal there, and where each point goes.
    pub(crate) fn mapped(mut self, normal: V3, place: impl Fn(V3) -> V3) -> Self {
        self.normal = normal;
        for p in &mut self.points[..self.len] {
            (p.on_a, p.on_b) = (place(p.on_a), place(p.on_b));
        }
        self
    }

    /// Adds the point whose position on A is `on_a`, `separation` away from B.
    pub(crate) fn push(&mut self, on_a: V3, separation: f32) {
        debug_assert!(self.len < MAX_MANIFOLD_POINTS);
        self.points[self.len] = ManifoldPoint {
            on_a,
            on_b: mul_add(on_a, self.normal, separation),
            separation,
        };
        self.len += 1;
    }

    pub(crate) fn single(normal: V3, on_a: V3, separation: f32) -> Self {
        let mut m = Self::new(normal);
        m.push(on_a, separation);
        m
    }

    /// Keeps the four most useful of `candidates` (`(point on A, separation)`).
    ///
    /// The deepest point comes first, then the points that make the patch as large as possible.
    /// A large patch is what stops a resting box from rocking.
    pub(crate) fn reduce(normal: V3, candidates: &[(V3, f32)]) -> Option<Self> {
        let mut m = Self::new(normal);
        if candidates.len() <= MAX_MANIFOLD_POINTS {
            for &(p, s) in candidates {
                m.push(p, s);
            }
            return (m.len > 0).then_some(m);
        }
        let best = |score: &dyn Fn(V3, f32) -> f32| {
            candidates
                .iter()
                .copied()
                .max_by(|a, b| score(a.0, a.1).total_cmp(&score(b.0, b.1)))
                .expect("candidates is not empty")
        };
        let a = best(&|_, s| -s);
        let b = best(&|p, _| len_sq(sub(p, a.0)));
        let side = cross(normal, sub(b.0, a.0));
        let c = best(&|p, _| dot(sub(p, a.0), side));
        let d = best(&|p, _| -dot(sub(p, a.0), side));
        for (i, q) in [a, b, c, d].into_iter().enumerate() {
            // `c` or `d` can repeat `a` or `b` when all points are on one side of the diagonal.
            let area = dot(sub(q.0, a.0), side).abs();
            if i < 2 || area > 1e-6 * len_sq(side) {
                m.push(q.0, q.1);
            }
        }
        Some(m)
    }

    /// Average of the contact points on A, useful for drawing.
    #[must_use]
    pub fn center(&self) -> [f32; 3] {
        let sum = self.points().iter().fold([0.0; 3], |s, p| add(s, p.on_a));
        scale(sum, 1.0 / self.len.max(1) as f32)
    }
}

#[cfg(test)]
mod tests {
    use super::Manifold;

    #[test]
    fn reduce_keeps_the_corners_of_a_patch() {
        let octagon: Vec<_> = (0..8)
            .map(|i| {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                ([a.cos(), 0.0, a.sin()], if i == 3 { -0.2 } else { -0.1 })
            })
            .collect();
        let m = Manifold::reduce([0.0, 1.0, 0.0], &octagon).unwrap();
        assert_eq!(m.points().len(), 4);
        assert!((m.depth() - 0.2).abs() < 1e-6, "deepest point must survive");
        let c = m.center();
        assert!(
            c[0].abs() < 1e-5 && c[2].abs() < 1e-5,
            "patch must stay centered: {c:?}"
        );
    }

    #[test]
    fn flipping_twice_is_identity() {
        let m = Manifold::single([1.0, 0.0, 0.0], [0.5, 0.0, 0.0], -0.1);
        assert_eq!(m.flipped().normal, [-1.0, 0.0, 0.0]);
        assert_eq!(m.flipped().points()[0].on_b, [0.5, 0.0, 0.0]);
        assert_eq!(m.flipped().flipped(), m);
    }
}
