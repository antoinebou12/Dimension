//! The whole Studio: the 3D desk, the 2D desk, the screen and the path tracer. Plain Rust, so that
//! the page, the tests and the MCP server use the same functions. See `docs/studio.md`.

use crate::clock;
use crate::command::Command;
use crate::desk::Desk;
use crate::export::{ExportOptions, FORMATS, Profile, export};
use crate::flat::Flat;
use crate::offline::arguments::{Moment, command};
use crate::offline::{Job, Look, Shot};
use crate::scenarios::{self, SCENARIOS};
use crate::screen::Screen;
use crate::solid::Solid;
use crate::space::{Catalog, CatalogItem, Drawing, Space};
use crate::texture::{self, Recipe};
use crate::viewport::camera::Camera;
use crate::viewport::{Pointer, Viewport};
use parse::json::{Value, json};
use render::studio::StudioRenderer;

/// Time per picture for painting the sky, until it is sharp.
const SKY_MS: f64 = 7.0;
/// The same while the picture stands still. Input is still answered in the next picture.
const IDLE_SKY_MS: f64 = 11.0;

/// Runs the same expression for the desk of the active space.
macro_rules! on {
    ($studio:ident, $desk:ident => $body:expr) => {
        if $studio.in_2d {
            let $desk = &$studio.flat;
            $body
        } else {
            let $desk = &$studio.solid;
            $body
        }
    };
    ($studio:ident, mut $desk:ident => $body:expr) => {
        if $studio.in_2d {
            let $desk = &mut $studio.flat;
            $body
        } else {
            let $desk = &mut $studio.solid;
            $body
        }
    };
}

/// Bytes of a recording for `dimension-render`. The memory of a page ends at 4 GB, and packing needs
/// it twice.
const MOST_FILM: usize = 1 << 30;

pub struct Studio {
    solid: Desk<Solid>,
    flat: Desk<Flat>,
    in_2d: bool,
    /// Changes of the active space.
    turns: u64,
    screen: Option<Screen>,
    /// CSS pixels, and pixels of the screen per CSS pixel.
    size: [f32; 3],
    build_ms: f32,
    sky_ready: bool,
    job: Option<Job>,
}

impl Default for Studio {
    fn default() -> Self {
        Self::new()
    }
}

impl Studio {
    pub fn new() -> Self {
        Self {
            solid: Desk::new(false),
            flat: Desk::new(true),
            in_2d: false,
            turns: 0,
            screen: None,
            size: [1280.0, 720.0, 1.0],
            build_ms: 0.0,
            sky_ready: false,
            job: None,
        }
    }

    // ---- Commands

    /// Runs a command that is written as JSON.
    pub fn run_json(&mut self, command: &str) -> Result<String, String> {
        let command = parse::json::from_str(command).map_err(|e| format!("command: {e}"))?;
        self.run(command).map(|result| result.to_string())
    }

    pub fn run(&mut self, command: Command) -> Result<Value, String> {
        if let Command::LoadPreset { name, space } = &command
            && let Some(scenario) = scenarios::find(name, space.as_deref())
        {
            let json = scenario.scene()?;
            return self.run(Command::Load { json });
        }
        let space = match &command {
            Command::Space { space } => {
                self.enter(space)?;
                return Ok(Value::Null);
            }
            Command::NewScene { space: Some(space) } => Some(space.as_str()),
            Command::LoadPreset {
                space: Some(space), ..
            } => Some(space.as_str()),
            Command::LoadPreset { name, .. } => Some(space_of_preset(name, self.in_2d)?),
            Command::Load { json } => Some(json["space"].as_str().unwrap_or(Solid::NAME)),
            _ => None,
        };
        let before = self.in_2d;
        if let Some(space) = space {
            self.enter(space)?;
        }
        let result = on!(self, mut desk => desk.run(command));
        if result.is_err() && before != self.in_2d {
            self.enter(if before { Flat::NAME } else { Solid::NAME })?;
        }
        result
    }

    fn enter(&mut self, space: &str) -> Result<(), String> {
        let in_2d = match space {
            Flat::NAME => true,
            Solid::NAME => false,
            _ => return Err(format!("space: \"{space}\" is not one of 3d, 2d")),
        };
        if in_2d != self.in_2d {
            self.in_2d = in_2d;
            self.turns += 1;
            if let Some(screen) = &mut self.screen {
                screen.clear();
            }
        }
        Ok(())
    }

    pub fn tick(&mut self, ms: f32) -> bool {
        on!(self, mut desk => desk.tick(ms))
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn gpu_desk(&mut self) -> Result<&mut Desk<Solid>, String> {
        if self.in_2d {
            return Err("GPU playback needs a 3D scene".into());
        }
        Ok(&mut self.solid)
    }

    // ---- What the page shows

    pub fn catalog(&self) -> Value {
        let (solid, flat) = (Solid::catalog(), Flat::catalog());
        let scene = |item: &CatalogItem, space: &str| {
            json!({ "id": item.id, "label": item.label, "icon": item.icon, "hint": item.hint,
                    "space": space })
        };
        let scenes = |catalog: &Catalog, space: &str| -> Vec<Value> {
            let items = catalog.presets.iter();
            items.map(|item| scene(item, space)).collect()
        };
        let mut presets = scenes(&solid, Solid::NAME);
        presets.extend(scenes(&flat, Flat::NAME));
        let scenarios = SCENARIOS.iter().map(|s| scene(&s.item, s.space));
        let scenarios: Vec<Value> = scenarios.collect();
        let active = if self.in_2d { flat } else { solid };
        json!({
            "space": if self.in_2d { Flat::NAME } else { Solid::NAME },
            "groups": active.groups,
            "skies": active.skies,
            "shadings": active.shadings,
            "presets": presets,
            "scenarios": scenarios,
            "textures": texture::catalog(),
            "formats": FORMATS,
        })
    }

    pub fn state(&self) -> Value {
        self.state_since(None)
    }

    /// Leaves out the tree if its `tree_key` is still this one. With thousands of objects, that is
    /// most of the state.
    pub fn state_since(&self, known: Option<u64>) -> Value {
        let mut state = on!(self, desk => desk.state(known));
        state["revision"] = self.revision().into();
        state["profile_csv"] = self.profile().is_ok().into();
        state
    }

    fn profile(&self) -> Result<Profile<'_>, String> {
        use crate::flat::document::{Kind, Motion};
        let error = "Select one unlocked, fixed Hills object or one unlocked terrain";
        let [id] = on!(self,desk => desk.selection()) else {
            return Err(error.into());
        };
        if self.in_2d {
            let node = &self.flat.space.sim().item(*id).ok_or(error)?.node;
            if !node.locked
                && node.physics.motion == Motion::Static
                && matches!(node.kind, Kind::Hills { .. })
            {
                return Ok(Profile::Hills(node));
            }
        } else {
            let node = self.solid.space.scene().node(*id).ok_or(error)?;
            if !node.locked && matches!(node.kind, crate::solid::document::Kind::Terrain { .. }) {
                return Ok(Profile::Terrain(node));
            }
        }
        Err(error.into())
    }

    // A rigid animation track cannot reproduce a change in terrain geometry.
    fn profile_changed(&self, selection: bool) -> bool {
        let ids = selection.then(|| on!(self, desk => desk.selection().iter().flat_map(|&id| desk.space.document().family(id)).collect::<std::collections::HashSet<_>>()));
        let wanted = |id| ids.as_ref().is_none_or(|ids| ids.contains(&id));
        if self.in_2d {
            let sim = self.flat.space.sim();
            let mut previous = None;
            self.flat.timeline.frames().iter().any(|frame| {
                let base = frame.pose.base();
                let key = std::sync::Arc::as_ptr(base);
                if previous.replace(key) == Some(key) {
                    return false;
                }
                base.items.iter().any(|item| {
                    let n = &item.node;
                    wanted(n.id)
                        && matches!(n.kind, crate::flat::document::Kind::Hills { .. })
                        && sim.item(n.id).is_some_and(|now| now.node.kind != n.kind)
                })
            })
        } else {
            let doc = self.solid.space.scene();
            let mut previous = None;
            self.solid.timeline.frames().iter().any(|frame| {
                let cast = frame.pose.cast();
                let key = std::sync::Arc::as_ptr(cast);
                if previous.replace(key) == Some(key) {
                    return false;
                }
                cast.doc.nodes.iter().any(|n| {
                    wanted(n.id)
                        && matches!(n.kind, crate::solid::document::Kind::Terrain { .. })
                        && doc.node(n.id).is_some_and(|now| now.kind != n.kind)
                })
            })
        }
    }

    pub fn revision(&self) -> u64 {
        self.solid.revision() + self.flat.revision() + self.turns
    }

    /// Stays the same as long as the path tracer would draw the same picture.
    pub fn picture_key(&self) -> String {
        on!(self, desk => {
            let sharp = desk.space.sky().sharp.is_some();
            format!("{} {} {sharp}", self.turns, desk.picture_key())
        })
    }

    pub fn inspect(&self, tab: &str, id: Option<u32>) -> Result<Value, String> {
        on!(self, desk => desk.inspect(tab, id)).map(|panel| json!(panel))
    }

    pub fn stats(&self) -> Value {
        let mut stats = on!(self, desk => desk.stats());
        stats["build_ms"] = self.build_ms.into();
        stats["sky_ready"] = self.sky_ready.into();
        stats["draw_ms"] = self.screen.as_ref().map_or(0.0, Screen::ms).into();
        stats["gpu"] = self.screen.as_ref().map_or(Value::Null, Screen::stats);
        #[cfg(target_arch = "wasm32")]
        {
            stats["wasm_bytes"] = (core::arch::wasm32::memory_size(0) as u64 * 65536).into();
        }
        stats
    }

    /// Everything that can move, as it is now.
    pub fn bodies(&self) -> Value {
        on!(self, desk => json!(desk.space.bodies()))
    }

    // ---- The viewport

    /// Draws with this renderer from now on.
    pub fn attach(&mut self, renderer: StudioRenderer) {
        let mut screen = Screen::new(renderer);
        screen.resize(self.size);
        self.screen = Some(screen);
    }

    pub fn screen(&self) -> Option<&Screen> {
        self.screen.as_ref()
    }

    pub fn resize(&mut self, width: f32, height: f32, scale: f32) {
        let finite = |v: f32, low: f32, high: f32| {
            if v.is_finite() {
                v.clamp(low, high)
            } else {
                low
            }
        };
        self.size = [
            finite(width, 1.0, 1e5),
            finite(height, 1.0, 1e5),
            finite(scale, 0.25, 8.0),
        ];
        let [width, height, scale] = self.size;
        self.solid.view.resize(width, height, scale);
        self.flat.view.resize(width, height, scale);
        if let Some(screen) = &mut self.screen {
            screen.resize(self.size);
        }
    }

    pub fn draw(&mut self) -> Result<(), String> {
        let screen = self.screen.as_mut().ok_or("There is no canvas yet")?;
        on!(self, mut desk => {
            let start = clock::now();
            let drawing = desk.drawing();
            self.build_ms += ((clock::now() - start) as f32 - self.build_ms) * 0.1;
            self.sky_ready = desk.space.polish_sky(SKY_MS);
            let (eye, view, sky) = (desk.view.eye(), desk.space.view(), desk.space.sky());
            screen.show(&drawing, eye, view, &sky, desk.selection())
        })
    }

    /// Works on a sharper sky while nothing has to be drawn. True if the next picture looks better.
    pub fn polish(&mut self) -> bool {
        if self.sky_ready {
            return false;
        }
        on!(self, desk => {
            let look = || {
                let sky = desk.space.sky();
                (sky.sharp.is_some(), sky.backdrop.map(|b| b.width))
            };
            let before = look();
            self.sky_ready = desk.space.polish_sky(IDLE_SKY_MS);
            before != look()
        })
    }

    /// Draws what the camera `id`, or else the one in use, sees, without any marks. The middle of the picture, 16 to
    /// 9, is that of the camera. False if there is no camera. The next [`Self::draw`] draws over it.
    pub fn draw_camera(&mut self, id: Option<u32>) -> Result<bool, String> {
        let screen = self.screen.as_mut().ok_or("There is no canvas yet")?;
        let space = &self.solid.space;
        let shape = self.size[0] / self.size[1];
        let eye = match id {
            Some(id) => space.camera_of(id),
            None => space.camera(),
        };
        let eye = eye.filter(|_| !self.in_2d);
        let eye = eye
            .and_then(|(at, target, fov)| Camera::seen_from(at, target, fov.to_radians(), shape));
        let Some(eye) = eye else {
            return Ok(false);
        };
        let mut drawing = Drawing {
            eye: eye.position,
            bare: true,
            ..Drawing::default()
        };
        space.draw(&[], &mut drawing);
        drawing.lines.clear();
        drawing.lines_on_top.clear();
        drawing.triangles_on_top.clear();
        let view = render::studio::ViewSettings {
            grid: false,
            wireframe: false,
            ..space.view()
        };
        screen.glance(&drawing, eye, view, &space.sky())?;
        Ok(true)
    }

    /// Whether a drag beside an object turns the head, not the scene.
    pub fn set_flying(&mut self, on: bool) {
        if self.solid.view.flying != on {
            self.solid.view.flying = on;
            self.turns += 1;
        }
    }

    /// Moves the eye by so many meters to the right, up and ahead.
    pub fn fly(&mut self, way: [f32; 3]) {
        if !self.in_2d && way.iter().all(|v| v.is_finite()) {
            self.solid.view.fly(way);
        }
    }

    pub fn pointer(&mut self, input: Pointer) -> Result<Value, String> {
        on!(self, mut desk => desk.pointer(input))
    }

    pub fn wheel(&mut self, delta: f32, x: f32, y: f32) {
        on!(self, mut desk => desk.view.wheel(delta, x, y));
    }

    /// Middle of an object on the screen, in CSS pixels.
    pub fn project(&self, id: u32) -> Option<[f32; 2]> {
        on!(self, desk => {
            let [center, _] = desk.space.bounds(Some(id))?;
            desk.view.project(center)
        })
    }

    /// Smallest and largest corner of an object as it is now. Lights and cameras have none.
    pub fn bounds(&self, id: u32) -> Option<[[f32; 3]; 2]> {
        on!(self, desk => desk.space.extent(id))
    }

    /// The point of the scene under a point of the screen.
    pub fn place(&self, x: f32, y: f32) -> Option<[f32; 3]> {
        on!(self, desk => desk.view.place(&desk.space, x, y))
    }

    // ---- Files

    /// The scene file as readable JSON.
    pub fn document(&self) -> String {
        on!(self, desk => text_of(&desk.space))
    }

    /// The scene of one space, also of the one that is not active.
    pub fn document_of(&self, space: &str) -> Result<String, String> {
        match space {
            Solid::NAME => Ok(text_of(&self.solid.space)),
            Flat::NAME => Ok(text_of(&self.flat.space)),
            _ => Err(format!("space: \"{space}\" is not one of 3d, 2d")),
        }
    }

    /// Opens a scene in its space as it was left, without a step of undo. The active space stays.
    pub fn restore(&mut self, json: &str) -> Result<(), String> {
        let json: Value = parse::json::from_str(json).map_err(|e| format!("scene: {e}"))?;
        match json["space"].as_str().unwrap_or(Solid::NAME) {
            Flat::NAME => self.flat.restore(&json),
            _ => self.solid.restore(&json),
        }
    }

    pub fn import_file(&mut self, name: &str, bytes: &[u8]) -> Result<Value, String> {
        let ending = name.to_lowercase();
        if ending.ends_with(".csv") {
            let command = self.profile()?.import(bytes)?;
            self.run(command)?;
            return Ok(json!({"message":"Imported terrain elevations"}));
        }
        if ending.ends_with(".json") && !ending.ends_with(".ecs.json") {
            let json = parse::json::from_slice(bytes).map_err(|e| format!("{name}: {e}"))?;
            self.run(Command::Load { json })
                .map_err(|e| format!("{name}: {e}"))?;
            on!(self, mut desk => desk.saved());
            return Ok(json!({ "ids": [], "message": format!("Opened {name}") }));
        }
        on!(self, mut desk => desk.import(name, bytes))
    }

    /// `options` is JSON, see [`ExportOptions`].
    pub fn export_file(&mut self, format: &str, options: &str) -> Result<Vec<u8>, String> {
        let text = if options.trim().is_empty() {
            "{}"
        } else {
            options
        };
        let options: ExportOptions =
            parse::json::from_str(text).map_err(|e| format!("options: {e}"))?;
        if options.animation
            && matches!(format, "glb" | "usda" | "usdz")
            && self.profile_changed(options.selection)
        {
            return Err("The recording contains terrain edits. Disable animation to export the displayed geometry.".into());
        }
        match format {
            "profile_csv" => self.profile()?.csv(),
            "json" => {
                on!(self, mut desk => desk.saved());
                Ok(self.document().into_bytes())
            }
            "png" => {
                let job = self.job.as_ref().ok_or(
                    "The page saves the picture of the viewport. Here is only the one of the path \
                     tracer, and it was not started yet",
                )?;
                let [width, height] = job.size().map(|v| v as u32);
                Ok(exchange::encode_png(width, height, &job.pixels()))
            }
            _ => on!(self, desk => export(desk, format, &options)),
        }
    }

    // ---- Previews

    pub fn texture_pixels(recipe: &str, size: u32) -> Result<Vec<u8>, String> {
        let recipe: Recipe = parse::json::from_str(recipe).map_err(|e| format!("recipe: {e}"))?;
        Ok(recipe.preview(size))
    }

    pub fn sky_pixels(name: &str, width: u32, height: u32) -> Result<Vec<u8>, String> {
        let [width, height] = [width, height].map(|v| v.clamp(1, 4096) as usize);
        let sky = algorithms::rendering::sky::Sky::preset(name, width.max(64));
        let sky = sky.ok_or_else(|| format!("There is no sky \"{name}\""))?;
        Ok(sky.pixels(width, height))
    }

    pub fn maps(&self) -> Value {
        on!(self, desk => desk.space.maps())
    }

    pub fn map_picture(&self, id: u32) -> Vec<u8> {
        on!(self, desk => desk.space.map_picture(id))
    }

    pub fn map_lines(&self, id: u32) -> Vec<f32> {
        on!(self, desk => desk.space.map_lines(id))
    }

    pub fn uv_lines(&self, id: u32) -> Vec<f32> {
        on!(self, desk => desk.space.uv_lines(id))
    }

    /// Marks a triangle in the viewport: the one at a point of the texture map, or else the one at a
    /// point of the viewport. Returns its number, how many share its place, and its corners in the map.
    pub fn mark_face(
        &mut self,
        id: u32,
        at: [f32; 2],
        on_map: bool,
    ) -> Option<(u32, usize, [[f32; 2]; 3])> {
        on!(self, mut desk => desk.mark_face(id, at, on_map))
    }

    pub fn forget_face(&mut self) {
        on!(self, mut desk => desk.forget_face());
    }

    // ---- The path tracer

    /// What the path tracer needs of the present state, for [`Studio::offline_start`].
    pub fn offline_scene(&mut self) -> Result<Vec<u8>, String> {
        Ok(self.shot_in_motion()?.to_bytes())
    }

    /// The present state for the path tracer.
    pub fn shot(&mut self) -> Result<Shot, String> {
        if self.in_2d {
            return Err("The path tracer draws only the 3D space".into());
        }
        let desk = &mut self.solid;
        Ok(shot_of(&desk.space, &mut desk.view).at(desk.time()))
    }

    /// A shot whose bodies go on as fast as they are now, while the shutter is open.
    fn shot_in_motion(&mut self) -> Result<Shot, String> {
        let mut shot = self.shot()?;
        let shutter = shot.options(&Value::Null)?.shutter;
        if shutter > 0.0 {
            shot.drift(&self.solid.space.bodies(), shutter);
        }
        Ok(shot)
    }

    /// The recording as a file for `dimension-render`, or only the present state without one.
    pub fn offline_film(&mut self) -> Result<Vec<u8>, String> {
        let first = self.shot()?;
        let frames = self.solid.timeline.frames();
        if frames.len() < 2 {
            return Ok(first.at(0.0).to_bytes());
        }
        // Another copy of the scene shows the frames, so that this one can go on.
        let (mut space, mut view) = (Solid::new(), self.solid.view.clone());
        space.load_json(&self.solid.space.to_json())?;
        let (mut shots, mut bytes) = (Vec::new(), 0);
        for frame in frames {
            space.show(&frame.pose);
            let shot = shot_of(&space, &mut view).at(frame.time);
            bytes += shot.new_bytes(shots.last());
            if bytes > MOST_FILM {
                return Err(format!(
                    "Only the first {:.1} of {:.1} seconds fit into a file. Save the scene, and \
                     the program simulates it again",
                    frame.time,
                    self.solid.timeline.duration()
                ));
            }
            shots.push(shot);
        }
        Ok(Shot::pack(&shots))
    }

    /// The command for `dimension-render` that gives the picture of the path tracer here, or an
    /// animation with so many frames of the simulation.
    pub fn offline_command(
        &self,
        file: &str,
        output: &str,
        frames: Option<u32>,
        fps: f32,
    ) -> String {
        let desk = &self.solid;
        let eye = desk.view.eye();
        let height = if eye.orthographic {
            eye.height
        } else {
            eye.height.to_degrees()
        };
        let moment = Moment {
            // The camera of the scene can move, and the program looks through it by itself.
            camera: (frames.is_none() || !desk.view.is_camera()).then_some((
                eye.position,
                eye.target,
                height,
                eye.orthographic,
            )),
            time: if frames.is_some() { 0.0 } else { desk.time() },
            frames: frames.map(|count| 0..count.max(1)),
            fps,
        };
        command(file, output, &desk.space.offline(), &moment)
    }

    /// Seconds of one step of the simulation.
    pub fn dt(&self) -> f32 {
        on!(self, desk => desk.space.dt())
    }

    pub fn offline_start(&mut self, options: &Value, scene: Option<&[u8]>) -> Result<(), String> {
        self.job = None;
        let shot = match scene {
            Some(bytes) => Shot::from_bytes(bytes)?,
            None => self.shot_in_motion()?,
        };
        self.job = Some(shot.start(options)?);
        Ok(())
    }

    /// Where the user looks from now, for [`Job::turn`].
    pub fn offline_look(&mut self) -> String {
        on!(self, mut desk => {
            desk.view.follow(&desk.space);
            let bounds = desk.space.bounds(None);
            let look = Look::new(desk.view.eye(), &desk.space.view(), bounds);
            json!(look).to_string()
        })
    }

    pub fn offline_job(&mut self) -> Result<&mut Job, String> {
        let job = self.job.as_mut();
        job.ok_or_else(|| "Call offlineStart first".into())
    }

    pub fn offline_sample(&mut self, ms: f64) -> Result<Value, String> {
        Ok(self.offline_job()?.sample(ms))
    }

    pub fn offline_pixels(&mut self) -> Result<Vec<u8>, String> {
        Ok(self.offline_job()?.pixels())
    }
}

fn shot_of(space: &Solid, view: &mut Viewport) -> Shot {
    view.follow(space);
    let eye = view.eye();
    let mut drawing = Drawing {
        eye: eye.position,
        bare: true,
        ..Drawing::default()
    };
    space.draw(&[], &mut drawing);
    let bounds = space.bounds(None);
    // A page cannot wait for the sharp sky, but a program can.
    let can_wait = cfg!(not(target_arch = "wasm32"));
    while can_wait && space.sky().sharp.is_none() && !space.polish_sky(1000.0) {}
    let (sky, settings) = (space.sky(), space.view());
    let sky = sky.sharp.as_deref().unwrap_or(&sky);
    Shot::new(&drawing, sky, eye, &settings, bounds, space.offline())
}

fn text_of<S: Space>(space: &S) -> String {
    let mut json = space.to_json();
    json["space"] = S::NAME.into();
    format!("{json:#}")
}

fn space_of_preset(name: &str, in_2d: bool) -> Result<&'static str, String> {
    let has = |catalog: Catalog| catalog.presets.iter().any(|item| item.id == name);
    match (has(Solid::catalog()), has(Flat::catalog())) {
        (true, true) if in_2d => Ok(Flat::NAME),
        (true, _) => Ok(Solid::NAME),
        (_, true) => Ok(Flat::NAME),
        _ => Err(format!(
            "There is no scene \"{name}\". The catalog lists them under presets and scenarios"
        )),
    }
}
