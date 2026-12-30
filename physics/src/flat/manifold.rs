//! Where two convex parts touch: at one point, or at the two ends of a common border.
//!
//! Separating axes find the edge that keeps the parts apart best. The opposite edge of the other
//! part is clipped to it (Catto, "Contact Manifolds", GDC 2007). Edges inside of a body never
//! collide, so nothing trips over the seams of a concave body.

use super::math::{Place, Vec2};
use super::shape::{IN_LINE, Part};

/// One point where two parts touch or nearly touch.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Touch {
    /// Middle between both surfaces.
    pub point: Vec2,
    /// Gap along the normal, negative if the parts overlap.
    pub separation: f32,
    /// Corners that made this point. It stays the same while the parts slide a bit.
    pub feature: u32,
}

/// Contact of two convex parts.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Manifold {
    /// Unit normal from the first part to the second one.
    pub normal: Vec2,
    /// The points, of which `count` are in use.
    pub points: [Touch; 2],
    /// 0, 1 or 2.
    pub count: usize,
}

impl Manifold {
    const NONE: Self = Self {
        normal: Vec2::ZERO,
        points: [Touch {
            point: Vec2::ZERO,
            separation: 0.0,
            feature: 0,
        }; 2],
        count: 0,
    };

    fn push(&mut self, touch: Touch) {
        self.points[self.count] = touch;
        self.count += 1;
    }

    /// The points in use.
    pub fn touches(&self) -> &[Touch] {
        &self.points[..self.count]
    }
}

/// Gap along the normal of one edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Axis {
    /// 0 if the edge belongs to the first part, 1 for the second one.
    pub owner: usize,
    /// Number of the edge.
    pub edge: usize,
    /// Middle of the edge.
    pub middle: Vec2,
    /// Its normal.
    pub normal: Vec2,
    /// Gap to the nearest corner of the other part, negative if they overlap along this normal.
    pub separation: f32,
}

/// Steps on the way to a contact, for pictures.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trace {
    /// All tested axes.
    pub axes: Vec<Axis>,
    /// Owner of the reference edge.
    pub owner: usize,
    /// The edge with the largest gap.
    pub reference: [Vec2; 2],
    /// The edge of the other part that faces it.
    pub incident: [Vec2; 2],
    /// What is left of the incident edge between the sides of the reference edge.
    pub clipped: [Vec2; 2],
    /// Whether two corners meet instead of an edge.
    pub corner: bool,
}

/// Overlap from which on the seams inside of a body count too.
const DEEP: f32 = 0.02;

#[derive(Clone, Copy)]
struct Best {
    edge: usize,
    separation: f32,
}

/// The edge of `a` with the largest gap to the points, over all edges and over the outer ones.
fn best_edges(a: &Part, points: impl Iterator<Item = Vec2> + Clone) -> (Best, Best) {
    let none = Best {
        edge: 0,
        separation: f32::NEG_INFINITY,
    };
    let (mut any, mut outer) = (none, none);
    for (edge, (&n, &v)) in a.normals.iter().zip(&a.points).enumerate() {
        let separation = points
            .clone()
            .map(|p| n.dot(p - v))
            .fold(f32::INFINITY, f32::min);
        if separation > any.separation {
            any = Best { edge, separation };
        }
        if separation > outer.separation && !a.inner[edge] {
            outer = Best { edge, separation };
        }
    }
    (any, outer)
}

/// Finds the contact of two parts. Points farther apart than `margin` do not count.
pub fn collide(a: &Part, at_a: Place, b: &Part, at_b: Place, margin: f32) -> Manifold {
    collide_with(a, at_a, b, at_b, margin, None)
}

/// Like [`collide`], and tells how it got there.
pub fn collide_with(
    a: &Part,
    at_a: Place,
    b: &Part,
    at_b: Place,
    margin: f32,
    trace: Option<&mut Trace>,
) -> Manifold {
    // Near the first part, where numbers are small and exact.
    let near = at_a.relative(at_b);
    let mut found = match (a.points.len(), b.points.len()) {
        (_, 1) => point_and_part(a, near.apply(b.points[0]), b.radius, margin),
        (1, _) => {
            let mut m = point_and_part(b, near.undo(a.points[0]), a.radius, margin);
            m.normal = -near.rotation.apply(m.normal);
            m.points[0].point = near.apply(m.points[0].point);
            m
        }
        _ => hulls(a, b, near, margin, trace, at_a),
    };
    found.normal = at_a.rotation.apply(found.normal);
    for touch in &mut found.points[..found.count] {
        touch.point = at_a.apply(touch.point);
    }
    found
}

/// Contact of a part with a disc.
fn point_and_part(part: &Part, center: Vec2, radius: f32, margin: f32) -> Manifold {
    let mut found = Manifold::NONE;
    if let Some((normal, distance)) = part.nearest(center) {
        let separation = distance - radius;
        if separation <= margin {
            found.normal = normal;
            found.push(Touch {
                point: center - normal * (radius + 0.5 * separation),
                separation,
                feature: 0,
            });
        }
    }
    found
}

fn hulls(
    a: &Part,
    b: &Part,
    near: Place,
    margin: f32,
    trace: Option<&mut Trace>,
    at_a: Place,
) -> Manifold {
    let radius = a.radius + b.radius;
    let on_a = b.points.iter().map(|&p| near.apply(p));
    let on_b = a.points.iter().map(|&p| near.undo(p));
    let (any_a, outer_a) = best_edges(a, on_a.clone());
    let (any_b, outer_b) = best_edges(b, on_b.clone());

    let mut trace = trace;
    if let Some(trace) = trace.as_deref_mut() {
        for (owner, part) in [a, b].into_iter().enumerate() {
            for edge in 0..part.normals.len() {
                let (v, w) = (
                    part.points[edge],
                    part.points[(edge + 1) % part.points.len()],
                );
                let (normal, middle) = (part.normals[edge], v.lerp(w, 0.5));
                let gap = |p: Vec2| normal.dot(p - v);
                let separation = if owner == 0 {
                    on_a.clone().map(gap).fold(f32::INFINITY, f32::min)
                } else {
                    on_b.clone().map(gap).fold(f32::INFINITY, f32::min)
                };
                let place = |p: Vec2| at_a.apply(if owner == 0 { p } else { near.apply(p) });
                trace.axes.push(Axis {
                    owner,
                    edge,
                    middle: place(middle),
                    normal: place(normal) - place(Vec2::ZERO),
                    separation,
                });
            }
        }
    }

    let gap = any_a.separation.max(any_b.separation);
    if gap > margin + radius {
        return Manifold::NONE;
    }
    let hidden = |any: &Best, outer: &Best| any.separation > outer.separation + IN_LINE;
    let seam = hidden(&any_a, &outer_a) && any_a.separation >= any_b.separation
        || hidden(&any_b, &outer_b) && any_b.separation > any_a.separation;
    if seam && gap > -DEEP {
        return Manifold::NONE;
    }

    // Prefers the first part a little, so that the choice does not flicker.
    let flip = outer_b.separation > outer_a.separation + 1e-3 * (1.0 + outer_a.separation.abs());
    let to_near = |part: usize, i: usize| {
        if part == 0 {
            a.points[i % a.points.len()]
        } else {
            near.apply(b.points[i % b.points.len()])
        }
    };
    let (owner, reference, other) = if flip {
        (1, (b, outer_b.edge), a)
    } else {
        (0, (a, outer_a.edge), b)
    };
    let (part, edge) = reference;
    if outer_a.separation.max(outer_b.separation) == f32::NEG_INFINITY {
        return Manifold::NONE;
    }
    let normal = if flip {
        near.rotation.apply(b.normals[edge])
    } else {
        a.normals[edge]
    };
    // The normal in the frame of the other part.
    let facing = if flip {
        normal
    } else {
        near.rotation.undo(normal)
    };
    let opposite = (0..other.normals.len())
        .min_by(|&i, &j| {
            let dot = |k: usize| other.normals[k].dot(facing);
            dot(i).total_cmp(&dot(j))
        })
        .unwrap_or(0);

    let next = (edge + 1) % part.points.len();
    let (r1, r2) = (to_near(owner, edge), to_near(owner, next));
    let after = (opposite + 1) % other.points.len();
    let (i1, i2) = (to_near(1 - owner, opposite), to_near(1 - owner, after));
    let length = (r2 - r1).length();
    let along = normal.left();
    let (low, high) = ((i2 - r1).dot(along), (i1 - r1).dot(along));

    let feature = |r: usize, i: usize| {
        let (i_a, i_b) = if flip { (i, r) } else { (r, i) };
        ((i_a as u32) << 16) | i_b as u32
    };
    let mut found = Manifold::NONE;
    let corner = if low >= length {
        Some((next, r2))
    } else if high <= 0.0 {
        Some((edge, r1))
    } else {
        None
    };
    let corner = corner.map(|(r, at_r)| {
        let far = |p: Vec2| (p - at_r).dot(p - at_r);
        if far(i1) < far(i2) {
            (r, at_r, opposite, i1)
        } else {
            (r, at_r, after, i2)
        }
    });
    let mut clipped = [i2, i1];
    if let Some((r, at_r, i, at_i)) = corner {
        clipped = [at_i, at_i];
        let d = at_i - at_r;
        let distance = d.length();
        // Overlapping corners have no direction of their own.
        let apart = outer_a.separation.max(outer_b.separation) > 1e-5 && distance > 1e-6;
        let n = if apart { d * (1.0 / distance) } else { normal };
        let separation = if apart { distance } else { d.dot(normal) } - radius;
        let faces = |owner: usize, corner: usize, n: Vec2| {
            if owner == 0 {
                a.corner_faces(corner, n)
            } else {
                b.corner_faces(corner, near.rotation.undo(n))
            }
        };
        if separation <= margin && (!apart || faces(owner, r, n) && faces(1 - owner, i, -n)) {
            found.normal = if flip { -n } else { n };
            let to_middle = 0.5 * (part.radius - other.radius - (separation + radius));
            found.push(Touch {
                point: at_i + n * to_middle,
                separation,
                feature: feature(r, i),
            });
        }
    } else {
        let span = (high - low).max(1e-12);
        if low < 0.0 {
            clipped[0] = i2.lerp(i1, -low / span);
        }
        if high > length {
            clipped[1] = i2.lerp(i1, (length - low) / span);
        }
        found.normal = if flip { -normal } else { normal };
        for (p, id) in clipped
            .into_iter()
            .zip([feature(edge, after), feature(next, opposite)])
        {
            let depth = normal.dot(p - r1);
            if depth - radius <= margin {
                found.push(Touch {
                    point: p + normal * (0.5 * (part.radius - other.radius - depth)),
                    separation: depth - radius,
                    feature: id,
                });
            }
        }
    }
    if let Some(trace) = trace {
        trace.owner = owner;
        trace.corner = corner.is_some();
        trace.reference = [r1, r2].map(|p| at_a.apply(p));
        trace.incident = [i1, i2].map(|p| at_a.apply(p));
        trace.clipped = clipped.map(|p| at_a.apply(p));
    }
    found
}

/// Largest gap along the normals of both parts, negative if they overlap. `near` is the place of
/// the second part in the frame of the first one.
pub(super) fn gap(a: &Part, b: &Part, near: Place) -> f32 {
    let along_a = best_edges(a, b.points.iter().map(|&p| near.apply(p)))
        .0
        .separation;
    let along_b = best_edges(b, a.points.iter().map(|&p| near.undo(p)))
        .0
        .separation;
    let round = if a.points.len() == 1 && b.points.len() == 1 {
        (a.points[0] - near.apply(b.points[0])).length()
    } else {
        f32::NEG_INFINITY
    };
    along_a.max(along_b).max(round) - a.radius - b.radius
}
