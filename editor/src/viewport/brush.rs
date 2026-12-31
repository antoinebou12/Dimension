//! A brush that shapes the ground under the pointer.

use super::ToolOptions;
use super::math::{Vec3, add, length, sub};
use super::pen::Pen;
use crate::command::{Brush, Command};
use crate::space::{Drawing, Space};
use render::studio::Lens;
use std::f32::consts::TAU;

/// The ground rises by this times the strength for each meter that the brush goes.
const RISE: f32 = 0.4;
/// So many radii of the brush go over a point when it passes, weighted by its shape.
const PASS: f32 = 1.07;

/// A stroke while the button is down.
#[derive(Clone, Debug)]
pub struct Shaping {
    id: Option<u32>,
    last: Vec3,
    /// Height at which the stroke began, which the ground gets when it is made flat.
    level: f32,
}

/// The terrain under a pixel, if it is one, and the place.
pub fn ground<S: Space>(space: &S, lens: &Lens, [x, y]: [f32; 2]) -> Option<(Option<u32>, Vec3)> {
    let ray = lens.ray(x, y);
    let hit = space.pick(ray.0, ray.1)?;
    let mut tree = space.tree().into_iter();
    let is_ground = tree.any(|n| n.id == hit.id && n.kind == "terrain");
    Some((is_ground.then_some(hit.id), hit.point))
}

fn chosen(options: &ToolOptions, keys: u32) -> Brush {
    match (keys & 1 != 0, keys & 2 != 0, options.brush) {
        (true, ..) => Brush::Smooth,
        (_, true, Brush::Raise) => Brush::Lower,
        (_, true, Brush::Lower) => Brush::Raise,
        (.., brush) => brush,
    }
}

impl Shaping {
    pub fn new((id, at): (Option<u32>, Vec3)) -> Self {
        Self {
            id,
            last: at,
            level: at[1],
        }
    }

    /// A click, which does as much as a stroke over half the brush.
    pub fn dab(&self, options: &ToolOptions, keys: u32) -> Command {
        let brush = chosen(options, keys);
        self.command(options, brush, vec![self.last], 0.5 * options.brush_radius)
    }

    /// The way since the last time, once it is long enough.
    pub fn go(&mut self, options: &ToolOptions, keys: u32, to: Vec3) -> Option<Command> {
        let flat = |v: Vec3| [v[0], 0.0, v[2]];
        let way = length(flat(sub(to, self.last)));
        if way < 0.2 * options.brush_radius {
            return None;
        }
        let brush = chosen(options, keys);
        let points = vec![self.last, to].into_iter().map(|p| match brush {
            Brush::Flatten => [p[0], self.level, p[2]],
            _ => p,
        });
        let command = self.command(options, brush, points.collect(), way);
        self.last = to;
        Some(command)
    }

    fn command(&self, o: &ToolOptions, brush: Brush, points: Vec<Vec3>, way: f32) -> Command {
        let amount = match brush {
            Brush::Raise | Brush::Lower => RISE * o.brush_strength * way.min(PASS * o.brush_radius),
            Brush::Smooth | Brush::Flatten => {
                (2.0 * o.brush_strength * way / o.brush_radius).min(1.0)
            }
        };
        Command::Sculpt {
            id: self.id,
            points,
            brush,
            radius: Some(o.brush_radius),
            amount: Some(amount),
        }
    }
}

/// The edge of the brush, laid over the ground.
pub fn ring<S: Space>(space: &S, lens: &Lens, at: Vec3, radius: f32, out: &mut Drawing) {
    const COUNT: usize = 48;
    const COLOR: Vec3 = [1.0, 0.83, 0.28];
    let edge = |k: usize| {
        let (sin, cos) = (TAU * k as f32 / COUNT as f32).sin_cos();
        let above = add(at, [radius * cos, 4.0 * radius + 1.0, radius * sin]);
        let hit = space.pick(above, [0.0, -1.0, 0.0]);
        let point = hit.map_or([above[0], at[1], above[2]], |hit| hit.point);
        add(point, [0.0, 0.01 * radius, 0.0])
    };
    let points: Vec<Vec3> = (0..=COUNT).map(edge).collect();
    let mut pen = Pen::new(lens, at, out);
    for ends in points.windows(2) {
        pen.ribbon(ends[0], ends[1], 2.0, COLOR, 0.95);
    }
    pen.disc(at, 3.0, COLOR, 0.95);
}
