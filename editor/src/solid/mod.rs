//! The 3D space: rigid and soft bodies, water, joints, robots, lights and decals.

mod articulated;
mod breaking;
mod build;
mod catalog;
mod convex;
mod crew;
mod cut;
pub(crate) mod document;
mod draw;
mod edit;
mod faces;
mod figure;
pub(crate) mod forces;
#[cfg(any(test, target_arch = "wasm32"))]
mod gpu_rigid;
mod import;
pub(crate) mod land;
mod legacy;
mod lines;
mod liquid;
mod live;
mod look;
mod magnets;
mod mapping;
mod now;
mod panel;
mod primitives;
pub(crate) mod props;
mod robot;
mod route;
mod rubbing;
mod scenes;
mod sensors;
mod shape;
mod sky;
mod stage;
mod store;
mod tools;
mod vehicle;
pub mod wear;

pub use document::Document;
pub use live::Pose;

use crate::command::Command;
use crate::space::{
    Catalog, Drawing, Face, Grab, Hit, Moving, Panel, Sky, Space, SpaceStats, Tab, TreeNode,
};
use crate::viewport::math::{Vec3, dot};
use build::Cast;
use crew::Crew;
use document::{Kind, Motion, Node};
use exchange::Stage;
use live::{Carry, Held, KeyFrame};
use parse::json::{FromJson, ToJson, Value};
use physics::PhysicsWorld;
use render::studio::ViewSettings;
use rubbing::Rubbing;
use shape::Shape;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
use store::Store;

pub struct Solid {
    doc: Document,
    store: RefCell<Store>,
    world: PhysicsWorld,
    cast: Arc<Cast>,
    /// Grows with each world that is made, and with each change of the objects in it.
    build: u64,
    structure: u64,
    /// Counts the steps in which something broke.
    breaks: u64,
    restarts: u64,
    steps: u64,
    clock: f32,
    wear: BTreeMap<u32, Arc<Rubbing>>,
    crew: Crew,
    held: Option<Held>,
    stiffness: f32,
    pulls: Vec<Option<Held>>,
    key: RefCell<Option<Arc<KeyFrame>>>,
    /// A recorded pose that is only looked at.
    shown: Option<Pose>,
    /// Collects changes: whether there is one, and whether shapes are among them.
    gathers: Option<Option<bool>>,
}

impl Solid {
    fn with(doc: Document) -> Self {
        let mut store = Store::default();
        let (world, cast) = build::build(&doc, &mut store, 0, 0, |_, _| {});
        let mut solid = Self {
            doc,
            store: RefCell::new(store),
            world,
            cast: Arc::new(cast),
            build: 0,
            structure: 0,
            breaks: 0,
            restarts: 0,
            steps: 0,
            clock: 0.0,
            wear: BTreeMap::new(),
            crew: Crew::default(),
            held: None,
            stiffness: 0.5,
            pulls: Vec::new(),
            key: RefCell::new(None),
            shown: None,
            gathers: None,
        };
        solid.start_robots();
        solid.man_robots();
        solid
    }

    fn open(&mut self, doc: Document) {
        self.shown = None;
        self.doc = doc;
        self.restart();
    }

    fn form_of(&self, node: &Node) -> Option<Shape> {
        match node.kind {
            Kind::Mesh => node.shape.clone(),
            Kind::Terrain { .. } => self.store.borrow_mut().form(&node.kind),
            _ if node.kind.is_body() => self.store.borrow_mut().form(&node.kind),
            _ => None,
        }
    }

    /// Kinetic energy, and that of the height above the origin.
    fn energy(&self) -> f32 {
        let state = &self.world.state;
        let g = state.config.gravity;
        let mut sum = 0.0;
        for b in state.rigid_bodies.iter().filter(|b| b.inv_mass > 0.0) {
            let height = -b.gravity_scale * dot(g, b.x);
            sum += (0.5 * dot(b.v, b.v) + height) / b.inv_mass;
            let l = b.angular_momentum();
            sum += 0.5 * dot(b.omega, l);
        }
        for p in state.particles.iter().filter(|p| p.inv_mass > 0.0) {
            sum += (0.5 * dot(p.v, p.v) - dot(g, p.x)) / p.inv_mass;
        }
        sum
    }

    fn set_one(&mut self, id: u32, path: &str, value: &Value) -> Result<(), String> {
        if path.starts_with("transform.") {
            return self.set_transform(id, path, value);
        }
        let flag = || {
            value
                .as_bool()
                .ok_or_else(|| format!("{path}: {value} is not true or false"))
        };
        if self.doc.node(id).is_none() {
            self.go_on();
            self.keep_pieces();
        }
        let mut doc = self.doc.clone();
        let node = doc
            .node_mut(id)
            .ok_or_else(|| format!("There is no object {id}"))?;
        match path {
            "name" => {
                let name = value
                    .as_str()
                    .map(str::trim)
                    .filter(|n| !n.is_empty() && n.len() <= 200);
                node.name = name
                    .ok_or_else(|| format!("name: {value} is not a name"))?
                    .into();
            }
            "comment" => node.comment = note(path, value)?,
            "visible" => node.visible = flag()?,
            "locked" => node.locked = flag()?,
            "material.preset" => panel::set_finish(&mut node.material, value)?,
            "water.liquid" => liquid::choose(node, value)?,
            "material.texture" => {
                catalog::set_texture(&mut node.material, props::recipe(path, value)?);
            }
            "camera.target" => {
                props::set_node(node, path, value)?;
                if let Kind::Camera { target, .. } = &mut node.kind {
                    *target = self.aim_from_start(id, *target);
                }
            }
            _ => {
                let was_worn = node.physics.wear;
                props::set_node(node, path, value)?;
                if node.physics.wear && !was_worn {
                    node.uv = rubbing::uv_for_wear(&node.uv);
                }
            }
        }
        let leader = match node.kind {
            Kind::Vehicle { path: leader, .. } if path == "vehicle.path" => leader,
            _ => node.follow.path.filter(|_| path == "follow.path"),
        };
        if let Some(target) = leader {
            let is_path = |n: &Arc<Node>| matches!(n.kind, Kind::Path { .. });
            if !doc.node(target).is_some_and(is_path) || doc.family(id).contains(&target) {
                return Err(format!("{path}: {target} is not a path that it can follow"));
            }
        }
        let look = panel::is_look(path) && !doc.node(id).is_some_and(|n| n.kind.measures())
            || ["name", "comment", "visible", "locked"].contains(&path)
            || path.starts_with("path.") && !self.leads(id);
        if look && !self.shown_is_older() {
            self.doc = doc;
            return Ok(());
        }
        self.go_on();
        let node = doc.node(id).cloned();
        if let (Some(slot), Some(node)) = (self.doc.index(id), node) {
            self.doc.nodes[slot] = node;
        }
        if !look {
            let is_shape = |start: &&str| path.starts_with(start);
            const SHAPES: [&str; 5] = [
                "shape.",
                "soft.detail",
                "vehicle.chassis",
                "vehicle.size",
                "vehicle.wheel",
            ];
            let reshaped = SHAPES.iter().any(is_shape);
            let reshaped = reshaped || ["physics.motion", "follow.path"].contains(&path);
            self.rebuild(&Carry::default(), reshaped);
        }
        Ok(())
    }

    /// Whether something follows this path.
    fn leads(&self, id: u32) -> bool {
        let mut nodes = self.doc.nodes.iter();
        nodes.any(|n| {
            n.follow.path == Some(id)
                || matches!(n.kind, Kind::Vehicle { path, .. } if path == Some(id))
        })
    }

    /// Whether the pose on screen is from before objects came or went.
    fn shown_is_older(&self) -> bool {
        self.cast.structure != self.structure
    }

    fn set_scene(&mut self, path: &str, value: &Value) -> Result<(), String> {
        if path == "name" {
            let name = value
                .as_str()
                .map(str::trim)
                .filter(|n| !n.is_empty() && n.len() <= 200);
            self.doc.name = name
                .ok_or_else(|| format!("name: {value} is not a name"))?
                .into();
            return Ok(());
        }
        if path == "description" {
            self.doc.description = note(path, value)?;
            return Ok(());
        }
        let mut doc = self.doc.clone();
        props::set_scene(&mut doc, path, value)?;
        if !path.starts_with("world.") {
            self.doc = doc;
            return Ok(());
        }
        self.go_on();
        self.doc.world = doc.world;
        self.recast();
        Ok(())
    }
}

fn note(path: &str, value: &Value) -> Result<String, String> {
    let text = value.as_str().filter(|text| text.len() <= 4000);
    text.map(Into::into)
        .ok_or_else(|| format!("{path}: this is not a text of up to 4000 bytes"))
}

impl Space for Solid {
    type Document = Document;
    type Pose = Pose;

    const NAME: &'static str = "3d";

    fn new() -> Self {
        Self::with(Document::sandbox())
    }

    fn title(&self) -> &str {
        &self.doc.name
    }

    fn document(&self) -> &Document {
        &self.doc
    }

    fn moves_like(&self, document: &Document) -> bool {
        self.doc.world == document.world && panel::same_nodes(&self.doc, document)
    }

    fn ground_bytes(&self) -> usize {
        self.doc
            .nodes
            .iter()
            .map(|node| match &node.kind {
                Kind::Terrain { hand, .. } => hand.bytes(),
                _ => 0,
            })
            .sum()
    }

    fn restore_ground(&mut self, document: &Document) -> Result<(), String> {
        self.restore_terrain(document)
    }

    fn sculpt_dabs(&mut self, command: &Command, selection: &[u32]) -> Result<Value, String> {
        self.dab_terrain(command, selection)
    }

    fn set_document(&mut self, document: Document) {
        if self.moves_like(&document) {
            self.doc = document;
            return;
        }
        if self.shown_is_older() || !panel::same_forms(&self.doc, &document) {
            return self.open(document);
        }
        if !panel::same_nodes(&self.doc, &document) {
            self.doc = document;
            return self.rebuild(&Carry::default(), true);
        }
        let same_world = self.doc.world == document.world;
        self.doc = document;
        if !same_world {
            self.recast();
        }
    }

    fn to_json(&self) -> Value {
        let mut json = self.doc.to_json();
        // Newer settings are only in a file that uses them, so that the older ones stay as they are.
        let usual = document::Offline::default().to_json();
        if let Some(offline) = json["offline"].as_object_mut() {
            for key in ["mixing", "noise", "photons", "gather", "shutter"] {
                if offline.get(key) == Some(&usual[key]) {
                    offline.remove(key);
                }
            }
        }
        let usual = document::Physics::default().to_json();
        for node in json["nodes"].as_array_mut().into_iter().flatten() {
            if let Some(physics) = node["physics"].as_object_mut() {
                for key in ["magnet", "pull", "north"] {
                    if physics.get(key) == Some(&usual[key]) {
                        physics.remove(key);
                    }
                }
            }
        }
        if let Some(debug) = json["debug"].as_object_mut()
            && debug.get("field") == Some(&Value::Bool(false))
        {
            debug.remove("field");
        }
        json
    }

    fn load_json(&mut self, json: &Value) -> Result<(), String> {
        let doc: Document = if legacy::is_old(json) {
            legacy::read(json)?
        } else {
            FromJson::from_json(json.clone())
                .map_err(|e| format!("This is no scene of the 3D space: {e}"))?
        };
        doc.check()?;
        props::check(&doc)?;
        self.open(doc);
        Ok(())
    }

    fn catalog() -> Catalog {
        Catalog {
            groups: catalog::groups(),
            presets: scenes::SCENES.to_vec(),
            skies: panel::sky_items(),
            shadings: panel::shading_items(),
        }
    }

    fn load_preset(&mut self, name: &str) -> Result<(), String> {
        self.open_scene(name)
    }

    fn tree(&self) -> Vec<TreeNode> {
        self.tree_nodes()
    }

    fn tabs(&self, selection: &[u32]) -> Vec<Tab> {
        self.tabs_for(selection)
    }

    fn inspect(&self, tab: &str, selection: &[u32]) -> Result<Panel, String> {
        self.panel(tab, selection)
    }

    fn set(&mut self, id: Option<u32>, path: &str, value: &Value) -> Result<(), String> {
        match id {
            Some(id) => self.set_one(id, path, value),
            None => self.set_scene(path, value),
        }
    }

    fn add(
        &mut self,
        kind: &str,
        at: Option<Vec3>,
        name: Option<&str>,
    ) -> Result<Vec<u32>, String> {
        self.add_kind(kind, at, name, &[])
    }

    fn add_to(
        &mut self,
        selection: &[u32],
        kind: &str,
        at: Option<Vec3>,
        name: Option<&str>,
    ) -> Result<Vec<u32>, String> {
        self.add_kind(kind, at, name, selection)
    }

    fn edit(&mut self, command: &Command, selection: &[u32]) -> Result<Value, String> {
        if let Command::Field {
            point,
            field,
            radius,
            strength,
            direction,
        } = command
        {
            return self.field(*point, *field, *radius, *strength, *direction);
        }
        self.go_on();
        let small = matches!(
            command,
            Command::Show { .. } | Command::Lock { .. } | Command::Rename { .. }
        );
        if !small {
            self.keep_pieces();
        }
        self.edit_one(command, selection)
    }

    fn dt(&self) -> f32 {
        self.doc.world.dt()
    }

    fn step(&mut self) {
        self.advance_one();
    }

    fn reset(&mut self) {
        self.shown = None;
        self.restart();
    }

    fn restarts(&self) -> u64 {
        self.restarts
    }

    fn capture(&self) -> Pose {
        self.capture_pose()
    }

    fn show(&mut self, pose: &Pose) {
        self.show_pose(pose);
    }

    fn resume(&mut self) {
        self.go_on();
    }

    fn pose_bytes(pose: &Pose) -> usize {
        pose.bytes()
    }

    fn shared_bytes(pose: &Pose) -> (usize, usize) {
        pose.shared_bytes()
    }

    fn gather(&mut self, on: bool) {
        let late = std::mem::replace(&mut self.gathers, on.then_some(None));
        if let (false, Some(Some(reshaped))) = (on, late) {
            self.rebuild(&Carry::default(), reshaped);
        }
    }

    fn objects(&self) -> u64 {
        self.objects_shown()
    }

    fn stats(&self) -> SpaceStats {
        let state = &self.world.state;
        let integrator = &self.world.integrator;
        let movable = state.rigid_bodies.iter().filter(|b| b.inv_mass > 0.0);
        let mut touching = HashSet::new();
        let contacts = self.world.contact_points();
        for c in &contacts {
            touching.insert((c.a, c.b));
        }
        SpaceStats {
            nodes: self.scene().nodes.len(),
            bodies: self.cast.owners.iter().filter(|o| o.0 != 0).count(),
            awake: movable.filter(|b| !b.sleeping).count(),
            particles: state.particles.len(),
            soft_bodies: state.soft_bodies.len(),
            tets: state.soft_bodies.iter().map(|b| b.mesh.tets.len()).sum(),
            joints: integrator.positional_constraints.len()
                + integrator
                    .revolute_constraints
                    .iter()
                    .filter(|r| !r.disabled)
                    .count()
                + integrator.rigid_springs.len(),
            contacts: contacts.len() + integrator.particle_contacts.len(),
            islands: self.world.islands().count,
            energy: self.energy(),
            solver: self.doc.world.solver.clone(),
        }
    }

    fn bodies(&self) -> Vec<Moving> {
        self.moving()
    }

    fn stage(&self, only: Option<&[u32]>, clip: &[(f32, &Pose)]) -> Stage {
        self.to_stage(only, clip)
    }

    fn import(&mut self, name: &str, bytes: &[u8]) -> Result<(Vec<u32>, String), String> {
        self.import_file(name, bytes)
    }

    fn view(&self) -> ViewSettings {
        let store = &mut *self.store.borrow_mut();
        let painted = store.sky(&self.doc.sky);
        ViewSettings {
            sky_disk: painted.disk,
            stars: painted.stars,
            ..self.doc.view()
        }
    }

    fn polish_sky(&self, ms: f64) -> bool {
        self.store.borrow_mut().polish_sky(ms)
    }

    fn sky(&self) -> Sky {
        self.store.borrow_mut().sky(&self.doc.sky).sky.clone()
    }

    fn draw(&self, selection: &[u32], out: &mut Drawing) {
        self.draw_all(selection, out);
    }

    fn pick(&self, origin: Vec3, direction: Vec3) -> Option<Hit> {
        self.pick_first(origin, direction)
    }

    fn bounds(&self, id: Option<u32>) -> Option<[Vec3; 2]> {
        self.bounds_of_id(id)
    }

    fn extent(&self, id: u32) -> Option<[Vec3; 2]> {
        let family = self.scene().family(id).into_iter();
        family
            .filter_map(|id| self.surface_box(id))
            .reduce(draw::union)
    }

    fn camera(&self) -> Option<(Vec3, Vec3, f32)> {
        let used = |n: &&Arc<Node>| matches!(n.kind, Kind::Camera { active: true, .. });
        self.camera_of(self.doc.nodes.iter().find(used)?.id)
    }

    fn camera_of(&self, id: u32) -> Option<(Vec3, Vec3, f32)> {
        let node = self.doc.node(id)?;
        let Kind::Camera { fov, .. } = node.kind else {
            return None;
        };
        Some((self.place(id)?.at, self.aim(node)?, fov))
    }

    fn maps(&self) -> Value {
        self.map_reports().to_json()
    }

    fn map_picture(&self, id: u32) -> Vec<u8> {
        self.known_map(id)
            .map_or(Vec::new(), |known| known.picture())
    }

    fn map_lines(&self, id: u32) -> Vec<f32> {
        let known = self.known_map(id);
        known.map_or(Vec::new(), |known| known.lines().concat())
    }

    fn placement(&self, id: u32) -> Option<(Vec3, [f32; 4], Vec3)> {
        let place = self.place(id)?;
        Some((place.at, place.q, self.scene().node(id)?.transform.scale))
    }

    fn curves(&self) -> Vec<(u32, Vec<Vec3>)> {
        let shown = self
            .scene()
            .nodes
            .iter()
            .filter(|n| self.scene().is_shown(n));
        shown
            .filter_map(|n| Some((n.id, route::of(self.doc.node(n.id)?)?.corners().to_vec())))
            .collect()
    }

    fn knots(&self, id: u32) -> Vec<Vec3> {
        match self.doc.node(id) {
            Some(node) => match &node.kind {
                Kind::Path { points, .. } => route::in_world(node, points),
                _ => Vec::new(),
            },
            None => Vec::new(),
        }
    }

    fn grab(&mut self, grab: Option<Grab>) {
        self.hold(grab);
    }

    fn set_grab_stiffness(&mut self, stiffness: f32) {
        self.stiffness = stiffness;
    }

    fn offline(&self) -> Value {
        self.doc.offline.to_json()
    }

    fn uv_lines(&self, id: u32) -> Vec<f32> {
        self.edges_of_map(id)
    }

    fn faces_on_map(&self, id: u32, at: [f32; 2]) -> Vec<u32> {
        self.find_on_map(id, at)
    }

    fn face_under(&self, id: u32, origin: Vec3, direction: Vec3) -> Option<u32> {
        self.find_under(id, origin, direction)
    }

    fn face(&self, id: u32, number: u32) -> Option<Face> {
        self.face_of(id, number)
    }
}

impl Solid {
    /// Edges of the texture map of an object, each once.
    fn edges_of_map(&self, id: u32) -> Vec<f32> {
        const MOST: usize = 60_000;
        let Some((uvs, repeat)) = self.map_of(id) else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        let mut lines = Vec::new();
        for uv in uvs.iter() {
            for k in 0..3 {
                let [a, b] = [uv[k], uv[(k + 1) % 3]];
                let cell = |p: [f32; 2]| p.map(|v| (v * 1e4).round() as i64);
                let edge = [cell(a).min(cell(b)), cell(a).max(cell(b))];
                if seen.insert(edge) {
                    lines.extend([a, b].iter().flatten().map(|v| v * repeat));
                }
            }
            if lines.len() > 4 * MOST {
                break;
            }
        }
        lines
    }

    /// The object whose surface is nearest to a point, for a decal.
    fn surface_at(&self, point: Vec3) -> Option<u32> {
        const REACH: f32 = 0.1;
        let scene = self.scene();
        let mut best: Option<(f32, u32)> = None;
        let mut keep = |distance: f32, id: u32| {
            if distance < REACH && best.is_none_or(|b| distance < b.0) {
                best = Some((distance, id));
            }
        };
        for actor in &self.cast.actors {
            let Some(node) = scene.node(actor.id).filter(|n| scene.is_shown(n)) else {
                continue;
            };
            if let Kind::Ground { .. } = node.kind {
                let place = self.place(node.id)?;
                keep(place.back().apply(point)[1].abs(), node.id);
                continue;
            }
            for part in &actor.parts {
                let place = part.place(&self.world.state.rigid_bodies[part.body]);
                let local = place.back().apply(point);
                let local = [0, 1, 2].map(|k| local[k] / part.size[k]);
                let least = part.size.iter().fold(f32::MAX, |a, b| a.min(*b));
                if let Some((t, shares)) = part.form.nearest(local, REACH / least) {
                    let near = shape::blend(part.form.surface.corners(t as usize), shares);
                    let gap = [0, 1, 2].map(|k| (near[k] - local[k]) * part.size[k]);
                    keep(dot(gap, gap).sqrt(), node.id);
                }
            }
            if let Some(soft) = &actor.soft {
                let (points, _) = draw::soft_surface(self.points_of(actor), soft);
                for t in soft.triangles.iter() {
                    let corners = t.map(|i| points[i as usize]);
                    let (gap, _) = shape::closest(point, corners);
                    keep(gap, node.id);
                }
            }
        }
        best.map(|b| b.1)
    }

    /// The highest point above the origin, where new objects land.
    fn landing(&self) -> Vec3 {
        let hit = self.pick_first([0.0, 200.0, 0.0], [0.0, -1.0, 0.0]);
        hit.map_or([0.0; 3], |h| h.point)
    }

    /// Whether anything in the physics world depends on these objects.
    fn is_physical(&self, ids: &[u32]) -> bool {
        ids.iter().any(|id| {
            self.cast.actor(*id).is_some()
                || self.doc.node(*id).is_some_and(|n| {
                    matches!(n.kind, Kind::Robot { .. } | Kind::Joint { .. })
                        || crew::is_crew(&n.kind)
                        || n.physics.motion == Motion::Soft
                        || n.follow.path.is_some()
                        || self.leads(*id)
                })
        })
    }
}
