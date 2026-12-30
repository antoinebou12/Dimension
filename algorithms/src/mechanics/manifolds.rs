//! Fewer contacts for the same push: patches, the four that matter, and islands.
//!
//! Two things that lie on each other touch in many points. The solver goes through all of them many
//! times, so most of them only cost time. Three steps make its work smaller. [`patches`] puts contacts
//! together that push nearly the same way. [`four`] keeps the ones of a patch that hold the body as
//! well as all of them. [`islands`] finds bodies that touch each other in any way: each island can be
//! solved alone, and sleeps as soon as nothing in it moves.
//!
//! [`pile`](super::pile) uses all three.
//!
//! E. Coumans, *Contact generation*, Game Developers Conference 2010, for the four points. R. Tarjan,
//! *Efficiency of a good but not linear set union algorithm*, 1975, for the islands.

use super::rigid_body::{length, sub};
use crate::robots::pose::{add, cross, dot, scaled};

/// A place where a body touches something.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RawContact {
    /// Where, in meters.
    pub pos: [f64; 3],
    /// The direction in which the body is pushed, with length 1.
    pub normal: [f64; 3],
    /// How far both are inside of each other, in meters. Below zero, there is still a gap.
    pub depth: f64,
}

/// Groups of contacts that push nearly the same way. Each group has the numbers of its contacts.
///
/// A group starts at the deepest contact that is left. It takes in all contacts that are closer than
/// `reach` in meters to one of its own, if their normal is at most `angle` in radians away from the
/// normal at the start. O(n²).
#[must_use]
pub fn patches(points: &[RawContact], reach: f64, angle: f64) -> Vec<Vec<usize>> {
    let cone = angle.cos();
    let mut left: Vec<usize> = (0..points.len()).collect();
    left.sort_by(|a, b| points[*b].depth.total_cmp(&points[*a].depth));
    let mut groups = Vec::new();
    while !left.is_empty() {
        let mut group = vec![left.remove(0)];
        let start = points[group[0]].normal;
        let mut next = 0;
        while next < group.len() {
            let from = points[group[next]].pos;
            left.retain(|i| {
                let point = &points[*i];
                let fits = dot(point.normal, start) >= cone;
                let joins = fits && length(sub(point.pos, from)) <= reach;
                if joins {
                    group.push(*i);
                }
                !joins
            });
            next += 1;
        }
        groups.push(group);
    }
    groups
}

/// A patch as a rectangle, to draw it.
#[derive(Debug, Clone, PartialEq)]
pub struct ContactPatch {
    /// The numbers of its contacts. The first one is the deepest.
    pub member_indices: Vec<usize>,
    /// The mean of all places.
    pub centroid: [f64; 3],
    /// The mean of all normals, with length 1.
    pub normal: [f64; 3],
    /// Two directions with length 1 across the normal.
    pub tangent_u: [f64; 3],
    /// See `tangent_u`.
    pub tangent_v: [f64; 3],
    /// How far the patch reaches along both directions in meters, at least 5 cm.
    pub extents: [f64; 2],
    /// The largest depth in meters.
    pub max_depth: f64,
}

/// The [`patches`] as rectangles, with a reach in meters and an angle in degrees.
#[must_use]
pub fn cluster_contacts(contacts: &[RawContact], reach: f64, angle: f64) -> Vec<ContactPatch> {
    let rectangle = |members: Vec<usize>| {
        let all = || members.iter().map(|i| &contacts[*i]);
        let centroid = all().fold([0.0; 3], |sum, c| add(sum, c.pos));
        let centroid = scaled(centroid, 1.0 / members.len() as f64);
        let sum = all().fold([0.0; 3], |sum, c| add(sum, c.normal));
        let normal = if length(sum) > 1e-9 {
            scaled(sum, 1.0 / length(sum))
        } else {
            contacts[members[0]].normal
        };
        let sides = across(normal);
        let far = |side| all().map(move |c| dot(sub(c.pos, centroid), side).abs());
        let extents = sides.map(|side| far(side).fold(0.05, f64::max));
        ContactPatch {
            max_depth: contacts[members[0]].depth,
            member_indices: members,
            centroid,
            normal,
            tangent_u: sides[0],
            tangent_v: sides[1],
            extents,
        }
    };
    let groups = patches(contacts, reach, angle.to_radians());
    groups.into_iter().map(rectangle).collect()
}

/// Two directions with length 1 across a normal.
#[must_use]
pub fn across(normal: [f64; 3]) -> [[f64; 3]; 2] {
    let away = if normal[1].abs() < 0.8 {
        [0.0, 1.0, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let side = cross(away, normal);
    let side = scaled(side, 1.0 / length(side));
    [side, cross(normal, side)]
}

/// Twice the area of a triangle. Positive if it goes counterclockwise.
fn double([ax, ay]: [f64; 2], [bx, by]: [f64; 2], [cx, cy]: [f64; 2]) -> f64 {
    (bx - ax) * (cy - ay) - (by - ay) * (cx - ax)
}

/// The number with the largest value.
fn best(count: usize, value: impl Fn(usize) -> f64) -> usize {
    (0..count).fold(0, |best, i| if value(i) > value(best) { i } else { best })
}

/// The contacts of a flat patch that hold a body nearly as well as all of them, at most four: the
/// deepest one, the one farthest from it, the one that makes the largest triangle with both, and the
/// one that adds the most area to this triangle. O(n).
///
/// # Examples
///
/// ```
/// use algorithms::mechanics::manifolds::four;
///
/// let square = [[0.0, 0.0], [1.0, 0.0], [0.5, 0.5], [1.0, 1.0], [0.0, 1.0]];
/// assert_eq!(four(&square, &[2.0, 1.0, 1.0, 1.0, 1.0]), [0, 3, 1, 4]);
/// ```
///
/// # Panics
///
/// If there are not as many depths as points.
#[must_use]
pub fn four(points: &[[f64; 2]], depths: &[f64]) -> Vec<usize> {
    assert_eq!(points.len(), depths.len(), "a depth for each point");
    let count = points.len();
    if count <= 4 {
        return (0..count).collect();
    }
    let a = best(count, |i| depths[i]);
    let apart = |i: usize| (points[i][0] - points[a][0]).hypot(points[i][1] - points[a][1]);
    let b = best(count, apart);
    let c = best(count, |i| double(points[a], points[b], points[i]).abs());
    // Counterclockwise, so that a point outside of an edge makes a negative triangle with it.
    let (p, q, r) = if double(points[a], points[b], points[c]) < 0.0 {
        (points[a], points[c], points[b])
    } else {
        (points[a], points[b], points[c])
    };
    let outside = |i: usize| {
        let edges = [(p, q), (q, r), (r, p)];
        let each = edges.map(|(from, to)| (-double(from, to, points[i])).max(0.0));
        each.iter().sum::<f64>()
    };
    let d = best(count, outside);
    let mut kept = vec![a, b, c];
    if outside(d) > 0.0 {
        kept.push(d);
    }
    kept
}

/// The corners of the smallest convex shape around some points, counterclockwise. O(n log n).
#[must_use]
pub fn hull(points: &[[f64; 2]]) -> Vec<[f64; 2]> {
    let mut sorted = points.to_vec();
    sorted.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let half = |points: &mut dyn Iterator<Item = [f64; 2]>| {
        let mut chain: Vec<[f64; 2]> = Vec::new();
        for p in points {
            while let [.., a, b] = chain[..]
                && double(a, b, p) <= 0.0
            {
                chain.pop();
            }
            chain.push(p);
        }
        chain.pop();
        chain
    };
    let mut out = half(&mut sorted.iter().copied());
    out.extend(half(&mut sorted.iter().rev().copied()));
    out
}

/// The area inside of the [`hull`] of some points.
#[must_use]
pub fn area(points: &[[f64; 2]]) -> f64 {
    let hull = hull(points);
    let next = hull.iter().cycle().skip(1);
    let parts = hull.iter().zip(next);
    0.5 * parts.map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum::<f64>()
}

/// For each of `count` things, the smallest number in its island. Two things are in the same island
/// if a chain of links leads from one to the other.
///
/// It keeps a tree for each island, and hangs one tree below the other for each link
/// (*union-find*). Nearly O(count + links).
///
/// ```
/// use algorithms::mechanics::manifolds::islands;
///
/// assert_eq!(islands(5, [(3, 1), (4, 3)]), [0, 1, 2, 1, 1]);
/// ```
///
/// # Panics
///
/// If a link has a number that is not below `count`.
#[must_use]
pub fn islands(count: usize, links: impl IntoIterator<Item = (usize, usize)>) -> Vec<usize> {
    fn top(above: &mut [usize], mut i: usize) -> usize {
        while above[i] != i {
            // Hang it one level higher on the way, so that the next search is shorter.
            above[i] = above[above[i]];
            i = above[i];
        }
        i
    }
    let mut above: Vec<usize> = (0..count).collect();
    for (a, b) in links {
        let (a, b) = (top(&mut above, a), top(&mut above, b));
        above[a.max(b)] = a.min(b);
    }
    (0..count).map(|i| top(&mut above, i)).collect()
}
