//! Shapes that people draw in 2D: by hand, point by point, or with a drag. The points of the
//! selected outline can be moved with the same tool.

use super::math::Vec3;
use super::pen::Pen;
use super::{CLICK, Context, Pointer, PointerKind, Response, Viewport};
use crate::command::{Command, SelectMode, Tool};
use crate::flat::matter::{CHOICES, Matter};
use crate::outline::{
    Knot, Ring, corners, ellipse, freehand, insert, nearest, rectangle, rounded, turn_over,
};
use crate::space::{Choice, Drawing, Field, Space};
use parse::json::{FromJson, ToJson, Value, json};
use physics::flat::{Vec2, convex_parts, outline, vec2};
use render::studio::Lens;
use std::f32::consts::FRAC_PI_4;

const YELLOW: Vec3 = [1.0, 0.83, 0.28];
const WHITE: Vec3 = [1.0; 3];
const DARK: Vec3 = [0.05, 0.06, 0.12];
const BLUE: Vec3 = [0.36, 0.62, 1.0];
const RED: Vec3 = [1.0, 0.36, 0.38];
/// How close the pointer has to be, in pixels.
const NEAR: f32 = 10.0;
const NEAR_LINE: f32 = 6.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Form {
    #[default]
    Freehand,
    Polygon,
    Curve,
    Rectangle,
    Ellipse,
}

const FORMS: [[&str; 3]; 5] = [
    ["freehand", "Freehand", "pencil"],
    ["polygon", "Polygon", "polygon"],
    ["curve", "Curve", "curve"],
    ["rectangle", "Rectangle", "rectangle"],
    ["ellipse", "Ellipse", "ellipse"],
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawOptions {
    pub form: Form,
    pub material: Matter,
    /// Takes the shape out of the bodies that it touches.
    pub cut: bool,
}

impl DrawOptions {
    pub fn fields(&self) -> Vec<Field> {
        let choice = |list: &[[&'static str; 3]]| {
            let one = |[value, label, icon]: &[&'static str; 3]| Choice {
                value: (*value).into(),
                label: (*label).into(),
                icon,
            };
            list.iter().map(one).collect()
        };
        let mut fields = vec![
            Field {
                path: "tool.draw.shape".into(),
                label: "Shape",
                kind: "choice",
                value: json!(self.form),
                default: Some(json!(Form::default())),
                icon: "polygon",
                options: choice(&FORMS),
                ..Field::default()
            },
            Field {
                path: "tool.draw.cut".into(),
                label: "Cut out",
                kind: "toggle",
                value: json!(self.cut),
                default: Some(json!(false)),
                icon: "cut",
                hint: "Takes the shape out of the bodies that it touches",
                ..Field::default()
            },
        ];
        if !self.cut {
            let material = Field {
                path: "tool.draw.material".into(),
                label: "Material",
                kind: "choice",
                value: json!(self.material),
                default: Some(json!(Matter::Plain)),
                icon: "material",
                options: choice(CHOICES),
                ..Field::default()
            };
            fields.insert(1, material);
        }
        fields
    }

    pub fn set(&mut self, path: &str, value: &Value) -> Result<(), String> {
        let told = |e| format!("{path}: {value}: {e}");
        match path {
            "tool.draw.shape" => {
                self.form = FromJson::from_json(value.clone()).map_err(told)?;
            }
            "tool.draw.material" => {
                self.material = FromJson::from_json(value.clone()).map_err(told)?;
            }
            "tool.draw.cut" => {
                let given = value.as_bool();
                self.cut = given.ok_or(format!("{path}: {value} is not true or false"))?;
            }
            _ => return Err(format!("{path}: the tools have no such option")),
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Part {
    Point,
    Ahead,
    Behind,
    /// Between two points, at this share of the way.
    Side(f32),
}

/// A place on the outline of the selected body.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    id: u32,
    ring: usize,
    index: usize,
    part: Part,
}

/// What the pressed button does.
#[derive(Clone, Debug, Default)]
enum Held {
    #[default]
    None,
    Line(Vec<Vec2>),
    Corner(Vec2),
    /// The last point of the sketch.
    Knot,
    Close,
    Change {
        spot: Spot,
        /// The outline before, and then with the new point if there is one.
        was: Vec<Ring>,
        base: Vec<Ring>,
        now: Vec<Ring>,
        moved: bool,
        crossed: bool,
    },
}

#[derive(Clone, Debug, Default)]
pub struct Sketch {
    knots: Ring,
    /// Whose handles were pulled. The other points are as round as their neighbors let them be.
    pulled: Vec<bool>,
    held: Held,
    at: Option<Vec2>,
    /// The point that shows its handles.
    chosen: Option<Spot>,
    hover: Option<Spot>,
}

/// The pointer on the plane.
fn plane(lens: &Lens, x: f32, y: f32) -> Vec2 {
    let [x, y, _] = lens.ray(x, y).0;
    vec2(x, y)
}

fn flat(p: Vec2) -> Vec3 {
    [p.x, p.y, 0.0]
}

fn snapped(p: Vec2, context: &Context, keys: u32) -> Vec2 {
    let step = context.options.snap_move;
    if context.options.snap != (keys & 2 != 0) {
        vec2((p.x / step).round() * step, (p.y / step).round() * step)
    } else {
        p
    }
}

fn set_outline(id: u32, rings: &[Ring]) -> Command {
    Command::Draw {
        points: rings[0].clone(),
        holes: rings[1..].to_vec(),
        smooth: false,
        id: Some(id),
        cut: false,
        material: None,
        name: None,
    }
}

impl Sketch {
    /// Whether there are points that wait for more.
    pub fn is_open(&self) -> bool {
        !self.knots.is_empty()
    }

    pub fn is_held(&self) -> bool {
        !matches!(self.held, Held::None)
    }

    /// Takes the last point back. False if there is none.
    pub fn take_back(&mut self) -> bool {
        self.held = Held::None;
        self.pulled.pop();
        self.knots.pop().is_some()
    }

    /// The outline through the points so far, and through `next`.
    fn ring(&self, form: Form, next: Option<Vec2>) -> Ring {
        let mut ring = self.knots.clone();
        let mut pulled = self.pulled.clone();
        if let Some(p) = next {
            ring.push(p.into());
            pulled.push(false);
        }
        if form == Form::Curve && ring.len() > 2 {
            ring = rounded(&ring, &pulled);
        }
        ring
    }

    /// Where the next point goes: with shift at a multiple of 45° from the last one.
    fn aim(&self, p: Vec2, context: &Context, keys: u32) -> Vec2 {
        let count = self.knots.len();
        let from = match self.held {
            Held::Knot => count.checked_sub(2),
            _ => count.checked_sub(1),
        };
        match from.map(|k| self.knots[k].at) {
            Some(from) if keys & 1 != 0 => {
                let way = p - from;
                let angle = (way.y.atan2(way.x) / FRAC_PI_4).round() * FRAC_PI_4;
                let (sin, cos) = angle.sin_cos();
                let along = vec2(cos, sin);
                from + along * way.dot(along)
            }
            _ => snapped(p, context, keys),
        }
    }

    /// The other corner of a rectangle: with shift it is a square.
    fn corner(from: Vec2, p: Vec2, context: &Context, keys: u32) -> Vec2 {
        let to = snapped(p, context, keys);
        if keys & 1 == 0 {
            return to;
        }
        let way = to - from;
        let size = way.x.abs().max(way.y.abs());
        from + vec2(size.copysign(way.x), size.copysign(way.y))
    }

    fn outline_of<S: Space>(&self, space: &S, context: &Context) -> Option<(u32, Vec<Ring>)> {
        let [id] = context.selection else {
            return None;
        };
        if context.running || context.locked.contains(id) || self.is_open() {
            return None;
        }
        Some((*id, space.outline(*id))).filter(|(_, rings)| !rings.is_empty())
    }

    /// What of the selected outline is under the pointer.
    fn spot<S: Space>(
        &self,
        space: &S,
        context: &Context,
        p: Vec2,
        pixel: f32,
    ) -> Option<(Spot, Vec<Ring>)> {
        let (id, rings) = self.outline_of(space, context)?;
        let at = |ring, index, part| Spot {
            id,
            ring,
            index,
            part,
        };
        let mut near: Vec<(f32, Spot)> = Vec::new();
        for (ring, knots) in rings.iter().enumerate() {
            for (index, knot) in knots.iter().enumerate() {
                near.push(((knot.at - p).length(), at(ring, index, Part::Point)));
                if self.shows_handles(id, ring, index) {
                    let handles = [(Part::Ahead, knot.ahead), (Part::Behind, knot.behind)];
                    let tips = handles.into_iter().filter(|h| h.1 != Vec2::ZERO);
                    near.extend(
                        tips.map(|(part, tip)| {
                            ((knot.at + tip - p).length(), at(ring, index, part))
                        }),
                    );
                }
            }
        }
        near.retain(|n| n.0 < NEAR * pixel);
        if near.is_empty() {
            let sides = rings.iter().enumerate().filter_map(|(ring, knots)| {
                let (far, index, t) = nearest(knots, p)?;
                Some((far, at(ring, index, Part::Side(t))))
            });
            near.extend(sides.filter(|n| n.0 < NEAR_LINE * pixel));
        }
        let best = near.into_iter().min_by(|a, b| a.0.total_cmp(&b.0));
        best.map(|(_, spot)| (spot, rings))
    }

    fn shows_handles(&self, id: u32, ring: usize, index: usize) -> bool {
        self.chosen
            .is_some_and(|c| (c.id, c.ring, c.index) == (id, ring, index))
    }

    fn press<S: Space>(&mut self, space: &S, context: &Context, p: Vec2, pixel: f32, keys: u32) {
        if let Some((mut spot, was)) = self.spot(space, context, p, pixel) {
            let mut base = was.clone();
            if let Part::Side(t) = spot.part {
                spot.index = insert(&mut base[spot.ring], spot.index, t);
                spot.part = Part::Point;
            }
            self.chosen = Some(spot);
            self.held = Held::Change {
                spot,
                was,
                now: base.clone(),
                base,
                moved: false,
                crossed: false,
            };
            return;
        }
        let near = |knot: Option<&Knot>| knot.is_some_and(|k| (k.at - p).length() < NEAR * pixel);
        self.held = match context.options.draw.form {
            Form::Freehand => Held::Line(vec![p]),
            Form::Rectangle | Form::Ellipse => Held::Corner(snapped(p, context, keys)),
            _ if self.knots.len() > 2 && near(self.knots.first()) => Held::Close,
            _ => {
                if !near(self.knots.last()) {
                    let at = self.aim(p, context, keys);
                    self.knots.push(at.into());
                    self.pulled.push(false);
                }
                Held::Knot
            }
        };
    }

    fn go<S: Space>(
        &mut self,
        space: &S,
        context: &Context,
        p: Vec2,
        pixel: f32,
        keys: u32,
        response: &mut Response,
    ) {
        let form = context.options.draw.form;
        let aimed = self.aim(p, context, keys);
        match &mut self.held {
            Held::Line(line) => {
                let last = line[line.len() - 1];
                if (p - last).length() > 1.5 * pixel && line.len() < 4000 {
                    line.push(p);
                }
            }
            Held::Corner(from) => {
                let size = Self::corner(*from, p, context, keys) - *from;
                response.readout = Some(format!("{:.2} × {:.2} m", size.x.abs(), size.y.abs()));
            }
            Held::Knot => {
                let last = self.knots.len() - 1;
                let far = (p - self.knots[last].at).length() > CLICK * pixel;
                if form != Form::Curve {
                    self.knots[last] = aimed.into();
                } else if far || self.pulled[last] {
                    let at = self.knots[last].at;
                    self.knots[last] = Knot::round(at, p - at);
                    self.pulled[last] = true;
                }
            }
            Held::Change {
                spot,
                base,
                now,
                moved,
                crossed,
                ..
            } => {
                let knot = base[spot.ring][spot.index];
                let start = match spot.part {
                    Part::Ahead => knot.at + knot.ahead,
                    Part::Behind => knot.at + knot.behind,
                    _ => knot.at,
                };
                if !*moved && (p - start).length() < CLICK * pixel {
                    return;
                }
                *moved = true;
                let mut new = knot;
                match spot.part {
                    Part::Ahead => new.pull(true, p - knot.at, keys & 4 != 0),
                    Part::Behind => new.pull(false, p - knot.at, keys & 4 != 0),
                    _ => new.at = snapped(p, context, keys),
                }
                now.clone_from(base);
                now[spot.ring][spot.index] = new;
                *crossed = now.iter().any(|ring| outline(&corners(ring)).is_err());
                let tip = match spot.part {
                    Part::Ahead => new.at + new.ahead,
                    Part::Behind => new.at + new.behind,
                    _ => new.at,
                };
                response.readout = Some(format!("{:.2}, {:.2}", tip.x, tip.y));
                if !*crossed {
                    response.commands = vec![set_outline(spot.id, now)];
                }
            }
            Held::Close => {}
            Held::None => {
                self.hover = self.spot(space, context, p, pixel).map(|found| found.0);
                if let (true, Some(last)) = (self.is_open(), self.knots.last()) {
                    let far = (aimed - last.at).length();
                    response.readout = Some(format!("{far:.2} m"));
                }
            }
        }
    }

    fn release<S: Space>(
        &mut self,
        space: &S,
        context: &Context,
        p: Vec2,
        pixel: f32,
        keys: u32,
        response: &mut Response,
    ) {
        let options = context.options.draw;
        let far = |a: Vec2, b: Vec2| (a - b).length() > CLICK * pixel;
        match std::mem::take(&mut self.held) {
            Held::None | Held::Knot => {}
            Held::Line(line) if line.iter().any(|&q| far(q, line[0])) => {
                let mut ring = freehand(&line, 3.5 * pixel);
                if outline(&corners(&ring)).is_err() {
                    // A round line may cross itself where the hand did not.
                    ring = ring.iter().map(|k| k.at.into()).collect();
                }
                finish(options, ring, response);
            }
            Held::Corner(from) if far(p, from) => {
                let to = Self::corner(from, p, context, keys);
                let ring = match options.form {
                    Form::Ellipse => ellipse(from.lerp(to, 0.5), (to - from) * 0.5),
                    _ => rectangle(from, to),
                };
                finish(options, ring, response);
            }
            Held::Line(_) | Held::Corner(_) => {
                let hit = space.pick([p.x, p.y, 0.0], [0.0, 0.0, -1.0]);
                let ids: Vec<u32> = hit.map(|h| h.id).into_iter().collect();
                let mode = match keys & 3 {
                    0 => SelectMode::Replace,
                    1 => SelectMode::Add,
                    _ => SelectMode::Toggle,
                };
                response.commands = vec![Command::Select { ids, mode }];
            }
            Held::Close => self.close(options, response),
            Held::Change {
                spot,
                was,
                mut base,
                moved,
                crossed,
                ..
            } => {
                response.done = true;
                if crossed {
                    response.message = Some("The outline must not cross itself".into());
                } else if !moved && keys & 6 != 0 && spot.part == Part::Point {
                    let ring = &mut base[spot.ring];
                    if ring.len() > 3 {
                        ring.remove(spot.index);
                        self.chosen = None;
                        response.commands = vec![set_outline(spot.id, &base)];
                    } else if spot.ring > 0 {
                        base.remove(spot.ring);
                        self.chosen = None;
                        response.commands = vec![set_outline(spot.id, &base)];
                    } else {
                        response.message = Some("An outline needs three points".into());
                    }
                } else if !moved && base != was {
                    response.commands = vec![set_outline(spot.id, &base)];
                }
            }
        }
    }

    fn close(&mut self, options: DrawOptions, response: &mut Response) {
        let ring = self.ring(options.form, None);
        if ring.len() < 3 {
            response.message = Some("Click at least three points".into());
            return;
        }
        finish(options, ring, response);
        self.knots.clear();
        self.pulled.clear();
    }

    /// A drag that never happened.
    fn cancel(&mut self, response: &mut Response) {
        match std::mem::take(&mut self.held) {
            Held::Change {
                spot,
                was,
                moved: true,
                ..
            } => {
                response.commands = vec![set_outline(spot.id, &was)];
                response.done = true;
            }
            Held::Knot => drop(self.knots.pop()),
            _ => {}
        }
        self.at = None;
        self.hover = None;
    }

    fn cursor(&self, form: Form, pixel: f32) -> &'static str {
        let near = |k: &Knot| self.at.is_some_and(|p| (k.at - p).length() < NEAR * pixel);
        match (&self.held, self.hover) {
            (Held::Change { .. }, _) => "move",
            (Held::None, Some(spot)) => match spot.part {
                Part::Side(_) => "copy",
                _ => "move",
            },
            _ if matches!(form, Form::Polygon | Form::Curve)
                && self.knots.len() > 2
                && near(&self.knots[0]) =>
            {
                "pointer"
            }
            _ => "crosshair",
        }
    }

    fn draw<S: Space>(&self, space: &S, context: &Context, lens: &Lens, out: &mut Drawing) {
        let options = context.options.draw;
        let color = match (options.cut, options.material.color()) {
            (true, _) => RED,
            (false, Some(color)) => color,
            _ => BLUE,
        };
        let mut pen = Pen::new(lens, flat(lens_center(lens)), out);
        let changed = match &self.held {
            Held::Change {
                spot, now, crossed, ..
            } => Some((spot.id, now.clone(), *crossed)),
            _ => None,
        };
        let open = self
            .outline_of(space, context)
            .map(|(id, r)| (id, r, false));
        if let Some((id, rings, crossed)) = changed.or(open) {
            self.points(&mut pen, id, &rings, crossed);
        }
        match (&self.held, self.at) {
            (Held::Line(line), _) => {
                fill(&mut pen, line, color);
                border(&mut pen, line, color, false);
                pen.disc(flat(line[0]), 4.0, color, 1.0);
            }
            (Held::Corner(from), Some(at)) => {
                let ring = match options.form {
                    Form::Ellipse => ellipse(from.lerp(at, 0.5), (at - *from) * 0.5),
                    _ => rectangle(*from, at),
                };
                let points = corners(&ring);
                fill(&mut pen, &points, color);
                border(&mut pen, &points, color, true);
            }
            _ if self.is_open() => self.open_line(&mut pen, options.form, color),
            _ => {}
        }
    }

    /// The points so far, with the line to the pointer.
    fn open_line(&self, pen: &mut Pen, form: Form, color: Vec3) {
        let first = self.knots[0].at;
        let closes = |p: &Vec2| self.knots.len() > 2 && (*p - first).length() < NEAR * pen.pixel;
        let next = self.at.filter(|_| matches!(self.held, Held::None));
        let closing = matches!(self.held, Held::Close) || next.as_ref().is_some_and(closes);
        let ring = self.ring(form, next.filter(|_| !closing));
        let points = corners(&ring);
        fill(pen, &points, color);
        if closing || ring.len() < 3 {
            border(pen, &points, color, closing);
        } else {
            // The way back to the first point is only a guess yet.
            let last = crate::outline::side(&ring[ring.len() - 1], &ring[0], 0.5 * pen.pixel);
            let sure = points.len() + 1 - last.len();
            border(pen, &points[..sure.max(1)], color, false);
            for ends in points[sure - 1..].windows(2) {
                pen.ribbon(flat(ends[0]), flat(ends[1]), 1.5, color, 0.4);
            }
            pen.ribbon(flat(points[points.len() - 1]), flat(first), 1.5, color, 0.4);
        }
        for (k, knot) in self.knots.iter().enumerate() {
            if self.pulled[k] && k + 1 == self.knots.len() {
                handle(pen, knot.at, knot.at + knot.ahead);
                handle(pen, knot.at, knot.at + knot.behind);
            }
            let large = k == 0 && closing;
            let tint = if k == 0 { YELLOW } else { WHITE };
            point(pen, knot.at, if large { 7.5 } else { 4.5 }, tint);
        }
    }

    /// The outline of the selected body with its points.
    fn points(&self, pen: &mut Pen, id: u32, rings: &[Ring], crossed: bool) {
        let color = if crossed { RED } else { BLUE };
        for (r, ring) in rings.iter().enumerate() {
            border(pen, &corners(ring), color, true);
            for (k, knot) in ring.iter().enumerate() {
                let own = |s: Option<Spot>, part: Part| {
                    s == Some(Spot {
                        id,
                        ring: r,
                        index: k,
                        part,
                    })
                };
                if self.shows_handles(id, r, k) {
                    for tip in [knot.ahead, knot.behind] {
                        if tip != Vec2::ZERO {
                            handle(pen, knot.at, knot.at + tip);
                        }
                    }
                }
                let radius = if own(self.hover, Part::Point) {
                    7.0
                } else {
                    4.5
                };
                let tint = if self.shows_handles(id, r, k) {
                    YELLOW
                } else {
                    WHITE
                };
                point(pen, knot.at, radius, tint);
                if let Some(Spot {
                    part: Part::Side(t),
                    ..
                }) = self.hover
                    && own(self.hover, Part::Side(t))
                    && matches!(self.held, Held::None)
                {
                    let mut with = ring.clone();
                    let new = insert(&mut with, k, t);
                    point(pen, with[new].at, 4.5, YELLOW);
                }
            }
        }
    }
}

fn lens_center(lens: &Lens) -> Vec2 {
    plane(lens, 0.0, 0.0)
}

fn point(pen: &mut Pen, at: Vec2, radius: f32, color: Vec3) {
    pen.disc(flat(at), radius + 1.8, DARK, 0.85);
    pen.disc(flat(at), radius, color, 1.0);
}

fn handle(pen: &mut Pen, from: Vec2, to: Vec2) {
    pen.ribbon(flat(from), flat(to), 1.5, YELLOW, 0.9);
    point(pen, to, 3.6, YELLOW);
}

fn border(pen: &mut Pen, points: &[Vec2], color: Vec3, closed: bool) {
    let n = points.len();
    let sides = if closed { n } else { n.saturating_sub(1) };
    for (width, tint, alpha) in [(4.6, DARK, 0.35), (2.4, color, 1.0)] {
        for k in 0..sides {
            let ends = (flat(points[k]), flat(points[(k + 1) % n]));
            pen.ribbon(ends.0, ends.1, width, tint, alpha);
            if n < 200 {
                pen.disc(ends.0, 0.5 * width, tint, alpha);
            }
        }
    }
}

fn fill(pen: &mut Pen, points: &[Vec2], color: Vec3) {
    // A line that crosses itself has no area that is easy to show.
    let Ok(points) = outline(points) else {
        return;
    };
    for part in convex_parts(&points) {
        let p: Vec<Vec3> = part.iter().map(|&i| flat(points[i])).collect();
        for k in 1..p.len() - 1 {
            pen.triangle([p[0], p[k], p[k + 1]], color, 0.3);
        }
    }
}

fn finish(options: DrawOptions, points: Ring, response: &mut Response) {
    let material = json!(options.material).as_str().map(str::to_owned);
    let matter = options.material != Matter::Plain && !options.cut;
    response.done = true;
    response.commands = vec![Command::Draw {
        points,
        holes: Vec::new(),
        smooth: false,
        id: None,
        cut: options.cut,
        material: material.filter(|_| matter),
        name: None,
    }];
}

impl Viewport {
    /// Whether this event belongs to the tool that draws.
    pub(super) fn sketches(&self, context: &Context, input: &Pointer) -> bool {
        let free = matches!(self.gesture, super::Gesture::None);
        let ours = match input.kind {
            PointerKind::Down => input.button == 0,
            _ => free,
        };
        free && ours && context.tool == Tool::Draw && self.camera.is_flat()
    }

    pub(super) fn sketch<S: Space>(
        &mut self,
        space: &S,
        context: &Context,
        lens: &Lens,
        input: Pointer,
    ) -> Response {
        let (p, keys) = (plane(lens, input.x, input.y), input.keys);
        let pixel = lens.pixel_size(flat(p));
        let sketch = &mut self.sketch;
        let form = context.options.draw.form;
        let mut response = Response {
            changed: true,
            ..Response::default()
        };
        match input.kind {
            PointerKind::Down if sketch.is_held() => {}
            PointerKind::Down => sketch.press(space, context, p, pixel, keys),
            PointerKind::Move => sketch.go(space, context, p, pixel, keys, &mut response),
            PointerKind::Up => sketch.release(space, context, p, pixel, keys, &mut response),
            PointerKind::Leave => sketch.cancel(&mut response),
            PointerKind::Double if sketch.is_open() => {
                sketch.close(context.options.draw, &mut response);
            }
            PointerKind::Double => {
                if let Some((spot, mut rings)) = sketch.spot(space, context, p, pixel)
                    && spot.part == Part::Point
                {
                    turn_over(&mut rings[spot.ring], spot.index);
                    response.commands = vec![set_outline(spot.id, &rings)];
                    response.done = true;
                }
            }
        }
        if input.kind != PointerKind::Leave {
            sketch.at = Some(match &sketch.held {
                Held::Corner(from) => Sketch::corner(*from, p, context, keys),
                Held::None if matches!(form, Form::Polygon | Form::Curve) => {
                    let first = sketch.knots.first().map(|k| k.at);
                    let closes = first.filter(|q| (*q - p).length() < NEAR * pixel);
                    closes.unwrap_or_else(|| sketch.aim(p, context, keys))
                }
                _ => p,
            });
        }
        response.cursor = sketch.cursor(form, pixel);
        response
    }

    /// Forgets the points of a sketch that is not complete.
    pub fn drop_sketch(&mut self) {
        self.sketch = Sketch::default();
    }

    /// Takes the last point of a sketch back. False if there is none.
    pub fn undo_sketch(&mut self) -> bool {
        self.sketch.take_back()
    }

    #[must_use]
    pub fn is_sketching(&self) -> bool {
        self.sketch.is_open()
    }

    pub(super) fn draw_sketch<S: Space>(
        &self,
        space: &S,
        context: &Context,
        lens: &Lens,
        out: &mut Drawing,
    ) {
        if context.tool == Tool::Draw && self.camera.is_flat() {
            self.sketch.draw(space, context, lens, out);
        }
    }
}
