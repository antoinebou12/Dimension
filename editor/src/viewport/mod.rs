//! The picture as a tool: camera, picking, handles, cuts and pulls. It changes nothing by itself. It
//! turns the pointer into commands, so undo, tests and the MCP server see the same thing as a mouse.

mod brush;
pub(crate) mod camera;
mod handles;
mod lamps;
pub(crate) mod math;
mod pen;
mod sketch;
mod stroke;
mod trail;

use crate::command::{Brush, Command, SelectMode, Tool};
use crate::space::{Drawing, Grab, Hit, Space, TreeNode};
use brush::Shaping;
use camera::Camera;
use handles::{Change, Drag, Handles, Part};
use math::{Quat, Vec3, Y, add, angles, inverse, meet, scale, sub, turn, up_to};
use parse::json::{Map, Value, json};
use pen::Pen;
use render::studio::{Eye, Lens, Light};
use sketch::{DrawOptions, Sketch};
use std::f32::consts::FRAC_PI_2;
use stroke::Stroke;
use trail::Knot;

/// How far the pointer may move in pixels during a click.
const CLICK: f32 = 4.0;

#[derive(Clone, Debug, PartialEq)]
pub struct ToolOptions {
    /// Share of a body that the blade goes through.
    pub cut_depth: f32,
    /// Thickness of the blade in meters.
    pub cut_kerf: f32,
    pub snap: bool,
    pub snap_move: f32,
    /// In degrees.
    pub snap_angle: f32,
    pub grab_stiffness: f32,
    pub decal_picture: String,
    pub decal_size: f32,
    pub brush: Brush,
    /// In meters.
    pub brush_radius: f32,
    /// From 0 to 1.
    pub brush_strength: f32,
    pub draw: DrawOptions,
}

impl Default for ToolOptions {
    fn default() -> Self {
        Self {
            cut_depth: 1.0,
            cut_kerf: 0.01,
            snap: false,
            snap_move: 0.25,
            snap_angle: 15.0,
            grab_stiffness: 0.5,
            decal_picture: "warning".into(),
            decal_size: 0.5,
            brush: Brush::Raise,
            brush_radius: 1.5,
            brush_strength: 0.5,
            draw: DrawOptions::default(),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    pub tool: Tool,
    pub options: &'a ToolOptions,
    pub selection: &'a [u32],
    pub running: bool,
    pub locked: &'a [u32],
    /// The ground and what belongs to it. A drag on it turns the view.
    pub scenery: &'a [u32],
}

impl Context<'_> {
    fn is_free(&self, id: u32) -> bool {
        !self.locked.contains(&id) && !self.scenery.contains(&id)
    }

    /// Whether a drag on an object moves it, without a handle.
    fn moves(&self, id: u32) -> bool {
        matches!(self.tool, Tool::Select | Tool::Move) && !self.running && self.is_free(id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerKind {
    Down,
    Move,
    Up,
    Double,
    /// The pointer left, or the person pressed Escape: the drag never happened.
    Leave,
}

#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    pub kind: PointerKind,
    pub x: f32,
    pub y: f32,
    pub button: i32,
    pub buttons: u32,
    /// Shift 1, control 2, alt 4.
    pub keys: u32,
}

/// What the desk has to do after an event.
#[derive(Clone, Debug, Default)]
pub struct Response {
    pub commands: Vec<Command>,
    /// `Some(None)` lets go.
    pub grab: Option<Option<Grab>>,
    /// A drag is over: the next change is a new step of undo.
    pub done: bool,
    /// The picture is not up to date any more.
    pub changed: bool,
    pub cursor: &'static str,
    /// An object was clicked, at this pixel.
    pub popover: Option<(u32, f32, f32)>,
    pub message: Option<String>,
    /// The present change in a few characters, to show next to the pointer.
    pub readout: Option<String>,
}

/// An object before it is dragged.
#[derive(Clone, Copy, Debug)]
struct Moved {
    id: u32,
    start: (Vec3, Quat, Vec3),
}

#[derive(Clone, Debug, Default)]
enum Gesture {
    #[default]
    None,
    /// A button is down, and nobody knows yet whether it is a click or a drag.
    Press {
        button: i32,
        hit: Option<Hit>,
        /// A lamp or a path.
        lamp: Option<u32>,
        part: Option<Part>,
        knot: Option<(u32, usize)>,
    },
    Orbit,
    Pan,
    Handle {
        drag: Drag,
        objects: Vec<Moved>,
    },
    Pull {
        id: u32,
        /// The place that was taken, seen from the body.
        local: Vec3,
        from: Vec3,
        to: Vec3,
    },
    Cut(Stroke),
    Frame(Stroke),
    /// A path that is drawn by hand.
    Trail(Vec<Vec3>),
    Knot(Knot),
    Shape(Shaping),
}

#[derive(Clone, Debug)]
pub struct Viewport {
    camera: Camera,
    pixels: f32,
    gesture: Gesture,
    start: [f32; 2],
    last: [f32; 2],
    hover: Option<Part>,
    /// The point of the selected path under the pointer.
    knot: Option<usize>,
    /// The ground under the brush.
    brush: Option<Vec3>,
    /// A drag beside an object turns the head, not the scene.
    pub flying: bool,
    /// Where the view was before that of the camera.
    free: Option<camera::Pose>,
    /// Place, target and height of the camera in the scene, while the picture is that of the camera.
    follows: Option<(Vec3, Vec3, f32)>,
    /// The lights of the last picture, to pick their symbols.
    lights: Vec<Light>,
    sketch: Sketch,
}

impl Viewport {
    #[must_use]
    pub fn new(flat: bool) -> Self {
        Self {
            camera: Camera::new(flat),
            pixels: 1.0,
            gesture: Gesture::None,
            start: [0.0; 2],
            last: [0.0; 2],
            hover: None,
            knot: None,
            brush: None,
            flying: false,
            free: None,
            follows: None,
            lights: Vec::new(),
            sketch: Sketch::default(),
        }
    }

    /// Size in CSS pixels, and device pixels per CSS pixel.
    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        self.camera.resize(width, height);
        self.pixels = scale.clamp(0.25, 8.0);
    }

    #[must_use]
    pub fn eye(&self) -> Eye {
        self.camera.eye()
    }

    #[must_use]
    pub fn device_scale(&self) -> f32 {
        self.pixels
    }

    /// Goes on with a move of the camera. True if the picture changed.
    pub fn tick(&mut self, ms: f32) -> bool {
        self.camera.tick(ms)
    }

    /// Moves the eye by so many meters to the right, up and ahead.
    pub fn fly(&mut self, way: [f32; 3]) {
        if !self.camera.is_flat() {
            self.follows = None;
            self.camera.orthographic = false;
            self.camera.fly(way);
        }
    }

    /// Place, target and height in radians, for a camera that sees the same.
    #[must_use]
    pub fn stand(&self) -> ([f32; 3], [f32; 3], f32) {
        self.camera.stand()
    }

    /// Whether the picture is that of the camera in the scene.
    #[must_use]
    pub fn is_camera(&self) -> bool {
        self.follows.is_some()
    }

    pub fn wheel(&mut self, delta: f32, x: f32, y: f32) {
        self.follows = None;
        self.camera.zoom(delta, x, y);
    }

    /// Goes along with the camera of the scene while the picture is that of the camera.
    pub fn follow<S: Space>(&mut self, space: &S) {
        let now = space.camera().filter(|_| self.follows.is_some());
        if now != self.follows
            && let Some((at, target, fov)) = now
        {
            self.follows = now;
            self.camera.stand_at(at, target, fov.to_radians());
        }
    }

    #[must_use]
    pub fn project(&self, point: [f32; 3]) -> Option<[f32; 2]> {
        self.camera.lens().project(point)
    }

    /// The first surface under a pixel, else the floor, or the plane in 2D.
    pub fn place<S: Space>(&self, space: &S, x: f32, y: f32) -> Option<[f32; 3]> {
        let ray = self.camera.lens().ray(x, y);
        if self.camera.is_flat() {
            return Some([ray.0[0], ray.0[1], 0.0]);
        }
        let hit = space.pick(ray.0, ray.1).map(|hit| hit.point);
        hit.or_else(|| meet(ray, [0.0; 3], Y).filter(|p| math::length(sub(*p, ray.0)) < 500.0))
    }

    /// The command `view`.
    pub fn view<S: Space>(
        &mut self,
        space: &S,
        selection: &[u32],
        name: &str,
    ) -> Result<(), String> {
        let flat = self.camera.is_flat();
        if name == "camera" && self.follows.is_none() {
            self.free = Some(self.camera.pose());
        }
        let was = self.follows.take();
        self.follows = space.camera().filter(|_| name == "camera");
        match name {
            "home" => self
                .camera
                .home(space.start().or_else(|| space.bounds(None))),
            "camera" => {
                let (at, target, fov) =
                    space.camera().ok_or("No camera is in use in this scene")?;
                self.camera.look_from(at, target, fov.to_radians());
            }
            "free" => {
                if let Some(pose) = self.free.take().filter(|_| was.is_some()) {
                    self.camera.go(pose);
                }
            }
            "focus" => {
                let boxes = selection.iter().filter_map(|id| space.bounds(Some(*id)));
                if let Some(bounds) = boxes.reduce(join).or_else(|| space.bounds(None)) {
                    self.camera.focus(bounds);
                }
            }
            _ if flat => return Err(format!("2D has no view \"{name}\", only home and focus")),
            "top" => self.camera.look_along(0.0, FRAC_PI_2),
            "front" => self.camera.look_along(0.0, 0.0),
            "right" => self.camera.look_along(FRAC_PI_2, 0.0),
            "perspective" => self.camera.orthographic = false,
            "orthographic" => self.camera.orthographic = true,
            _ => {
                return Err(format!(
                    "\"{name}\" is not a view: home, camera, free, focus, top, front, right, \
                     perspective or orthographic"
                ));
            }
        }
        Ok(())
    }

    pub fn pointer<S: Space>(&mut self, space: &S, context: &Context, input: Pointer) -> Response {
        let lens = self.camera.lens();
        if self.sketches(context, &input) {
            self.last = [input.x, input.y];
            return self.sketch(space, context, &lens, input);
        }
        let mut response = match input.kind {
            PointerKind::Down => self.down(space, context, &lens, input),
            PointerKind::Move => self.drag(space, context, &lens, input),
            PointerKind::Up => self.up(space, context, &lens, input),
            PointerKind::Double => self.double(space, context, &lens, input),
            PointerKind::Leave => self.cancel(),
        };
        self.last = [input.x, input.y];
        if response.cursor.is_empty() {
            response.cursor = self.cursor(context);
        }
        response
    }

    /// Adds the symbols of the lights, the handles, the cut line and the cord.
    pub fn decorate<S: Space>(&mut self, space: &S, context: &Context, out: &mut Drawing) {
        let lens = self.camera.lens();
        self.lights.clone_from(&out.lights);
        lamps::draw(&self.lights, context.selection, &lens, out);
        self.draw_paths(space, context, &lens, out);
        self.draw_sketch(space, context, &lens, out);
        let (part, dragged) = match &self.gesture {
            Gesture::Handle { drag, .. } => (Some(drag.part), true),
            _ => (self.hover, false),
        };
        if let Some(handles) = self.handles(space, context) {
            let mut pen = Pen::new(&lens, handles.center, out);
            handles.draw(&lens, part, dragged, &mut pen);
        }
        match &self.gesture {
            Gesture::Cut(stroke) => {
                let middle = [0, 1].map(|k| 0.5 * (stroke.from[k] + stroke.to[k]));
                let ray = lens.ray(middle[0], middle[1]);
                let at = space
                    .pick(ray.0, ray.1)
                    .map_or(self.eye().target, |hit| hit.point);
                stroke.draw(&lens, at, out);
            }
            Gesture::Frame(stroke) => frame(stroke, &lens, self.eye().target, out),
            Gesture::Pull { id, local, to, .. } => {
                if let Some((p, q, _)) = space.placement(*id) {
                    let from = add(p, turn(q, *local));
                    let mut pen = Pen::new(&lens, *to, out);
                    pen.ribbon(from, *to, 2.5, [1.0, 0.83, 0.28], 0.95);
                    pen.disc(from, 4.0, [1.0, 0.83, 0.28], 1.0);
                    pen.circle(*to, 8.0, 2.0, [1.0, 1.0, 1.0], 0.9);
                }
            }
            _ => {}
        }
        if let Some(at) = self.brush.filter(|_| context.tool == Tool::Sculpt) {
            brush::ring(space, &lens, at, context.options.brush_radius, out);
        }
    }

    /// Marks a triangle, also through what stands in front of it.
    pub fn mark(&self, corners: [Vec3; 3], out: &mut Drawing) {
        const COLOR: Vec3 = [1.0, 0.83, 0.28];
        let lens = self.camera.lens();
        let [a, b, c] = corners;
        let mut pen = Pen::new(&lens, scale(add(add(a, b), c), 1.0 / 3.0), out);
        pen.triangle(corners, COLOR, 0.45);
        for [from, to] in [[a, b], [b, c], [c, a]] {
            pen.ribbon(from, to, 2.5, COLOR, 1.0);
        }
    }

    /// Origin and direction of what is seen at a point.
    pub fn ray(&self, x: f32, y: f32) -> (Vec3, Vec3) {
        self.camera.lens().ray(x, y)
    }

    fn handles<S: Space>(&self, space: &S, context: &Context) -> Option<Handles> {
        if let Gesture::Handle { drag, objects } = &self.gesture {
            let place = space.placement(objects.first()?.id)?;
            let mut handles = Handles::new(context.tool, place.0, place.1, self.camera.is_flat())?;
            if objects.len() > 1 {
                let now = objects
                    .iter()
                    .filter_map(|o| Some(space.placement(o.id)?.0));
                handles.center = handles::middle(&now.collect::<Vec<_>>());
            }
            if !matches!(drag.part, Part::Floor) {
                return Some(handles);
            }
        }
        if context.running {
            return None;
        }
        let objects = movable(space, context, context.selection);
        let places: Vec<_> = objects.iter().map(|o| o.start.0).collect();
        let turned = if objects.len() == 1 {
            objects[0].start.1
        } else {
            [1.0, 0.0, 0.0, 0.0]
        };
        (!objects.is_empty())
            .then(|| handles::middle(&places))
            .and_then(|center| Handles::new(context.tool, center, turned, self.camera.is_flat()))
    }

    fn down<S: Space>(
        &mut self,
        space: &S,
        context: &Context,
        lens: &Lens,
        input: Pointer,
    ) -> Response {
        if !matches!(self.gesture, Gesture::None) {
            return Response::default();
        }
        self.start = [input.x, input.y];
        self.last = self.start;
        let ray = lens.ray(input.x, input.y);
        let handles = (input.button == 0)
            .then(|| self.handles(space, context))
            .flatten();
        let part = handles.and_then(|h| h.hit(lens, input.x, input.y));
        let at = [input.x, input.y];
        let lamp = lamps::hit(&self.lights, lens, input.x, input.y)
            .or_else(|| trail::curve(space, lens, at));
        self.gesture = Gesture::Press {
            button: input.button,
            hit: if lamp.is_none() {
                space.pick(ray.0, ray.1)
            } else {
                None
            },
            lamp,
            part,
            knot: trail::knot(space, context, lens, at),
        };
        Response::default()
    }

    fn drag<S: Space>(
        &mut self,
        space: &S,
        context: &Context,
        lens: &Lens,
        input: Pointer,
    ) -> Response {
        let mut response = Response::default();
        let step = [input.x - self.last[0], input.y - self.last[1]];
        if let Gesture::Press {
            button,
            hit,
            lamp,
            part,
            knot,
        } = self.gesture
        {
            let far = (input.x - self.start[0]).hypot(input.y - self.start[1]) > CLICK;
            if !far {
                return response;
            }
            let target = lamp.or(hit.map(|h| h.id));
            self.gesture = if let Some(knot) = knot.filter(|_| button == 0 && part.is_none())
                && let Some(knot) = Knot::new(space, knot, lens, self.start, input.keys & 1 != 0)
            {
                Gesture::Knot(knot)
            } else {
                self.begin(space, context, lens, button, input.keys, hit, target, part)
            };
            if let Gesture::Orbit | Gesture::Pan = self.gesture {
                self.follows = None;
            }
            if let Gesture::Handle { objects, .. } = &self.gesture
                && !objects.iter().any(|o| context.selection.contains(&o.id))
            {
                response.commands.push(Command::Select {
                    ids: objects.iter().map(|o| o.id).collect(),
                    mode: SelectMode::Replace,
                });
            }
            if context.tool == Tool::Grab && button == 0 && hit.is_some() && !context.running {
                response.message = Some("Press play first, then pull".into());
            }
        }
        response.changed = true;
        let options = context.options;
        let ground = (context.tool == Tool::Sculpt)
            .then(|| brush::ground(space, lens, [input.x, input.y]))
            .flatten();
        let ground = ground.map(|(_, at)| at);
        let brush_moved = std::mem::replace(&mut self.brush, ground) != ground;
        let steps = [options.snap_move, options.snap_angle.to_radians(), 0.1];
        let snaps = options.snap != (input.keys & 2 != 0);
        let steps = snaps.then_some(steps);
        match &mut self.gesture {
            Gesture::Orbit if self.flying => self.camera.look(step[0], step[1]),
            Gesture::Orbit => self.camera.orbit(step[0], step[1]),
            Gesture::Pan => self.camera.pan(step[0], step[1]),
            Gesture::Cut(stroke) | Gesture::Frame(stroke) => stroke.to = [input.x, input.y],
            Gesture::Trail(_) => {
                let point = self.camera_point(space, lens, input.x, input.y);
                if let (Gesture::Trail(trail), Some(point)) = (&mut self.gesture, point)
                    && trail.len() < 4000
                {
                    trail.push(point);
                }
            }
            Gesture::Shape(shaping) => {
                let command = ground.and_then(|to| shaping.go(options, input.keys, to));
                response.commands.extend(command);
            }
            Gesture::Knot(knot) => {
                let changed = knot.change(space, lens, [input.x, input.y], steps);
                if let Some((command, text)) = changed {
                    self.knot = Some(knot.index);
                    response.readout = Some(text);
                    response.commands.push(command);
                }
            }
            Gesture::Handle { drag, objects } => {
                let change = drag.change(lens, input.x, input.y, steps);
                if let Some(change) = change {
                    response.readout = Some(change.text());
                    let change = set_all(&change, drag.center, objects);
                    response.commands.push(change);
                }
            }
            Gesture::Pull { id, from, to, .. } => {
                if let Some(p) = meet(lens.ray(input.x, input.y), *from, lens.forward()) {
                    *to = p;
                    response.grab = Some(Some(Grab {
                        id: *id,
                        from: *from,
                        to: p,
                    }));
                }
            }
            Gesture::None | Gesture::Press { .. } => {
                let handles = self.handles(space, context);
                let hover = handles.and_then(|h| h.hit(lens, input.x, input.y));
                let knot = trail::knot(space, context, lens, [input.x, input.y]).map(|k| k.1);
                response.changed = hover != self.hover || knot != self.knot || brush_moved;
                (self.hover, self.knot) = (hover, knot);
                if knot.is_some() {
                    response.cursor = "move";
                } else if hover.is_none()
                    && !matches!(context.tool, Tool::Cut | Tool::Path | Tool::Sculpt)
                {
                    let ray = lens.ray(input.x, input.y);
                    let over = lamps::hit(&self.lights, lens, input.x, input.y)
                        .or_else(|| trail::curve(space, lens, [input.x, input.y]))
                        .or_else(|| space.pick(ray.0, ray.1).map(|hit| hit.id));
                    response.cursor = match (context.tool, over) {
                        (Tool::Decal, Some(_)) => "copy",
                        (Tool::Decal, None) => "not-allowed",
                        (_, Some(id)) if context.moves(id) => "move",
                        (Tool::Grab, Some(_)) => "grab",
                        (_, Some(id)) if context.running && context.is_free(id) => "grab",
                        (_, Some(_)) => "pointer",
                        _ => "default",
                    };
                }
            }
        }
        response
    }

    /// Decides what a drag does.
    #[allow(clippy::too_many_arguments)]
    fn begin<S: Space>(
        &self,
        space: &S,
        context: &Context,
        lens: &Lens,
        button: i32,
        keys: u32,
        hit: Option<Hit>,
        target: Option<u32>,
        part: Option<Part>,
    ) -> Gesture {
        let flat = self.camera.is_flat();
        let line = Stroke {
            from: self.start,
            to: self.start,
        };
        match button {
            0 => {}
            2 if !flat && keys & 1 == 0 => return Gesture::Orbit,
            _ => return Gesture::Pan,
        }
        if let (Some(part), Some(handles)) = (part, self.handles(space, context))
            && let Some(drag) = Drag::new(part, &handles, lens, self.start, None)
        {
            return Gesture::Handle {
                drag,
                objects: movable(space, context, context.selection),
            };
        }
        if context.tool == Tool::Cut {
            return Gesture::Cut(line);
        }
        if context.tool == Tool::Path
            && let Some(point) = self.camera_point(space, lens, self.start[0], self.start[1])
        {
            return Gesture::Trail(vec![point]);
        }
        if context.tool == Tool::Sculpt
            && let Some(ground) = brush::ground(space, lens, self.start)
        {
            return Gesture::Shape(Shaping::new(ground));
        }
        let moving = |id: u32| space.bodies().iter().any(|body| body.id == id);
        if let Some(hit) = hit.filter(|h| context.running && context.is_free(h.id) && moving(h.id))
            && let Some((p, q, _)) = space.placement(hit.id)
        {
            return Gesture::Pull {
                id: hit.id,
                local: turn(inverse(q), sub(hit.point, p)),
                from: hit.point,
                to: hit.point,
            };
        }
        if let Some(id) = target.filter(|id| context.moves(*id)) {
            let selected = context.selection.contains(&id)
                || has_ancestor(&space.tree(), id, context.selection);
            let ids = if selected { context.selection } else { &[id] };
            let objects = movable(space, context, ids);
            let places: Vec<_> = objects.iter().map(|o| o.start.0).collect();
            let center = handles::middle(&places);
            let at = hit.map_or(center, |h| h.point);
            let handles = Handles::new(Tool::Move, center, [1.0, 0.0, 0.0, 0.0], flat);
            // Over the floor, unless it is seen from its edge.
            let steep = lens.ray(self.start[0], self.start[1]).1[1].abs() > 0.2;
            let part = if !flat && steep {
                Part::Floor
            } else {
                Part::Free
            };
            let drag = handles
                .filter(|_| !objects.is_empty())
                .and_then(|handles| Drag::new(part, &handles, lens, self.start, Some(at)));
            if let Some(drag) = drag {
                return Gesture::Handle { drag, objects };
            }
        }
        match (keys & 1 != 0, flat) {
            (true, _) => Gesture::Frame(line),
            (false, true) => Gesture::Pan,
            (false, false) => Gesture::Orbit,
        }
    }

    fn up<S: Space>(
        &mut self,
        space: &S,
        context: &Context,
        lens: &Lens,
        input: Pointer,
    ) -> Response {
        let mut response = Response {
            changed: true,
            ..Response::default()
        };
        match std::mem::take(&mut self.gesture) {
            Gesture::Press {
                button: 0,
                hit,
                lamp,
                knot,
                ..
            } => {
                if context.tool == Tool::Path {
                    let point = self.camera_point(space, lens, input.x, input.y);
                    match trail::click(space, context, point, knot) {
                        Ok(command) => response.commands = command.into_iter().collect(),
                        Err(message) => response.message = Some(message),
                    }
                    response.done = true;
                } else if context.tool == Tool::Sculpt {
                    match brush::ground(space, lens, [input.x, input.y]) {
                        Some(ground) => {
                            let dab = Shaping::new(ground).dab(context.options, input.keys);
                            response.commands = vec![dab];
                        }
                        None => response.message = Some("Click on a terrain to shape it".into()),
                    }
                    response.done = true;
                } else if knot.is_none() {
                    self.click(space, context, hit, lamp, input, &mut response);
                }
            }
            Gesture::Trail(trail) => {
                response.commands = trail::finish(&trail, lens).into_iter().collect();
                response.done = true;
            }
            Gesture::Handle { .. } | Gesture::Knot(_) | Gesture::Shape(_) => {
                response.done = true;
            }
            Gesture::Pull { .. } => response.grab = Some(None),
            Gesture::Cut(stroke) => {
                let flat = self.camera.is_flat();
                let options = context.options;
                match stroke.commands(space, lens, options, context.locked, flat) {
                    Ok(cuts) => response.commands = together(cuts, "Cut").into_iter().collect(),
                    Err(message) => response.message = Some(message),
                }
                response.done = true;
            }
            Gesture::Frame(stroke) => {
                let ids = framed(space, lens, &stroke);
                response.commands = vec![Command::Select {
                    ids,
                    mode: SelectMode::Add,
                }];
            }
            _ => {}
        }
        response
    }

    fn click<S: Space>(
        &self,
        space: &S,
        context: &Context,
        hit: Option<Hit>,
        lamp: Option<u32>,
        input: Pointer,
        response: &mut Response,
    ) {
        if context.tool == Tool::Decal {
            match hit {
                Some(hit) => response.commands = vec![decal(space, context.options, hit)],
                None => response.message = Some("Click on a surface to stick a decal on it".into()),
            }
            response.done = true;
            return;
        }
        let id = lamp.or(hit.map(|h| h.id));
        let mode = match input.keys & 3 {
            0 => SelectMode::Replace,
            1 => SelectMode::Add,
            _ => SelectMode::Toggle,
        };
        if id.is_none() && mode != SelectMode::Replace {
            return;
        }
        response.commands = vec![Command::Select {
            ids: id.into_iter().collect(),
            mode,
        }];
        if let Some(id) = id.filter(|_| mode == SelectMode::Replace) {
            response.popover = Some((id, input.x, input.y));
        }
    }

    /// Where a path would get a point.
    fn camera_point<S: Space>(&self, space: &S, lens: &Lens, x: f32, y: f32) -> Option<Vec3> {
        let ray = lens.ray(x, y);
        let hit = space.pick(ray.0, ray.1).map(|hit| hit.point);
        let floor = || meet(ray, [0.0; 3], Y).filter(|p| math::length(sub(*p, ray.0)) < 200.0);
        hit.or_else(floor)
    }

    fn double<S: Space>(
        &mut self,
        space: &S,
        context: &Context,
        lens: &Lens,
        input: Pointer,
    ) -> Response {
        self.gesture = Gesture::None;
        if context.tool == Tool::Path {
            // The path is complete, and the next click starts another one.
            return Response {
                commands: vec![Command::Select {
                    ids: Vec::new(),
                    mode: SelectMode::Replace,
                }],
                changed: true,
                ..Response::default()
            };
        }
        let ray = lens.ray(input.x, input.y);
        let lamp = lamps::hit(&self.lights, lens, input.x, input.y);
        let id = lamp.or_else(|| space.pick(ray.0, ray.1).map(|h| h.id));
        if let Some(bounds) = id.and_then(|id| space.bounds(Some(id))) {
            self.camera.focus(bounds);
        }
        Response {
            changed: true,
            ..Response::default()
        }
    }

    fn cancel(&mut self) -> Response {
        let mut response = Response {
            changed: true,
            ..Response::default()
        };
        match std::mem::take(&mut self.gesture) {
            Gesture::Handle { drag, objects } => {
                response.commands = vec![set_all(&drag.nothing(), drag.center, &objects)];
                response.done = true;
            }
            Gesture::Pull { .. } => response.grab = Some(None),
            Gesture::Knot(knot) => {
                response.commands = vec![knot.undo()];
                response.done = true;
            }
            Gesture::Shape(_) => response.done = true,
            _ => {}
        }
        self.hover = None;
        self.brush = None;
        response
    }

    fn cursor(&self, context: &Context) -> &'static str {
        match &self.gesture {
            Gesture::Orbit | Gesture::Pan | Gesture::Pull { .. } => "grabbing",
            Gesture::Handle { .. } | Gesture::Knot(_) => "move",
            Gesture::Cut(_) | Gesture::Frame(_) | Gesture::Trail(_) => "crosshair",
            _ if self.hover.is_some() || self.knot.is_some() => "move",
            _ if matches!(context.tool, Tool::Cut | Tool::Path | Tool::Sculpt) => "crosshair",
            _ => "default",
        }
    }
}

/// The objects that are not locked and do not move with a parent that is among them.
fn movable<S: Space>(space: &S, context: &Context, ids: &[u32]) -> Vec<Moved> {
    let free = |id: &&u32| !context.locked.contains(id);
    let mut ids: Vec<u32> = ids.iter().filter(free).copied().collect();
    if ids.len() > 1 {
        let tree = space.tree();
        let all = ids.clone();
        ids.retain(|id| !has_ancestor(&tree, *id, &all));
    }
    let object = |id: u32| {
        Some(Moved {
            id,
            start: space.placement(id)?,
        })
    };
    ids.into_iter().filter_map(object).collect()
}

fn has_ancestor(tree: &[TreeNode], id: u32, among: &[u32]) -> bool {
    let parent = |id: u32| tree.iter().find(|n| n.id == id).and_then(|n| n.parent);
    std::iter::successors(parent(id), |id| parent(*id))
        .take(tree.len())
        .any(|id| among.contains(&id))
}

fn set(id: u32, path: &str, value: Vec3) -> Command {
    let value = value.map(|v| (f64::from(v) * 1e5).round() / 1e5);
    Command::Set {
        id: Some(id),
        path: path.into(),
        value: json!(value),
    }
}

/// One command, or a list of them as one step of undo.
fn together(mut commands: Vec<Command>, label: &str) -> Option<Command> {
    match commands.len() {
        0 | 1 => commands.pop(),
        _ => Some(Command::Batch {
            commands,
            label: Some(label.into()),
        }),
    }
}

fn set_all(change: &Change, center: Vec3, objects: &[Moved]) -> Command {
    let label = match change {
        Change::Move(_) => "Move",
        Change::Turn(..) => "Rotate",
        Change::Stretch(_) => "Scale",
    };
    let sets = objects.iter().flat_map(|object| {
        let values = change.values(change.apply(center, object.start), objects.len() == 1);
        values
            .into_iter()
            .map(|(path, value)| set(object.id, path, value))
    });
    together(sets.collect(), label).expect("a drag has an object")
}

fn decal<S: Space>(space: &S, options: &ToolOptions, hit: Hit) -> Command {
    let mut values = Map::new();
    let mut put = |path: &str, value: Value| values.insert(path.into(), value);
    put("transform.position", json!(hit.point));
    put("transform.rotation", json!(angles(up_to(hit.normal))));
    put("decal.picture", json!(options.decal_picture));
    put("decal.size", json!(options.decal_size));
    let tree = space.tree();
    let name = tree
        .iter()
        .find(|n| n.id == hit.id)
        .map(|n| format!("Decal on {}", n.name));
    Command::Add {
        kind: "decal".into(),
        at: Some(hit.point),
        name,
        set: Some(values),
    }
}

/// Everything whose middle is in the rectangle.
fn framed<S: Space>(space: &S, lens: &Lens, stroke: &Stroke) -> Vec<u32> {
    let inside = |node: &TreeNode| {
        let [x, y] = lens.project(space.bounds(Some(node.id))?[0])?;
        let within = |v: f32, k: usize| {
            (stroke.from[k].min(stroke.to[k])..=stroke.from[k].max(stroke.to[k])).contains(&v)
        };
        (within(x, 0) && within(y, 1)).then_some(node.id)
    };
    let tree = space.tree();
    let nodes = tree
        .iter()
        .filter(|n| n.visible && !n.locked && n.group != "environment");
    nodes.filter_map(inside).collect()
}

fn frame(stroke: &Stroke, lens: &Lens, at: Vec3, out: &mut Drawing) {
    let ([a, b], [c, d]) = (stroke.from, stroke.to);
    let corners = [[a, b], [c, b], [c, d], [a, d]]
        .map(|[x, y]| meet(lens.ray(x, y), at, scale(lens.forward(), -1.0)).unwrap_or(at));
    let mut pen = Pen::new(lens, at, out);
    pen.quad(corners, [0.35, 0.6, 1.0], 0.14);
    for k in 0..4 {
        pen.ribbon(
            corners[k],
            corners[(k + 1) % 4],
            1.5,
            [0.45, 0.68, 1.0],
            1.0,
        );
    }
}

/// The box around two boxes. A box is its center and half its size.
fn join(a: [Vec3; 2], b: [Vec3; 2]) -> [Vec3; 2] {
    let low: Vec3 = std::array::from_fn(|i| (a[0][i] - a[1][i]).min(b[0][i] - b[1][i]));
    let high: Vec3 = std::array::from_fn(|i| (a[0][i] + a[1][i]).max(b[0][i] + b[1][i]));
    [scale(add(low, high), 0.5), scale(sub(high, low), 0.5)]
}
