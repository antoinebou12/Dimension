//! Signed distance fields (SDF): shapes defined by "how far is the surface from here?".
//!
//! An SDF returns a positive distance outside, zero on the surface, and a negative value inside.
//! That single number is enough to collide, trace rays, and blend shapes:
//!
//! - the **gradient** is the surface normal, so a contact is `normal = ∇d`, `depth = r − d`;
//! - a ray can safely jump forward by `d`, since nothing is closer (**sphere tracing**);
//! - `min`, `max`, and negation of distances are union, intersection, and complement.
//!
//! Any `Fn([f32; 3]) -> f32` is an [`Sdf`], and so are the shapes of this crate. [`SdfGrid`]
//! samples a slow field once and answers later queries with trilinear interpolation.

use crate::vec3::{closest_on_segment, len, len_sq, mul_add, normalize_or, scale, sub, V3};
use crate::{Aabb, Capsule, HalfSpace, Manifold, Obb, Sphere};

const UP: V3 = [0.0, 1.0, 0.0];

/// A signed distance field.
pub trait Sdf {
    /// Signed distance from `p` to the surface: negative inside.
    fn distance(&self, p: [f32; 3]) -> f32;

    /// Direction in which the distance grows fastest; the outward normal near the surface.
    ///
    /// The default samples the field at four tetrahedron corners, which costs two samples less
    /// than central differences.
    fn gradient(&self, p: [f32; 3]) -> [f32; 3] {
        const K: [V3; 4] = [
            [1.0, -1.0, -1.0],
            [-1.0, -1.0, 1.0],
            [-1.0, 1.0, -1.0],
            [1.0, 1.0, 1.0],
        ];
        const H: f32 = 1e-3;
        K.iter().fold([0.0; 3], |g, &k| {
            mul_add(g, k, self.distance(mul_add(p, k, H)) / (4.0 * H))
        })
    }

    /// Unit outward normal at `p`.
    fn normal(&self, p: [f32; 3]) -> [f32; 3] {
        normalize_or(self.gradient(p), UP)
    }

    /// [`distance`](Self::distance) and [`normal`](Self::normal) at once. Shapes with a formula for
    /// both do not sample the field for it.
    fn closest(&self, p: [f32; 3]) -> (f32, [f32; 3]) {
        (self.distance(p), self.normal(p))
    }

    /// Marches a ray to the surface. `dir` must be a unit vector.
    ///
    /// Each step moves by the distance at the current point, so it can never jump through a
    /// surface as long as the field does not overestimate.
    ///
    /// # Examples
    ///
    /// ```
    /// use collision::{Sdf, Sphere};
    /// let ball = Sphere::new([0.0; 3], 1.0);
    /// let t = ball.sphere_trace([0.0, 0.0, 5.0], [0.0, 0.0, -1.0], 100.0).unwrap();
    /// assert!((t - 4.0).abs() < 1e-3);
    /// ```
    fn sphere_trace(&self, origin: [f32; 3], dir: [f32; 3], t_max: f32) -> Option<f32> {
        let mut t = 0.0;
        for _ in 0..256 {
            let d = self.distance(mul_add(origin, dir, t));
            if d < 1e-4 * (1.0 + t) {
                return Some(t);
            }
            t += d;
            if t > t_max {
                break;
            }
        }
        None
    }
}

/// One step of a ray that marches to a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MarchStep {
    /// Where the ray is.
    pub place: [f32; 3],
    /// Distance from there to the surface, which is also how far the next step goes.
    pub distance: f32,
}

/// Every step of [`Sdf::sphere_trace`], to draw or count them.
///
/// `dir` must be a unit vector. The last step is on the surface, or the first one farther away than
/// `t_max`, or number `limit`.
///
/// # Examples
///
/// ```
/// use collision::{sdf::march, Sphere};
/// let ball = Sphere::new([0.0; 3], 1.0);
/// // The first jump leads right to the ball if the ray points at its center.
/// let steps = march(&ball, [0.0, 0.0, 5.0], [0.0, 0.0, -1.0], 100.0, 64);
/// assert_eq!((steps.len(), steps[0].distance), (2, 4.0));
/// // Next to the edge of the ball, all jumps are small.
/// assert!(march(&ball, [0.0, 0.99, 5.0], [0.0, 0.0, -1.0], 100.0, 64).len() > 8);
/// ```
#[must_use]
pub fn march(
    field: &impl Sdf,
    origin: [f32; 3],
    dir: [f32; 3],
    t_max: f32,
    limit: usize,
) -> Vec<MarchStep> {
    let mut steps = Vec::new();
    let mut t = 0.0;
    for _ in 0..limit {
        let place = mul_add(origin, dir, t);
        let distance = field.distance(place);
        steps.push(MarchStep { place, distance });
        if distance < 1e-3 || t > t_max {
            break;
        }
        t += distance;
    }
    steps
}

impl<F: Fn([f32; 3]) -> f32> Sdf for F {
    fn distance(&self, p: V3) -> f32 {
        self(p)
    }
}

impl Sdf for Sphere {
    fn distance(&self, p: V3) -> f32 {
        len(sub(p, self.center)) - self.radius
    }

    fn gradient(&self, p: V3) -> V3 {
        self.closest(p).1
    }

    fn closest(&self, p: V3) -> (f32, V3) {
        ball_closest(sub(p, self.center), self.radius)
    }
}

impl Sdf for Capsule {
    fn distance(&self, p: V3) -> f32 {
        len(sub(p, closest_on_segment(p, self.a, self.b).0)) - self.radius
    }

    fn gradient(&self, p: V3) -> V3 {
        self.closest(p).1
    }

    fn closest(&self, p: V3) -> (f32, V3) {
        let middle = closest_on_segment(p, self.a, self.b).0;
        ball_closest(sub(p, middle), self.radius)
    }
}

impl Sdf for HalfSpace {
    fn distance(&self, p: V3) -> f32 {
        self.signed_distance(p)
    }

    fn gradient(&self, _: V3) -> V3 {
        self.normal
    }
}

impl Sdf for Obb {
    fn distance(&self, p: V3) -> f32 {
        box_distance(self.to_local(p), self.half_extents)
    }

    fn gradient(&self, p: V3) -> V3 {
        self.closest(p).1
    }

    fn closest(&self, p: V3) -> (f32, V3) {
        let (distance, normal) = box_closest(self.to_local(p), self.half_extents);
        (distance, self.rotate(normal))
    }
}

impl Sdf for Aabb {
    fn distance(&self, p: V3) -> f32 {
        box_distance(sub(p, self.center()), self.half_extents())
    }

    fn gradient(&self, p: V3) -> V3 {
        self.closest(p).1
    }

    fn closest(&self, p: V3) -> (f32, V3) {
        box_closest(sub(p, self.center()), self.half_extents())
    }
}

fn ball_closest(from_center: V3, radius: f32) -> (f32, V3) {
    let far = len(from_center);
    (far - radius, normalize_or(from_center, UP))
}

/// Signed distance from `p` to the box `|x_i| <= h_i`.
fn box_distance(p: V3, h: V3) -> f32 {
    let q: V3 = std::array::from_fn(|i| p[i].abs() - h[i]);
    let outside = len(q.map(|x| x.max(0.0)));
    outside + q[0].max(q[1]).max(q[2]).min(0.0)
}

/// The distance of [`box_distance`] and the direction in which it grows: away from the closest
/// point, or inside of the box to the closest side.
fn box_closest(p: V3, h: V3) -> (f32, V3) {
    let q: V3 = std::array::from_fn(|i| p[i].abs() - h[i]);
    let outside = q.map(|x| x.max(0.0));
    let far = len(outside);
    let (distance, way) = if far > 0.0 {
        (far, scale(outside, 1.0 / far))
    } else {
        let side = (1..3).fold(0, |a, b| if q[b] > q[a] { b } else { a });
        (q[side], std::array::from_fn(|i| f32::from(i == side)))
    };
    (
        distance,
        std::array::from_fn(|i| if p[i] < 0.0 { -way[i] } else { way[i] }),
    )
}

/// Torus around the Y axis through `center`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Torus {
    /// Center (x, y, z).
    pub center: [f32; 3],
    /// Distance from the center to the middle of the tube.
    pub major: f32,
    /// Radius of the tube.
    pub minor: f32,
}

impl Sdf for Torus {
    fn distance(&self, p: V3) -> f32 {
        let q = sub(p, self.center);
        let ring = (q[0] * q[0] + q[2] * q[2]).sqrt() - self.major;
        (ring * ring + q[1] * q[1]).sqrt() - self.minor
    }
}

/// Ellipsoid with its axes along X, Y and Z.
///
/// The distance is exact on the surface and close to it. Farther away, it is only an estimate that
/// has the right sign.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ellipsoid {
    /// Center (x, y, z).
    pub center: [f32; 3],
    /// Radius along each axis.
    pub radii: [f32; 3],
}

impl Sdf for Ellipsoid {
    fn distance(&self, p: V3) -> f32 {
        let q = sub(p, self.center);
        let once: V3 = std::array::from_fn(|k| q[k] / self.radii[k]);
        let twice: V3 = std::array::from_fn(|k| once[k] / self.radii[k]);
        let (once, twice) = (len(once), len(twice));
        if twice > 0.0 {
            once * (once - 1.0) / twice
        } else {
            -self.radii[0].min(self.radii[1]).min(self.radii[2])
        }
    }
}

/// Cylinder along the Y axis with round edges.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundCylinder {
    /// Center (x, y, z).
    pub center: [f32; 3],
    /// Radius of the cylinder.
    pub radius: f32,
    /// Half of its height.
    pub half_height: f32,
    /// Radius of its edges, at most as large as the other two numbers.
    pub round: f32,
}

impl Sdf for RoundCylinder {
    fn distance(&self, p: V3) -> f32 {
        let q = sub(p, self.center);
        let out = q[0].hypot(q[2]) - self.radius + self.round;
        let up = q[1].abs() - self.half_height + self.round;
        out.max(up).min(0.0) + out.max(0.0).hypot(up.max(0.0)) - self.round
    }
}

/// Union of two fields.
#[must_use]
pub fn union(a: impl Sdf, b: impl Sdf) -> impl Sdf {
    move |p| a.distance(p).min(b.distance(p))
}

/// Intersection of two fields.
#[must_use]
pub fn intersection(a: impl Sdf, b: impl Sdf) -> impl Sdf {
    move |p| a.distance(p).max(b.distance(p))
}

/// `a` with `b` carved out of it.
#[must_use]
pub fn difference(a: impl Sdf, b: impl Sdf) -> impl Sdf {
    move |p| a.distance(p).max(-b.distance(p))
}

/// Union with a fillet of size `k` where the shapes meet.
///
/// # Examples
///
/// ```
/// use collision::{sdf::{smooth_union, union}, Sdf, Sphere};
/// let (a, b) = (Sphere::new([-0.9, 0.0, 0.0], 1.0), Sphere::new([0.9, 0.0, 0.0], 1.0));
/// let crease = [0.0, 0.5, 0.0];
/// assert!(smooth_union(a, b, 0.5).distance(crease) < union(a, b).distance(crease));
/// ```
#[must_use]
pub fn smooth_union(a: impl Sdf, b: impl Sdf, k: f32) -> impl Sdf {
    move |p| {
        let (da, db) = (a.distance(p), b.distance(p));
        if k <= 0.0 {
            return da.min(db);
        }
        let h = (k - (da - db).abs()).max(0.0) / k;
        da.min(db) - 0.25 * h * h * k
    }
}

/// `a` grown by `r`, which also rounds its corners.
#[must_use]
pub fn rounded(a: impl Sdf, r: f32) -> impl Sdf {
    move |p| a.distance(p) - r
}

/// Contact of a ball (or a particle, with a small radius) against any field.
///
/// Returns `None` when the ball is more than `margin` away. The normal points from the ball into
/// the field, following the crate's A-toward-B convention.
///
/// # Examples
///
/// ```
/// use collision::{sdf::Torus, sdf_sphere_contact, Sphere};
/// let ring = Torus { center: [0.0; 3], major: 2.0, minor: 0.5 };
/// // A ball in the hole touches nothing; one on the tube does.
/// assert!(sdf_sphere_contact(&Sphere::new([0.0; 3], 0.5), &ring, 0.0).is_none());
/// let m = sdf_sphere_contact(&Sphere::new([2.0, 0.9, 0.0], 0.5), &ring, 0.0).unwrap();
/// assert!((m.depth() - 0.1).abs() < 1e-3);
/// assert!(m.normal[1] < -0.99);
/// ```
#[must_use]
pub fn sdf_sphere_contact(ball: &Sphere, field: &impl Sdf, margin: f32) -> Option<Manifold> {
    let separation = field.distance(ball.center) - ball.radius;
    if separation > margin {
        return None;
    }
    let n = scale(field.normal(ball.center), -1.0);
    let on_ball = mul_add(ball.center, n, ball.radius);
    Some(Manifold::single(n, on_ball, separation))
}

/// A signed distance field sampled on a regular grid.
///
/// Memory grows with the cube of the resolution, but a lookup is eight reads no matter how
/// complicated the original field was.
///
/// # Examples
///
/// ```
/// use collision::{Aabb, Sdf, SdfGrid, Sphere};
/// let ball = Sphere::new([0.0; 3], 1.0);
/// let grid = SdfGrid::sample(&ball, Aabb::new([-2.0; 3], [2.0; 3]), [33; 3]);
/// assert!((grid.distance([1.5, 0.0, 0.0]) - 0.5).abs() < 0.02);
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct SdfGrid {
    bounds: Aabb,
    dims: [usize; 3],
    values: Vec<f32>,
}

impl SdfGrid {
    /// Samples `field` at `dims` points per axis spread over `bounds`.
    ///
    /// # Panics
    ///
    /// Panics if any dimension is smaller than 2.
    #[must_use]
    pub fn sample(field: &impl Sdf, bounds: Aabb, dims: [usize; 3]) -> Self {
        assert!(
            dims.iter().all(|&d| d >= 2),
            "a grid needs 2 samples per axis"
        );
        let mut values = Vec::with_capacity(dims[0] * dims[1] * dims[2]);
        for z in 0..dims[2] {
            for y in 0..dims[1] {
                for x in 0..dims[0] {
                    let idx = [x, y, z];
                    values.push(field.distance(std::array::from_fn(|i| {
                        let t = idx[i] as f32 / (dims[i] - 1) as f32;
                        bounds.min[i] + t * (bounds.max[i] - bounds.min[i])
                    })));
                }
            }
        }
        Self {
            bounds,
            dims,
            values,
        }
    }

    /// Samples per axis.
    #[must_use]
    pub const fn dims(&self) -> [usize; 3] {
        self.dims
    }

    /// Sampled distances; X varies fastest, then Y, then Z.
    #[must_use]
    pub fn values(&self) -> &[f32] {
        &self.values
    }
}

impl Sdf for SdfGrid {
    /// Trilinear interpolation. Outside the grid, adds the distance back to its border.
    fn distance(&self, p: V3) -> f32 {
        let inside: V3 =
            std::array::from_fn(|i| p[i].clamp(self.bounds.min[i], self.bounds.max[i]));
        let outside_sq = len_sq(sub(p, inside));
        let mut cell = [0usize; 3];
        let mut frac = [0.0f32; 3];
        for i in 0..3 {
            let n = self.dims[i] - 1;
            let extent = self.bounds.max[i] - self.bounds.min[i];
            let g = (inside[i] - self.bounds.min[i]) / extent * n as f32;
            cell[i] = (g as usize).min(n - 1);
            frac[i] = g - cell[i] as f32;
        }
        let at = |dx: usize, dy: usize, dz: usize| {
            let [nx, ny, _] = self.dims;
            self.values[(cell[0] + dx) + nx * ((cell[1] + dy) + ny * (cell[2] + dz))]
        };
        let lerp = |a: f32, b: f32, t: f32| a + (b - a) * t;
        let row = |dy, dz| lerp(at(0, dy, dz), at(1, dy, dz), frac[0]);
        let slab = |dz| lerp(row(0, dz), row(1, dz), frac[1]);
        lerp(slab(0), slab(1), frac[2]) + outside_sq.sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn box_distance_outside_edge_and_inside() {
        let b = Aabb::new([-1.0; 3], [1.0; 3]);
        assert!((b.distance([3.0, 0.0, 0.0]) - 2.0).abs() < 1e-6);
        assert!((b.distance([2.0, 2.0, 0.0]) - 2.0_f32.sqrt()).abs() < 1e-6);
        assert!((b.distance([0.5, 0.0, 0.0]) + 0.5).abs() < 1e-6);
    }

    #[test]
    fn gradient_has_unit_length_and_points_out() {
        let t = Torus {
            center: [0.0; 3],
            major: 1.0,
            minor: 0.25,
        };
        let g = t.gradient([1.6, 0.2, 0.1]);
        assert!((len(g) - 1.0).abs() < 1e-2, "{g:?}");
        assert!(g[0] > 0.0 && g[1] > 0.0);
    }

    #[test]
    fn an_ellipsoid_is_exact_at_its_surface() {
        let egg = Ellipsoid {
            center: [1.0, 0.0, 0.0],
            radii: [2.0, 1.0, 0.5],
        };
        for i in 0..100 {
            let (a, b) = (0.1 * i as f32, 0.7 * i as f32);
            let unit = [a.cos() * b.cos(), a.sin(), a.cos() * b.sin()];
            let on: V3 = std::array::from_fn(|k| egg.center[k] + egg.radii[k] * unit[k]);
            assert!(egg.distance(on).abs() < 1e-5, "{on:?}");
            // A little step along the normal changes the distance by its length.
            let out = mul_add(on, egg.normal(on), 0.01);
            assert!((egg.distance(out) - 0.01).abs() < 1e-3, "{on:?}");
        }
        let ball = Ellipsoid {
            center: [0.0; 3],
            radii: [2.0; 3],
        };
        assert!((ball.distance([3.0, 4.0, 0.0]) - 3.0).abs() < 1e-5);
        assert_eq!(ball.distance([0.0; 3]), -2.0);
    }

    #[test]
    fn a_round_cylinder_has_the_right_size() {
        let can = RoundCylinder {
            center: [0.0, 1.0, 0.0],
            radius: 1.0,
            half_height: 0.5,
            round: 0.2,
        };
        for (p, want) in [
            ([3.0, 1.0, 0.0], 2.0),
            ([0.0, 3.0, 0.0], 1.5),
            ([0.0, 1.2, 0.0], -0.3),
            // Along the diagonal of an edge, from the middle of its round part.
            ([0.8 + 3.0, 1.3 + 4.0, 0.0], 4.8),
        ] {
            assert!((can.distance(p) - want).abs() < 1e-5, "{p:?}");
        }
    }

    #[test]
    fn every_step_of_a_march_is_known() {
        let ring = Torus {
            center: [0.0; 3],
            major: 1.0,
            minor: 0.25,
        };
        let dir = normalize_or([1.0, 0.1, 0.0], [0.0; 3]);
        let steps = march(&ring, [-3.0, 0.0, 0.0], dir, 10.0, 100);
        let t = ring.sphere_trace([-3.0, 0.0, 0.0], dir, 10.0).unwrap();
        let last = steps.last().unwrap();
        assert!(last.distance < 1e-3 && len(sub(last.place, [-3.0, 0.0, 0.0])) - t < 1e-2);
        for pair in steps.windows(2) {
            let moved = len(sub(pair[1].place, pair[0].place));
            assert!((moved - pair[0].distance).abs() < 1e-5);
        }
        assert_eq!(march(&ring, [-3.0, 0.0, 0.0], dir, 10.0, 2).len(), 2);
        let away = march(&ring, [-3.0, 0.0, 0.0], scale(dir, -1.0), 10.0, 100);
        assert!(away.len() < 10 && away.last().unwrap().distance > 10.0);
    }

    #[test]
    fn boolean_operations() {
        let a = Sphere::new([0.0; 3], 1.0);
        let b = Sphere::new([1.0, 0.0, 0.0], 1.0);
        assert!(union(a, b).distance([1.8, 0.0, 0.0]) < 0.0);
        assert!(intersection(a, b).distance([0.5, 0.0, 0.0]) < 0.0);
        assert!(intersection(a, b).distance([-0.5, 0.0, 0.0]) > 0.0);
        assert!(difference(a, b).distance([-0.5, 0.0, 0.0]) < 0.0);
        assert!(difference(a, b).distance([0.5, 0.0, 0.0]) > 0.0);
        assert!((rounded(a, 0.5).distance([2.0, 0.0, 0.0]) - 0.5).abs() < 1e-6);
    }

    #[test]
    fn sphere_trace_agrees_with_the_exact_ray_test() {
        let c = Capsule::new([-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.5);
        for k in 0..20 {
            let x = -2.0 + 0.2 * k as f32;
            let exact = c.ray_intersect(&[x, 0.1, 4.0], &[0.0, 0.0, -1.0]);
            let traced = c.sphere_trace([x, 0.1, 4.0], [0.0, 0.0, -1.0], 20.0);
            match (exact, traced) {
                (Some(e), Some(t)) => assert!((e - t).abs() < 0.02, "x={x}: {e} vs {t}"),
                (None, None) => {}
                // Sphere tracing accepts grazing rays within its tolerance.
                (None, Some(t)) => assert!(c.distance([x, 0.1, 4.0 - t]) < 1e-3),
                (Some(e), None) => panic!("x={x}: missed a hit at {e}"),
            }
        }
    }

    #[test]
    fn grid_reproduces_its_samples_and_extends_outside() {
        let ball = Sphere::new([0.1, 0.0, 0.0], 0.8);
        let grid = SdfGrid::sample(&ball, Aabb::new([-1.0; 3], [1.0; 3]), [9, 9, 9]);
        for p in [[-1.0, -0.5, 0.25], [0.0, 0.0, 0.0], [1.0, 1.0, 1.0]] {
            assert!((grid.distance(p) - ball.distance(p)).abs() < 1e-5);
        }
        assert!(grid.distance([3.0, 0.0, 0.0]) > 1.9);
        assert_eq!(grid.values().len(), 9 * 9 * 9);
    }
}
