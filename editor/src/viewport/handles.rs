//! The handles to move, turn and stretch what is selected. They keep their size on the screen.

use super::math::{
    Quat, Vec3, X, Y, Z, about, add, angles, beside, cross, dot, line_distance, meet, mul, scale,
    snap, sub, turn, unit,
};
use super::pen::Pen;
use crate::command::Tool;
use render::studio::Lens;
use std::f32::consts::TAU;

const ARM: f32 = 92.0;
const RING: f32 = 80.0;
const OUTER_RING: f32 = 98.0;
const SQUARE: [f32; 2] = [26.0, 44.0];
const REACH: f32 = 8.0;

const COLORS: [Vec3; 3] = [[1.0, 0.34, 0.42], [0.45, 0.85, 0.36], [0.31, 0.56, 1.0]];
const ACTIVE: Vec3 = [1.0, 0.83, 0.28];
const PLAIN: Vec3 = [0.95, 0.96, 1.0];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// Along one axis.
    Arrow(usize),
    /// In the plane that stands on one axis.
    Square(usize),
    /// In the plane of the screen.
    Free,
    /// Over the floor, without a handle.
    Floor,
    /// Around one axis.
    Ring(usize),
    /// Around the direction of view.
    Outer,
    /// Longer along one axis.
    Stretch(usize),
    /// Larger in all directions.
    Uniform,
}

#[derive(Clone, Copy, Debug)]
pub struct Handles {
    pub center: Vec3,
    pub axes: [Vec3; 3],
    pub flat: bool,
    pub tool: Tool,
}

/// What a drag does to the things it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    Move(Vec3),
    Turn(Vec3, f32),
    Stretch(Vec3),
}

impl Handles {
    pub fn new(tool: Tool, center: Vec3, turned: Quat, flat: bool) -> Option<Self> {
        let axes = match tool {
            Tool::Move | Tool::Rotate => [X, Y, Z],
            Tool::Scale => [X, Y, Z].map(|axis| turn(turned, axis)),
            _ => return None,
        };
        Some(Self {
            center,
            axes,
            flat,
            tool,
        })
    }

    /// The parts that can be seen well, from the far ones to the near ones.
    fn parts(&self, lens: &Lens) -> Vec<Part> {
        let view = view_at(lens, self.center);
        let mut axes: Vec<usize> = (0..if self.flat { 2 } else { 3 }).collect();
        axes.sort_by(|&a, &b| dot(self.axes[b], view).total_cmp(&dot(self.axes[a], view)));
        let long = |i: &usize| dot(self.axes[*i], view).abs() < 0.985;
        match self.tool {
            Tool::Move => {
                let faces = |i: &usize| !self.flat && dot(self.axes[*i], view).abs() > 0.2;
                let squares = axes.iter().copied().filter(faces).map(Part::Square);
                let arrows = axes.iter().copied().filter(long).map(Part::Arrow);
                squares.chain(arrows).chain([Part::Free]).collect()
            }
            Tool::Rotate if self.flat => vec![Part::Ring(2)],
            Tool::Rotate => {
                let rings = axes.iter().copied().map(Part::Ring);
                [Part::Outer].into_iter().chain(rings).collect()
            }
            Tool::Scale => {
                let arms = axes.iter().copied().filter(long).map(Part::Stretch);
                arms.chain([Part::Uniform]).collect()
            }
            _ => Vec::new(),
        }
    }

    pub fn hit(&self, lens: &Lens, x: f32, y: f32) -> Option<Part> {
        let middle = lens.project(self.center)?;
        let away = (x - middle[0]).hypot(y - middle[1]);
        let mut parts = self.parts(lens);
        parts.reverse();
        let near = |part: &Part| match *part {
            Part::Free | Part::Uniform => (away - 9.0).max(0.0),
            Part::Outer => (away - OUTER_RING).abs(),
            Part::Arrow(i) | Part::Stretch(i) => {
                let arm = scale(self.axes[i], lens.pixel_size(self.center));
                let from = lens.project(add(self.center, scale(arm, 16.0)));
                let to = lens.project(add(self.center, scale(arm, ARM + 8.0)));
                match (from, to) {
                    (Some(a), Some(b)) => line_distance([x, y], a, b),
                    _ => f32::INFINITY,
                }
            }
            Part::Square(i) => match self.square_place(lens, i, x, y) {
                Some(p) if p.iter().all(|v| (SQUARE[0]..=SQUARE[1]).contains(v)) => 0.0,
                _ => f32::INFINITY,
            },
            Part::Ring(i) => {
                let points = self.ring(lens, i);
                let screen: Vec<_> = points.iter().map(|p| lens.project(p.0)).collect();
                let lines = screen.windows(2).zip(&points).filter(|(_, p)| p.1);
                let distance = |(line, _): (&[Option<[f32; 2]>], _)| match line {
                    [Some(a), Some(b)] => line_distance([x, y], *a, *b),
                    _ => f32::INFINITY,
                };
                lines.map(distance).fold(f32::INFINITY, f32::min)
            }
            Part::Floor => f32::INFINITY,
        };
        let distances = parts.iter().map(|part| (*part, near(part)));
        let best = distances.min_by(|a, b| a.1.total_cmp(&b.1))?;
        (best.1 <= REACH).then_some(best.0)
    }

    /// Place on the square of an axis in pixels.
    fn square_place(&self, lens: &Lens, axis: usize, x: f32, y: f32) -> Option<[f32; 2]> {
        let p = meet(lens.ray(x, y), self.center, self.axes[axis])?;
        let offset = scale(sub(p, self.center), 1.0 / lens.pixel_size(self.center));
        let [u, v] = [1, 2].map(|k| self.axes[(axis + k) % 3]);
        Some([dot(offset, u), dot(offset, v)])
    }

    /// Points of a ring, and whether they are on the near side.
    fn ring(&self, lens: &Lens, axis: usize) -> Vec<(Vec3, bool)> {
        let view = view_at(lens, self.center);
        let radius = RING * lens.pixel_size(self.center);
        let (u, v) = beside(self.axes[axis]);
        let faces = dot(self.axes[axis], view).abs() > 0.95;
        let point = |i: usize| {
            let (sin, cos) = (i as f32 / 72.0 * TAU).sin_cos();
            let out = add(scale(u, cos), scale(v, sin));
            let near = faces || dot(out, view) < 0.08;
            (add(self.center, scale(out, radius)), near)
        };
        (0..=72).map(point).collect()
    }

    pub fn draw(&self, lens: &Lens, bright: Option<Part>, dragged: bool, pen: &mut Pen) {
        for part in self.parts(lens) {
            let active = bright == Some(part);
            if dragged && !active {
                continue;
            }
            let paint = |i: usize| if active { ACTIVE } else { COLORS[i] };
            match part {
                Part::Arrow(i) => {
                    if dragged {
                        let far = scale(self.axes[i], pen.pixel * 4000.0);
                        let ends = [sub(self.center, far), add(self.center, far)];
                        pen.line(ends[0], ends[1], paint(i), 0.45);
                    }
                    let tip = self.along(pen, i, ARM - 14.0);
                    pen.ribbon(self.along(pen, i, 14.0), tip, 3.0, paint(i), 1.0);
                    pen.cone(tip, self.axes[i], 6.5, 20.0, paint(i));
                }
                Part::Stretch(i) => {
                    let tip = self.along(pen, i, ARM - 6.0);
                    pen.ribbon(self.along(pen, i, 14.0), tip, 3.0, paint(i), 1.0);
                    pen.cube(tip, self.axes, 6.0, paint(i));
                }
                Part::Square(i) => {
                    let [u, v] = [1, 2].map(|k| scale(self.axes[(i + k) % 3], pen.pixel));
                    let corner = |a: f32, b: f32| add(self.center, add(scale(u, a), scale(v, b)));
                    let [low, high] = SQUARE;
                    let corners = [
                        corner(low, low),
                        corner(high, low),
                        corner(high, high),
                        corner(low, high),
                    ];
                    pen.quad(corners, paint(i), if active { 0.8 } else { 0.45 });
                    for k in 0..4 {
                        pen.ribbon(corners[k], corners[(k + 1) % 4], 1.5, paint(i), 1.0);
                    }
                }
                Part::Ring(i) => {
                    for pair in self.ring(lens, i).windows(2) {
                        let strength = if pair[0].1 { 1.0 } else { 0.16 };
                        pen.ribbon(pair[0].0, pair[1].0, 3.0, paint(i), strength);
                    }
                }
                Part::Outer => {
                    let color = if active { ACTIVE } else { PLAIN };
                    pen.circle(self.center, OUTER_RING, 2.0, color, 0.55);
                }
                Part::Free | Part::Uniform => {
                    let color = if active { ACTIVE } else { PLAIN };
                    pen.disc(self.center, 7.0, color, 0.92);
                }
                Part::Floor => {}
            }
        }
    }

    fn along(&self, pen: &Pen, axis: usize, pixels: f32) -> Vec3 {
        add(self.center, scale(self.axes[axis], pixels * pen.pixel))
    }
}

/// A drag of one handle. It always starts from the place where it began, so errors do not add up.
#[derive(Clone, Copy, Debug)]
pub struct Drag {
    pub part: Part,
    pub center: Vec3,
    axes: [Vec3; 3],
    start: [f32; 2],
    grip: Grip,
}

#[derive(Clone, Copy, Debug)]
enum Grip {
    /// Place along the axis.
    Line(f32),
    /// Point on a plane, and its normal.
    Plane(Vec3, Vec3),
    /// Axis, direction to the last place, and the angle so far.
    Turn(Vec3, Vec3, f32),
    /// Axis, and the way on the screen for one radian.
    Edge(Vec3, [f32; 2]),
    Screen,
}

impl Drag {
    pub fn new(
        part: Part,
        handles: &Handles,
        lens: &Lens,
        [x, y]: [f32; 2],
        at: Option<Vec3>,
    ) -> Option<Self> {
        let Handles { center, axes, .. } = *handles;
        let ray = lens.ray(x, y);
        let view = view_at(lens, center);
        let plane =
            |normal: Vec3, point: Vec3| meet(ray, point, normal).map(|p| Grip::Plane(p, normal));
        let grip = match part {
            Part::Arrow(i) | Part::Stretch(i) => Grip::Line(nearest(ray, center, axes[i])?),
            Part::Square(i) => plane(axes[i], center)?,
            Part::Free => plane(view, at.unwrap_or(center))?,
            Part::Floor => plane(Y, at.unwrap_or(center))?,
            Part::Uniform => Grip::Screen,
            Part::Ring(_) | Part::Outer => {
                let axis = if let Part::Ring(i) = part {
                    axes[i]
                } else {
                    view
                };
                Self::hold_ring(lens, center, axis, view, [x, y])?
            }
        };
        Some(Self {
            part,
            center,
            axes,
            start: [x, y],
            grip,
        })
    }

    fn hold_ring(
        lens: &Lens,
        center: Vec3,
        axis: Vec3,
        view: Vec3,
        [x, y]: [f32; 2],
    ) -> Option<Grip> {
        if dot(axis, view).abs() > 0.2 {
            let out = unit(sub(meet(lens.ray(x, y), center, axis)?, center))?;
            return Some(Grip::Turn(axis, out, 0.0));
        }
        // The ring is seen from its edge, so that a plane would jump. Follow its near side instead.
        let radius = RING * lens.pixel_size(center);
        let toward = unit(sub(scale(view, -1.0), scale(axis, -dot(axis, view))))?;
        let near = add(center, scale(toward, radius));
        let beyond = add(near, scale(cross(axis, toward), 0.01 * radius));
        let (a, b) = (lens.project(near)?, lens.project(beyond)?);
        Some(Grip::Edge(axis, [0, 1].map(|k| (b[k] - a[k]) * 100.0)))
    }

    /// The change that puts everything back to the start.
    pub fn nothing(&self) -> Change {
        match self.part {
            Part::Ring(_) | Part::Outer => Change::Turn(Y, 0.0),
            Part::Stretch(_) | Part::Uniform => Change::Stretch([1.0; 3]),
            _ => Change::Move([0.0; 3]),
        }
    }

    /// The change since the start. `steps` are the grid, the angle in radians, and the factor.
    pub fn change(
        &mut self,
        lens: &Lens,
        x: f32,
        y: f32,
        steps: Option<[f32; 3]>,
    ) -> Option<Change> {
        let ray = lens.ray(x, y);
        let [grid, corner, factor] = steps.unwrap_or_default();
        let moved = [x - self.start[0], y - self.start[1]];
        let change = match (self.part, &mut self.grip) {
            (Part::Arrow(i), Grip::Line(from)) => {
                let along = nearest(ray, self.center, self.axes[i])? - *from;
                let goal = add(self.center, scale(self.axes[i], along));
                let goal = std::array::from_fn(|k| {
                    if self.axes[i][k].abs() > 0.5 {
                        snap(goal[k], grid)
                    } else {
                        self.center[k]
                    }
                });
                Change::Move(sub(goal, self.center))
            }
            (Part::Stretch(i), Grip::Line(from)) => {
                let along = nearest(ray, self.center, self.axes[i])?;
                let ratio = if from.abs() > 1e-6 {
                    along / *from
                } else {
                    1.0
                };
                let mut stretch = [1.0; 3];
                stretch[i] = snap(ratio, factor).clamp(0.01, 100.0);
                Change::Stretch(stretch)
            }
            (Part::Uniform, _) => {
                let ratio = ((moved[0] - moved[1]) * 0.01).exp();
                Change::Stretch([snap(ratio, factor).clamp(0.01, 100.0); 3])
            }
            (_, Grip::Plane(from, normal)) => {
                let goal = add(self.center, sub(meet(ray, *from, *normal)?, *from));
                let goal = std::array::from_fn(|k| {
                    if normal[k].abs() > 0.999 {
                        self.center[k]
                    } else {
                        snap(goal[k], grid)
                    }
                });
                Change::Move(sub(goal, self.center))
            }
            (_, Grip::Turn(axis, last, total)) => {
                let out = unit(sub(meet(ray, self.center, *axis)?, self.center))?;
                *total += dot(cross(*last, out), *axis).atan2(dot(*last, out));
                *last = out;
                Change::Turn(*axis, snap(*total, corner))
            }
            (_, Grip::Edge(axis, way)) => {
                let square = (way[0] * way[0] + way[1] * way[1]).max(1.0);
                let angle = (moved[0] * way[0] + moved[1] * way[1]) / square;
                Change::Turn(*axis, snap(angle, corner))
            }
            _ => return None,
        };
        Some(change)
    }
}

impl Change {
    /// Position, turn and scale after the change.
    pub fn apply(&self, center: Vec3, (p, q, s): (Vec3, Quat, Vec3)) -> (Vec3, Quat, Vec3) {
        match *self {
            Self::Move(path) => (add(p, path), q, s),
            Self::Turn(axis, angle) => {
                let by = about(axis, angle);
                (add(center, turn(by, sub(p, center))), mul(by, q), s)
            }
            Self::Stretch(by) => {
                let all = by[0] == by[1] && by[1] == by[2];
                let spread = if all { by[0] } else { 1.0 };
                let place = add(center, scale(sub(p, center), spread));
                (place, q, std::array::from_fn(|i| s[i] * by[i]))
            }
        }
    }

    /// The change in a few characters, to show next to the pointer.
    pub fn text(&self) -> String {
        match *self {
            Self::Move(path) => {
                let named = "XYZ".chars().zip(path).filter(|(_, v)| v.abs() > 5e-4);
                let parts: Vec<_> = named.map(|(name, v)| format!("{name} {v:+.2}")).collect();
                format!(
                    "{} m",
                    if parts.is_empty() {
                        "0".into()
                    } else {
                        parts.join("  ")
                    }
                )
            }
            Self::Turn(_, angle) => format!("{:+.1}°", angle.to_degrees()),
            Self::Stretch(by) => {
                let largest = by
                    .into_iter()
                    .max_by(|a, b| a.ln().abs().total_cmp(&b.ln().abs()));
                format!("× {:.2}", largest.unwrap_or(1.0))
            }
        }
    }

    /// Values of the transform that this change sets, by path.
    pub fn values(&self, (p, q, s): (Vec3, Quat, Vec3), alone: bool) -> Vec<(&'static str, Vec3)> {
        let place = ("transform.position", p);
        match self {
            Self::Move(_) => vec![place],
            Self::Turn(..) if alone => vec![("transform.rotation", angles(q))],
            Self::Turn(..) => vec![place, ("transform.rotation", angles(q))],
            Self::Stretch(_) if alone => vec![("transform.scale", s)],
            Self::Stretch(_) => vec![place, ("transform.scale", s)],
        }
    }
}

/// Direction from the eye to a point.
pub fn view_at(lens: &Lens, point: Vec3) -> Vec3 {
    match lens.project(point) {
        Some([x, y]) => lens.ray(x, y).1,
        None => lens.forward(),
    }
}

/// Place on the line through `center` that is nearest to the ray.
fn nearest(ray: (Vec3, Vec3), center: Vec3, axis: Vec3) -> Option<f32> {
    let slope = dot(ray.1, axis);
    let square = 1.0 - slope * slope;
    if square < 1e-4 {
        return None;
    }
    let from = sub(center, ray.0);
    Some((slope * dot(from, ray.1) - dot(from, axis)) / square)
}

/// The middle of several points.
pub fn middle(points: &[Vec3]) -> Vec3 {
    let sum = points.iter().fold([0.0; 3], |sum, p| add(sum, *p));
    scale(sum, 1.0 / points.len().max(1) as f32)
}

#[cfg(test)]
mod tests {
    use super::super::camera::Camera;
    use super::super::math::length;
    use super::*;

    /// Dragging a handle must bring the object under the pointer again.
    #[test]
    fn a_drag_follows_the_pointer() {
        let mut camera = Camera::new(false);
        camera.resize(1000.0, 700.0);
        let lens = camera.lens();
        let center = [0.5, 1.0, -0.5];
        let handles = Handles::new(Tool::Move, center, [1.0, 0.0, 0.0, 0.0], false).unwrap();
        let pixel = lens.pixel_size(center);
        for (axis, step) in [(X, 1.0_f32), (Y, 0.7), (Z, -1.3)] {
            let grip = add(center, scale(axis, 60.0 * pixel));
            let from = lens.project(grip).unwrap();
            let part = handles.hit(&lens, from[0], from[1]).unwrap();
            let mut drag = Drag::new(part, &handles, &lens, from, None).unwrap();
            let to = lens.project(add(grip, scale(axis, step))).unwrap();
            let Some(Change::Move(path)) = drag.change(&lens, to[0], to[1], None) else {
                panic!("{part:?} does not move");
            };
            assert!(
                length(sub(path, scale(axis, step))) < 0.01,
                "{part:?}: {path:?}"
            );
        }
    }

    #[test]
    fn a_ring_turns_more_than_half_way_around() {
        let mut camera = Camera::new(true);
        camera.resize(800.0, 800.0);
        let lens = camera.lens();
        let center = [0.0, 3.0, 0.0];
        let handles = Handles::new(Tool::Rotate, center, [1.0, 0.0, 0.0, 0.0], true).unwrap();
        let radius = RING * lens.pixel_size(center);
        let at = |angle: f32| {
            let out = [angle.cos() * radius, angle.sin() * radius, 0.0];
            lens.project(add(center, out)).unwrap()
        };
        assert_eq!(
            handles.hit(&lens, at(0.0)[0], at(0.0)[1]),
            Some(Part::Ring(2))
        );
        let mut drag = Drag::new(Part::Ring(2), &handles, &lens, at(0.0), None).unwrap();
        let mut last = 0.0;
        for i in 1..=27 {
            let [x, y] = at(i as f32 * 10.0_f32.to_radians());
            if let Some(Change::Turn(_, angle)) = drag.change(&lens, x, y, None) {
                last = angle;
            }
        }
        assert!(
            (last.to_degrees() - 270.0).abs() < 0.5,
            "{}",
            last.to_degrees()
        );
    }
}
