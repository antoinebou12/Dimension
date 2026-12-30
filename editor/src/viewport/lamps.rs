//! Symbols for the lights, so that they can be seen, taken and moved.

use super::math::{Vec3, add, beside, scale, unit};
use super::pen::Pen;
use crate::space::Drawing;
use render::studio::{Lens, Light, LightKind};
use std::f32::consts::TAU;

const SIZE: f32 = 9.0;
const SELECTED: Vec3 = [1.0, 0.62, 0.2];

/// The light whose symbol is under the pointer.
pub fn hit(lights: &[Light], lens: &Lens, x: f32, y: f32) -> Option<u32> {
    let distance = |light: &Light| {
        let [a, b] = lens.project(light.position)?;
        Some((light.id, (a - x).hypot(b - y)))
    };
    let near = lights.iter().filter_map(distance);
    let best = near.min_by(|a, b| a.1.total_cmp(&b.1))?;
    (best.1 < SIZE + 6.0).then_some(best.0)
}

pub fn draw(lights: &[Light], selection: &[u32], lens: &Lens, out: &mut Drawing) {
    for light in lights.iter().filter(|l| lens.project(l.position).is_some()) {
        let selected = selection.contains(&light.id);
        let brightest = light.color.into_iter().fold(1e-4_f32, f32::max);
        let own = light
            .color
            .map(|c| (c / brightest).max(0.0).powf(1.0 / 2.2));
        let edge = if selected { SELECTED } else { own };
        let mut pen = Pen::new(lens, light.position, out);
        pen.disc(light.position, SIZE + 1.5, [0.05, 0.06, 0.09], 0.75);
        pen.disc(light.position, SIZE - 3.0, own, 1.0);
        pen.circle(light.position, SIZE, 1.6, edge, 1.0);
        let axis = unit(light.direction).unwrap_or([0.0, -1.0, 0.0]);
        match light.kind {
            LightKind::Sun => {
                pen.rays(light.position, SIZE + 3.0, SIZE + 8.0, 8, edge);
                let from = add(light.position, scale(axis, (SIZE + 10.0) * pen.pixel));
                let to = add(from, scale(axis, 34.0 * pen.pixel));
                pen.ribbon(from, to, 1.8, edge, 0.9);
                pen.cone(to, axis, 4.5, 11.0, edge);
            }
            LightKind::Point if selected && light.range > 0.0 => {
                for axis in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
                    circle(&mut pen, light.position, axis, light.range, edge, 0.35);
                }
            }
            LightKind::Point => {}
            LightKind::Spot { outer, .. } => {
                let reach = if light.range > 0.0 { light.range } else { 6.0 };
                let shown = if selected { reach } else { reach.min(1.2) };
                let middle = add(light.position, scale(axis, shown));
                let wide = shown * outer.min(1.4).tan();
                circle(&mut pen, middle, axis, wide, edge, 0.6);
                let (u, v) = beside(axis);
                for side in [u, v, scale(u, -1.0), scale(v, -1.0)] {
                    let rim = add(middle, scale(side, wide));
                    pen.line(light.position, rim, edge, 0.6);
                }
            }
        }
    }
}

/// A circle in the world, with its radius in meters.
fn circle(pen: &mut Pen, center: Vec3, axis: Vec3, radius: f32, color: Vec3, alpha: f32) {
    let (u, v) = beside(axis);
    let point = |i: usize| {
        let (sin, cos) = (i as f32 / 48.0 * TAU).sin_cos();
        add(center, scale(add(scale(u, cos), scale(v, sin)), radius))
    };
    for i in 0..48 {
        pen.line(point(i), point(i + 1), color, alpha);
    }
}
