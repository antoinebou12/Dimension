//! Decals: pictures that are put on a finished surface, such as a bullet hole, a sticker or paint.
//!
//! The surface needs no texture coordinates for that. A [`Decal`] is a box in the scene, and it
//! works like a slide projector: a point of the surface inside of the box gets the color of the
//! picture straight above it. There are two ways to draw it, and both use the same box:
//!
//! - **Projected**: for every pixel, [`Decal::project`] moves the point of the surface into the box
//!   and reads the picture there. The mesh does not matter, so this fits into a shader.
//! - **Clipped mesh**: [`Decal::patch`] cuts the triangles of the surface at the six sides of the
//!   box, once, and the pieces are drawn a little above the surface.
//!
//! On a side that is steep for the projector, the picture gets smeared, by [`stretch`]. That is why
//! a decal [`Fade`]s away with the angle.
//!
//! Sutherland and Hodgman, *Reentrant Polygon Clipping*, 1974.

use super::vector::{Vec3, vec3};
use crate::images::noise::{layers, smooth_step};
use std::f64::consts::{FRAC_PI_2, TAU};

/// Where a decal gets weaker, so that it does not end with a hard edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fade {
    /// Up to this angle between the surface and the decal, nothing is lost. In radians.
    pub full: f64,
    /// From this angle on, nothing is left. A right angle is the most that makes sense.
    pub gone: f64,
    /// The part of the depth, from 0 to 1, over which both ends of the box fade.
    pub ends: f64,
}

impl Fade {
    /// The whole picture on every surface that faces the decal at all, up to the ends of the box.
    pub const NONE: Self = Self {
        full: FRAC_PI_2,
        gone: FRAC_PI_2,
        ends: 0.0,
    };
}

/// A picture that shines through a box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Decal {
    /// The middle of the box, which is a point of the surface.
    pub center: Vec3,
    /// To the right and up in the picture, and out of the surface. All with length 1, and at right
    /// angles to each other.
    pub axes: [Vec3; 3],
    /// Half of the width, of the height and of the depth.
    pub half: [f64; 3],
    /// Where it gets weaker.
    pub fade: Fade,
}

/// What a point of the surface gets from a decal.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Print {
    /// The place in the picture, from 0 at the left edge to 1 at the right one.
    pub u: f64,
    /// The place in the picture, from 0 at the lower edge to 1 at the upper one.
    pub v: f64,
    /// How much of the picture is left after the fade, from 0 to 1.
    pub strength: f64,
}

/// A corner of a clipped triangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    /// The place in the box, from −1 to 1 along each axis.
    pub place: [f64; 3],
    /// How much of each corner of the whole triangle is in it. The sum is 1.
    pub weights: [f64; 3],
}

impl Corner {
    /// The corner at a part `t` of the way to another one.
    fn toward(&self, other: &Self, t: f64) -> Self {
        let mix = |a: [f64; 3], b: [f64; 3]| std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t);
        Self {
            place: mix(self.place, other.place),
            weights: mix(self.weights, other.weights),
        }
    }
}

/// The part of a surface that is inside of the box, ready to be drawn above it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Patch {
    /// The corners of all pieces.
    pub points: Vec<Vec3>,
    /// The normal of the surface at each corner.
    pub normals: Vec<Vec3>,
    /// The place of each corner in the box, from −1 to 1 along each axis.
    pub places: Vec<[f64; 3]>,
    /// Three corners for each triangle.
    pub triangles: Vec<[usize; 3]>,
    /// The triangles of the surface that are in the box at least in part.
    pub touched: usize,
}

impl Decal {
    /// Puts a decal on a point of a surface. `normal` has length 1, `up` is about where the upper
    /// edge of the picture goes, and `size` is the width, the height and the depth of the box.
    /// `up` must not be parallel to the normal, see [`upright`].
    #[must_use]
    pub fn new(point: Vec3, normal: Vec3, up: Vec3, size: [f64; 3], fade: Fade) -> Self {
        let right = up.cross(normal).unit();
        Self {
            center: point,
            axes: [right, normal.cross(right), normal],
            half: size.map(|s| 0.5 * s),
            fade,
        }
    }

    /// The same decal, turned counterclockwise around its middle.
    #[must_use]
    pub fn turned(mut self, angle: f64) -> Self {
        let (sin, cos) = angle.sin_cos();
        let [right, up, out] = self.axes;
        self.axes = [right * cos + up * sin, up * cos - right * sin, out];
        self
    }

    /// The place of a point in the box: from −1 to 1 along each axis, and more outside.
    #[inline]
    #[must_use]
    pub fn local(&self, point: Vec3) -> [f64; 3] {
        let way = point - self.center;
        std::array::from_fn(|i| way.dot(self.axes[i]) / self.half[i])
    }

    /// How much of the picture is left at a height in the box (−1 to 1) on a surface with this
    /// normal of length 1. Surfaces that face away get nothing.
    #[inline]
    #[must_use]
    pub fn strength(&self, height: f64, normal: Vec3) -> f64 {
        let facing = normal.dot(self.axes[2]);
        let (full, gone) = (self.fade.full.cos(), self.fade.gone.cos());
        if facing <= gone.max(1e-9) {
            return 0.0;
        }
        let by_angle = ramp(facing - gone, full - gone);
        by_angle * ramp(1.0 - height.abs(), self.fade.ends)
    }

    /// What a point of the surface gets, or nothing if it is outside of the box or faces away.
    ///
    /// # Examples
    ///
    /// ```
    /// use algorithms::rendering::decals::{Decal, Fade};
    /// use algorithms::rendering::vector::vec3;
    ///
    /// // A picture of 2 by 1 on a wall that faces z.
    /// let (wall, up) = (vec3(0.0, 0.0, 1.0), vec3(0.0, 1.0, 0.0));
    /// let decal = Decal::new(vec3(5.0, 3.0, 0.0), wall, up, [2.0, 1.0, 0.4], Fade::NONE);
    /// let print = decal.project(vec3(5.5, 3.0, 0.0), wall).unwrap();
    /// assert_eq!((print.u, print.v, print.strength), (0.75, 0.5, 1.0));
    /// assert_eq!(decal.project(vec3(6.5, 3.0, 0.0), wall), None);
    /// ```
    #[inline]
    #[must_use]
    pub fn project(&self, point: Vec3, normal: Vec3) -> Option<Print> {
        let place = self.local(point);
        if place.iter().any(|p| p.abs() > 1.0) {
            return None;
        }
        let strength = self.strength(place[2], normal);
        (strength > 0.0).then_some(Print {
            u: 0.5 + 0.5 * place[0],
            v: 0.5 + 0.5 * place[1],
            strength,
        })
    }

    /// The part of a triangle that is inside of the box, as a polygon with up to nine corners.
    ///
    /// Every side of the box cuts off what is beyond it (Sutherland and Hodgman).
    #[must_use]
    pub fn clip(&self, triangle: [Vec3; 3]) -> Vec<Corner> {
        let mut polygon: Vec<Corner> = (0..3)
            .map(|i| Corner {
                place: self.local(triangle[i]),
                weights: std::array::from_fn(|k| if k == i { 1.0 } else { 0.0 }),
            })
            .collect();
        for axis in 0..3 {
            for side in [-1.0, 1.0] {
                polygon = cut(&polygon, |corner| 1.0 - side * corner.place[axis]);
            }
        }
        polygon
    }

    /// Cuts out the part of a mesh that the decal covers, and lifts it by `lift` along the normals.
    ///
    /// Without the lift, the patch and the surface are at the same depth, and rounding decides at
    /// each pixel which one is in front.
    ///
    /// # Panics
    ///
    /// If a triangle has a number that is not a corner, or if there is not one normal per point.
    #[must_use]
    pub fn patch(
        &self,
        points: &[Vec3],
        normals: &[Vec3],
        triangles: &[[usize; 3]],
        lift: f64,
    ) -> Patch {
        assert_eq!(points.len(), normals.len(), "one normal for each point");
        let mut patch = Patch::default();
        let least = self.fade.gone.cos().max(1e-9);
        for triangle in triangles {
            let bent = triangle.map(|i| normals[i]);
            if bent.iter().all(|n| n.dot(self.axes[2]) <= least) {
                continue;
            }
            let corners = triangle.map(|i| points[i]);
            let polygon = self.clip(corners);
            if polygon.len() < 3 {
                continue;
            }
            let first = patch.points.len();
            for corner in &polygon {
                let normal = blend(corner.weights, bent).unit();
                patch
                    .points
                    .push(blend(corner.weights, corners) + normal * lift);
                patch.normals.push(normal);
                patch.places.push(corner.place);
            }
            // The polygon has no dents, so triangles around its first corner fill it.
            patch
                .triangles
                .extend((2..polygon.len()).map(|i| [first, first + i - 1, first + i]));
            patch.touched += 1;
        }
        patch
    }

    /// The eight corners of the box. Bits 0, 1 and 2 of a number tell the side along each axis.
    #[must_use]
    pub fn corners(&self) -> [Vec3; 8] {
        std::array::from_fn(|i| {
            (0..3).fold(self.center, |at, axis| {
                let side = if i >> axis & 1 == 1 { 1.0 } else { -1.0 };
                at + self.axes[axis] * (side * self.half[axis])
            })
        })
    }
}

impl Patch {
    /// The area of all pieces.
    #[must_use]
    pub fn area(&self) -> f64 {
        let area = |t: &[usize; 3]| {
            let [a, b, c] = t.map(|i| self.points[i]);
            0.5 * (b - a).cross(c - a).length()
        };
        self.triangles.iter().map(area).sum()
    }
}

/// How many times longer the picture gets on a surface that is turned away by this angle, in the
/// direction of the turn. It has no limit at a right angle.
#[inline]
#[must_use]
pub fn stretch(normal: Vec3, out: Vec3) -> f64 {
    1.0 / normal.dot(out).max(0.0)
}

/// A direction for the upper edge of a decal: up on walls, and away from the reader on floors.
#[inline]
#[must_use]
pub fn upright(normal: Vec3) -> Vec3 {
    if normal.y.abs() < 0.98 {
        vec3(0.0, 1.0, 0.0)
    } else {
        vec3(0.0, 0.0, -1.0)
    }
}

/// Keeps the part of a polygon where `inside` is not negative. It must be linear in the place.
fn cut(polygon: &[Corner], inside: impl Fn(&Corner) -> f64) -> Vec<Corner> {
    let mut kept = Vec::with_capacity(polygon.len() + 1);
    for (i, b) in polygon.iter().enumerate() {
        let a = &polygon[(i + polygon.len() - 1) % polygon.len()];
        let (from, to) = (inside(a), inside(b));
        if (from < 0.0) != (to < 0.0) {
            // The side of the polygon crosses the border here.
            let t = from / (from - to);
            kept.push(a.toward(b, t));
        }
        if to >= 0.0 {
            kept.push(*b);
        }
    }
    kept
}

/// From 0 at 0 to 1 at `width`, without a bend at the ends. A width of 0 is a step.
#[inline]
fn ramp(value: f64, width: f64) -> f64 {
    if value >= width {
        1.0
    } else {
        smooth((value / width).max(0.0))
    }
}

#[inline]
fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn blend(weights: [f64; 3], values: [Vec3; 3]) -> Vec3 {
    values[0] * weights[0] + values[1] * weights[1] + values[2] * weights[2]
}

/// Pictures for decals, made of formulas alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    /// A dark hole in a crater, with cracks around it.
    BulletHole,
    /// A round sticker with a cube on it.
    Sticker,
    /// A splash of paint with drops around it.
    Splash,
    /// Even squares, to see how the picture gets stretched.
    Squares,
}

/// All pictures, in the order in which they are declared.
pub const PICTURES: [Picture; 4] = [
    Picture::BulletHole,
    Picture::Sticker,
    Picture::Splash,
    Picture::Squares,
];

impl Picture {
    /// Red, green, blue and opacity at a place from 0 to 1, with (0, 0) at the lower left.
    #[must_use]
    pub fn color(self, u: f64, v: f64) -> [f64; 4] {
        let (x, y) = (2.0 * u - 1.0, 2.0 * v - 1.0);
        match self {
            Self::BulletHole => bullet_hole(x, y),
            Self::Sticker => sticker(x, y),
            Self::Splash => splash(x, y),
            Self::Squares => squares(x, y),
        }
    }

    /// The picture as `side` × `side` pixels in RGBA, row by row from the bottom.
    ///
    /// The colors are multiplied by the opacity. Only then can a graphics card average pixels
    /// without a dark or a bright edge around the picture.
    #[must_use]
    pub fn pixels(self, side: usize) -> Vec<u8> {
        /// Points along each side of a pixel, for smooth edges.
        const FINE: usize = 3;
        let mut bytes = Vec::with_capacity(4 * side * side);
        let place = |pixel: usize, part: usize| {
            (pixel as f64 + (part as f64 + 0.5) / FINE as f64) / side as f64
        };
        for (row, column) in (0..side).flat_map(|r| (0..side).map(move |c| (r, c))) {
            let mut sum = [0.0; 4];
            for (j, i) in (0..FINE).flat_map(|j| (0..FINE).map(move |i| (j, i))) {
                let [r, g, b, a] = self.color(place(column, i), place(row, j));
                // A highlight can be brighter than white, but a pixel cannot.
                let [r, g, b] = [r, g, b].map(|c| c.min(1.0));
                for (total, value) in sum.iter_mut().zip([r * a, g * a, b * a, a]) {
                    *total += value / (FINE * FINE) as f64;
                }
            }
            bytes.extend(sum.map(|value| (255.0 * value.clamp(0.0, 1.0) + 0.5) as u8));
        }
        bytes
    }
}

/// Puts a color with an opacity over another one.
fn over([r, g, b, a]: [f64; 4], below: [f64; 4]) -> [f64; 4] {
    let total = a + below[3] * (1.0 - a);
    if total <= 0.0 {
        return [0.0; 4];
    }
    let mixed = |top: f64, low: f64| (top * a + low * below[3] * (1.0 - a)) / total;
    [
        mixed(r, below[0]),
        mixed(g, below[1]),
        mixed(b, below[2]),
        total,
    ]
}

/// 1 below `from`, 0 above `to`, and smooth in between.
fn falling(value: f64, from: f64, to: f64) -> f64 {
    1.0 - smooth_step(((value - from) / (to - from)).clamp(0.0, 1.0))
}

fn bullet_hole(x: f64, y: f64) -> [f64; 4] {
    let far = x.hypot(y);
    let angle = y.atan2(x);
    // The edge is broken, not round.
    let rough = layers(3.0 * x + 7.0, 3.0 * y + 3.0, 5, 4, 0.55);
    let r = far * (1.0 + 0.35 * rough);
    let soot = [0.13, 0.11, 0.10, 0.62 * falling(r, 0.16, 0.62)];
    // The crater is lit from the upper left, so its lower right wall is bright.
    let slope = falling((r - 0.27).abs(), 0.0, 0.1);
    let light = 0.62 + 0.3 * slope * (x - y) / (far + 1e-6) + 0.25 * rough;
    let crater = [
        light,
        0.96 * light,
        0.9 * light,
        0.95 * falling(r, 0.33, 0.37),
    ];
    let hole = [0.03, 0.03, 0.035, falling(r, 0.17, 0.22)];
    let cracks = (0..7).fold(0.0_f64, |most, i| {
        let i = f64::from(i);
        let way = TAU * (i + 0.6 * (3.7 * i).sin()) / 7.0 + 0.25 * (9.0 * far + i).sin() * far;
        let reach = 0.6 + 0.36 * (2.3 * i + 1.0).sin().abs();
        let side = far * (angle - way).sin();
        let ahead = (angle - way).cos() > 0.0;
        let width = 0.022 * (1.0 - far / reach).max(0.0) + 0.002;
        if ahead && far < reach && far > 0.2 {
            most.max(falling(side.abs(), 0.4 * width, 1.4 * width))
        } else {
            most
        }
    });
    let crack = [0.07, 0.06, 0.06, 0.85 * cracks];
    over(hole, over(crater, over(crack, soot)))
}

fn sticker(x: f64, y: f64) -> [f64; 4] {
    let far = x.hypot(y);
    if far > 0.94 {
        return [0.0; 4];
    }
    if far > 0.8 {
        return [0.98, 0.98, 0.97, 1.0];
    }
    // Seen along a diagonal, a cube is a hexagon with three equal faces.
    let (x, y) = (x / 0.58, y / 0.58);
    let sides = [x, 0.5 * x + 0.866 * y, 0.5 * x - 0.866 * y];
    if sides.iter().any(|side| side.abs() > 0.866) {
        return [0.12, 0.35, 0.78, 1.0];
    }
    // The three edges in front meet in the middle: one goes down, and two around the top face.
    let above = y - 0.577 * x.abs();
    let edge = if y < 0.0 {
        x.abs()
    } else {
        0.866 * above.abs()
    };
    if edge < 0.03 {
        [0.98, 0.98, 0.97, 1.0]
    } else if above > 0.0 {
        [1.0, 0.83, 0.36, 1.0]
    } else if x < 0.0 {
        [0.96, 0.58, 0.2, 1.0]
    } else {
        [0.85, 0.36, 0.17, 1.0]
    }
}

fn splash(x: f64, y: f64) -> [f64; 4] {
    let far = x.hypot(y);
    let angle = y.atan2(x);
    // Long arms where a wave around the circle is high.
    let arms = (0..5).fold(0.0, |sum, i| {
        let i = f64::from(i);
        sum + (0.5 + 0.5 * ((3.0 + 2.0 * i) * angle + 1.7 * i * i).cos()).powi(6)
            * (0.34 - 0.05 * i)
    });
    let rim = 0.36 + arms.min(0.46) + 0.05 * layers(4.0 * x, 4.0 * y, 11, 3, 0.5);
    let mut body = falling(far / rim, 0.93, 1.0);
    let mut depth = 1.0 - far / rim;
    for i in 0..18 {
        let i = f64::from(i);
        let way = 2.399_963_229_728_653 * i + 0.4 * (5.1 * i).sin();
        let out = 0.56 + 0.34 * (0.5 + 0.5 * (7.3 * i).sin());
        let size = 0.022 + 0.045 * (0.5 + 0.5 * (3.9 * i + 1.0).cos()).powi(2);
        // Drops are longer in the direction in which they flew.
        let (sin, cos) = way.sin_cos();
        let along = (x * cos + y * sin - out) / 1.6;
        let across = y * cos - x * sin;
        let near = along.hypot(across) / size;
        body = body.max(falling(near, 0.85, 1.0));
        depth = depth.max(1.0 - near);
    }
    // Thick in the middle and thin at the edge, with a wet highlight toward the light.
    let shine = falling((x + 0.16).hypot(y - 0.2) / 0.3, 0.0, 1.0) * 0.28;
    let tone = 0.72 + 0.28 * depth.clamp(0.0, 0.35) / 0.35;
    [
        0.93 * tone + shine,
        0.16 * tone + shine,
        0.33 * tone + shine,
        0.97 * body,
    ]
}

fn squares(x: f64, y: f64) -> [f64; 4] {
    if x.abs().max(y.abs()) > 0.92 {
        return [0.1, 0.13, 0.2, 1.0];
    }
    let cell = |t: f64| (4.0 * (t / 0.92 + 1.0)).floor() as i64;
    if (cell(x) + cell(y)).rem_euclid(2) == 0 {
        [0.96, 0.97, 0.99, 1.0]
    } else if cell(x) < 4 {
        [0.05, 0.55, 0.65, 1.0]
    } else {
        [0.9, 0.38, 0.16, 1.0]
    }
}
