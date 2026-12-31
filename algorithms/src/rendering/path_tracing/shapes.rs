//! Balls, blocks and flat pieces, and where a ray hits them.

use super::{NEAR, Ray};
use crate::rendering::vector::{Vec3, vec3};
use crate::statistic::Pcg32;
use std::f64::consts::{PI, TAU};

/// A ball, a block or a flat piece.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Shape {
    /// All points at one distance from the center.
    Sphere {
        /// The center.
        center: Vec3,
        /// The distance from the center.
        radius: f64,
    },
    /// A box with its sides along the three axes.
    Block {
        /// The center.
        center: Vec3,
        /// Half of the width, the height and the depth.
        half: Vec3,
    },
    /// A parallelogram. Make it with [`Shape::quad`].
    Quad(Quad),
    /// The wall of an upright pipe: open at both ends, and too thin to have an inside.
    Tube {
        /// The center.
        center: Vec3,
        /// The distance from the axis.
        radius: f64,
        /// Half of the height.
        half: f64,
    },
}

/// A parallelogram, prepared for fast tests against rays.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quad {
    corner: Vec3,
    sides: [Vec3; 2],
    normal: Vec3,
    area: f64,
    /// The dot products with these two vectors give the place along each side, from 0 to 1.
    measures: [Vec3; 2],
}

/// The two distances at which a line goes into a block and out again, or nothing if it misses.
fn through_block(to_center: Vec3, half: Vec3, direction: Vec3) -> Option<[f64; 2]> {
    let [mut near, mut far] = [f64::NEG_INFINITY, f64::INFINITY];
    let along = |way: f64, size: f64, step: f64| [(way - size) / step, (way + size) / step];
    for [a, b] in [
        along(to_center.x, half.x, direction.x),
        along(to_center.y, half.y, direction.y),
        along(to_center.z, half.z, direction.z),
    ] {
        // If the line runs along these two sides, both are infinite: with different signs when it
        // is between them, and with the same sign when it is not.
        near = near.max(a.min(b));
        far = far.min(a.max(b));
    }
    (near <= far).then_some([near, far])
}

impl Shape {
    /// The parallelogram with the corners `corner`, `corner + u`, `corner + u + v` and
    /// `corner + v`. Its front is the side from which these four run counterclockwise.
    #[must_use]
    pub fn quad(corner: Vec3, u: Vec3, v: Vec3) -> Self {
        let cross = u.cross(v);
        let square = cross.dot(cross);
        Self::Quad(Quad {
            corner,
            sides: [u, v],
            normal: cross.unit(),
            area: square.sqrt(),
            measures: [
                v.cross(cross) * (1.0 / square),
                cross.cross(u) * (1.0 / square),
            ],
        })
    }

    /// The four corners of a parallelogram, or nothing for other shapes.
    #[must_use]
    pub fn corners(&self) -> Option<[Vec3; 4]> {
        let Self::Quad(q) = self else { return None };
        let [u, v] = q.sides;
        Some([q.corner, q.corner + u, q.corner + u + v, q.corner + v])
    }

    /// True if the shape has an inside, which a material can fill.
    #[inline]
    #[must_use]
    pub fn is_solid(&self) -> bool {
        !matches!(self, Self::Quad(_) | Self::Tube { .. })
    }

    /// How far the ray flies until it hits the shape, if that is less than `limit`.
    #[inline]
    #[must_use]
    pub fn hit(&self, ray: &Ray, limit: f64) -> Option<f64> {
        let ahead = |t: f64| t > NEAR && t < limit;
        let first_ahead = |[near, far]: [f64; 2]| {
            if ahead(near) {
                Some(near)
            } else {
                ahead(far).then_some(far)
            }
        };
        match self {
            Self::Sphere { center, radius } => {
                let to_center = *center - ray.origin;
                let middle = to_center.dot(ray.direction);
                let square = middle * middle - to_center.dot(to_center) + radius * radius;
                if square < 0.0 {
                    return None;
                }
                let half = square.sqrt();
                first_ahead([middle - half, middle + half])
            }
            Self::Block { center, half } => {
                through_block(*center - ray.origin, *half, ray.direction).and_then(first_ahead)
            }
            Self::Quad(q) => {
                let t = (q.corner - ray.origin).dot(q.normal) / ray.direction.dot(q.normal);
                if !ahead(t) {
                    return None;
                }
                let place = ray.origin + ray.direction * t - q.corner;
                let on_it = |m: Vec3| (0.0..=1.0).contains(&place.dot(m));
                (on_it(q.measures[0]) && on_it(q.measures[1])).then_some(t)
            }
            Self::Tube {
                center,
                radius,
                half,
            } => {
                let (way, step) = (*center - ray.origin, ray.direction);
                // Seen from above, the pipe is a circle.
                let across = step.x * step.x + step.z * step.z;
                let middle = (way.x * step.x + way.z * step.z) / across;
                let inside = (radius * radius - way.x * way.x - way.z * way.z) / across;
                let square = middle * middle + inside;
                // A ray along the axis gives no number here, and it misses the wall.
                if square.is_nan() || square < 0.0 {
                    return None;
                }
                let root = square.sqrt();
                let on_it = |t: f64| (step.y * t - way.y).abs() <= *half;
                [middle - root, middle + root]
                    .into_iter()
                    .find(|&t| ahead(t) && on_it(t))
            }
        }
    }

    /// The direction away from the front or the outside at a point of the shape.
    #[inline]
    #[must_use]
    pub fn normal(&self, point: Vec3) -> Vec3 {
        match self {
            Self::Sphere { center, radius } => (point - *center) * (1.0 / radius),
            Self::Block { center, half } => {
                // The point belongs to the side that it has reached along its axis.
                let way = point - *center;
                let (x, y, z) = (way.x / half.x, way.y / half.y, way.z / half.z);
                if x.abs() >= y.abs().max(z.abs()) {
                    vec3(x.signum(), 0.0, 0.0)
                } else if y.abs() >= z.abs() {
                    vec3(0.0, y.signum(), 0.0)
                } else {
                    vec3(0.0, 0.0, z.signum())
                }
            }
            Self::Quad(q) => q.normal,
            Self::Tube { center, radius, .. } => {
                let way = (point - *center) * (1.0 / radius);
                vec3(way.x, 0.0, way.z)
            }
        }
    }

    /// The area of the surface.
    #[must_use]
    pub fn area(&self) -> f64 {
        match self {
            Self::Sphere { radius, .. } => 4.0 * PI * radius * radius,
            Self::Block { half, .. } => 8.0 * (half.x * half.y + half.y * half.z + half.z * half.x),
            Self::Quad(q) => q.area,
            Self::Tube { radius, half, .. } => 4.0 * PI * radius * half,
        }
    }

    /// A random point, where every piece of the surface is equally likely.
    #[must_use]
    pub fn random_point(&self, random: &mut Pcg32) -> Vec3 {
        let (a, b) = (random.unit(), random.unit());
        match self {
            Self::Sphere { center, radius } => {
                let height = 1.0 - 2.0 * a;
                let around = (1.0 - height * height).max(0.0).sqrt();
                let (sin, cos) = (TAU * b).sin_cos();
                *center + vec3(around * cos, around * sin, height) * *radius
            }
            Self::Block { center, half } => {
                let side = if random.below(2) == 0 { -1.0 } else { 1.0 };
                let (a, b) = (2.0 * a - 1.0, 2.0 * b - 1.0);
                // One of the three pairs of sides, by its area.
                let [x, y, z] = [half.y * half.z, half.z * half.x, half.x * half.y];
                let place = random.unit() * (x + y + z);
                let on_side = if place < x {
                    vec3(side, a, b)
                } else if place < x + y {
                    vec3(a, side, b)
                } else {
                    vec3(a, b, side)
                };
                *center + on_side * *half
            }
            Self::Quad(q) => q.corner + q.sides[0] * a + q.sides[1] * b,
            Self::Tube {
                center,
                radius,
                half,
            } => {
                let (sin, cos) = (TAU * a).sin_cos();
                *center + vec3(radius * cos, (2.0 * b - 1.0) * half, radius * sin)
            }
        }
    }

    /// A ball around the shape: its center and its radius.
    #[must_use]
    pub fn surrounding_ball(&self) -> (Vec3, f64) {
        match self {
            Self::Sphere { center, radius } => (*center, *radius),
            Self::Block { center, half } => (*center, half.length()),
            Self::Quad(q) => {
                let [u, v] = q.sides;
                let far = (u + v).length().max((u - v).length());
                (q.corner + (u + v) * 0.5, 0.5 * far)
            }
            Self::Tube {
                center,
                radius,
                half,
            } => (*center, radius.hypot(*half)),
        }
    }

    /// A random point of the shape to aim at from another point, and the chance of that direction
    /// per solid angle.
    ///
    /// From outside, a ball is a round spot, and each direction into the spot is equally likely. So
    /// no try is lost on the back of the ball. For other shapes, each piece of the surface is
    /// equally likely.
    #[must_use]
    pub fn aim(&self, from: Vec3, random: &mut Pcg32) -> (Vec3, f64) {
        if let Self::Sphere { center, radius } = self
            && let Some(spot) = Spot::of(*center - from, *radius)
        {
            let to_center = *center - from;
            let direction = spot.pick(random);
            let middle = to_center.dot(direction);
            let square = middle * middle - to_center.dot(to_center) + radius * radius;
            let point = from + direction * (middle - square.max(0.0).sqrt());
            return (point, spot.chance());
        }
        let point = self.random_point(random);
        (point, self.chance_to_aim(from, point))
    }

    /// The chance per solid angle that [`Shape::aim`] picks the direction to a point that it can
    /// see.
    #[must_use]
    pub fn chance_to_aim(&self, from: Vec3, point: Vec3) -> f64 {
        if let Self::Sphere { center, radius } = self
            && let Some(spot) = Spot::of(*center - from, *radius)
        {
            return spot.chance();
        }
        let way = point - from;
        let square = way.dot(way);
        // A small piece of the surface fills cos / distance² of the view.
        let cos = self.normal(point).dot(way).abs() / square.sqrt();
        square / (cos * self.area())
    }
}

/// All directions in which a ball is, seen from outside.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Spot {
    /// The direction to the middle, with length 1.
    middle: Vec3,
    /// 1 minus the cosine of the angle between the middle and the edge.
    size: f64,
}

impl Spot {
    /// Nothing if the point is inside of the ball.
    pub(crate) fn of(to_center: Vec3, radius: f64) -> Option<Self> {
        let square = to_center.dot(to_center);
        let sin_square = radius * radius / square;
        (sin_square < 1.0).then(|| Self {
            middle: to_center * (1.0 / square.sqrt()),
            // The same as 1 − cos, but exact for tiny spots.
            size: sin_square / (1.0 + (1.0 - sin_square).sqrt()),
        })
    }

    /// The chance of each direction per solid angle, if all are equally likely.
    pub(crate) fn chance(&self) -> f64 {
        1.0 / (TAU * self.size)
    }

    /// True if a direction of length 1 goes into the spot.
    pub(crate) fn contains(&self, direction: Vec3) -> bool {
        direction.dot(self.middle) >= 1.0 - self.size
    }

    /// A random direction into the spot, all equally likely.
    pub(crate) fn pick(&self, random: &mut Pcg32) -> Vec3 {
        let away = random.unit() * self.size;
        let radius = (away * (2.0 - away)).sqrt();
        let (sin, cos) = (TAU * random.unit()).sin_cos();
        let (a, b) = self.middle.frame();
        a * (radius * cos) + b * (radius * sin) + self.middle * (1.0 - away)
    }
}
