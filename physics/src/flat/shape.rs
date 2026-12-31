//! Shapes of a body, and the convex parts that contacts are made of.

use super::FlatError;
use super::math::{Bounds, Place, Vec2, sin_cos, vec2};
use super::polygon::{Moments, moments, outline};
use super::region::{checked, region_parts, shape_of};
use std::f32::consts::{PI, TAU};

/// Corners of the polygon that takes the place of a circle or a capsule after a cut.
pub const ROUND_CORNERS: usize = 32;

/// One shape in the frame of its body.
#[derive(Clone, Debug, PartialEq)]
pub enum Shape {
    /// A disc.
    Circle {
        /// Center.
        center: Vec2,
        /// Radius.
        radius: f32,
    },
    /// Everything within `radius` of a segment.
    Capsule {
        /// One end of the segment.
        a: Vec2,
        /// The other end.
        b: Vec2,
        /// Radius.
        radius: f32,
    },
    /// A simple polygon. It may have corners that point inside.
    Polygon {
        /// Corners in order.
        points: Vec<Vec2>,
    },
    /// A simple polygon with holes that do not touch each other.
    Region {
        /// Corners in order.
        points: Vec<Vec2>,
        /// Corners of each hole in order.
        holes: Vec<Vec<Vec2>>,
    },
}

impl Shape {
    /// A box around the origin from its half size.
    pub fn rectangle(half: Vec2) -> Self {
        let (x, y) = (half.x, half.y);
        Self::Polygon {
            points: vec![vec2(-x, -y), vec2(x, -y), vec2(x, y), vec2(-x, y)],
        }
    }

    /// The shape with clean corners, or what is wrong with it.
    pub(super) fn checked(self) -> Result<Self, FlatError> {
        let size = |radius: f32| {
            if radius.is_finite() && radius > 0.0 {
                Ok(())
            } else {
                Err(FlatError::Empty)
            }
        };
        match self {
            Self::Circle { center, radius } => {
                size(radius)?;
                if !center.is_finite() {
                    return Err(FlatError::NotFinite("circle"));
                }
                Ok(self)
            }
            Self::Capsule { a, b, radius } => {
                size(radius)?;
                if !(a.is_finite() && b.is_finite()) {
                    return Err(FlatError::NotFinite("capsule"));
                }
                if (b - a).length() < 1e-4 * radius {
                    return Ok(Self::Circle { center: a, radius });
                }
                Ok(self)
            }
            Self::Polygon { points } => Ok(Self::Polygon {
                points: outline(&points)?,
            }),
            Self::Region { points, holes } => Ok(shape_of(checked(&points, &holes)?)),
        }
    }

    /// Area, center and second moment.
    pub fn moments(&self) -> Moments {
        match *self {
            Self::Circle { center, radius } => {
                let area = PI * radius * radius;
                Moments {
                    area,
                    center,
                    second: 0.5 * area * radius * radius,
                }
            }
            Self::Capsule { a, b, radius } => {
                let length = (b - a).length();
                let (middle, ends) = (2.0 * radius * length, PI * radius * radius);
                let bar = middle * (length * length + 4.0 * radius * radius) / 12.0;
                // A half disc has its center 4r/3π from the flat side.
                let shift = 4.0 * radius / (3.0 * PI);
                let own = 0.5 * radius * radius - shift * shift;
                let far = 0.5 * length + shift;
                Moments {
                    area: middle + ends,
                    center: a.lerp(b, 0.5),
                    second: bar + ends * (own + far * far),
                }
            }
            Self::Polygon { ref points } => moments(points),
            Self::Region {
                ref points,
                ref holes,
            } => {
                let whole = moments(points);
                let (mut area, mut second, mut shift) = (whole.area, whole.second, Vec2::ZERO);
                for own in holes.iter().map(|hole| moments(hole)) {
                    let (d, size) = (own.center - whole.center, own.area.abs());
                    area -= size;
                    second -= own.second.abs() + size * d.dot(d);
                    shift += d * -size;
                }
                shift = shift * (1.0 / area);
                Moments {
                    area,
                    center: whole.center + shift,
                    second: second - area * shift.dot(shift),
                }
            }
        }
    }

    /// Border as a polygon, without holes. A round shape gets [`ROUND_CORNERS`] corners and keeps
    /// its area.
    pub fn outline(&self) -> Vec<Vec2> {
        let (a, b) = match *self {
            Self::Circle { center, .. } => (center, center),
            Self::Capsule { a, b, .. } => (a, b),
            Self::Polygon { ref points } | Self::Region { ref points, .. } => {
                return points.clone();
            }
        };
        let length = (b - a).length();
        let n = ROUND_CORNERS as f32;
        let k = 0.5 * n * sin_cos(TAU / n).0;
        let area = self.moments().area;
        let r = ((length * length + k * area).sqrt() - length) / k;
        let along = if length > 0.0 {
            (b - a).unit()
        } else {
            vec2(1.0, 0.0)
        };
        // A capsule has the corner between its two halves twice, once at each end.
        let half = ROUND_CORNERS / 2;
        let arc = |center: Vec2, from: usize, count: usize| {
            (0..count).map(move |i| {
                let (sin, cos) = sin_cos(TAU * (from + i) as f32 / n);
                center + (along.right() * cos + along * sin) * r
            })
        };
        if length > 0.0 {
            arc(b, 0, half + 1).chain(arc(a, half, half + 1)).collect()
        } else {
            arc(a, 0, ROUND_CORNERS).collect()
        }
    }

    /// The same shape moved by `by`.
    pub fn moved(&self, by: Vec2) -> Self {
        match self {
            Self::Circle { center, radius } => Self::Circle {
                center: *center + by,
                radius: *radius,
            },
            Self::Capsule { a, b, radius } => Self::Capsule {
                a: *a + by,
                b: *b + by,
                radius: *radius,
            },
            Self::Polygon { points } => Self::Polygon {
                points: points.iter().map(|&p| p + by).collect(),
            },
            Self::Region { points, holes } => {
                let moved = |ring: &Vec<Vec2>| ring.iter().map(|&p| p + by).collect();
                Self::Region {
                    points: moved(points),
                    holes: holes.iter().map(moved).collect(),
                }
            }
        }
    }

    /// Distance from a point to the border, negative inside.
    pub fn distance(&self, p: Vec2) -> f32 {
        let to_segment = |a: Vec2, b: Vec2| {
            let e = b - a;
            let t = ((p - a).dot(e) / e.dot(e).max(1e-30)).clamp(0.0, 1.0);
            (p - a - e * t).length()
        };
        match self {
            Self::Circle { center, radius } => (p - *center).length() - radius,
            Self::Capsule { a, b, radius } => to_segment(*a, *b) - radius,
            Self::Polygon { points } | Self::Region { points, .. } => {
                let holes: &[Vec<Vec2>] = match self {
                    Self::Region { holes, .. } => holes,
                    _ => &[],
                };
                let edges = || {
                    let rings = std::iter::once(points).chain(holes);
                    rings.flat_map(|r| (0..r.len()).map(|i| (r[i], r[(i + 1) % r.len()])))
                };
                let near = edges()
                    .map(|(a, b)| to_segment(a, b))
                    .fold(f32::INFINITY, f32::min);
                let inside = edges()
                    .filter(|(a, b)| (a.y > p.y) != (b.y > p.y))
                    .filter(|(a, b)| p.x < a.x + (b.x - a.x) * (p.y - a.y) / (b.y - a.y))
                    .count()
                    % 2
                    == 1;
                if inside { -near } else { near }
            }
        }
    }

    /// Splits the shape into convex parts, seen from `center`.
    pub(super) fn parts(&self, center: Vec2) -> Vec<Part> {
        match self {
            Self::Circle { center: c, radius } => vec![Part::round(vec![*c - center], *radius)],
            Self::Capsule { a, b, radius } => {
                vec![Part::round(vec![*a - center, *b - center], *radius)]
            }
            Self::Polygon { .. } | Self::Region { .. } => {
                let rings = self.rings();
                // The corners before and after each corner on its own ring.
                let mut points: Vec<Vec2> = Vec::new();
                let mut beside: Vec<[usize; 2]> = Vec::new();
                for ring in &rings {
                    let (first, n) = (points.len(), ring.len());
                    beside.extend((0..n).map(|i| [first + (i + n - 1) % n, first + (i + 1) % n]));
                    points.extend(ring);
                }
                let normal = |i: usize, j: usize| (points[j] - points[i]).right().unit();
                region_parts(&rings)
                    .into_iter()
                    .map(|part| {
                        let m = part.len();
                        let sides = || (0..m).map(|k| (part[k], part[(k + 1) % m]));
                        let corner = |&i: &usize| {
                            let [before, after] = beside[i];
                            [normal(before, i), normal(i, after)]
                        };
                        Part {
                            points: part.iter().map(|&i| points[i] - center).collect(),
                            normals: sides().map(|(i, j)| normal(i, j)).collect(),
                            inner: sides().map(|(i, j)| beside[i][1] != j).collect(),
                            corners: part.iter().map(corner).collect(),
                            radius: 0.0,
                        }
                    })
                    .collect()
            }
        }
    }
}

/// An inner edge can lie in line with an outer one. It only wins if it is farther out than this.
pub(super) const IN_LINE: f32 = 1e-4;

/// A convex part of a body in the frame of its center of mass: all points within `radius` of the
/// polygon. One point makes a circle, two points a capsule.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// Corners counterclockwise.
    pub points: Vec<Vec2>,
    /// Unit normal of the edge from each corner to the next one.
    pub normals: Vec<Vec2>,
    /// Edges inside of the body, where two parts meet. They never touch anything.
    pub inner: Vec<bool>,
    /// Normals of the two edges of the body at each corner. Empty for round parts.
    pub(super) corners: Vec<[Vec2; 2]>,
    /// Rounding.
    pub radius: f32,
}

impl Part {
    fn round(points: Vec<Vec2>, radius: f32) -> Self {
        let normals = if let [a, b] = points[..] {
            let normal = (b - a).right().unit();
            vec![normal, -normal]
        } else {
            Vec::new()
        };
        Self {
            inner: vec![false; normals.len()],
            corners: Vec::new(),
            points,
            normals,
            radius,
        }
    }

    /// Box around the part at a place.
    pub fn bounds(&self, place: Place) -> Bounds {
        Bounds::of(self.points.iter().map(|&p| place.apply(p))).grow(self.radius)
    }

    /// Whether something can touch the corner `i` from the direction `normal`. If not, it touches
    /// an edge next to it, perhaps one of another part.
    #[inline]
    pub(super) fn corner_faces(&self, i: usize, normal: Vec2) -> bool {
        const TILT: f32 = 0.02;
        self.corners.get(i).is_none_or(|[before, after]| {
            before.cross(*after) > 0.0
                && before.cross(normal) >= -TILT
                && normal.cross(*after) >= -TILT
        })
    }

    /// Direction away from the part at a point, and the distance to it, negative inside. `None` if
    /// the point is nearer to another part of the same body.
    #[inline]
    pub(super) fn nearest(&self, p: Vec2) -> Option<(Vec2, f32)> {
        let n = self.points.len();
        if n == 1 {
            let d = p - self.points[0];
            let distance = d.length();
            let normal = if distance > 1e-9 {
                d * (1.0 / distance)
            } else {
                vec2(0.0, 1.0)
            };
            return Some((normal, distance - self.radius));
        }
        let (mut best, mut outer) = ((0, f32::NEG_INFINITY), (0, f32::NEG_INFINITY));
        for i in 0..n {
            let s = self.normals[i].dot(p - self.points[i]);
            if s > best.1 {
                best = (i, s);
            }
            if s > outer.1 && !self.inner[i] {
                outer = (i, s);
            }
        }
        if best.1 <= 0.0 {
            let normal = self.normals[outer.0];
            return outer
                .1
                .is_finite()
                .then_some((normal, outer.1 - self.radius));
        }
        if best.1 > outer.1 + IN_LINE {
            return None;
        }
        // Two edges that are almost in line are equally far away, so the neighbor may be the one
        // that faces the point.
        let along = |i: usize| {
            let (a, b) = (self.points[i], self.points[(i + 1) % n]);
            ((p - a).dot(b - a), (p - b).dot(a - b))
        };
        let i = outer.0;
        let (from_start, from_end) = along(i);
        let (corner, other) = if from_start < 0.0 {
            (i, (i + n - 1) % n)
        } else if from_end < 0.0 {
            ((i + 1) % n, (i + 1) % n)
        } else {
            return Some((self.normals[i], outer.1 - self.radius));
        };
        let (from_start, from_end) = along(other);
        if from_start >= 0.0 && from_end >= 0.0 && !self.inner[other] {
            let s = self.normals[other].dot(p - self.points[other]);
            return Some((self.normals[other], s - self.radius));
        }
        let d = p - self.points[corner];
        let distance = d.length();
        let normal = d * (1.0 / distance);
        self.corner_faces(corner, normal)
            .then_some((normal, distance - self.radius))
    }
}
