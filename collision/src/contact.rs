//! Narrow phase for the primitive shapes: sphere, capsule, OBB, and half-space.
//!
//! Every function returns a [`Manifold`] whose normal points from the first argument toward the
//! second, or `None` when the shapes are more than `margin` apart. A positive `margin` gives
//! *speculative* contacts: a solver sees the surface coming before the shapes overlap.

use crate::vec3::{
    add, any_perpendicular, closest_on_segment, closest_segment_segment, col, cross, dot, len,
    len_sq, mul_add, neg, normalize_or, scale, sub, V3,
};
use crate::{Capsule, HalfSpace, Manifold, Obb, Sphere};

const UP: V3 = [0.0, 1.0, 0.0];

/// Contact between two balls given by center and radius.
fn ball_ball(ca: V3, ra: f32, cb: V3, rb: f32, margin: f32) -> Option<Manifold> {
    let d = sub(cb, ca);
    let reach = ra + rb + margin;
    if len_sq(d) > reach * reach {
        return None;
    }
    let normal = normalize_or(d, UP);
    Some(Manifold::single(
        normal,
        mul_add(ca, normal, ra),
        len(d) - ra - rb,
    ))
}

/// Sphere–sphere contact.
///
/// # Examples
///
/// ```
/// use collision::{sphere_sphere, Sphere};
/// let a = Sphere::new([0.0, 0.0, 0.0], 1.0);
/// let b = Sphere::new([1.5, 0.0, 0.0], 1.0);
/// let m = sphere_sphere(&a, &b, 0.0).unwrap();
/// assert_eq!(m.normal, [1.0, 0.0, 0.0]);
/// assert!((m.depth() - 0.5).abs() < 1e-6);
/// ```
#[must_use]
pub fn sphere_sphere(a: &Sphere, b: &Sphere, margin: f32) -> Option<Manifold> {
    ball_ball(a.center, a.radius, b.center, b.radius, margin)
}

/// Sphere–capsule contact.
#[must_use]
pub fn sphere_capsule(a: &Sphere, b: &Capsule, margin: f32) -> Option<Manifold> {
    let (p, _) = closest_on_segment(a.center, b.a, b.b);
    ball_ball(a.center, a.radius, p, b.radius, margin)
}

/// Capsule–capsule contact. Parallel capsules get two points, so they can rest side by side.
#[must_use]
pub fn capsule_capsule(a: &Capsule, b: &Capsule, margin: f32) -> Option<Manifold> {
    let da = sub(a.b, a.a);
    let db = sub(b.b, b.a);
    let cross_sq = len_sq(cross(da, db));
    if cross_sq <= 1e-4 * len_sq(da) * len_sq(db) && len_sq(da) > 1e-12 && len_sq(db) > 1e-12 {
        // Overlap of B's segment with A's, as parameters on A.
        let inv = 1.0 / len_sq(da);
        let t0 = dot(sub(b.a, a.a), da) * inv;
        let t1 = dot(sub(b.b, a.a), da) * inv;
        let lo = t0.min(t1).max(0.0);
        let hi = t0.max(t1).min(1.0);
        if hi - lo > 1e-3 {
            let pa = mul_add(a.a, da, lo);
            let (pb, _) = closest_on_segment(pa, b.a, b.b);
            let first = ball_ball(pa, a.radius, pb, b.radius, margin)?;
            let mut m = Manifold::new(first.normal);
            for t in [lo, hi] {
                let pa = mul_add(a.a, da, t);
                let (pb, _) = closest_on_segment(pa, b.a, b.b);
                let gap = dot(sub(pb, pa), m.normal) - a.radius - b.radius;
                m.push(mul_add(pa, m.normal, a.radius), gap);
            }
            return Some(m);
        }
    }
    let (s, t) = closest_segment_segment(a.a, a.b, b.a, b.b);
    let (pa, pb) = (mul_add(a.a, da, s), mul_add(b.a, db, t));
    if len_sq(sub(pb, pa)) < 1e-12 {
        // The axes cross: push apart along the direction perpendicular to both.
        let n = normalize_or(cross(da, db), any_perpendicular(normalize_or(da, UP)));
        return Some(Manifold::single(
            n,
            mul_add(pa, n, a.radius),
            -a.radius - b.radius,
        ));
    }
    ball_ball(pa, a.radius, pb, b.radius, margin)
}

/// Sphere–OBB contact.
#[must_use]
pub fn sphere_obb(a: &Sphere, b: &Obb, margin: f32) -> Option<Manifold> {
    let local = b.to_local(a.center);
    let clamped: V3 =
        std::array::from_fn(|i| local[i].clamp(-b.half_extents[i], b.half_extents[i]));
    let d = sub(clamped, local);
    let dist_sq = len_sq(d);
    let reach = a.radius + margin;
    if dist_sq > reach * reach {
        return None;
    }
    if dist_sq > 1e-12 {
        let dist = dist_sq.sqrt();
        let n = b.rotate(scale(d, 1.0 / dist));
        return Some(Manifold::single(
            n,
            mul_add(a.center, n, a.radius),
            dist - a.radius,
        ));
    }
    // Center inside the box: leave through the nearest face.
    let (axis, gap) = (0..3)
        .map(|i| (i, b.half_extents[i] - local[i].abs()))
        .min_by(|x, y| x.1.total_cmp(&y.1))
        .expect("three axes");
    let n = scale(col(&b.rotation, axis), -local[axis].signum());
    Some(Manifold::single(
        n,
        mul_add(a.center, n, a.radius),
        -gap - a.radius,
    ))
}

/// Parameter in `[0, 1]` of the point of segment `p`–`q` closest to the box `|x_i| <= h_i`.
///
/// The squared distance is convex and piecewise quadratic, so its slope is increasing and
/// piecewise linear. Walking the breakpoints brackets the zero, and one interpolation is exact.
fn segment_param_closest_to_box(p: V3, q: V3, h: V3) -> f32 {
    let d = sub(q, p);
    let slope = |t: f32| -> f32 {
        (0..3)
            .map(|i| {
                let x = p[i] + t * d[i];
                (x - x.clamp(-h[i], h[i])) * d[i]
            })
            .sum()
    };
    let mut ts = [0.0_f32; 8];
    ts[7] = 1.0;
    let mut n = 1;
    for i in 0..3 {
        if d[i].abs() > 1e-9 {
            for side in [-h[i], h[i]] {
                ts[n] = ((side - p[i]) / d[i]).clamp(0.0, 1.0);
                n += 1;
            }
        }
    }
    for t in &mut ts[n..7] {
        *t = 1.0;
    }
    ts.sort_unstable_by(f32::total_cmp);
    if slope(0.0) > 0.0 {
        return 0.0;
    }
    if slope(1.0) < 0.0 {
        return 1.0;
    }
    // The minimum can be a whole interval (parallel to a face); return its middle.
    let mut lo = 0.0;
    let mut hi = 1.0;
    for w in ts.windows(2) {
        let (s0, s1) = (slope(w[0]), slope(w[1]));
        if s0 < 0.0 && s1 >= 0.0 {
            lo = w[0] + (w[1] - w[0]) * (-s0 / (s1 - s0));
        }
        if s0 <= 0.0 && s1 > 0.0 {
            hi = w[0] + (w[1] - w[0]) * (-s0 / (s1 - s0));
        }
    }
    0.5 * (lo + hi)
}

/// Capsule–OBB contact. A capsule lying on a face gets two points.
#[must_use]
pub fn capsule_obb(a: &Capsule, b: &Obb, margin: f32) -> Option<Manifold> {
    let h = b.half_extents;
    let (p, q) = (b.to_local(a.a), b.to_local(a.b));
    let t = segment_param_closest_to_box(p, q, h);
    let on_seg = mul_add(p, sub(q, p), t);
    let on_box: V3 = std::array::from_fn(|i| on_seg[i].clamp(-h[i], h[i]));
    let to_box = sub(on_box, on_seg);
    let dist = len(to_box);
    if dist > a.radius + margin {
        return None;
    }

    // Local normal from the capsule toward the box, and the gap from the axis to the box.
    let (n, gap) = if dist > 1e-6 {
        (scale(to_box, 1.0 / dist), dist)
    } else {
        segment_box_penetration(p, q, h)
    };

    // Lying on a face: clip the axis to the face and use both ends.
    let axis = (0..3)
        .max_by(|&i, &j| n[i].abs().total_cmp(&n[j].abs()))
        .expect("three axes");
    let d = sub(q, p);
    if n[axis].abs() > 0.999 && d[axis].abs() < 0.2 * len(d) {
        let (mut lo, mut hi) = (0.0_f32, 1.0_f32);
        for i in (0..3).filter(|&i| i != axis) {
            if d[i].abs() > 1e-9 {
                let (t0, t1) = ((-h[i] - p[i]) / d[i], (h[i] - p[i]) / d[i]);
                lo = lo.max(t0.min(t1));
                hi = hi.min(t0.max(t1));
            }
        }
        if hi - lo > 1e-3 {
            let mut face = [0.0; 3];
            face[axis] = n[axis].signum();
            let mut m = Manifold::new(b.rotate(face));
            for t in [lo, hi] {
                let x = mul_add(p, d, t);
                // `face` points into the box, so the surface is at -h along it.
                let gap = -h[axis] - x[axis] * face[axis] - a.radius;
                if gap <= margin {
                    m.push(b.to_world(mul_add(x, face, a.radius)), gap);
                }
            }
            // Hanging over an edge, the closest point can lie outside the clipped part.
            if m.depth() >= a.radius - gap - 1e-3 {
                return Some(m);
            }
        }
    }
    Some(Manifold::single(
        b.rotate(n),
        b.to_world(mul_add(on_seg, n, a.radius)),
        gap - a.radius,
    ))
}

/// Shortest way out for a segment that cuts through a box: direction into the box, and depth < 0.
fn segment_box_penetration(p: V3, q: V3, h: V3) -> (V3, f32) {
    let mut best = ([0.0, -1.0, 0.0], f32::NEG_INFINITY);
    let mut test = |axis: V3| {
        let radius: f32 = (0..3).map(|i| h[i] * axis[i].abs()).sum();
        let (sp, sq) = (dot(p, axis), dot(q, axis));
        for (dir, lowest) in [(axis, sp.min(sq)), (neg(axis), -sp.max(sq))] {
            let sep = lowest - radius;
            if sep > best.1 {
                best = (neg(dir), sep);
            }
        }
    };
    let d = sub(q, p);
    for i in 0..3 {
        let mut e = [0.0; 3];
        e[i] = 1.0;
        test(e);
        let c = cross(d, e);
        if len_sq(c) > 1e-8 * len_sq(d) {
            test(normalize_or(c, e));
        }
    }
    best
}

/// Sphere–half-space contact.
#[must_use]
pub fn sphere_half_space(a: &Sphere, b: &HalfSpace, margin: f32) -> Option<Manifold> {
    support_points_half_space(&[a.center], a.radius, b, margin)
}

/// Capsule–half-space contact.
#[must_use]
pub fn capsule_half_space(a: &Capsule, b: &HalfSpace, margin: f32) -> Option<Manifold> {
    support_points_half_space(&[a.a, a.b], a.radius, b, margin)
}

/// OBB–half-space contact: every corner within `margin` of the surface, reduced to four.
#[must_use]
pub fn obb_half_space(a: &Obb, b: &HalfSpace, margin: f32) -> Option<Manifold> {
    support_points_half_space(&a.corners(), 0.0, b, margin)
}

fn support_points_half_space(
    points: &[V3],
    radius: f32,
    b: &HalfSpace,
    margin: f32,
) -> Option<Manifold> {
    let n = neg(b.normal);
    let mut hits = [([0.0; 3], 0.0); 8];
    let mut count = 0;
    for &p in points {
        let sep = b.signed_distance(p) - radius;
        if sep <= margin {
            hits[count] = (add(p, scale(n, radius)), sep);
            count += 1;
        }
    }
    Manifold::reduce(n, &hits[..count])
}

#[cfg(test)]
mod tests {
    use super::*;

    const ID: [f32; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

    fn close(a: V3, b: V3) -> bool {
        len(sub(a, b)) < 1e-4
    }

    #[test]
    fn sphere_inside_box_leaves_through_nearest_face() {
        let b = Obb::new([0.0; 3], [1.0, 2.0, 3.0], ID);
        let m = sphere_obb(&Sphere::new([0.8, 0.0, 0.0], 0.25), &b, 0.0).unwrap();
        assert!(close(m.normal, [-1.0, 0.0, 0.0]), "{:?}", m.normal);
        assert!((m.depth() - 0.45).abs() < 1e-5);
    }

    #[test]
    fn capsule_lying_on_a_box_gets_two_points() {
        let ground = Obb::new([0.0, -0.5, 0.0], [5.0, 0.5, 5.0], ID);
        let c = Capsule::new([-1.0, 0.24, 0.0], [1.0, 0.24, 0.0], 0.25);
        let m = capsule_obb(&c, &ground, 0.0).unwrap();
        assert_eq!(m.points().len(), 2);
        assert!(close(m.normal, [0.0, -1.0, 0.0]));
        assert!((m.depth() - 0.01).abs() < 1e-5);
    }

    #[test]
    fn capsule_standing_on_a_box_gets_one_point() {
        let ground = Obb::new([0.0, -0.5, 0.0], [5.0, 0.5, 5.0], ID);
        let c = Capsule::new([0.0, 0.24, 0.0], [0.0, 2.0, 0.0], 0.25);
        let m = capsule_obb(&c, &ground, 0.0).unwrap();
        assert_eq!(m.points().len(), 1);
        assert!(close(m.normal, [0.0, -1.0, 0.0]));
        assert!((m.depth() - 0.01).abs() < 1e-5);
    }

    #[test]
    fn capsule_axis_through_a_box_is_pushed_out() {
        let b = Obb::new([0.0; 3], [1.0, 1.0, 1.0], ID);
        let c = Capsule::new([-3.0, 0.9, 0.0], [3.0, 0.9, 0.0], 0.2);
        let m = capsule_obb(&c, &b, 0.0).unwrap();
        assert!(close(m.normal, [0.0, -1.0, 0.0]), "{:?}", m.normal);
        assert!((m.depth() - 0.3).abs() < 1e-5, "{}", m.depth());
    }

    #[test]
    fn capsule_near_a_box_edge_uses_the_diagonal() {
        let b = Obb::new([0.0; 3], [1.0, 1.0, 1.0], ID);
        let c = Capsule::new([1.1, 1.1, -0.5], [1.1, 1.1, 0.5], 0.2);
        let m = capsule_obb(&c, &b, 0.0).unwrap();
        let s = -std::f32::consts::FRAC_1_SQRT_2;
        assert!(close(m.normal, [s, s, 0.0]), "{:?}", m.normal);
    }

    #[test]
    fn crossing_capsules_and_parallel_capsules() {
        let x = Capsule::new([-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], 0.3);
        let z = Capsule::new([0.0, 0.5, -1.0], [0.0, 0.5, 1.0], 0.3);
        let m = capsule_capsule(&x, &z, 0.0).unwrap();
        assert!(close(m.normal, [0.0, 1.0, 0.0]) && (m.depth() - 0.1).abs() < 1e-5);
        let touching = Capsule::new([0.0, 0.0, -1.0], [0.0, 0.0, 1.0], 0.3);
        let m = capsule_capsule(&x, &touching, 0.0).unwrap();
        assert!((m.normal[1].abs() - 1.0).abs() < 1e-5 && (m.depth() - 0.6).abs() < 1e-5);
        let beside = Capsule::new([1.5, 0.5, 0.0], [-0.5, 0.5, 0.0], 0.3);
        let m = capsule_capsule(&x, &beside, 0.0).unwrap();
        assert_eq!(m.points().len(), 2);
    }

    #[test]
    fn margin_reports_the_gap() {
        let ground = HalfSpace::new(UP, 0.0);
        let s = Sphere::new([0.0, 0.55, 0.0], 0.5);
        assert!(sphere_half_space(&s, &ground, 0.01).is_none());
        let m = sphere_half_space(&s, &ground, 0.1).unwrap();
        assert!((m.points()[0].separation - 0.05).abs() < 1e-6);
        assert!(close(m.points()[0].on_b, [0.0; 3]));
    }

    #[test]
    fn box_on_ground_uses_its_bottom_corners() {
        let ground = HalfSpace::new(UP, 0.0);
        let b = Obb::new([3.0, 0.49, 0.0], [0.5; 3], ID);
        let m = obb_half_space(&b, &ground, 0.0).unwrap();
        assert_eq!(m.points().len(), 4);
        assert!((m.depth() - 0.01).abs() < 1e-5);
        assert!(close(m.normal, [0.0, -1.0, 0.0]));
    }
}
