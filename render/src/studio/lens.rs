//! From the world to the picture and back.

use super::math::{
    add, dot, frame, length, look, mul, orthographic, perspective, point, scale, sub, transform,
    unit_or, Mat4, Vec3,
};
use super::types::Eye;

/// An [`Eye`] with the size of its picture. Pixels count from the upper left corner.
#[derive(Clone, Copy, Debug)]
pub struct Lens {
    pub(super) position: Vec3,
    pub(super) forward: Vec3,
    pub(super) right: Vec3,
    pub(super) up: Vec3,
    pub(super) orthographic: bool,
    /// Half width and height, at distance 1 with perspective.
    pub(super) half: [f32; 2],
    pub(super) near: f32,
    pub(super) far: f32,
    /// Distance to the target.
    pub(super) focus: f32,
    pub(super) size: [f32; 2],
    pub(super) view: Mat4,
    pub(super) view_projection: Mat4,
}

impl Lens {
    /// Prepares the matrices for a picture of `width` times `height` pixels.
    #[must_use]
    pub fn new(eye: &Eye, width: f32, height: f32) -> Self {
        let path = sub(eye.target, eye.position);
        let forward = unit_or(path, [0.0, 0.0, -1.0]);
        let (right, up) = frame(forward, eye.up);
        let size = [width.max(1.0), height.max(1.0)];
        let tall = if eye.orthographic {
            0.5 * eye.height.abs().max(1e-6)
        } else {
            (0.5 * eye.height.clamp(1e-3, 3.1)).tan()
        };
        let half = [tall * size[0] / size[1], tall];
        let near = if eye.orthographic {
            eye.near
        } else {
            eye.near.max(1e-4)
        };
        let far = eye.far.max(near + near.abs().max(1e-3));
        let view = look(eye.position, forward, right, up);
        let projection = if eye.orthographic {
            orthographic(half, near, far)
        } else {
            perspective(half, near, far)
        };
        let focus = if eye.orthographic {
            eye.height.abs()
        } else {
            length(path)
        };
        Self {
            position: eye.position,
            forward,
            right,
            up,
            orthographic: eye.orthographic,
            half,
            near,
            far,
            focus: focus.max(1e-3),
            size,
            view,
            view_projection: mul(&projection, &view),
        }
    }

    /// Unit direction to the right of the picture.
    #[must_use]
    pub fn right(&self) -> [f32; 3] {
        self.right
    }

    /// Unit direction to the top of the picture.
    #[must_use]
    pub fn up(&self) -> [f32; 3] {
        self.up
    }

    /// Unit direction into the picture.
    #[must_use]
    pub fn forward(&self) -> [f32; 3] {
        self.forward
    }

    /// Unit direction from a point in the world to the eye.
    #[must_use]
    pub fn eye_direction(&self, world: [f32; 3]) -> [f32; 3] {
        let back = scale(self.forward, -1.0);
        if self.orthographic {
            back
        } else {
            unit_or(sub(self.position, world), back)
        }
    }

    /// Start and unit direction of the ray through a pixel.
    #[must_use]
    pub fn ray(&self, x: f32, y: f32) -> ([f32; 3], [f32; 3]) {
        let across = (2.0 * x / self.size[0] - 1.0) * self.half[0];
        let above = (1.0 - 2.0 * y / self.size[1]) * self.half[1];
        let offset = add(scale(self.right, across), scale(self.up, above));
        if self.orthographic {
            let start = add(self.position, scale(self.forward, self.near));
            (add(start, offset), self.forward)
        } else {
            let direction = unit_or(add(self.forward, offset), self.forward);
            (self.position, direction)
        }
    }

    /// Pixel of a point in the world, if it is in front of the eye.
    #[must_use]
    pub fn project(&self, world: [f32; 3]) -> Option<[f32; 2]> {
        let clip = transform(&self.view_projection, point(world));
        (clip[3] > 1e-6).then(|| {
            [
                (clip[0] / clip[3] + 1.0) * 0.5 * self.size[0],
                (1.0 - clip[1] / clip[3]) * 0.5 * self.size[1],
            ]
        })
    }

    /// Meters per pixel at a point, to draw things that keep their size on the screen.
    #[must_use]
    pub fn pixel_size(&self, world: [f32; 3]) -> f32 {
        let pixel = 2.0 * self.half[1] / self.size[1];
        if self.orthographic {
            pixel
        } else {
            pixel * dot(sub(world, self.position), self.forward).max(self.near)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pixel_and_its_ray_meet_again() {
        for orthographic in [false, true] {
            let eye = Eye {
                position: [3.0, 2.0, 5.0],
                target: [0.0, 0.5, 0.0],
                up: [0.0, 1.0, 0.0],
                height: if orthographic { 4.0 } else { 0.8 },
                orthographic,
                near: 0.1,
                far: 100.0,
            };
            let lens = Lens::new(&eye, 640.0, 400.0);
            let (start, direction) = lens.ray(123.0, 321.0);
            let pixel = lens.project(add(start, scale(direction, 4.0))).unwrap();
            assert!((pixel[0] - 123.0).abs() < 0.05 && (pixel[1] - 321.0).abs() < 0.05);
        }
    }
}
