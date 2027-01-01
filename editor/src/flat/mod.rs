//! The 2D space: polygons, circles and capsules with a solver of their own, water, soft bodies,
//! ropes and cuts. It shares nothing with the 3D space but the trait [`Space`].

mod breaking;
mod cut;
pub mod document;
mod draw;
mod drawn;
mod edit;
mod fields;
mod forces;
mod ink;
pub mod kit;
pub mod matter;
mod matter_scenes;
mod paint;
mod panel;
pub(crate) mod profile;
mod scenes;
mod shape;
mod sim;
mod stage;

pub use document::{Document, SCHEMA};
pub use scenes::scene;
pub use sim::Pose;

use crate::command::Command;
use crate::outline::Ring;
use crate::space::{
    Catalog, CatalogItem, Drawing, Grab, Hit, Moving, Panel, Sky, Space, SpaceStats, Tab, TreeNode,
};
use exchange::Stage;
use parse::json::{FromJson, ToJson, Value};
use physics::flat::{Bounds, Vec2, vec2};
use render::studio::ViewSettings;
use sim::{Part, Sim};
use std::cell::{Cell, OnceCell};

pub struct Flat {
    document: Document,
    /// Built when somebody asks for it, so that a list of changes builds it only once.
    sim: OnceCell<Sim>,
    /// The last one. Shapes that did not change keep their pictures.
    old: Option<Sim>,
    restarts: u64,
    stiffness: f32,
    /// Collects changes, and whether there is one.
    gathers: Option<bool>,
    /// The body that was picked last, to know which piece of a broken object is meant.
    picked: Cell<Option<usize>>,
}

impl Flat {
    fn from_document(document: Document) -> Self {
        Self {
            document,
            sim: OnceCell::new(),
            old: None,
            restarts: 0,
            stiffness: 0.5,
            gathers: None,
            picked: Cell::new(None),
        }
    }

    pub(crate) fn sim(&self) -> &Sim {
        self.sim
            .get_or_init(|| Sim::new(&self.document, self.old.as_ref()).unwrap_or_else(Sim::broken))
    }

    fn with_sim(&mut self, work: impl FnOnce(&mut Sim, &Document)) {
        self.sim();
        if let Some(sim) = self.sim.get_mut() {
            work(sim, &self.document);
        }
    }

    fn restart(&mut self) {
        if let Some(sim) = self.sim.take() {
            self.old = Some(sim);
        }
        self.restarts += 1;
    }

    fn mass(&self, id: u32) -> Option<f32> {
        let sim = self.sim();
        sim.all(id)
            .filter_map(|item| sim.mass(item))
            .reduce(|a, b| a + b)
    }

    /// Makes the pieces of broken bodies objects of the document.
    fn keep_pieces(&mut self) {
        self.sim();
        if let Some(sim) = self.sim.get_mut() {
            cut::keep_pieces(&mut self.document, sim);
        }
    }

    fn force(&self, id: u32) -> Option<f32> {
        match self.sim().item(id)?.part {
            Part::Joint(Some(joint)) => Some(self.sim().world.joints[joint].force()),
            _ => None,
        }
    }

    /// Box around an object and everything below it.
    fn around(&self, id: u32) -> Option<Bounds> {
        let sim = self.sim();
        let family = self.document.family(id);
        let items = family.iter().flat_map(|&id| sim.all(id));
        items
            .filter_map(|item| sim.bounds(item))
            .reduce(Bounds::union)
    }
}

fn space3(p: Vec2) -> [f32; 3] {
    [p.x, p.y, 0.0]
}

impl Space for Flat {
    type Document = Document;
    type Pose = Pose;

    const NAME: &'static str = "2d";

    fn new() -> Self {
        Self::from_document(Document::sandbox())
    }

    fn title(&self) -> &str {
        &self.document.name
    }

    fn document(&self) -> &Document {
        &self.document
    }

    fn moves_like(&self, document: &Document) -> bool {
        self.document.moves_like(document)
    }

    fn sculpt_hit(&self, xy: [f32; 2], target: Option<u32>, radius: f32) -> Option<Hit> {
        self.profile_hit(xy, target, radius)
    }

    fn ground_bytes(&self) -> usize {
        self.document
            .nodes
            .iter()
            .map(|node| match &node.kind {
                document::Kind::Hills { offsets, .. } => offsets.len() * size_of::<f32>(),
                _ => 0,
            })
            .sum()
    }

    fn restore_ground(&mut self, document: &Document) -> Result<(), String> {
        self.restore_profile(document)
    }

    fn sculpt_dabs(&mut self, command: &Command, selection: &[u32]) -> Result<Value, String> {
        self.dab_profile(command, selection)
    }

    fn set_document(&mut self, document: Document) {
        let same = self.document.has_same_bodies(&document);
        self.document = document;
        if same {
            self.with_sim(|sim, doc| {
                sim.repaint(doc, |_| true);
                sim.tune(doc);
            });
        } else {
            self.restart();
        }
    }

    fn to_json(&self) -> Value {
        self.document.to_json()
    }

    fn load_json(&mut self, json: &Value) -> Result<(), String> {
        let document: Document =
            FromJson::from_json(json.clone()).map_err(|e| format!("The scene file: {e}"))?;
        document.check()?;
        self.document = document;
        self.restart();
        Ok(())
    }

    fn catalog() -> Catalog {
        Catalog {
            groups: kit::groups(),
            presets: scenes::all().cloned().collect(),
            skies: Vec::new(),
            shadings: fields::SHADINGS
                .iter()
                .map(|[id, label, icon]| CatalogItem::new(id, label, icon, ""))
                .collect(),
        }
    }

    fn load_preset(&mut self, name: &str) -> Result<(), String> {
        let document = scene(name).ok_or_else(|| {
            let all: Vec<&str> = scenes::all().map(|s| s.id).collect();
            format!("name: \"{name}\" is not one of {}", all.join(", "))
        })?;
        self.document = document;
        self.restart();
        Ok(())
    }

    fn tree(&self) -> Vec<TreeNode> {
        let nodes = self.document.nodes.iter().map(|node| {
            let [kind, icon] = node.kind.names();
            TreeNode {
                id: node.id,
                parent: node.parent,
                name: node.name.clone(),
                kind,
                icon,
                group: node.group(),
                visible: node.visible,
                locked: node.locked,
                color: node.material.color.hex(),
            }
        });
        nodes.collect()
    }

    fn tabs(&self, selection: &[u32]) -> Vec<Tab> {
        panel::tabs(&self.document, selection)
    }

    fn inspect(&self, tab: &str, selection: &[u32]) -> Result<Panel, String> {
        panel::inspect(self, tab, selection)
    }

    fn set(&mut self, id: Option<u32>, path: &str, value: &Value) -> Result<(), String> {
        match id {
            Some(id) => self.set_node(id, path, value),
            None => self.set_scene(path, value),
        }
    }

    fn add(
        &mut self,
        kind: &str,
        at: Option<[f32; 3]>,
        name: Option<&str>,
    ) -> Result<Vec<u32>, String> {
        self.add_kind(kind, at, name)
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
        self.run(command, selection)
    }

    fn dt(&self) -> f32 {
        1.0 / self.document.world.rate
    }

    fn step(&mut self) {
        let dt = self.dt();
        self.with_sim(|sim, doc| {
            sim.step(dt);
            sim.shatter(doc);
        });
    }

    fn reset(&mut self) {
        self.restart();
    }

    fn restarts(&self) -> u64 {
        self.restarts
    }

    fn objects(&self) -> u64 {
        self.sim.get().map_or(0, |sim| sim.base.breaks.into())
    }

    fn capture(&self) -> Pose {
        self.sim().capture()
    }

    fn show(&mut self, pose: &Pose) {
        self.with_sim(|sim, _| {
            sim.show(pose);
            sim.world.refresh();
        });
    }

    fn resume(&mut self) {
        self.follow();
        self.with_sim(|sim, doc| sim.tune(doc));
    }

    fn pose_bytes(pose: &Pose) -> usize {
        pose.bytes()
    }

    fn shared_bytes(pose: &Pose) -> (usize, usize) {
        let base = pose.base();
        (std::sync::Arc::as_ptr(base).addr(), base.bytes())
    }

    fn gather(&mut self, on: bool) {
        if !on && self.gathers == Some(true) {
            self.with_sim(|sim, doc| sim.tune(doc));
        }
        self.gathers = on.then_some(false);
    }

    fn stats(&self) -> SpaceStats {
        use physics::flat::Kind;
        let sim = self.sim();
        let world = &sim.world;
        let bodies = || {
            world
                .bodies
                .iter()
                .filter(|b| b.present && b.kind != Kind::Static)
        };
        SpaceStats {
            nodes: self.document.nodes.len(),
            bodies: bodies().count(),
            awake: bodies().filter(|b| b.awake).count(),
            particles: world.grains.group.iter().filter(|g| **g == 0).count(),
            soft_bodies: world.grains.softs.len(),
            tets: 0,
            joints: world.joints.iter().filter(|j| !j.broken).count(),
            contacts: world.contacts().iter().filter(|c| c.is_touching()).count(),
            islands: world.island_count(),
            energy: world.energy(),
            solver: sim.problem.clone().unwrap_or_else(|| "soft-step".into()),
        }
    }

    fn bodies(&self) -> Vec<Moving> {
        self.sim().moving(&self.document)
    }

    fn stage(&self, only: Option<&[u32]>, clip: &[(f32, &Pose)]) -> Stage {
        stage::stage(&self.document, self.sim(), only, clip)
    }

    fn view(&self) -> ViewSettings {
        draw::view(&self.document)
    }

    fn sky(&self) -> Sky {
        Sky::default()
    }

    fn draw(&self, selection: &[u32], out: &mut Drawing) {
        draw::draw(&self.document, self.sim(), selection, out);
    }

    fn pick(&self, origin: [f32; 3], direction: [f32; 3]) -> Option<Hit> {
        // The ray meets the plane z = 0.
        let distance = if direction[2] == 0.0 {
            0.0
        } else {
            -origin[2] / direction[2]
        };
        let p = vec2(
            origin[0] + direction[0] * distance,
            origin[1] + direction[1] * distance,
        );
        let id = self.sim().at(&self.document, p)?;
        self.picked
            .set(self.sim().piece_at(id, p).and_then(|item| match item.part {
                Part::Body { body, .. } => Some(body),
                _ => None,
            }));
        Some(Hit {
            id,
            distance,
            point: space3(p),
            normal: [0.0, 0.0, 1.0],
        })
    }

    fn start(&self) -> Option<[[f32; 3]; 2]> {
        let [[x, y], [width, height]] = self.document.start?;
        Some([[x, y, 0.0], [0.5 * width, 0.5 * height, 0.0]])
    }

    fn bounds(&self, id: Option<u32>) -> Option<[[f32; 3]; 2]> {
        let bounds = match id {
            Some(id) => self.around(id)?,
            None => {
                let sim = self.sim();
                let near = |b: &Bounds| b.min.length().max(b.max.length()) < 200.0;
                let items = sim
                    .items()
                    .iter()
                    .filter(|i| i.node.group() != "environment");
                let mut all = items
                    .filter_map(|i| sim.bounds(i))
                    .filter(near)
                    .reduce(Bounds::union)?;
                // A little of the ground belongs to the picture.
                all.min.y -= 0.5;
                all
            }
        };
        let half = (bounds.max - bounds.min) * 0.5;
        half.is_finite()
            .then(|| [space3(bounds.min + half), space3(half)])
    }

    fn extent(&self, id: u32) -> Option<[[f32; 3]; 2]> {
        let all = self.around(id)?;
        let solid = all.min.is_finite() && all.max.is_finite();
        solid.then(|| [space3(all.min), space3(all.max)])
    }

    fn placement(&self, id: u32) -> Option<([f32; 3], [f32; 4], [f32; 3])> {
        let node = self.document.node(id)?;
        let picked = self.picked.get();
        let (position, angle) = self.sim().placement(&self.document, node, picked);
        let (sin, cos) = physics::flat::sin_cos(0.5 * angle);
        let [x, y] = node.transform.scale;
        Some((space3(position), [cos, 0.0, 0.0, sin], [x, y, 1.0]))
    }

    fn outline(&self, id: u32) -> Vec<Ring> {
        let broken = self.sim().pieces(id) > 0;
        let node = self.document.node(id).filter(|n| !n.is_soft() && !broken);
        let mut rings = node.map_or(Vec::new(), |n| shape::knots(&n.kind));
        if let (Some(node), Some((at, angle))) = (
            node,
            node.map(|n| self.sim().placement(&self.document, n, None)),
        ) {
            let place = physics::flat::Place::new(at, angle);
            for knot in rings.iter_mut().flatten() {
                *knot = knot.map(|p| place.apply(node.transform.scaled(p)));
            }
        }
        rings
    }

    fn grab(&mut self, grab: Option<Grab>) {
        let stiffness = self.stiffness;
        self.with_sim(|sim, _| match grab {
            Some(grab) => sim.pull(&grab, stiffness),
            None => sim.release(),
        });
    }

    fn set_grab_stiffness(&mut self, stiffness: f32) {
        self.stiffness = stiffness.clamp(0.0, 1.0);
    }
}
