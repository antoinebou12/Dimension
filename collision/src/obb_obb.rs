//! OBB–OBB collision with the Separating Axis Theorem (SAT) and face clipping.
//!
//! Two convex shapes are disjoint exactly when some axis separates their projections. For boxes
//! it is enough to test 15 axes: 3 face normals of each box, and the 9 cross products of their
//! edges. The axis with the smallest overlap gives the contact normal. If it is a face normal,
//! the touching face of the other box is clipped against it to get up to four contact points.
//! If it is an edge pair, the contact is the closest point between those two edges.

use crate::vec3::{closest_segment_segment, col, cross, dot, len, mul_add, neg, scale, sub, V3};
use crate::{convex_contact, Manifold, Obb};

/// Single contact point in a manifold: offsets in each body's local frame.
#[derive(Clone, Debug, PartialEq)]
pub struct ObbContactPoint {
    /// Contact point on the surface of box A, in A's local frame.
    pub r_a: [f32; 3],
    /// Contact point on the surface of box B, in B's local frame.
    pub r_b: [f32; 3],
}

/// Contact manifold between two OBBs: normal, depth, and 1–4 contact points.
#[derive(Clone, Debug, PartialEq)]
pub struct ObbContactManifold {
    /// Contact normal (world space, from A toward B).
    pub normal: [f32; 3],
    /// Penetration depth of the deepest point (positive = overlapping).
    pub depth: f32,
    /// Contact points; 1 for an edge contact, up to 4 for a face contact.
    pub points: Vec<ObbContactPoint>,
}

/// Result of testing one separating axis between two boxes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SatAxis {
    /// Unit axis (world space), oriented from A toward B.
    pub axis: [f32; 3],
    /// Gap between the projections: negative when they overlap on this axis.
    pub separation: f32,
}

/// Tests all 15 separating axes of two boxes and returns the result for each.
///
/// Order: 3 face normals of A, 3 of B, then the 9 edge pairs `a_i × b_j`. An edge pair is
/// `None` when its edges are parallel, because it then adds nothing to the face tests.
/// The boxes overlap exactly when no returned separation is positive.
///
/// # Examples
///
/// ```
/// use collision::{obb_sat_axes, Obb};
/// let id = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
/// let a = Obb::new([0.0; 3], [1.0; 3], id);
/// let b = Obb::new([3.0, 0.0, 0.0], [1.0; 3], id);
/// let axes = obb_sat_axes(&a, &b);
/// assert_eq!(axes[0].unwrap().separation, 1.0); // apart along X
/// assert_eq!(axes.iter().filter(|a| a.is_none()).count(), 3); // x×x, y×y and z×z are parallel
/// ```
#[must_use]
pub fn obb_sat_axes(a: &Obb, b: &Obb) -> [Option<SatAxis>; 15] {
    let d = sub(b.center, a.center);
    let ax: [V3; 3] = std::array::from_fn(|i| col(&a.rotation, i));
    let bx: [V3; 3] = std::array::from_fn(|i| col(&b.rotation, i));
    let test = |axis: V3| {
        let dist = dot(d, axis);
        SatAxis {
            axis: if dist < 0.0 { neg(axis) } else { axis },
            separation: dist.abs() - radius(a, &ax, axis) - radius(b, &bx, axis),
        }
    };
    std::array::from_fn(|i| match i {
        0..3 => Some(test(ax[i])),
        3..6 => Some(test(bx[i - 3])),
        _ => {
            let c = cross(ax[(i - 6) / 3], bx[(i - 6) % 3]);
            let l = len(c);
            (l > 1e-3).then(|| test(scale(c, 1.0 / l)))
        }
    })
}

/// Half-length of the box's projection onto a unit axis.
#[inline]
fn radius(obb: &Obb, axes: &[V3; 3], axis: V3) -> f32 {
    (0..3)
        .map(|i| obb.half_extents[i] * dot(axes[i], axis).abs())
        .sum()
}

/// OBB–OBB contact with up to four points, or `None` when the boxes are more than `margin` apart.
///
/// This is the allocation-free form used by the physics broad/narrow phase. The normal points
/// from A toward B.
///
/// # Examples
///
/// ```
/// use collision::{obb_obb, Obb};
/// let id = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
/// let floor = Obb::new([0.0, 0.0, 0.0], [5.0, 0.5, 5.0], id);
/// let crate_ = Obb::new([0.0, 0.99, 0.0], [0.5, 0.5, 0.5], id);
/// let m = obb_obb(&floor, &crate_, 0.0).unwrap();
/// assert_eq!(m.points().len(), 4);
/// assert!((m.depth() - 0.01).abs() < 1e-5);
/// ```
#[must_use]
pub fn obb_obb(a: &Obb, b: &Obb, margin: f32) -> Option<Manifold> {
    let axes = obb_sat_axes(a, b);
    if axes.iter().flatten().any(|x| x.separation > margin) {
        return None;
    }
    let best = |range: std::ops::Range<usize>| {
        range
            .filter_map(|i| axes[i].map(|x| (i, x)))
            .max_by(|x, y| x.1.separation.total_cmp(&y.1.separation))
    };
    let face_a = best(0..3).expect("face axes always exist");
    let face_b = best(3..6).expect("face axes always exist");
    let size = a.half_extents.iter().chain(&b.half_extents);
    // Near-ties flip between frames and make a stack jitter, so face A wins them, then face B.
    let slop = 1e-2 * size.copied().fold(f32::INFINITY, f32::min);
    let face = if face_b.1.separation > face_a.1.separation + slop {
        face_b
    } else {
        face_a
    };
    if let Some((i, edge)) = best(6..15) {
        if edge.separation > face.1.separation + slop {
            return Some(edge_contact(a, b, (i - 6) / 3, (i - 6) % 3, edge));
        }
    }
    let patch = if face.0 < 3 {
        face_contact(a, face.0, face.1.axis, b, margin)
    } else {
        face_contact(b, face.0 - 3, neg(face.1.axis), a, margin).map(Manifold::flipped)
    };
    // Boxes that are still apart can be closest at a corner that is not above the face.
    patch.or_else(|| convex_contact(a, b, margin))
}

/// Clips the face of `other` that looks at `reference` against that reference face.
fn face_contact(
    reference: &Obb,
    axis: usize,
    normal: V3,
    other: &Obb,
    margin: f32,
) -> Option<Manifold> {
    // Incident face: the one most opposed to the normal.
    let facing: V3 = std::array::from_fn(|i| dot(col(&other.rotation, i), normal));
    let inc = (0..3)
        .max_by(|&i, &j| facing[i].abs().total_cmp(&facing[j].abs()))
        .expect("three axes");
    let (u, v) = ((inc + 1) % 3, (inc + 2) % 3);
    let mut poly = [[0.0; 3]; 8];
    let mut count = 4;
    for (k, (su, sv)) in [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
        .into_iter()
        .enumerate()
    {
        let mut local = [0.0; 3];
        local[inc] = -facing[inc].signum() * other.half_extents[inc];
        local[u] = su * other.half_extents[u];
        local[v] = sv * other.half_extents[v];
        poly[k] = reference.to_local(other.to_world(local));
    }

    // Sutherland–Hodgman against the four side planes, in the reference box's frame.
    for i in (0..3).filter(|&i| i != axis) {
        for side in [1.0_f32, -1.0] {
            let limit = reference.half_extents[i];
            let mut out = [[0.0; 3]; 8];
            let mut n = 0;
            for k in 0..count {
                let (p, q) = (poly[k], poly[(k + 1) % count]);
                let (dp, dq) = (side * p[i] - limit, side * q[i] - limit);
                if dp <= 0.0 && n < 8 {
                    out[n] = p;
                    n += 1;
                }
                if dp * dq < 0.0 && n < 8 {
                    out[n] = mul_add(p, sub(q, p), dp / (dp - dq));
                    n += 1;
                }
            }
            poly = out;
            count = n;
        }
    }

    let face_sign = dot(col(&reference.rotation, axis), normal).signum();
    let h = reference.half_extents[axis];
    let mut hits = [([0.0; 3], 0.0); 8];
    let mut n = 0;
    for p in &poly[..count] {
        let sep = face_sign * p[axis] - h;
        if sep <= margin {
            // Project onto the reference face: that is the point on the reference box.
            let mut on_ref = *p;
            on_ref[axis] = face_sign * h;
            hits[n] = (reference.to_world(on_ref), sep);
            n += 1;
        }
    }
    Manifold::reduce(normal, &hits[..n])
}

/// Contact between edge direction `i` of A and edge direction `j` of B.
fn edge_contact(a: &Obb, b: &Obb, i: usize, j: usize, sat: SatAxis) -> Manifold {
    let edge = |obb: &Obb, k: usize, dir: V3| {
        let mid: V3 = std::array::from_fn(|m| {
            if m == k {
                0.0
            } else {
                obb.half_extents[m] * dot(col(&obb.rotation, m), dir).signum()
            }
        });
        let half = scale(col(&obb.rotation, k), obb.half_extents[k]);
        let mid = obb.to_world(mid);
        (sub(mid, half), mul_add(mid, half, 1.0))
    };
    let (p1, q1) = edge(a, i, sat.axis);
    let (p2, q2) = edge(b, j, neg(sat.axis));
    let (s, _) = closest_segment_segment(p1, q1, p2, q2);
    Manifold::single(sat.axis, mul_add(p1, sub(q1, p1), s), sat.separation)
}

/// OBB–OBB collision detection using SAT.
///
/// Returns `Some(manifold)` if the OBBs overlap, `None` otherwise. The manifold contains the
/// contact normal (from A toward B), the penetration depth, and 1–4 contact points in local
/// coordinates. See [`obb_obb`] for the allocation-free version.
///
/// # Examples
///
/// ```
/// use collision::{Obb, obb_obb_contact};
///
/// let rot = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
/// let a = Obb::new([0.0, 0.0, 0.0], [0.5, 0.5, 0.5], rot);
/// let b = Obb::new([0.8, 0.0, 0.0], [0.5, 0.5, 0.5], rot);
/// let manifold = obb_obb_contact(&a, &b);
/// assert!(manifold.is_some());
/// ```
#[must_use]
pub fn obb_obb_contact(a: &Obb, b: &Obb) -> Option<ObbContactManifold> {
    let m = obb_obb(a, b, 0.0)?;
    Some(ObbContactManifold {
        normal: m.normal,
        depth: m.depth(),
        points: m
            .points()
            .iter()
            .map(|p| ObbContactPoint {
                r_a: a.to_local(p.on_a),
                r_b: b.to_local(p.on_b),
            })
            .collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::{obb_obb, obb_sat_axes};
    use crate::Obb;

    const ID: [f32; 9] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];

    /// Column-major rotation by `angle` about a coordinate axis.
    fn rot(axis: usize, angle: f32) -> [f32; 9] {
        let (s, c) = angle.sin_cos();
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let mut m = [0.0; 9];
        m[4 * axis] = 1.0;
        m[3 * u + u] = c;
        m[3 * u + v] = s;
        m[3 * v + u] = -s;
        m[3 * v + v] = c;
        m
    }

    fn mul(a: [f32; 9], b: [f32; 9]) -> [f32; 9] {
        std::array::from_fn(|k| (0..3).map(|m| a[3 * m + k % 3] * b[3 * (k / 3) + m]).sum())
    }

    #[test]
    fn edge_edge_contact_has_one_point_between_the_edges() {
        // Two cubes balanced edge on edge, their top/bottom edges crossing at 90°.
        let a = Obb::new([0.0; 3], [1.0; 3], rot(0, std::f32::consts::FRAC_PI_4));
        let b_rot = rot(2, std::f32::consts::FRAC_PI_4);
        let gap = 2.0 * 2.0_f32.sqrt() - 0.05;
        let b = Obb::new([0.0, gap, 0.0], [1.0; 3], b_rot);
        let m = obb_obb(&a, &b, 0.0).unwrap();
        assert_eq!(m.points().len(), 1);
        assert!(m.normal[1] > 0.999, "{:?}", m.normal);
        assert!((m.depth() - 0.05).abs() < 1e-4, "{}", m.depth());
        let p = m.points()[0].on_a;
        assert!(p[0].abs() < 1e-4 && p[2].abs() < 1e-4, "{p:?}");
    }

    #[test]
    fn swapping_the_boxes_flips_the_normal() {
        let a = Obb::new([0.0; 3], [1.0, 0.6, 0.8], mul(rot(1, 0.4), rot(0, 0.2)));
        let b = Obb::new([0.9, 1.1, 0.2], [0.7; 3], mul(rot(2, 0.7), rot(1, -0.3)));
        let ab = obb_obb(&a, &b, 0.0).unwrap();
        let ba = obb_obb(&b, &a, 0.0).unwrap();
        assert!((ab.depth() - ba.depth()).abs() < 2e-2);
        let d: f32 = (0..3).map(|i| ab.normal[i] * ba.normal[i]).sum();
        assert!(d < -0.99, "{:?} vs {:?}", ab.normal, ba.normal);
    }

    #[test]
    fn moving_out_by_the_depth_separates_the_boxes() {
        let a = Obb::new([0.0; 3], [1.0, 0.5, 0.75], mul(rot(1, 0.3), rot(2, 0.5)));
        for k in 0..64 {
            let t = k as f32 * 0.37;
            let dir = [t.sin(), (1.7 * t).cos(), (0.6 * t).sin()];
            let mut b = Obb::new(
                dir.map(|x| x * 0.8),
                [0.6, 0.9, 0.4],
                mul(rot(0, t), rot(1, 0.5 * t)),
            );
            let Some(m) = obb_obb(&a, &b, 0.0) else {
                continue;
            };
            let min_sep = obb_sat_axes(&a, &b)
                .iter()
                .flatten()
                .map(|x| x.separation)
                .fold(f32::NEG_INFINITY, f32::max);
            // The bias toward faces may cost up to 1% of the smallest half extent.
            let push = -min_sep + 0.02;
            for i in 0..3 {
                b.center[i] += m.normal[i] * push;
            }
            assert!(obb_obb(&a, &b, 0.0).is_none(), "case {k} still overlaps");
        }
    }

    #[test]
    fn speculative_margin_sees_a_corner_beside_the_face() {
        let a = Obb::new([0.0; 3], [1.0; 3], ID);
        let b = Obb::new([2.03, 2.03, 0.0], [1.0; 3], ID);
        let m = obb_obb(&a, &b, 0.1).unwrap();
        assert!((m.depth() + 0.03 * 2.0_f32.sqrt()).abs() < 1e-4, "{m:?}");
        assert!(obb_obb(&a, &b, 0.04).is_none());
    }

    #[test]
    fn speculative_margin_sees_a_gap() {
        let a = Obb::new([0.0; 3], [1.0; 3], ID);
        let b = Obb::new([0.0, 2.05, 0.0], [1.0; 3], ID);
        assert!(obb_obb(&a, &b, 0.0).is_none());
        let m = obb_obb(&a, &b, 0.1).unwrap();
        assert_eq!(m.points().len(), 4);
        assert!((m.depth() + 0.05).abs() < 1e-5);
    }
}
