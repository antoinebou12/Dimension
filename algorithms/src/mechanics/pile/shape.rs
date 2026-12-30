//! Boxes, drums and balls, and the points in which they touch.
//!
//! Two convex bodies do not touch if a gap can be seen from some side. For flat faces, only a few
//! sides have to be checked: along each face, and across each pair of edges (*separating axis*). The
//! side with the smallest overlap tells how both get apart. Then the face of one body is cut to the
//! shape of the other one, and each corner that is left is a contact.
//!
//! S. Gottschalk, M. Lin and D. Manocha, *OBBTree*, 1996. I. Sutherland and G. Hodgman, *Reentrant
//! polygon clipping*, 1974.

use crate::mechanics::manifolds::RawContact;
use crate::mechanics::rigid_body::{RigidBody, length, sub};
use crate::robots::pose::{add, cross, dot, scaled};
use std::f64::consts::TAU;

/// An edge has to be better than a face by this many meters, because a face gives more contacts.
const PREFER_FACE: f64 = 1e-3;
/// And a face of the body has to be better than one of the other by this, so that it does not change
/// all the time.
const PREFER_OTHER: f64 = 2e-4;
/// Corners that are closer than this in meters are one contact.
const ONE_POINT: f64 = 2e-3;

/// A flat outline that is as thick everywhere, such as a box or a drum.
#[derive(Debug, Clone, PartialEq)]
pub struct Prism {
    outline: Vec<[f64; 2]>,
    half: f64,
    /// How far a push has to move it along z to get it out of something.
    wall: f64,
    normals: Vec<[f64; 2]>,
    /// The directions of the edges, each one only once.
    ways: Vec<[f64; 2]>,
}

/// The shape of a body.
#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// See [`Shape::prism`].
    Prism(Prism),
    /// A ball with a radius in meters.
    Ball(f64),
}

impl Shape {
    /// A convex outline in the xy plane, counterclockwise and in meters, that reaches from `-half` to
    /// `half` along z. Its center of mass moves to the origin.
    ///
    /// # Panics
    ///
    /// If the outline has fewer than three corners or no area.
    #[must_use]
    pub fn prism(outline: &[[f64; 2]], half: f64) -> Self {
        let count = outline.len();
        let parts = || {
            (0..count).map(|i| {
                let ([ax, ay], [bx, by]) = (outline[i], outline[(i + 1) % count]);
                ([ax + bx, ay + by], ax * by - ay * bx)
            })
        };
        let area: f64 = parts().map(|(_, a)| a).sum();
        assert!(count >= 3 && area > 0.0, "an outline goes counterclockwise");
        let middle = [0, 1].map(|k| parts().map(|(p, a)| p[k] * a).sum::<f64>() / (3.0 * area));
        let outline: Vec<_> = outline
            .iter()
            .map(|p| [p[0] - middle[0], p[1] - middle[1]])
            .collect();
        let normals: Vec<_> = (0..count)
            .map(|i| {
                let ([ax, ay], [bx, by]) = (outline[i], outline[(i + 1) % count]);
                let long = (bx - ax).hypot(by - ay);
                [(by - ay) / long, (ax - bx) / long]
            })
            .collect();
        let mut ways: Vec<[f64; 2]> = Vec::new();
        for [x, y] in &normals {
            if ways.iter().all(|w| (w[0] * x + w[1] * y).abs() > 1e-9) {
                ways.push([-y, *x]);
            }
        }
        Self::Prism(Prism {
            outline,
            half,
            wall: half,
            normals,
            ways,
        })
    }

    /// The same shape as a slice of something very long, so that nothing pushes it along z.
    #[must_use]
    pub fn sliced(mut self) -> Self {
        if let Self::Prism(prism) = &mut self {
            prism.wall = 1e6;
        }
        self
    }

    /// A box with half of its width, height and depth.
    #[must_use]
    pub fn cuboid([x, y, z]: [f64; 3]) -> Self {
        Self::prism(&[[-x, -y], [x, -y], [x, y], [-x, y]], z)
    }

    /// A drum whose flat sides look along z, with a rim of flat pieces.
    #[must_use]
    pub fn drum(radius: f64, half: f64, corners: usize) -> Self {
        let corner = |i: usize| {
            let angle = TAU * (i as f64 + 0.5) / corners as f64;
            [radius * angle.cos(), radius * angle.sin()]
        };
        Self::prism(&(0..corners).map(corner).collect::<Vec<_>>(), half)
    }

    /// The radius of the ball around the origin that holds the whole shape.
    #[must_use]
    pub fn reach(&self) -> f64 {
        match self {
            Self::Ball(radius) => *radius,
            Self::Prism(prism) => {
                let far = prism.outline.iter().map(|[x, y]| x.hypot(*y));
                far.fold(0.0, f64::max).hypot(prism.half)
            }
        }
    }

    /// The outline and half of the thickness, if it has one.
    #[must_use]
    pub fn outline(&self) -> Option<(&[[f64; 2]], f64)> {
        match self {
            Self::Ball(_) => None,
            Self::Prism(prism) => Some((&prism.outline, prism.half)),
        }
    }

    /// A body at rest that is filled with a material, whose density is in kg/m³.
    #[must_use]
    pub fn body(&self, place: [f64; 3], density: f64) -> RigidBody {
        let prism = match self {
            Self::Ball(radius) => {
                let mass = density * 2.0 / 3.0 * TAU * radius.powi(3);
                return RigidBody::ball(place, *radius, mass);
            }
            Self::Prism(prism) => prism,
        };
        let (mut area, mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0, 0.0);
        let count = prism.outline.len();
        for i in 0..count {
            let ([ax, ay], [bx, by]) = (prism.outline[i], prism.outline[(i + 1) % count]);
            let part = ax * by - ay * bx;
            area += part / 2.0;
            xx += part * (ax * ax + ax * bx + bx * bx) / 12.0;
            yy += part * (ay * ay + ay * by + by * by) / 12.0;
            xy += part * (ax * by + 2.0 * ax * ay + 2.0 * bx * by + bx * ay) / 24.0;
        }
        let thick = 2.0 * prism.half * density;
        let mass = area * thick;
        let along = mass * prism.half.powi(2) / 3.0;
        RigidBody::new(
            place,
            mass,
            [
                [thick * yy + along, -thick * xy, 0.0],
                [-thick * xy, thick * xx + along, 0.0],
                [0.0, 0.0, thick * (xx + yy)],
            ],
        )
    }
}

impl Prism {
    /// How far it reaches in a direction of its own.
    fn support(&self, [x, y, z]: [f64; 3]) -> f64 {
        let far = self.outline.iter().map(|p| p[0] * x + p[1] * y);
        far.fold(f64::NEG_INFINITY, f64::max) + self.wall * z.abs()
    }

    /// The normals of all faces: the sides, then the front and the back.
    fn faces(&self) -> impl Iterator<Item = [f64; 3]> {
        let sides = self.normals.iter().map(|[x, y]| [*x, *y, 0.0]);
        sides.chain([[0.0, 0.0, 1.0], [0.0, 0.0, -1.0]])
    }

    /// The corners of a face, counterclockwise if you look at it from outside.
    fn face(&self, number: usize) -> Vec<[f64; 3]> {
        let (count, half) = (self.outline.len(), self.half);
        if number < count {
            let ([ax, ay], [bx, by]) = (self.outline[number], self.outline[(number + 1) % count]);
            return vec![
                [ax, ay, -half],
                [bx, by, -half],
                [bx, by, half],
                [ax, ay, half],
            ];
        }
        let front = number == count;
        let z = if front { half } else { -half };
        let mut out: Vec<_> = self.outline.iter().map(|[x, y]| [*x, *y, z]).collect();
        if !front {
            out.reverse();
        }
        out
    }

    /// The number of the face that looks the most in a direction.
    fn facing(&self, direction: [f64; 3]) -> usize {
        let fits = |normal: [f64; 3]| dot(normal, direction);
        let all = self.faces().map(fits).enumerate();
        let best = all.max_by(|a, b| a.1.total_cmp(&b.1));
        best.map_or(0, |(number, _)| number)
    }

    /// The directions of all edges.
    fn edges(&self) -> impl Iterator<Item = [f64; 3]> {
        let around = self.ways.iter().map(|[x, y]| [*x, *y, 0.0]);
        around.chain([[0.0, 0.0, 1.0]])
    }

    /// A corner of the edge along `way` that reaches the farthest in a direction.
    fn outermost(&self, way: [f64; 3], direction: [f64; 3]) -> [f64; 3] {
        let corners = self.outline.iter().map(|p| {
            // For an edge of the outline, both ends are equally far. One of them is enough.
            [p[0], p[1], self.half.copysign(direction[2])]
        });
        let best = corners.max_by(|a, b| dot(*a, direction).total_cmp(&dot(*b, direction)));
        let [x, y, z] = best.unwrap_or_default();
        [x, y, if way[2] == 0.0 { z } else { 0.0 }]
    }

    /// The nearest point on the surface, and how deep below it a point is.
    fn surface(&self, point: [f64; 3]) -> ([f64; 3], [f64; 3], f64) {
        let [x, y, z] = point;
        let corners = self.outline.iter().zip(&self.normals);
        let out = |(p, n): (&[f64; 2], &[f64; 2])| (x - p[0]) * n[0] + (y - p[1]) * n[1];
        let sides = corners.map(out).enumerate();
        let (side, beyond) = sides.max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0));
        if beyond <= 0.0 && z.abs() <= self.half {
            // Inside: to the nearest face.
            if beyond > z.abs() - self.wall {
                let [a, b] = self.normals[side];
                let normal = [a, b, 0.0];
                return (add(point, scaled(normal, -beyond)), normal, -beyond);
            }
            let normal = [0.0, 0.0, 1f64.copysign(z)];
            return ([x, y, self.half.copysign(z)], normal, self.half - z.abs());
        }
        let flat = if beyond <= 0.0 {
            [x, y]
        } else {
            self.beside([x, y])
        };
        let near = [flat[0], flat[1], z.clamp(-self.half, self.half)];
        let away = sub(point, near);
        let far = length(away);
        (near, scaled(away, 1.0 / far.max(1e-12)), -far)
    }

    /// The nearest point on the outline.
    fn beside(&self, [x, y]: [f64; 2]) -> [f64; 2] {
        let count = self.outline.len();
        let on_edge = |i: usize| {
            let ([ax, ay], [bx, by]) = (self.outline[i], self.outline[(i + 1) % count]);
            let (ux, uy) = (bx - ax, by - ay);
            let part = ((x - ax) * ux + (y - ay) * uy) / (ux * ux + uy * uy);
            let part = part.clamp(0.0, 1.0);
            [ax + part * ux, ay + part * uy]
        };
        let far = |p: &[f64; 2]| (p[0] - x).hypot(p[1] - y);
        let all = (0..count).map(on_edge);
        all.min_by(|a, b| far(a).total_cmp(&far(b)))
            .unwrap_or_default()
    }
}

/// A shape and where it is.
pub type Placed<'a> = (&'a Shape, &'a RigidBody);

/// The points in which a body touches the floor at the height 0. Gaps up to `margin` in meters count.
#[must_use]
pub fn touch_floor((shape, body): Placed, margin: f64) -> Vec<RawContact> {
    let point = |[x, y, z]: [f64; 3]| RawContact {
        pos: [x, 0.5 * y, z],
        normal: [0.0, 1.0, 0.0],
        depth: -y,
    };
    let near = |place: &[f64; 3]| place[1] < margin;
    match shape {
        Shape::Ball(radius) => {
            let [x, y, z] = body.position;
            let lowest = [x, y - radius, z];
            near(&lowest).then(|| point(lowest)).into_iter().collect()
        }
        Shape::Prism(prism) => {
            let ends = [-prism.half, prism.half];
            let corners = prism
                .outline
                .iter()
                .flat_map(|[x, y]| ends.map(|z| [*x, *y, z]));
            let places = corners.map(|corner| body.to_world(corner));
            places.filter(near).map(point).collect()
        }
    }
}

/// The points in which two bodies touch. The normals push the first one away from the second. Gaps up
/// to `margin` in meters count.
#[must_use]
pub fn touch(a: Placed, b: Placed, margin: f64) -> Vec<RawContact> {
    match (a.0, b.0) {
        (Shape::Prism(p), Shape::Prism(q)) => prisms((p, a.1), (q, b.1), margin),
        (Shape::Ball(radius), Shape::Prism(prism)) => {
            let point = ball((*radius, a.1), (prism, b.1), margin);
            point.into_iter().collect()
        }
        (Shape::Prism(prism), Shape::Ball(radius)) => {
            let point = ball((*radius, b.1), (prism, a.1), margin).map(|p| RawContact {
                normal: scaled(p.normal, -1.0),
                ..p
            });
            point.into_iter().collect()
        }
        (Shape::Ball(r), Shape::Ball(s)) => {
            let away = sub(a.1.position, b.1.position);
            let far = length(away);
            let depth = r + s - far;
            if depth <= -margin || far < 1e-9 {
                return Vec::new();
            }
            let normal = scaled(away, 1.0 / far);
            let place = add(b.1.position, scaled(normal, s - 0.5 * depth));
            vec![RawContact {
                pos: place,
                normal,
                depth,
            }]
        }
    }
}

fn ball(
    (radius, body): (f64, &RigidBody),
    (prism, other): (&Prism, &RigidBody),
    margin: f64,
) -> Option<RawContact> {
    let (near, normal, inside) = prism.surface(other.to_local(body.position));
    let depth = radius + inside;
    let normal = other.direction(normal);
    (depth > -margin).then(|| RawContact {
        pos: add(other.to_world(near), scaled(normal, -0.5 * depth)),
        normal,
        depth,
    })
}

/// What separates two prisms best.
enum Side {
    /// A face of the first or the second one, as its number.
    Own(usize),
    Other(usize),
    /// An edge of each, as directions of their own.
    Edges([f64; 3], [f64; 3]),
}

fn prisms(
    (a, body): (&Prism, &RigidBody),
    (b, other): (&Prism, &RigidBody),
    margin: f64,
) -> Vec<RawContact> {
    let apart = sub(body.position, other.position);
    // How far they overlap if the first one is pushed along a direction.
    let overlap = |n: [f64; 3]| {
        let back = scaled(n, -1.0);
        b.support(other.back(n)) + a.support(body.back(back)) - dot(apart, n)
    };
    let mut best = (f64::INFINITY, [0.0; 3], Side::Own(0));
    let mut take = |normal: [f64; 3], handicap: f64, side: Side| {
        let depth = overlap(normal);
        if depth + handicap < best.0 {
            best = (depth + handicap, normal, side);
        }
        depth > -margin
    };
    for (i, normal) in b.faces().enumerate() {
        if !take(other.direction(normal), 0.0, Side::Other(i)) {
            return Vec::new();
        }
    }
    for (i, normal) in a.faces().enumerate() {
        let normal = scaled(body.direction(normal), -1.0);
        if !take(normal, PREFER_OTHER, Side::Own(i)) {
            return Vec::new();
        }
    }
    for own in a.edges() {
        let along = body.direction(own);
        for edge in b.edges() {
            let normal = cross(along, other.direction(edge));
            let long = length(normal);
            if long < 1e-3 {
                continue;
            }
            // From the second one to the first, as far as their centers tell.
            let way = (1.0 / long).copysign(dot(normal, apart));
            if !take(scaled(normal, way), PREFER_FACE, Side::Edges(own, edge)) {
                return Vec::new();
            }
        }
    }
    let (_, normal, side) = best;
    match side {
        Side::Other(face) => cut((b, other, face), (a, body), normal, normal, margin),
        Side::Own(face) => {
            let out = scaled(normal, -1.0);
            cut((a, body, face), (b, other), out, normal, margin)
        }
        Side::Edges(own, edge) => {
            let back = scaled(normal, -1.0);
            let p = body.to_world(a.outermost(own, body.back(back)));
            let q = other.to_world(b.outermost(edge, other.back(normal)));
            let place = between((p, body.direction(own)), (q, other.direction(edge)));
            let depth = overlap(normal);
            vec![RawContact {
                pos: place,
                normal,
                depth,
            }]
        }
    }
}

/// The middle of the shortest way between two lines, each with a point and a direction.
fn between((p, u): ([f64; 3], [f64; 3]), (q, v): ([f64; 3], [f64; 3])) -> [f64; 3] {
    let apart = sub(q, p);
    let both = dot(u, v);
    let (along_u, along_v) = (dot(apart, u), dot(apart, v));
    let flat = (1.0 - both * both).max(1e-9);
    let s = (along_u - both * along_v) / flat;
    let t = (both * along_u - along_v) / flat;
    scaled(add(add(p, scaled(u, s)), add(q, scaled(v, t))), 0.5)
}

/// Cuts the face of `cutee` that looks at a face to the outline of this face, and keeps the corners
/// that are below it. `out` is the normal of the face, and `normal` the direction of the push.
fn cut(
    (prism, body, face): (&Prism, &RigidBody, usize),
    (cutee, other): (&Prism, &RigidBody),
    out: [f64; 3],
    normal: [f64; 3],
    margin: f64,
) -> Vec<RawContact> {
    let frame: Vec<_> = prism.face(face).iter().map(|p| body.to_world(*p)).collect();
    let facing = cutee.facing(other.back(scaled(out, -1.0)));
    let mut shape: Vec<_> = cutee
        .face(facing)
        .iter()
        .map(|p| other.to_world(*p))
        .collect();
    for (i, from) in frame.iter().enumerate() {
        let to = frame[(i + 1) % frame.len()];
        let inward = cross(out, sub(to, *from));
        let inside = |p: &[f64; 3]| dot(sub(*p, *from), inward);
        let mut left = Vec::with_capacity(shape.len() + 1);
        for (k, p) in shape.iter().enumerate() {
            let q = shape[(k + 1) % shape.len()];
            let (here, there) = (inside(p), inside(&q));
            if here >= 0.0 {
                left.push(*p);
            }
            if (here < 0.0) != (there < 0.0) {
                let part = here / (here - there);
                left.push(add(*p, scaled(sub(q, *p), part)));
            }
        }
        shape = left;
    }
    // Two outlines that are nearly the same cross in pairs of points. One of them is enough.
    let mut corners: Vec<[f64; 3]> = Vec::new();
    for p in shape {
        if corners.iter().all(|q| length(sub(*q, p)) > ONE_POINT) {
            corners.push(p);
        }
    }
    let points = corners.iter().map(|p| {
        let depth = dot(sub(frame[0], *p), out);
        RawContact {
            pos: add(*p, scaled(out, 0.5 * depth)),
            normal,
            depth,
        }
    });
    points.filter(|point| point.depth > -margin).collect()
}
