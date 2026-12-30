//! The view volume of a camera (its frustum): what lies inside, how to cut a shape at its border,
//! and how the projection squeezes it into a cube.
//!
//! All functions take the view matrix of [`look_at_rh`](crate::look_at_rh), and a projection with
//! depth from -1 (near) to 1 (far): [`new_perspective`](crate::new_perspective),
//! [`new_orthographic`](crate::new_orthographic) or one [`between_lenses`]. In an orthographic view,
//! the volume is a box and w is always 1.

use crate::cg::{
    new_nonuniform_scaling, new_translation, projection_inverse, transform_point, vector3,
    vector4_from_point,
};
use crate::math3d::{Matrix4f, Vector3f, matrix4f_inverse};

/// The six walls as factors of x, y, z and w. A point is inside if every sum is at least zero.
const WALLS: [[f32; 4]; 6] = [
    [1.0, 0.0, 0.0, 1.0],
    [-1.0, 0.0, 0.0, 1.0],
    [0.0, 1.0, 0.0, 1.0],
    [0.0, -1.0, 0.0, 1.0],
    [0.0, 0.0, 1.0, 1.0],
    [0.0, 0.0, -1.0, 1.0],
];

/// A point of the world with its clip coordinates.
#[derive(Clone, Copy)]
struct Corner {
    world: [f32; 3],
    clip: [f32; 4],
}

impl Corner {
    fn new(view_projection: &Matrix4f, point: &Vector3f) -> Self {
        let world = [point.get(0), point.get(1), point.get(2)];
        let clip = view_projection * &vector4_from_point(world[0], world[1], world[2]);
        Self {
            world,
            clip: [clip.get(0), clip.get(1), clip.get(2), clip.get(3)],
        }
    }

    /// Positive on the inner side of a wall. It grows evenly along a line, even behind the eye.
    fn inside(&self, wall: &[f32; 4]) -> f32 {
        self.clip.iter().zip(wall).map(|(c, w)| c * w).sum()
    }

    /// The point at the part `t` of the way to `other`.
    fn toward(&self, other: &Self, t: f32) -> Self {
        let mix = |a: f32, b: f32| a + (b - a) * t;
        Self {
            world: std::array::from_fn(|i| mix(self.world[i], other.world[i])),
            clip: std::array::from_fn(|i| mix(self.clip[i], other.clip[i])),
        }
    }
}

/// True if the camera sees the point: `-w <= x, y, z <= w` after the matrix
/// `view_projection = projection * view`.
#[must_use]
pub fn is_in_view(view_projection: &Matrix4f, point: &Vector3f) -> bool {
    let corner = Corner::new(view_projection, point);
    WALLS.iter().all(|wall| corner.inside(wall) >= 0.0)
}

/// The part of a flat convex polygon that the camera sees, in the coordinates of the world. It is
/// empty if nothing of it is in view.
///
/// This is the algorithm of Sutherland and Hodgman (1974): one wall after the other cuts away what
/// is outside of it. It works before the division by w, so a polygon may also reach behind the eye.
#[must_use]
pub fn clip_to_view(view_projection: &Matrix4f, polygon: &[Vector3f]) -> Vec<Vector3f> {
    let corners: Vec<Corner> = polygon
        .iter()
        .map(|p| Corner::new(view_projection, p))
        .collect();
    WALLS
        .iter()
        .fold(corners, |kept, wall| cut(&kept, wall))
        .iter()
        .map(|c| vector3(c.world[0], c.world[1], c.world[2]))
        .collect()
}

/// Cuts a polygon at one wall.
fn cut(polygon: &[Corner], wall: &[f32; 4]) -> Vec<Corner> {
    let mut kept = Vec::with_capacity(polygon.len() + 1);
    for (i, corner) in polygon.iter().enumerate() {
        let next = &polygon[(i + 1) % polygon.len()];
        let (here, there) = (corner.inside(wall), next.inside(wall));
        if here >= 0.0 {
            kept.push(*corner);
        }
        if (here >= 0.0) != (there >= 0.0) {
            kept.push(corner.toward(next, here / (here - there)));
        }
    }
    kept
}

/// Where a camera sees a point: x, y and z after the division by w, and then w itself.
///
/// In the picture, x goes from -1 (left) to 1 (right) and y from -1 (bottom) to 1. The depth z goes
/// from -1 at the near plane to 1 at the far plane. With a perspective, w is the distance from the
/// eye along the line of sight, and a point behind the eye has a w below zero and no place in the
/// picture. In an orthographic view, w is 1.
#[must_use]
pub fn project_point(view_projection: &Matrix4f, point: &Vector3f) -> [f32; 4] {
    let [x, y, z, w] = Corner::new(view_projection, point).clip;
    [x / w, y / w, z / w, w]
}

/// The place in the world of a point of the cube, which is where the projection puts things after
/// the division by w. For example `(0, 0, -1)` is the middle of the near plane, and `(1, 1, 1)` the
/// upper right corner of the far plane.
#[must_use]
pub fn cube_to_world(view: &Matrix4f, projection: &Matrix4f, point: &Vector3f) -> Vector3f {
    let seen = transform_point(&projection_inverse(projection), point);
    transform_point(&matrix4f_inverse(view), &seen)
}

/// A lens between a perspective (`amount` 0) and an orthographic view (`amount` 1).
///
/// The mixture of both matrices is again a camera with a perspective, and its eye has moved back to
/// `distance / (1 - amount)` from the things at `distance`. If both matrices show those things in the
/// same size, they keep it on the whole way, because the lens zooms in while the eye moves away. At
/// the end, the eye is infinitely far away and all rays are parallel. The near and the far plane stay
/// in their places.
#[must_use]
pub fn between_lenses(
    perspective: &Matrix4f,
    orthographic: &Matrix4f,
    distance: f32,
    amount: f32,
) -> Matrix4f {
    // The w of a perspective is the distance, and that of an orthographic view is 1. The powers make
    // both count the same, and leave each matrix unchanged at its end.
    let mut out = ((1.0 - amount) * distance.powf(-amount)) * perspective;
    let share = amount * distance.powf(1.0 - amount);
    for i in 0..4 {
        for j in 0..4 {
            out.set(i, j, out.get(i, j) + share * orthographic.get(i, j));
        }
    }
    out
}

/// A matrix between the world and the cube of the projection, to show how one becomes the other.
///
/// With `amount` 0, [`transform_point`] leaves every point in its place. With 1, the frustum is a
/// cube with edges of `2 * half`, which stands at the middle of the frustum and looks the same way
/// as the camera. In between, both matrices are blended *before* the division by w. So straight
/// lines stay straight on the whole way. Points behind the eye have no place in the cube.
#[must_use]
pub fn squeeze_matrix(view: &Matrix4f, projection: &Matrix4f, amount: f32, half: f32) -> Matrix4f {
    let (near, far) = planes(projection);
    let middle = 0.5 * (near + far);
    // Out of the cube: farther away is -z for the camera, but +z in the cube.
    let stand = &new_translation(&vector3(0.0, 0.0, -middle))
        * &new_nonuniform_scaling(&vector3(half, half, -half));
    let cube = &(&(&matrix4f_inverse(view) * &stand) * projection) * view;
    let mut blend = amount * &cube;
    // With this weight, both matrices count the same in the middle of the frustum.
    let weight = projection.get(3, 3) - projection.get(3, 2) * middle;
    for i in 0..4 {
        blend.set(i, i, blend.get(i, i) + (1.0 - amount) * weight);
    }
    blend
}

/// Four numbers of a projection. They turn a distance `t` into the depth `(b - a t) / (d - c t)`.
fn depth_rule(projection: &Matrix4f) -> [f64; 4] {
    [(2, 2), (2, 3), (3, 2), (3, 3)].map(|(i, j)| f64::from(projection.get(i, j)))
}

/// Distances of the near and the far plane.
fn planes(projection: &Matrix4f) -> (f32, f32) {
    let place = |depth| distance_at(projection, depth) as f32;
    (place(-1.0), place(1.0))
}

/// The distance along the line of sight that gets a depth from -1 (near) to 1 (far).
#[must_use]
pub fn distance_at(projection: &Matrix4f, depth: f64) -> f64 {
    let [a, b, c, d] = depth_rule(projection);
    (b - d * depth) / (a - c * depth)
}

/// How far apart two surfaces must be at a distance from the eye, so that a depth buffer with
/// `bits` bits of whole numbers can tell them apart.
///
/// The steps grow with the square of w. With a perspective, that is the square of the distance. In an
/// orthographic view, all steps are equal.
#[must_use]
pub fn depth_step(projection: &Matrix4f, distance: f64, bits: u32) -> f64 {
    let [a, b, c, d] = depth_rule(projection);
    let w = d - c * distance;
    2.0 * w * w / (b * c - a * d) / f64::from(bits).exp2()
}
