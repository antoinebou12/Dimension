//! Draws flat shapes whose size is in pixels, for handles and symbols.

use super::handles::view_at;
use super::math::{Vec3, add, beside, cross, dot, scale, sub, unit};
use crate::space::Drawing;
use render::studio::{Lens, OverlayVertex};
use std::f32::consts::TAU;

pub struct Pen<'a> {
    lens: &'a Lens,
    out: &'a mut Drawing,
    /// Meters per pixel at the place of the pen.
    pub pixel: f32,
    view: Vec3,
}

impl<'a> Pen<'a> {
    pub fn new(lens: &'a Lens, at: Vec3, out: &'a mut Drawing) -> Self {
        Self {
            lens,
            out,
            pixel: lens.pixel_size(at),
            view: view_at(lens, at),
        }
    }

    pub fn line(&mut self, a: Vec3, b: Vec3, color: Vec3, alpha: f32) {
        self.out
            .lines_on_top
            .extend([a, b].map(|p| dot_of(p, color, alpha)));
    }

    pub fn triangle(&mut self, corners: [Vec3; 3], color: Vec3, alpha: f32) {
        let corners = corners.map(|p| dot_of(p, color, alpha));
        self.out.triangles_on_top.extend(corners);
    }

    pub fn quad(&mut self, [a, b, c, d]: [Vec3; 4], color: Vec3, alpha: f32) {
        self.triangle([a, b, c], color, alpha);
        self.triangle([a, c, d], color, alpha);
    }

    /// A line that is `width` pixels wide.
    pub fn ribbon(&mut self, a: Vec3, b: Vec3, width: f32, color: Vec3, alpha: f32) {
        if let Some(side) = unit(cross(sub(b, a), self.view)) {
            let side = scale(side, 0.5 * width * self.pixel);
            self.quad(
                [sub(a, side), add(a, side), add(b, side), sub(b, side)],
                color,
                alpha,
            );
        }
    }

    /// Points on a circle that faces the eye.
    fn around(&self, center: Vec3, radius: f32, count: usize) -> Vec<Vec3> {
        let (right, up) = (self.lens.right(), self.lens.up());
        let point = |i: usize| {
            let (sin, cos) = (i as f32 / count as f32 * TAU).sin_cos();
            let out = add(scale(right, cos), scale(up, sin));
            add(center, scale(out, radius * self.pixel))
        };
        (0..=count).map(point).collect()
    }

    pub fn circle(&mut self, center: Vec3, radius: f32, width: f32, color: Vec3, alpha: f32) {
        for pair in self.around(center, radius, 64).windows(2) {
            self.ribbon(pair[0], pair[1], width, color, alpha);
        }
    }

    pub fn disc(&mut self, center: Vec3, radius: f32, color: Vec3, alpha: f32) {
        for pair in self.around(center, radius, 24).windows(2) {
            self.triangle([center, pair[0], pair[1]], color, alpha);
        }
    }

    /// Lines from a circle outwards, like the rays of a sun.
    pub fn rays(&mut self, center: Vec3, from: f32, to: f32, count: usize, color: Vec3) {
        let (inner, outer) = (
            self.around(center, from, count),
            self.around(center, to, count),
        );
        for (a, b) in inner.into_iter().zip(outer).take(count) {
            self.ribbon(a, b, 1.6, color, 1.0);
        }
    }

    pub fn cone(&mut self, base: Vec3, axis: Vec3, radius: f32, height: f32, color: Vec3) {
        let (u, v) = beside(axis);
        let tip = add(base, scale(axis, height * self.pixel));
        let edge: Vec<_> = (0..=16)
            .map(|i| {
                let (sin, cos) = (i as f32 / 16.0 * TAU).sin_cos();
                let out = add(scale(u, cos), scale(v, sin));
                add(base, scale(out, radius * self.pixel))
            })
            .collect();
        for pair in edge.windows(2) {
            self.face(&[pair[0], pair[1], tip], color);
            self.face(&[base, pair[1], pair[0]], color);
        }
    }

    pub fn cube(&mut self, center: Vec3, axes: [Vec3; 3], half: f32, color: Vec3) {
        let axes = axes.map(|a| scale(a, half * self.pixel));
        for i in 0..3 {
            for sign in [1.0, -1.0] {
                let middle = add(center, scale(axes[i], sign));
                let u = scale(axes[(i + 1) % 3], sign);
                let v = axes[(i + 2) % 3];
                let corners = [
                    sub(sub(middle, u), v),
                    sub(add(middle, u), v),
                    add(add(middle, u), v),
                    add(sub(middle, u), v),
                ];
                self.face(&corners, color);
            }
        }
    }

    /// A side of a solid, darker the more it turns away. Sides that face away are left out.
    fn face(&mut self, corners: &[Vec3], color: Vec3) {
        let normal = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
        let Some(facing) = unit(normal)
            .map(|n| -dot(n, self.view))
            .filter(|f| *f > 0.0)
        else {
            return;
        };
        let color = scale(color, 0.62 + 0.38 * facing);
        for i in 1..corners.len() - 1 {
            self.triangle([corners[0], corners[i], corners[i + 1]], color, 1.0);
        }
    }
}

fn dot_of(position: Vec3, [r, g, b]: Vec3, alpha: f32) -> OverlayVertex {
    OverlayVertex {
        position,
        color: [r, g, b, alpha],
    }
}
