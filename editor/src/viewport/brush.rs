//! A brush that shapes the ground under the pointer.

use super::math::{Vec3, Y, Z, add, dot, length, meet, mix, scale, sub, turn};
use super::pen::Pen;
use super::{Context, Gesture, Pointer, PointerKind, Response, ToolOptions, Viewport};
use crate::command::{Brush, Command};
use crate::space::{Drawing, Hit, Space};
use render::studio::Lens;
use std::f32::consts::TAU;

/// The ground rises by this times the strength for each meter that the brush goes.
const RISE: f32 = 0.4;

const MAX_DABS: usize = 256;

#[derive(Clone, Debug)]
pub struct Shaping {
    id: u32,
    start: Vec3,
    last: Vec3,
    up: Vec3,
    carry: f32,
}

fn ground<S: Space>(
    space: &S,
    lens: &Lens,
    [x, y]: [f32; 2],
    context: &Context,
    flat: bool,
    target: Option<u32>,
) -> Option<Hit> {
    let ray = lens.ray(x, y);
    let hit = if flat {
        let [x, y, _] = meet(ray, [0.; 3], Z)?;
        space.sculpt_hit([x, y], target, context.options.brush_radius)?
    } else {
        let mut hit = space.pick(ray.0, ray.1)?;
        if target.map_or_else(
            || {
                !space
                    .tree()
                    .iter()
                    .any(|n| n.id == hit.id && n.kind == "terrain")
            },
            |id| id != hit.id,
        ) {
            return None;
        }
        hit.normal = turn(space.placement(hit.id)?.1, Y);
        hit
    };
    (!context.locked.contains(&hit.id)).then_some(hit)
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
    pub fn new(hit: Hit) -> Self {
        Self {
            id: hit.id,
            start: hit.point,
            last: hit.point,
            up: hit.normal,
            carry: 0.,
        }
    }

    pub fn dab(&self, o: &ToolOptions, keys: u32) -> Command {
        self.command(o, chosen(o, keys), vec![self.start])
    }

    pub fn go(
        &mut self,
        o: &ToolOptions,
        keys: u32,
        to: Vec3,
        finish: bool,
        response: &mut Response,
    ) {
        let brush = chosen(o, keys);
        let delta = sub(to, self.last);
        let way = length(sub(delta, scale(self.up, dot(delta, self.up))));
        let step = o.brush_radius * 0.25;
        let mut points = Vec::new();
        let mut distance = step - self.carry;
        while distance <= way && way > 0. && points.len() < MAX_DABS - 1 {
            points.push(mix(self.last, to, distance / way));
            distance += step;
        }
        if distance <= way && way > 0. {
            response.message =
                Some("Brush moved too far in one event. Intermediate dabs were skipped.".into());
            points.push(to);
            self.carry = 0.;
        } else {
            self.carry = (step + way - distance).clamp(0., step);
            if finish && self.carry > step * 0.0001 {
                points.push(to);
            }
        }
        self.last = to;
        if matches!(brush, Brush::Flatten) {
            for point in &mut points {
                *point = sub(
                    *point,
                    scale(self.up, dot(sub(*point, self.start), self.up)),
                );
            }
        }
        if !points.is_empty() {
            response.commands.push(self.command(o, brush, points));
        }
    }

    fn command(&self, o: &ToolOptions, brush: Brush, points: Vec<Vec3>) -> Command {
        let way = 0.25 * o.brush_radius;
        let amount = match brush {
            Brush::Raise | Brush::Lower => RISE * o.brush_strength * way,
            Brush::Smooth | Brush::Flatten => {
                (2.0 * o.brush_strength * way / o.brush_radius).min(1.0)
            }
        };
        Command::Sculpt {
            id: Some(self.id),
            points,
            brush,
            radius: Some(o.brush_radius),
            amount: Some(amount),
        }
    }
}

/// The edge of the brush, laid over the ground.
pub fn ring<S: Space>(
    space: &S,
    lens: &Lens,
    hit: Hit,
    radius: f32,
    flat: bool,
    out: &mut Drawing,
) {
    const COUNT: usize = 48;
    const COLOR: Vec3 = [1.0, 0.83, 0.28];
    if flat {
        let [x, y, _] = hit.point;
        let Some(now) = space.sculpt_hit([x, y], Some(hit.id), radius) else {
            return;
        };
        let at = now.point;
        let mut pen = Pen::new(lens, at, out);
        let pixels = radius / pen.pixel;
        pen.circle(at, pixels, 2.0, COLOR, 0.95);
        let [nx, ny, _] = now.normal;
        let side = scale([ny, -nx, 0.], radius);
        pen.ribbon(sub(at, side), add(at, side), 1., COLOR, 0.7);
        pen.disc(at, 3., COLOR, 0.95);
        return;
    }
    let at = hit.point;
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

impl Viewport {
    pub(super) fn sculpt<S: Space>(
        &mut self,
        space: &S,
        context: &Context,
        lens: &Lens,
        input: Pointer,
    ) -> Option<Response> {
        let target = match (&self.gesture, input.kind) {
            (Gesture::Shape(s), PointerKind::Move | PointerKind::Up) => Some(s.id),
            (Gesture::None, PointerKind::Move) => None,
            (Gesture::None, PointerKind::Down) if input.button == 0 => None,
            _ => return None,
        };
        let stationary = self.last == [input.x, input.y];
        self.last = [input.x, input.y];
        let hit = ground(
            space,
            lens,
            self.last,
            context,
            self.camera.is_flat(),
            target,
        );
        let mut response = Response {
            changed: self.brush != hit,
            cursor: "crosshair",
            readout: hit.map(|h| format!("Elevation {:.3} m", h.point[1])),
            ..Response::default()
        };
        self.brush = hit;
        if let Gesture::Shape(s) = &mut self.gesture {
            let finish = matches!(input.kind, PointerKind::Up);
            s.go(
                context.options,
                input.keys,
                if stationary {
                    s.last
                } else {
                    hit.map_or(s.last, |h| h.point)
                },
                finish,
                &mut response,
            );
            if finish {
                self.gesture = Gesture::None;
                response.done = true;
            }
        } else if matches!(input.kind, PointerKind::Down) {
            if let Some(hit) = hit {
                let shaping = Shaping::new(hit);
                response
                    .commands
                    .push(shaping.dab(context.options, input.keys));
                self.gesture = Gesture::Shape(shaping);
            } else {
                response.message = Some(
                    if self.camera.is_flat() {
                        "Start near the top of unlocked, fixed Hills"
                    } else {
                        "Start on an unlocked terrain"
                    }
                    .into(),
                );
            }
        }

        Some(response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotated_path_keeps_spacing_around_a_turn_and_emits_the_endpoint_once() {
        let sample = |path: &[f32]| {
            let mut stroke = Shaping::new(Hit {
                id: 1,
                point: [0.; 3],
                normal: [-1., 0., 0.],
                distance: 0.,
            });
            let options = ToolOptions {
                brush_radius: 1.,
                ..Default::default()
            };
            let mut response = Response::default();
            for (index, &y) in path.iter().enumerate() {
                stroke.go(
                    &options,
                    0,
                    [0., y, 0.],
                    index + 1 == path.len(),
                    &mut response,
                );
            }
            response
                .commands
                .into_iter()
                .flat_map(|c| match c {
                    Command::Sculpt { points, .. } => points,
                    _ => unreachable!(),
                })
                .map(|p| p[1])
                .collect::<Vec<_>>()
        };
        let sparse = sample(&[0.625, 0.125]);
        assert_eq!(sparse, [0.25, 0.5, 0.5, 0.25, 0.125]);
        assert_eq!(
            sparse,
            sample(&[0.125, 0.375, 0.625, 0.625, 0.375, 0.125, 0.125])
        );
        assert!(sample(&[0., 0.]).is_empty());
    }
}
