//! Paths under the pointer: their points, their curves, and lines drawn by hand.

use super::handles::{Change, Drag, Handles, Part};
use super::math::{Vec3, inverse, line_distance, sub, turn};
use super::pen::Pen;
use super::{Context, Viewport};
use crate::command::{Command, Tool};
use crate::space::{Drawing, Space};
use geometry::path::thin;
use parse::json::{Value, json};
use render::studio::Lens;

const VIOLET: Vec3 = [0.72, 0.55, 1.0];
const YELLOW: Vec3 = [1.0, 0.83, 0.28];
const WHITE: Vec3 = [1.0; 3];
/// Most points of a line that was drawn by hand.
const MOST: usize = 40;

/// A point of a path while it is dragged.
#[derive(Clone, Debug)]
pub struct Knot {
    pub id: u32,
    pub index: usize,
    /// Points of the path before, seen from its place.
    points: Vec<Vec3>,
    drag: Drag,
}

fn chosen<S: Space>(space: &S, context: &Context) -> Option<(u32, Vec<Vec3>)> {
    let tool = matches!(context.tool, Tool::Select | Tool::Move | Tool::Path);
    let id = *context.selection.first().filter(|_| tool)?;
    Some((id, space.knots(id))).filter(|(_, knots)| !knots.is_empty())
}

/// The point of the selected path that is under the pointer.
pub fn knot<S: Space>(
    space: &S,
    context: &Context,
    lens: &Lens,
    [x, y]: [f32; 2],
) -> Option<(u32, usize)> {
    let (id, knots) = chosen(space, context)?;
    let gap = |p: &Vec3| lens.project(*p).map(|[a, b]| (a - x).hypot(b - y));
    let gaps = knots.iter().enumerate();
    let near = gaps.filter_map(|(k, p)| Some((k, gap(p).filter(|gap| *gap < 10.0)?)));
    let nearest = near.min_by(|a, b| a.1.total_cmp(&b.1))?;
    Some((id, nearest.0))
}

/// The path whose curve is under the pointer.
pub fn curve<S: Space>(space: &S, lens: &Lens, at: [f32; 2]) -> Option<u32> {
    let touched = |corners: &[Vec3]| {
        corners.windows(2).any(|ends| {
            let ends = (lens.project(ends[0]), lens.project(ends[1]));
            matches!(ends, (Some(a), Some(b)) if line_distance(at, a, b) < 6.0)
        })
    };
    let curves = space.curves().into_iter();
    curves.filter(|c| touched(&c.1)).map(|c| c.0).next()
}

impl Knot {
    /// Over the floor, or up and down with the shift key.
    pub fn new<S: Space>(
        space: &S,
        (id, index): (u32, usize),
        lens: &Lens,
        start: [f32; 2],
        upright: bool,
    ) -> Option<Self> {
        let world = space.knots(id);
        let at = *world.get(index)?;
        let handles = Handles::new(Tool::Move, at, [1.0, 0.0, 0.0, 0.0], false)?;
        let steep = lens.ray(start[0], start[1]).1[1].abs() > 0.12;
        let part = match (upright, steep) {
            (true, _) => Part::Arrow(1),
            (false, true) => Part::Floor,
            (false, false) => Part::Free,
        };
        let (place, q, size) = space.placement(id)?;
        let local = |p: &Vec3| {
            let p = turn(inverse(q), sub(*p, place));
            [0, 1, 2].map(|k| p[k] / size[k])
        };
        Some(Self {
            id,
            index,
            points: world.iter().map(local).collect(),
            drag: Drag::new(part, &handles, lens, start, Some(at))?,
        })
    }

    pub fn change<S: Space>(
        &mut self,
        space: &S,
        lens: &Lens,
        [x, y]: [f32; 2],
        steps: Option<[f32; 3]>,
    ) -> Option<(Command, String)> {
        let change = self.drag.change(lens, x, y, steps)?;
        let Change::Move(by) = change else {
            return None;
        };
        let (_, q, size) = space.placement(self.id)?;
        let by = turn(inverse(q), by);
        let mut points = self.points.clone();
        let p = &mut points[self.index];
        *p = [0, 1, 2].map(|k| p[k] + by[k] / size[k]);
        Some((self.set(&points), change.text()))
    }

    /// Puts everything back.
    pub fn undo(&self) -> Command {
        self.set(&self.points)
    }

    fn set(&self, points: &[Vec3]) -> Command {
        Command::Set {
            id: Some(self.id),
            path: "path.points".into(),
            value: json!(points),
        }
    }
}

/// A click with the tool for paths: a new point, or the first one again to close the path.
pub fn click<S: Space>(
    space: &S,
    context: &Context,
    point: Option<Vec3>,
    knot: Option<(u32, usize)>,
) -> Result<Option<Command>, String> {
    let path = context.selection.first().copied();
    let path = path.filter(|id| !space.knots(*id).is_empty());
    match (path, knot) {
        (Some(id), Some((_, 0))) if space.knots(id).len() > 2 => Ok(Some(Command::Set {
            id: Some(id),
            path: "path.closed".into(),
            value: Value::from(true),
        })),
        (_, Some(_)) => Ok(None),
        _ => Ok(Some(Command::Path {
            points: vec![point.ok_or("Click on the floor or on an object")?],
            id: path,
            closed: None,
        })),
    }
}

/// The path that a line drawn by hand becomes.
pub fn finish(trail: &[Vec3], lens: &Lens) -> Option<Command> {
    let pixels = |a: Vec3, b: Vec3| -> f32 {
        let ends = (lens.project(a), lens.project(b));
        match ends {
            (Some(a), Some(b)) => (a[0] - b[0]).hypot(a[1] - b[1]),
            _ => f32::MAX,
        }
    };
    let (&first, &last) = (trail.first()?, trail.last()?);
    let long = trail.windows(2).map(|p| pixels(p[0], p[1])).sum::<f32>() > 80.0;
    let closed = long && pixels(first, last) < 16.0;
    let mut error = 3.0 * lens.pixel_size(trail[trail.len() / 2]);
    let mut kept = thin(trail, error);
    while kept.len() > MOST {
        error *= 1.5;
        kept = thin(trail, error);
    }
    let mut points: Vec<Vec3> = kept.into_iter().map(|k| trail[k]).collect();
    if closed && points.len() > 3 {
        points.pop();
    }
    (points.len() > 1).then_some(Command::Path {
        points,
        id: None,
        closed: Some(closed),
    })
}

impl Viewport {
    /// The points of the selected path, and the line that is being drawn.
    pub(super) fn draw_paths<S: Space>(
        &self,
        space: &S,
        context: &Context,
        lens: &Lens,
        out: &mut Drawing,
    ) {
        if let super::Gesture::Trail(trail) = &self.gesture {
            let mut pen = Pen::new(lens, trail[0], out);
            for ends in trail.windows(2) {
                pen.ribbon(ends[0], ends[1], 3.0, VIOLET, 0.95);
            }
            pen.disc(trail[0], 5.0, YELLOW, 1.0);
        }
        let Some((_, knots)) = chosen(space, context) else {
            return;
        };
        for (k, p) in knots.iter().enumerate() {
            let mut pen = Pen::new(lens, *p, out);
            let radius = if self.knot == Some(k) { 7.5 } else { 5.0 };
            pen.disc(*p, radius + 1.5, [0.08, 0.06, 0.14], 0.9);
            pen.disc(*p, radius, if k == 0 { YELLOW } else { WHITE }, 1.0);
        }
    }
}
