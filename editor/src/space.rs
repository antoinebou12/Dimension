//! What the 2D and the 3D space have in common. The desk around a space adds undo, the selection and
//! the timeline, and the viewport draws what a space puts into a [`Drawing`].

use crate::command::Command;
use crate::outline::Ring;
use algorithms::rendering::sky::Backdrop;
use exchange::Stage;
use exchange::stage::Texture;
use parse::json::{ToJson, Value, json};
use render::studio::{Light, MeshData, OverlayVertex, Particle, ViewSettings, Volume};
use std::sync::Arc;

pub trait Space: Sized {
    /// Cheap to clone, because undo keeps many of them: share meshes with `Arc`.
    type Document: Clone + PartialEq;
    /// Pose of everything that moves at one step.
    type Pose: Clone;

    const NAME: &'static str;

    fn new() -> Self;
    fn title(&self) -> &str;

    fn document(&self) -> &Self::Document;
    /// Replaces the document and starts the simulation again.
    fn set_document(&mut self, document: Self::Document);
    fn ground_bytes(&self) -> usize {
        0
    }
    fn restore_ground(&mut self, document: &Self::Document) -> Result<(), String>;
    fn sculpt_dabs(&mut self, command: &Command, selection: &[u32]) -> Result<Value, String>;
    fn sculpt_hit(&self, _xy: [f32; 2], _target: Option<u32>, _radius: f32) -> Option<Hit> {
        None
    }
    fn to_json(&self) -> Value;
    fn load_json(&mut self, json: &Value) -> Result<(), String>;

    fn catalog() -> Catalog;
    fn load_preset(&mut self, name: &str) -> Result<(), String>;

    fn tree(&self) -> Vec<TreeNode>;
    fn tabs(&self, selection: &[u32]) -> Vec<Tab>;
    fn inspect(&self, tab: &str, selection: &[u32]) -> Result<Panel, String>;

    fn set(&mut self, id: Option<u32>, path: &str, value: &Value) -> Result<(), String>;
    fn add(
        &mut self,
        kind: &str,
        at: Option<[f32; 3]>,
        name: Option<&str>,
    ) -> Result<Vec<u32>, String>;
    /// Like [`Space::add`], where a sensor goes on what is selected.
    fn add_to(
        &mut self,
        _selection: &[u32],
        kind: &str,
        at: Option<[f32; 3]>,
        name: Option<&str>,
    ) -> Result<Vec<u32>, String> {
        self.add(kind, at, name)
    }
    /// All other commands that change the document or cut the running simulation.
    fn edit(&mut self, command: &Command, selection: &[u32]) -> Result<Value, String>;

    fn dt(&self) -> f32;
    fn step(&mut self);
    fn reset(&mut self);
    /// Grows each time the simulation starts from the document again, for whatever reason. A change
    /// that the running simulation takes over in place leaves it as it is.
    fn restarts(&self) -> u64;
    fn capture(&self) -> Self::Pose;
    /// Shows a recorded pose. The simulation goes on from it with [`Space::resume`].
    fn show(&mut self, pose: &Self::Pose);
    fn resume(&mut self);
    /// Memory of a pose without what it shares with others.
    fn pose_bytes(pose: &Self::Pose) -> usize;
    /// The part that a pose shares with its neighbors: a number that tells one from another, and its
    /// memory.
    fn shared_bytes(pose: &Self::Pose) -> (usize, usize);

    /// Whether the simulation would run the same with the other document.
    fn moves_like(&self, document: &Self::Document) -> bool;

    /// While this is on, changes of properties reach the simulation together, when it goes off.
    fn gather(&mut self, on: bool);

    /// Another number each time that other objects are shown, without a command: something broke, or
    /// an older pose has objects that are gone now.
    fn objects(&self) -> u64 {
        0
    }

    fn stats(&self) -> SpaceStats;
    /// Everything that can move, as it is at this step.
    fn bodies(&self) -> Vec<Moving>;
    /// The scene, with the recorded poses as its clip if there are any. With `only`, it holds just
    /// these objects and what they need.
    fn stage(&self, only: Option<&[u32]>, clip: &[(f32, &Self::Pose)]) -> Stage;

    fn view(&self) -> ViewSettings;
    fn sky(&self) -> Sky;
    /// Works on a sharper picture of the sky for about this many milliseconds, and says whether there is
    /// nothing left to do.
    fn polish_sky(&self, _ms: f64) -> bool {
        true
    }
    /// Also draws what the debug view shows: contacts, islands, boxes, joints, velocities.
    fn draw(&self, selection: &[u32], out: &mut Drawing);
    fn pick(&self, origin: [f32; 3], direction: [f32; 3]) -> Option<Hit>;
    /// Center and half size of an object, or of everything without an id.
    fn bounds(&self, id: Option<u32>) -> Option<[[f32; 3]; 2]>;
    /// Smallest and largest corner of the surface of an object. Slower than [`Space::bounds`], and
    /// nothing for objects without a surface, such as lights.
    fn extent(&self, id: u32) -> Option<[[f32; 3]; 2]>;
    /// The part that the scene starts with, like [`Space::bounds`]. Without one it shows everything.
    fn start(&self) -> Option<[[f32; 3]; 2]> {
        None
    }
    /// Place, target and height in degrees of the camera in use.
    fn camera(&self) -> Option<([f32; 3], [f32; 3], f32)> {
        None
    }
    /// The same of a certain camera, in use or not.
    fn camera_of(&self, _id: u32) -> Option<([f32; 3], [f32; 3], f32)> {
        None
    }
    /// What the robots with SLAM know so far.
    fn maps(&self) -> Value {
        json!([])
    }
    /// The map of a robot as RGBA, row by row from the smallest Z.
    fn map_picture(&self, _id: u32) -> Vec<u8> {
        Vec::new()
    }
    /// The ways and links of a robot: X and Z of both ends, and what each line is.
    fn map_lines(&self, _id: u32) -> Vec<f32> {
        Vec::new()
    }
    /// Position, quaternion `[w, x, y, z]` and scale.
    fn placement(&self, id: u32) -> Option<([f32; 3], [f32; 4], [f32; 3])>;
    /// The paths that are shown, each as a line through these corners.
    fn curves(&self) -> Vec<(u32, Vec<[f32; 3]>)> {
        Vec::new()
    }
    /// The points in the world that make a path. Empty for everything else.
    fn knots(&self, _id: u32) -> Vec<[f32; 3]> {
        Vec::new()
    }
    /// The outline of a body and its holes, in the world, if their points can be moved.
    fn outline(&self, _id: u32) -> Vec<Ring> {
        Vec::new()
    }
    /// Pulls a body with a soft spring while the simulation runs. `None` lets go.
    fn grab(&mut self, grab: Option<Grab>);
    /// How hard [`Space::grab`] pulls, from 0 to 1.
    fn set_grab_stiffness(&mut self, _stiffness: f32) {}
    /// Settings of the path tracer that belong to the scene.
    fn offline(&self) -> Value {
        Value::Null
    }
    /// Adds a file to the scene, or opens it. Returns the new objects and a message.
    fn import(&mut self, name: &str, _bytes: &[u8]) -> Result<(Vec<u32>, String), String> {
        Err(format!(
            "{name}: the {} space reads no such files",
            Self::NAME
        ))
    }
    /// Pairs of texture coordinates for the edges of the UV map of an object.
    fn uv_lines(&self, _id: u32) -> Vec<f32> {
        Vec::new()
    }
    /// The triangles of the texture map at a point of the map, several where they lie over each other.
    fn faces_on_map(&self, _id: u32, _at: [f32; 2]) -> Vec<u32> {
        Vec::new()
    }
    /// The triangle of the texture map that a ray meets.
    fn face_under(&self, _id: u32, _origin: [f32; 3], _direction: [f32; 3]) -> Option<u32> {
        None
    }
    fn face(&self, _id: u32, _number: u32) -> Option<Face> {
        None
    }
}

#[derive(Clone, Debug, Default, ToJson)]
pub struct Catalog {
    pub groups: Vec<CatalogGroup>,
    pub presets: Vec<CatalogItem>,
    pub skies: Vec<CatalogItem>,
    pub shadings: Vec<CatalogItem>,
}

#[derive(Clone, Debug, Default, ToJson)]
pub struct CatalogGroup {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub items: Vec<CatalogItem>,
}

#[derive(Clone, Copy, Debug, Default, ToJson)]
pub struct CatalogItem {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub hint: &'static str,
}

impl CatalogItem {
    #[must_use]
    pub const fn new(
        id: &'static str,
        label: &'static str,
        icon: &'static str,
        hint: &'static str,
    ) -> Self {
        Self {
            id,
            label,
            icon,
            hint,
        }
    }
}

#[derive(Clone, Debug, ToJson)]
pub struct TreeNode {
    pub id: u32,
    pub parent: Option<u32>,
    pub name: String,
    pub kind: &'static str,
    pub icon: &'static str,
    pub group: &'static str,
    pub visible: bool,
    pub locked: bool,
    pub color: String,
}

#[derive(Clone, Copy, Debug, ToJson)]
pub struct Tab {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
}

#[derive(Clone, Debug, Default, ToJson)]
pub struct Panel {
    pub title: String,
    pub icon: &'static str,
    pub sections: Vec<Section>,
}

#[derive(Clone, Debug, Default, ToJson)]
pub struct Section {
    pub id: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub fields: Vec<Field>,
}

/// One control. See `docs/studio.md` for the types.
#[derive(Clone, Debug, Default, ToJson)]
pub struct Field {
    pub path: String,
    #[json(skip_if = Option::is_none)]
    pub id: Option<u32>,
    pub label: &'static str,
    #[json(rename = "type")]
    pub kind: &'static str,
    pub value: Value,
    #[json(skip_if = Option::is_none)]
    pub default: Option<Value>,
    #[json(skip_if = Option::is_none)]
    pub min: Option<f32>,
    #[json(skip_if = Option::is_none)]
    pub max: Option<f32>,
    #[json(skip_if = Option::is_none)]
    pub step: Option<f32>,
    #[json(skip_if = str::is_empty)]
    pub unit: &'static str,
    #[json(skip_if = str::is_empty)]
    pub icon: &'static str,
    #[json(skip_if = str::is_empty)]
    pub hint: &'static str,
    #[json(skip_if = Vec::is_empty)]
    pub options: Vec<Choice>,
    /// What a button sends to `run`.
    #[json(skip_if = Value::is_null)]
    pub command: Value,
}

#[derive(Clone, Debug, Default, ToJson)]
pub struct Choice {
    pub value: String,
    pub label: String,
    #[json(skip_if = str::is_empty)]
    pub icon: &'static str,
}

/// A button that changes several properties of the scene in one step.
pub fn preset(
    label: &'static str,
    icon: &'static str,
    hint: &'static str,
    values: &[(&str, Value)],
) -> Field {
    let set = |(path, value): &(&str, Value)| json!({ "type": "set", "path": *path, "value": value.clone() });
    let commands: Vec<Value> = values.iter().map(set).collect();
    Field {
        label,
        kind: "button",
        icon,
        hint,
        command: json!({ "type": "batch", "label": label, "commands": commands }),
        ..Field::default()
    }
}

/// Buttons for the pull of the Earth, of the Moon, and none. `down` makes the value of a space.
pub fn gravity_presets(down: impl Fn(f32) -> Value) -> [Field; 3] {
    [
        ("Earth", "world", 9.81),
        ("Moon", "moon", 1.62),
        ("Zero", "gravity-off", 0.0),
    ]
    .map(|(label, icon, g)| preset(label, icon, "Gravity", &[("world.gravity", down(g))]))
}

/// Buttons that trade speed for precision, around the numbers that suit the solver. Each takes a
/// share of the substeps and iterations, and the steps per second.
pub fn quality_presets(values: impl Fn(f32, f32) -> Vec<(&'static str, Value)>) -> [Field; 3] {
    [
        ("Fast", "speed", "Half of the work", 0.5, 60.0),
        ("Balanced", "check", "What suits the solver", 1.0, 60.0),
        (
            "Precise",
            "ruler",
            "For high stacks and long chains",
            2.0,
            120.0,
        ),
    ]
    .map(|(label, icon, hint, share, rate)| preset(label, icon, hint, &values(share, rate)))
}

#[derive(Clone, Debug, Default, PartialEq, ToJson)]
pub struct SpaceStats {
    pub nodes: usize,
    pub bodies: usize,
    pub awake: usize,
    pub particles: usize,
    pub soft_bodies: usize,
    pub tets: usize,
    pub joints: usize,
    pub contacts: usize,
    pub islands: usize,
    pub energy: f32,
    pub solver: String,
}

/// A body, a soft body or water. Objects of several bodies, such as ropes, have one for each.
#[derive(Clone, Debug, PartialEq, ToJson)]
pub struct Moving {
    pub id: u32,
    pub name: String,
    pub position: [f32; 3],
    /// `[w, x, y, z]`
    pub rotation: [f32; 4],
    pub velocity: [f32; 3],
    /// Radians per second.
    pub spin: [f32; 3],
    pub awake: bool,
    pub island: Option<usize>,
}

impl Default for Moving {
    fn default() -> Self {
        Self {
            id: 0,
            name: String::new(),
            position: [0.0; 3],
            rotation: [1.0, 0.0, 0.0, 0.0],
            velocity: [0.0; 3],
            spin: [0.0; 3],
            awake: true,
            island: None,
        }
    }
}

/// Middle of a list of points, or the origin.
pub fn middle(points: impl Iterator<Item = [f32; 3]>) -> [f32; 3] {
    let (mut sum, mut count) = ([0.0; 3], 0.0_f32);
    for p in points {
        (0..3).for_each(|k| sum[k] += p[k]);
        count += 1.0;
    }
    sum.map(|v| v / count.max(1.0))
}

/// Surrounding light: rows of linear RGB from the top. A new `key` means a new picture.
#[derive(Clone, Debug, Default)]
pub struct Sky {
    pub key: u64,
    pub width: u32,
    pub height: u32,
    pub rgb: Arc<Vec<f32>>,
    /// The same sky with more pixels, for mirrors and exports. It takes a moment to paint.
    pub sharp: Option<Arc<Sky>>,
    /// What is behind the scene, with even more pixels.
    pub backdrop: Option<Arc<Backdrop>>,
}

/// A picture with a key that changes with its content.
#[derive(Clone, Debug)]
pub struct Image {
    pub key: u64,
    pub texture: Arc<Texture>,
}

/// A mesh to draw. The viewport uploads it once per `key`.
#[derive(Clone, Debug)]
pub struct Item {
    pub id: u32,
    pub key: u64,
    pub mesh: Arc<MeshData>,
    pub transform: [[f32; 4]; 4],
    /// The maps in here stay empty. The viewport fills them from the images below.
    pub material: render::studio::Material,
    pub base_map: Option<Image>,
    pub normal_map: Option<Image>,
    pub orm_map: Option<Image>,
    pub tint: [f32; 3],
    pub casts_shadow: bool,
    pub decal: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Drawing {
    /// Where the picture is taken from.
    pub eye: [f32; 3],
    pub items: Vec<Item>,
    pub lights: Vec<Light>,
    pub particles: Vec<Particle>,
    pub volumes: Vec<Volume>,
    /// Only things, without what sensors see and robots think.
    pub bare: bool,
    pub lines: Vec<OverlayVertex>,
    pub lines_on_top: Vec<OverlayVertex>,
    pub triangles_on_top: Vec<OverlayVertex>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub id: u32,
    pub distance: f32,
    pub point: [f32; 3],
    pub normal: [f32; 3],
}

/// The corners of a triangle in the texture map and in the world.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub map: [[f32; 2]; 3],
    pub world: [[f32; 3]; 3],
}

impl Face {
    /// A point of the map in this triangle. The middle would lie on the diagonal of a square that is
    /// split the other way.
    pub fn inside(&self) -> [f32; 2] {
        let [a, b, c] = self.map;
        [0, 1].map(|k| 0.6 * a[k] + 0.3 * b[k] + 0.1 * c[k])
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grab {
    pub id: u32,
    /// Where the body was taken, in the world, at the start of the pull.
    pub from: [f32; 3],
    pub to: [f32; 3],
}
