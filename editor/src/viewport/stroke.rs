//! A line that is dragged over the picture, and the cuts that it stands for.

use super::ToolOptions;
use super::math::{Vec3, add, cross, dot, scale, sub, unit};
use super::pen::Pen;
use crate::command::Command;
use crate::space::{Drawing, Space};
use render::studio::Lens;

const COLOR: Vec3 = [1.0, 0.55, 0.2];

#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    pub from: [f32; 2],
    pub to: [f32; 2],
}

/// Where the line is over one body.
struct Crossing {
    id: u32,
    first: Vec3,
    last: Vec3,
    /// The line ends over the body and began outside of it.
    ends_inside: bool,
}

impl Stroke {
    pub fn draw(&self, lens: &Lens, at: Vec3, out: &mut Drawing) {
        let depth = dot(
            sub(at, lens.ray(self.from[0], self.from[1]).0),
            lens.forward(),
        );
        let place = |[x, y]: [f32; 2]| {
            let (start, direction) = lens.ray(x, y);
            let far = depth.max(0.2) / dot(direction, lens.forward()).max(1e-3);
            add(start, scale(direction, far))
        };
        let (a, b) = (place(self.from), place(self.to));
        let mut pen = Pen::new(lens, a, out);
        pen.ribbon(a, b, 5.0, [0.0, 0.0, 0.0], 0.35);
        pen.ribbon(a, b, 2.4, COLOR, 1.0);
        for end in [a, b] {
            pen.disc(end, 5.0, COLOR, 1.0);
            pen.disc(end, 2.5, [1.0, 1.0, 1.0], 1.0);
        }
    }

    pub fn commands<S: Space>(
        &self,
        space: &S,
        lens: &Lens,
        options: &ToolOptions,
        locked: &[u32],
        flat: bool,
    ) -> Result<Vec<Command>, String> {
        if (self.to[0] - self.from[0]).hypot(self.to[1] - self.from[1]) < 6.0 {
            return Err("Drag a longer line to cut".into());
        }
        let [a, b] = [self.from, self.to].map(|[x, y]| lens.ray(x, y));
        if flat {
            let [from, to] = [a, b].map(|(p, _)| [p[0], p[1]]);
            return Ok(vec![Command::Cut {
                origin: None,
                normal: None,
                into: None,
                until: None,
                from: Some(from),
                to: Some(to),
                depth: Some(options.cut_depth),
                kerf: Some(options.cut_kerf),
                ids: None,
            }]);
        }
        // The plane of the blade holds both rays.
        let across = if lens_is_parallel(lens) {
            sub(b.0, a.0)
        } else {
            b.1
        };
        let normal = unit(cross(a.1, across)).ok_or("Drag a longer line to cut")?;
        let mut crossings = self.crossings(space, lens);
        crossings.retain(|c| !locked.contains(&c.id));
        let Some(origin) = crossings.first().map(|c| c.first) else {
            return Err("There is nothing under this line".into());
        };
        let cut = |ids: Vec<u32>, into: Vec3, until: Option<Vec3>| Command::Cut {
            origin: Some(origin),
            normal: Some(normal),
            into: Some(into),
            until,
            from: None,
            to: None,
            depth: Some(if until.is_some() {
                1.0
            } else {
                options.cut_depth
            }),
            kerf: Some(options.cut_kerf),
            ids: Some(ids),
        };
        let (partial, whole): (Vec<_>, Vec<_>) = crossings.into_iter().partition(|c| c.ends_inside);
        let mut commands = Vec::new();
        if !whole.is_empty() {
            // Away from the eye, but inside the plane of the blade.
            let ahead = add(a.1, b.1);
            let into = unit(sub(ahead, scale(normal, dot(ahead, normal))));
            let ids = whole.iter().map(|c| c.id).collect();
            commands.push(cut(ids, into.ok_or("Drag a shorter line to cut")?, None));
        }
        for c in partial {
            // The blade comes from the side where the line enters.
            let way = sub(c.last, c.first);
            let sideways = cross(normal, lens.ray(self.to[0], self.to[1]).1);
            let sign = if dot(sideways, way) < 0.0 { -1.0 } else { 1.0 };
            let into = unit(scale(sideways, sign)).ok_or("Drag a longer line to cut")?;
            commands.push(cut(vec![c.id], into, Some(c.last)));
        }
        Ok(commands)
    }

    fn crossings<S: Space>(&self, space: &S, lens: &Lens) -> Vec<Crossing> {
        let way = [self.to[0] - self.from[0], self.to[1] - self.from[1]];
        let count = (way[0].hypot(way[1]) / 4.0).clamp(12.0, 200.0) as usize;
        let mut found: Vec<Crossing> = Vec::new();
        let mut under_start = None;
        for i in 0..=count {
            let t = i as f32 / count as f32;
            let ray = lens.ray(self.from[0] + way[0] * t, self.from[1] + way[1] * t);
            let Some(hit) = space.pick(ray.0, ray.1) else {
                continue;
            };
            if i == 0 {
                under_start = Some(hit.id);
            }
            let ends_inside = i == count && under_start != Some(hit.id);
            if let Some(known) = found.iter_mut().find(|c| c.id == hit.id) {
                known.last = hit.point;
                known.ends_inside = ends_inside;
            } else {
                found.push(Crossing {
                    id: hit.id,
                    first: hit.point,
                    last: hit.point,
                    ends_inside,
                });
            }
        }
        found
    }
}

fn lens_is_parallel(lens: &Lens) -> bool {
    lens.ray(0.0, 0.0).1 == lens.forward()
}
