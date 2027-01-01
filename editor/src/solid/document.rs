//! The scene file of the 3D space, `dimension.studio.scene/v3`.

use super::land::{Cover, Hand, Land};
use super::shape::{Shape, Tets};
use crate::texture::Recipe;
use crate::viewport::math::{Quat, Vec3, angles};
use parse::json::{FromJson, JsonError, ToJson, Value};
use physics::{PhysicsConfig, SoftSolverKind, SolverKind};
use render::studio::{Shading, ToneMap, ViewSettings};
use std::collections::HashSet;
use std::sync::Arc;

pub const SCHEMA: &str = "dimension.studio.scene/v3";
/// How deep objects may hang below each other.
const MOST_LEVELS: usize = 64;

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Document {
    pub schema: String,
    pub name: String,
    #[json(skip_if = String::is_empty)]
    pub description: String,
    #[json(skip_if = Vec::is_empty)]
    pub tags: Vec<String>,
    pub world: World,
    pub sky: SkyPart,
    pub render: Render,
    pub offline: Offline,
    pub debug: Debug,
    pub nodes: Vec<Arc<Node>>,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            schema: SCHEMA.into(),
            name: "Untitled".into(),
            description: String::new(),
            tags: Vec::new(),
            world: World::default(),
            sky: SkyPart::default(),
            render: Render::default(),
            offline: Offline::default(),
            debug: Debug::default(),
            nodes: Vec::new(),
        }
    }
}

impl Document {
    /// A floor and a sky.
    pub fn sandbox() -> Self {
        let mut doc = Self::default();
        let mut floor = Node::new(1, "Floor", Kind::Ground { size: 40.0 });
        floor.physics.motion = Motion::Static;
        floor.material = Material {
            color: Color([0x8b, 0x92, 0xa3]),
            roughness: 0.75,
            ..Material::default()
        };
        doc.nodes.push(Arc::new(floor));
        doc
    }

    pub fn next_id(&self) -> u32 {
        self.nodes.iter().map(|n| n.id).max().unwrap_or(0) + 1
    }

    /// New objects get the highest number and the last place, so this is mostly quick.
    pub fn index(&self, id: u32) -> Option<usize> {
        let quick = self.nodes.binary_search_by_key(&id, |n| n.id).ok();
        quick.or_else(|| self.nodes.iter().position(|n| n.id == id))
    }

    pub fn node(&self, id: u32) -> Option<&Arc<Node>> {
        self.index(id).map(|i| &self.nodes[i])
    }

    pub fn node_mut(&mut self, id: u32) -> Option<&mut Node> {
        self.index(id).map(|i| Arc::make_mut(&mut self.nodes[i]))
    }

    pub fn get(&self, id: u32) -> Result<&Arc<Node>, String> {
        self.node(id)
            .ok_or_else(|| format!("There is no object {id}"))
    }

    /// The object and everything below it.
    pub fn family(&self, id: u32) -> Vec<u32> {
        let mut family = vec![id];
        let mut next = 0;
        while next < family.len() {
            let parent = Some(family[next]);
            family.extend(
                self.nodes
                    .iter()
                    .filter(|n| n.parent == parent)
                    .map(|n| n.id),
            );
            next += 1;
        }
        family
    }

    /// Whether the object and all of its parents are shown.
    pub fn is_shown(&self, node: &Node) -> bool {
        let up = |id: &u32| self.node(*id).and_then(|n| n.parent);
        node.visible
            && std::iter::successors(node.parent, up)
                .take(MOST_LEVELS)
                .all(|id| self.node(id).is_none_or(|n| n.visible))
    }

    /// A name that no other object has.
    pub fn free_name(&self, name: &str) -> String {
        let taken: HashSet<&str> = self.nodes.iter().map(|n| n.name.as_str()).collect();
        if !taken.contains(name) {
            return name.into();
        }
        let stem = name
            .trim_end_matches(|c: char| c.is_ascii_digit())
            .trim_end();
        let stem = if stem.is_empty() { name } else { stem };
        (2..)
            .map(|k| format!("{stem} {k}"))
            .find(|n| !taken.contains(n.as_str()))
            .unwrap()
    }

    /// Finds what a broken or hostile file could contain.
    pub fn check(&self) -> Result<(), String> {
        let mut ids = HashSet::new();
        for node in &self.nodes {
            if node.id == 0 {
                return Err(format!("{}: the id 0 is reserved", node.name));
            }
            if !ids.insert(node.id) {
                return Err(format!("Two objects have the id {}", node.id));
            }
        }
        for node in &self.nodes {
            let up = |id: &u32| self.node(*id).and_then(|n| n.parent);
            if let Some(parent) = node.parent {
                if !ids.contains(&parent) {
                    return Err(format!("{}: there is no parent {parent}", node.name));
                }
                if std::iter::successors(Some(parent), up)
                    .take(MOST_LEVELS + 1)
                    .count()
                    > MOST_LEVELS
                {
                    return Err(format!(
                        "{}: its parents form a loop or go too deep",
                        node.name
                    ));
                }
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Node {
    pub id: u32,
    pub parent: Option<u32>,
    pub name: String,
    pub visible: bool,
    pub locked: bool,
    pub kind: Kind,
    /// Place in the world, not relative to the parent.
    pub transform: Transform,
    pub material: Material,
    pub uv: Uv,
    pub physics: Physics,
    pub soft: Soft,
    #[json(skip_if = Follow::is_usual)]
    pub follow: Follow,
    /// The shape of a [`Kind::Mesh`].
    #[json(skip_if = Option::is_none)]
    pub shape: Option<Shape>,
    /// The inside of a soft body that was cut or came with one.
    #[json(skip_if = Option::is_none)]
    pub tets: Option<Tets>,
    /// How often something was cut off or slit.
    #[json(skip_if = is_zero)]
    pub cuts: u32,
    #[json(skip_if = String::is_empty)]
    pub source: String,
    #[json(skip_if = Vec::is_empty)]
    pub tags: Vec<String>,
    #[json(skip_if = String::is_empty)]
    pub comment: String,
}

fn is_zero(count: &u32) -> bool {
    *count == 0
}

impl Default for Node {
    fn default() -> Self {
        Self::new(0, "Object", Kind::Group)
    }
}

impl Node {
    pub fn new(id: u32, name: impl Into<String>, kind: Kind) -> Self {
        Self {
            id,
            parent: None,
            name: name.into(),
            visible: true,
            locked: false,
            kind,
            transform: Transform::default(),
            material: Material::default(),
            uv: Uv::default(),
            physics: Physics::default(),
            soft: Soft::default(),
            follow: Follow::default(),
            shape: None,
            tets: None,
            cuts: 0,
            source: String::new(),
            tags: Vec::new(),
            comment: String::new(),
        }
    }

    pub fn at(mut self, position: Vec3) -> Self {
        self.transform.position = position;
        self
    }

    pub fn turned(mut self, degrees: Vec3) -> Self {
        self.transform.rotation = degrees;
        self
    }

    pub fn under(mut self, parent: u32) -> Self {
        self.parent = Some(parent);
        self
    }

    pub fn is_soft(&self) -> bool {
        self.kind.is_body() && self.physics.motion == Motion::Soft
            || matches!(self.kind, Kind::Sheet { .. })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Transform {
    pub position: Vec3,
    /// XYZ in degrees: first about X, then about Y, then about Z.
    pub rotation: Vec3,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: [0.0; 3],
            rotation: [0.0; 3],
            scale: [1.0; 3],
        }
    }
}

impl Transform {
    pub fn turn(&self) -> Quat {
        quat(self.rotation)
    }

    pub fn set_turn(&mut self, q: Quat) {
        self.rotation = angles(q).map(|a| (a * 1e4).round() / 1e4);
    }
}

pub fn quat(degrees: Vec3) -> Quat {
    use crate::viewport::math::{X, Y, Z, about, mul};
    let [x, y, z] = degrees.map(f32::to_radians);
    mul(about(Z, z), mul(about(Y, y), about(X, x)))
}

/// sRGB, `#rrggbb` in files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub [u8; 3]);

impl Color {
    /// From `0xrrggbb`.
    pub fn of(number: u32) -> Self {
        let [_, r, g, b] = number.to_be_bytes();
        Self([r, g, b])
    }

    pub fn parse(text: &str) -> Option<Self> {
        let digits = text
            .strip_prefix('#')
            .filter(|d| d.len() == 6 && d.is_ascii())?;
        let part = |i: usize| u8::from_str_radix(&digits[2 * i..2 * i + 2], 16).ok();
        Some(Self([part(0)?, part(1)?, part(2)?]))
    }

    pub fn hex(self) -> String {
        let [r, g, b] = self.0;
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    pub fn linear(self) -> Vec3 {
        self.0.map(|v| {
            let v = f32::from(v) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        })
    }

    pub fn from_linear(rgb: Vec3) -> Self {
        Self(rgb.map(|v| {
            let v = v.clamp(0.0, 1.0);
            let v = if v <= 0.003_130_8 {
                12.92 * v
            } else {
                1.055 * v.powf(1.0 / 2.4) - 0.055
            };
            (255.0 * v).round() as u8
        }))
    }
}

impl ToJson for Color {
    fn to_json(&self) -> Value {
        self.hex().into()
    }
}

impl FromJson for Color {
    fn from_json(value: Value) -> Result<Self, JsonError> {
        let text = String::from_json(value)?;
        Self::parse(&text).ok_or_else(|| JsonError::new(format!("\"{text}\" is not like #rrggbb")))
    }
}

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Material {
    pub color: Color,
    pub roughness: f32,
    pub metal: f32,
    pub coat: f32,
    pub coat_roughness: f32,
    pub glow: f32,
    pub glow_color: Color,
    pub opacity: f32,
    /// Share of the light that goes through.
    pub glass: f32,
    pub ior: f32,
    /// Way in meters after which light inside has taken on the color, or 0.
    pub clear: f32,
    pub bump: f32,
    /// One of [`SHADINGS`], or [`AS_SCENE`].
    pub shading: String,
    #[json(skip_if = Option::is_none)]
    pub texture: Option<Recipe>,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            color: Color([0x5b, 0x8d, 0xef]),
            roughness: 0.5,
            metal: 0.0,
            coat: 0.0,
            coat_roughness: 0.1,
            glow: 0.0,
            glow_color: Color([255; 3]),
            opacity: 1.0,
            glass: 0.0,
            ior: 1.5,
            clear: 0.0,
            bump: 1.0,
            shading: AS_SCENE.into(),
            texture: None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum UvMethod {
    /// As the shape or the file has them.
    #[default]
    Own,
    Charts,
    Box,
    Planar,
    Cylinder,
    Sphere,
}

#[derive(Clone, Copy, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Uv {
    pub method: UvMethod,
    pub repeat: f32,
    /// Charts: largest angle between neighbors, in degrees.
    pub angle: f32,
    /// Charts: empty space around each one.
    pub padding: f32,
    /// Normals are smooth over edges flatter than this, in degrees.
    pub smooth: f32,
}

impl Default for Uv {
    fn default() -> Self {
        Self {
            method: UvMethod::Own,
            repeat: 1.0,
            angle: 66.0,
            padding: 0.01,
            smooth: 40.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Motion {
    #[default]
    Dynamic,
    Static,
    /// Moves with its velocity, whatever is in its way.
    Kinematic,
    Soft,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Collides {
    #[default]
    All,
    Others,
    Same,
    None,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Magnetic {
    #[default]
    None,
    Magnet,
    /// Soft iron, which is a magnet as long as another one is close.
    Iron,
}

/// Where the north pole of a magnet is, in its own coordinates.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Pole {
    Right,
    Left,
    #[default]
    Up,
    Down,
    Front,
    Back,
}

impl Pole {
    pub fn axis(self) -> Vec3 {
        match self {
            Self::Right => [1.0, 0.0, 0.0],
            Self::Left => [-1.0, 0.0, 0.0],
            Self::Up => [0.0, 1.0, 0.0],
            Self::Down => [0.0, -1.0, 0.0],
            Self::Front => [0.0, 0.0, 1.0],
            Self::Back => [0.0, 0.0, -1.0],
        }
    }
}

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Physics {
    pub motion: Motion,
    pub by_density: bool,
    pub mass: f32,
    pub density: f32,
    pub friction: f32,
    pub rolling: f32,
    pub bounce: f32,
    pub damping: f32,
    pub spin_damping: f32,
    pub gravity: f32,
    pub velocity: Vec3,
    /// In degrees per second.
    pub spin: Vec3,
    pub layer: u32,
    pub collides: Collides,
    pub asleep: bool,
    /// Friction that depends on the direction of the motion, like the hairs of a brush.
    pub directional: bool,
    pub forward: f32,
    pub backward: f32,
    pub wear: bool,
    /// In GPa.
    pub hardness: f32,
    pub wear_rate: f32,
    /// In micrometers.
    pub paint: f32,
    pub peaks: f32,
    pub breaks: bool,
    /// Change of its speed by a hit, in m/s, that it just withstands.
    pub strength: f32,
    pub pieces: u32,
    pub magnet: Magnetic,
    /// Newtons with which it would hold on to a thick plate of iron.
    pub pull: f32,
    pub north: Pole,
}

impl Default for Physics {
    fn default() -> Self {
        Self {
            motion: Motion::Dynamic,
            by_density: false,
            mass: 1.0,
            density: 1000.0,
            friction: 0.5,
            rolling: 1.0,
            bounce: 0.1,
            damping: 0.0,
            spin_damping: 0.0,
            gravity: 1.0,
            velocity: [0.0; 3],
            spin: [0.0; 3],
            layer: 0,
            collides: Collides::All,
            asleep: false,
            directional: false,
            forward: 0.15,
            backward: 0.85,
            wear: false,
            hardness: 1.0,
            wear_rate: 1.0,
            paint: 20.0,
            peaks: 10.0,
            breaks: false,
            strength: 3.0,
            pieces: 12,
            magnet: Magnetic::None,
            pull: 100.0,
            north: Pole::Up,
        }
    }
}

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Soft {
    /// Tetrahedra along the longest side.
    pub detail: u32,
    pub young: f32,
    pub poisson: f32,
    pub density: f32,
    pub damping: f32,
    pub drag: f32,
    pub self_collision: bool,
}

/// Air drag of a sheet at the start, in 1/s. A curtain comes to rest within some 10 s.
pub const SHEET_DRAG: f32 = 0.3;

impl Default for Soft {
    fn default() -> Self {
        Self {
            detail: 6,
            young: 30_000.0,
            poisson: 0.35,
            density: 1000.0,
            damping: 0.02,
            drag: 0.0,
            self_collision: false,
        }
    }
}

/// How an object moves along a path. Everything below it in the tree goes with it.
#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Follow {
    pub path: Option<u32>,
    /// In meters per second.
    pub speed: f32,
    /// Share of the path where it starts.
    pub start: f32,
    /// Meters above the path.
    pub height: f32,
    /// Looks where the path goes.
    pub turn: bool,
    /// Turns around at the end of an open path, instead of stopping there.
    pub back: bool,
}

impl Default for Follow {
    fn default() -> Self {
        Self {
            path: None,
            speed: 1.0,
            start: 0.0,
            height: 0.0,
            turn: true,
            back: true,
        }
    }
}

impl Follow {
    fn is_usual(&self) -> bool {
        *self == Self::default()
    }
}

/// How a path goes from point to point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Curve {
    Straight,
    /// Through all points, without corners.
    #[default]
    Smooth,
    /// Near the points, and smoother still.
    Loose,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Joined {
    #[default]
    Ball,
    Hinge,
    Weld,
    Motor,
    Spring,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Lamp {
    Sun,
    #[default]
    Point,
    Spot,
}

/// What fills the box of a [`Kind::Cloud`].
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Haze {
    #[default]
    Cloud,
    Fog,
}

/// Serde keeps the fields flat, so the path `shape.radius` is the key `radius` in here.
#[derive(Clone, Debug, Default, PartialEq, ToJson, FromJson)]
#[json(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Group,
    Ground {
        size: f32,
    },
    Terrain {
        /// Width, height between the lowest and the highest place, and depth.
        size: Vec3,
        /// Along the longer side.
        cells: u32,
        land: Land,
        seed: u32,
        /// How many fit along the longer side.
        hills: f32,
        rough: f32,
        /// From 0 to 1.
        rain: f32,
        cover: Cover,
        #[json(default, skip_if = Hand::is_empty)]
        hand: Hand,
    },
    Box {
        size: Vec3,
    },
    Sphere {
        radius: f32,
    },
    Capsule {
        radius: f32,
        height: f32,
    },
    Cylinder {
        radius: f32,
        height: f32,
    },
    Cone {
        radius: f32,
        height: f32,
    },
    Torus {
        radius: f32,
        tube: f32,
    },
    Ramp {
        size: Vec3,
    },
    Stairs {
        size: Vec3,
        steps: u32,
    },
    Arch {
        size: Vec3,
        thickness: f32,
    },
    Gear {
        radius: f32,
        hole: f32,
        thickness: f32,
        teeth: u32,
    },
    Table {
        size: Vec3,
        top: f32,
        leg: f32,
    },
    Bracket {
        size: Vec3,
        thickness: f32,
    },
    /// A prism, or a pyramid if the radius at the top is 0.
    Prism {
        radius: f32,
        top: f32,
        height: f32,
        sides: u32,
    },
    Tube {
        radius: f32,
        hole: f32,
        height: f32,
    },
    Rounded {
        size: Vec3,
        corner: f32,
    },
    /// An ellipsoid, or anything between a box, a ball and a double pyramid.
    Superquad {
        size: Vec3,
        up: f32,
        around: f32,
    },
    /// With 4, 6, 8, 12 or 20 equal faces.
    Platonic {
        radius: f32,
        faces: String,
    },
    Helix {
        radius: f32,
        tube: f32,
        height: f32,
        turns: f32,
    },
    /// A tube that goes `p` times around the axis and `q` times through the hole.
    Knot {
        radius: f32,
        tube: f32,
        p: u32,
        q: u32,
    },
    /// A line of letters. `height` is that of a capital letter.
    Text {
        text: String,
        height: f32,
        depth: f32,
        /// Width of the strokes as a share of the height.
        bold: f32,
    },
    Voxel {
        op: String,
        a: String,
        b: String,
        smooth: u32,
        cell: f32,
    },
    Mesh,
    Sheet {
        size: [f32; 2],
        thickness: f32,
        cells: u32,
        #[json(default)]
        pins: Pins,
    },
    Water {
        count: [u32; 3],
        spacing: f32,
        density: f32,
        /// Share of the whirls that calm down in each substep.
        viscosity: f32,
        /// In Pa·s, at a shear rate of 1/s.
        #[json(default)]
        thickness: f32,
        /// In Pa. Below this stress it stands still.
        #[json(default)]
        yield_stress: f32,
        /// How the stress grows with the shear rate.
        #[json(default = one)]
        power: f32,
        #[json(default)]
        grip: f32,
        /// In °C, at the start.
        #[json(default = room)]
        temperature: f32,
        /// So many degrees less make it ten times as thick. 0 for never.
        #[json(default)]
        decade: f32,
        #[json(default)]
        cooling: f32,
        /// Drops instead of a surface.
        #[json(default)]
        drops: bool,
    },
    Spring {
        length: f32,
        stiffness: f32,
        damping: f32,
        bob: f32,
        #[json(default)]
        snapped: bool,
    },
    Rope {
        style: RopeStyle,
        segments: u32,
        length: f32,
        radius: f32,
        hangs: bool,
        /// Numbers of the joints that were cut.
        #[json(default, skip_if = Vec::is_empty)]
        snapped: Vec<u32>,
    },
    Joint {
        a: Option<u32>,
        b: Option<u32>,
        #[json(rename = "kind")]
        joint: Joined,
        axis: Vec3,
        limited: bool,
        low: f32,
        high: f32,
        speed: f32,
        torque: f32,
        stiffness: f32,
        damping: f32,
        /// Force at which it breaks, or 0.
        breaks: f32,
        #[json(default)]
        snapped: bool,
    },
    Light {
        #[json(rename = "kind")]
        lamp: Lamp,
        color: Color,
        intensity: f32,
        range: f32,
        angle: f32,
        blend: f32,
        shadow: bool,
    },
    Camera {
        fov: f32,
        target: Vec3,
        active: bool,
        /// How far it measures distances, or 0.
        #[json(default)]
        depth: f32,
    },
    /// A box with a cloud or with fog.
    Cloud {
        #[json(rename = "kind")]
        style: Haze,
        size: Vec3,
        color: Color,
        /// Light that is lost per meter.
        density: f32,
        /// Width of the pattern.
        scale: f32,
        cover: f32,
        softness: f32,
        /// How much more light goes on than back.
        forward: f32,
        /// In meters per second.
        wind: Vec3,
        /// Along each ray.
        steps: u32,
    },
    Decal {
        picture: Recipe,
        size: f32,
        depth: f32,
        /// Also lies on the other bodies that its box touches.
        #[json(default)]
        wide: bool,
        /// Higher ones cover lower ones.
        #[json(default)]
        layer: u32,
    },
    Figure {
        arm: f32,
        leg: f32,
        stiffness: f32,
    },
    Robot {
        waypoints: Vec<Vec3>,
        path_speed: f32,
        ik: bool,
    },
    /// A curve that other objects can follow.
    Path {
        /// Seen from the place of the path.
        points: Vec<Vec3>,
        curve: Curve,
        closed: bool,
    },
    /// Drives by itself. What is below it in the tree rides on it.
    Vehicle {
        chassis: Chassis,
        /// Length, height and width.
        size: Vec3,
        /// Radius of the wheels.
        wheel: f32,
        drive: Drive,
        path: Option<u32>,
        speed: f32,
        /// Degrees per second.
        turning: f32,
    },
    /// A laser scanner. It turns about its Y axis and starts to look along X.
    Lidar {
        beams: u32,
        channels: u32,
        fov: f32,
        vertical: f32,
        range: f32,
        rate: f32,
        noise: f32,
        points: bool,
    },
    /// The brain of the robot that it belongs to.
    Slam {
        sensor: Sensor,
        method: Against,
        /// Share of each motion that the wheels get wrong.
        wheel_error: f32,
        cell: f32,
        key_distance: f32,
        loop_radius: f32,
        map: bool,
        ways: bool,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Chassis {
    #[default]
    Car,
    Rover,
}

/// Who holds the steering wheel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Drive {
    #[default]
    Explore,
    Path,
    Stop,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Sensor {
    #[default]
    Lidar,
    Camera,
}

/// What a robot does against the errors of its wheels. Each one also does what those before do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Against {
    Wheels,
    Matching,
    #[default]
    Loops,
}

fn one() -> f32 {
    1.0
}

fn room() -> f32 {
    20.0
}

/// Where a sheet is held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Pins {
    #[default]
    None,
    Corners,
    Edge,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum RopeStyle {
    #[default]
    Rope,
    Chain,
    Rod,
}

impl Kind {
    pub fn joint(joint: Joined, a: Option<u32>, b: Option<u32>) -> Self {
        Self::Joint {
            a,
            b,
            joint,
            axis: [0.0, 0.0, 1.0],
            limited: false,
            low: -45.0,
            high: 45.0,
            speed: 90.0,
            torque: 200.0,
            stiffness: 200.0,
            damping: 2.0,
            breaks: 0.0,
            snapped: false,
        }
    }

    pub fn lamp(lamp: Lamp) -> Self {
        Self::Light {
            lamp,
            color: Color([0xff, 0xf1, 0xdd]),
            intensity: match lamp {
                Lamp::Sun => 3.0,
                Lamp::Point => 30.0,
                Lamp::Spot => 60.0,
            },
            range: 0.0,
            angle: 35.0,
            blend: 0.3,
            shadow: true,
        }
    }

    pub fn vehicle(chassis: Chassis) -> Self {
        let (size, wheel) = match chassis {
            Chassis::Car => ([0.95, 0.42, 0.52], 0.12),
            Chassis::Rover => ([0.46, 0.36, 0.46], 0.09),
        };
        Self::Vehicle {
            chassis,
            size,
            wheel,
            drive: Drive::Explore,
            path: None,
            speed: 1.2,
            turning: 110.0,
        }
    }

    pub fn lidar() -> Self {
        Self::Lidar {
            beams: 240,
            channels: 1,
            fov: 360.0,
            vertical: 30.0,
            range: 12.0,
            rate: 10.0,
            noise: 0.015,
            points: true,
        }
    }

    pub fn slam() -> Self {
        Self::Slam {
            sensor: Sensor::Lidar,
            method: Against::Loops,
            wheel_error: 0.08,
            cell: 0.1,
            key_distance: 0.6,
            loop_radius: 2.5,
            map: true,
            ways: true,
        }
    }

    /// Whether it measures distances.
    pub fn measures(&self) -> bool {
        match self {
            Self::Lidar { .. } => true,
            Self::Camera { depth, .. } => *depth > 0.0,
            _ => false,
        }
    }

    pub fn voxel() -> Self {
        Self::Voxel {
            op: "subtract".into(),
            a: "box".into(),
            b: "sphere".into(),
            smooth: 2,
            cell: 0.07,
        }
    }

    /// The word in the file, the icon, and the group of the tree.
    pub fn words(&self) -> [&'static str; 3] {
        match self {
            Self::Group => ["group", "group", "empty"],
            Self::Ground { .. } => ["ground", "ground", "environment"],
            Self::Terrain { .. } => ["terrain", "terrain", "environment"],
            Self::Box { .. } => ["box", "cube", "rigid"],
            Self::Sphere { .. } => ["sphere", "sphere", "rigid"],
            Self::Capsule { .. } => ["capsule", "capsule", "rigid"],
            Self::Cylinder { .. } => ["cylinder", "cylinder", "rigid"],
            Self::Cone { .. } => ["cone", "cone", "rigid"],
            Self::Torus { .. } => ["torus", "torus", "rigid"],
            Self::Ramp { .. } => ["ramp", "ramp", "rigid"],
            Self::Stairs { .. } => ["stairs", "stairs", "rigid"],
            Self::Arch { .. } => ["arch", "arch", "rigid"],
            Self::Gear { .. } => ["gear", "gear", "rigid"],
            Self::Table { .. } => ["table", "table", "rigid"],
            Self::Bracket { .. } => ["bracket", "bracket", "rigid"],
            Self::Prism { .. } => ["prism", "prism", "rigid"],
            Self::Tube { .. } => ["tube", "tube", "rigid"],
            Self::Rounded { .. } => ["rounded", "rounded", "rigid"],
            Self::Superquad { .. } => ["superquad", "superquad", "rigid"],
            Self::Platonic { .. } => ["platonic", "platonic", "rigid"],
            Self::Helix { .. } => ["helix", "helix", "rigid"],
            Self::Knot { .. } => ["knot", "knot", "rigid"],
            Self::Text { .. } => ["text", "text", "rigid"],
            Self::Voxel { .. } => ["voxel", "difference", "mesh"],
            Self::Mesh => ["mesh", "mesh", "mesh"],
            Self::Sheet { .. } => ["sheet", "sheet", "soft"],
            Self::Water { .. } => ["water", "water", "fluid"],
            Self::Spring { .. } => ["spring", "spring", "joint"],
            Self::Rope { style, .. } => match style {
                RopeStyle::Rope => ["rope", "rope", "joint"],
                RopeStyle::Chain => ["chain", "chain", "joint"],
                RopeStyle::Rod => ["rod", "rod", "joint"],
            },
            Self::Joint { joint, .. } => match joint {
                Joined::Ball => ["ball", "ball", "joint"],
                Joined::Hinge => ["hinge", "hinge", "joint"],
                Joined::Weld => ["weld", "weld", "joint"],
                Joined::Motor => ["motor", "motor", "joint"],
                Joined::Spring => ["link", "spring", "joint"],
            },
            Self::Light { lamp, .. } => match lamp {
                Lamp::Sun => ["sun", "sun", "light"],
                Lamp::Point => ["point", "point", "light"],
                Lamp::Spot => ["spot", "spot", "light"],
            },
            Self::Camera { .. } => ["camera", "camera", "empty"],
            Self::Cloud { style, .. } => match style {
                Haze::Cloud => ["cloud", "cloud", "environment"],
                Haze::Fog => ["fog", "fog", "environment"],
            },
            Self::Decal { .. } => ["decal", "decal", "decal"],
            Self::Figure { .. } => ["figure", "robot", "rigid"],
            Self::Robot { .. } => ["robot", "robot", "empty"],
            Self::Path { .. } => ["path", "path", "empty"],
            Self::Vehicle { chassis, .. } => match chassis {
                Chassis::Car => ["car", "car", "rigid"],
                Chassis::Rover => ["rover", "rover", "rigid"],
            },
            Self::Lidar { .. } => ["lidar", "lidar", "sensor"],
            Self::Slam { .. } => ["slam", "slam", "sensor"],
        }
    }

    /// Whether it has a surface of its own that can be rigid, soft, cut or textured.
    pub fn is_body(&self) -> bool {
        matches!(
            self,
            Self::Box { .. }
                | Self::Sphere { .. }
                | Self::Capsule { .. }
                | Self::Cylinder { .. }
                | Self::Cone { .. }
                | Self::Torus { .. }
                | Self::Ramp { .. }
                | Self::Stairs { .. }
                | Self::Arch { .. }
                | Self::Gear { .. }
                | Self::Table { .. }
                | Self::Bracket { .. }
                | Self::Prism { .. }
                | Self::Tube { .. }
                | Self::Rounded { .. }
                | Self::Superquad { .. }
                | Self::Platonic { .. }
                | Self::Helix { .. }
                | Self::Knot { .. }
                | Self::Text { .. }
                | Self::Voxel { .. }
                | Self::Mesh
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum JointSolver {
    /// All joints at once, exactly.
    #[default]
    Direct,
    Pgs,
    Cg,
}

/// Settings of the whole simulation.
#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct World {
    pub gravity: Vec3,
    /// Steps per second.
    pub rate: f32,
    pub solver: String,
    pub soft_solver: String,
    pub joint_solver: JointSolver,
    pub substeps: u32,
    pub iterations: u32,
    pub relax: u32,
    pub friction: f32,
    pub bounce: f32,
    pub rolling: f32,
    pub damping: f32,
    /// Speed below which bodies fall asleep, or 0.
    pub sleep: f32,
    pub warm_start: f32,
    pub margin: f32,
    pub max_push: f32,
    pub over_relax: f32,
    pub accelerate: bool,
    pub rho: f32,
    pub joint_gamma: f32,
    pub cg_iterations: u32,
    pub penalty: f32,
    pub post_stabilize: bool,
    /// Everything stays in the XY plane.
    pub flat: bool,
}

impl Default for World {
    fn default() -> Self {
        Self {
            gravity: [0.0, -9.81, 0.0],
            rate: 60.0,
            solver: "soft-step".into(),
            soft_solver: "vbd".into(),
            joint_solver: JointSolver::Direct,
            substeps: 4,
            iterations: 2,
            relax: 1,
            friction: 1.0,
            bounce: 0.0,
            rolling: 0.02,
            damping: 0.0,
            sleep: 0.05,
            warm_start: 1.0,
            margin: 0.01,
            max_push: 0.0,
            over_relax: 1.0,
            accelerate: false,
            rho: 0.5,
            joint_gamma: 0.3,
            cg_iterations: 50,
            penalty: 1e5,
            post_stabilize: true,
            flat: false,
        }
    }
}

impl World {
    /// Substeps and iterations that suit a solver, for a share of the usual work.
    pub fn effort(solver: &str, share: f32) -> [u32; 2] {
        let solver = SolverKind::from_name(solver).unwrap_or_default();
        let config = PhysicsConfig::default().with_solver(solver);
        [(config.substeps, 60.0), (config.solver_iterations, 100.0)]
            .map(|(count, most)| (count as f32 * share).round().clamp(1.0, most) as u32)
    }

    /// Takes over the numbers of substeps and iterations that suit the solver. If they were half or
    /// twice of what suited the last one, they are again.
    pub fn use_solver(&mut self, name: &str) {
        let now = [self.substeps, self.iterations];
        let share = [1.0, 0.5, 2.0]
            .into_iter()
            .find(|share| Self::effort(&self.solver, *share) == now);
        self.solver = SolverKind::from_name(name)
            .unwrap_or_default()
            .name()
            .into();
        [self.substeps, self.iterations] = Self::effort(&self.solver, share.unwrap_or(1.0));
    }

    pub fn dt(&self) -> f32 {
        1.0 / self.rate.clamp(20.0, 480.0)
    }

    pub fn config(&self) -> PhysicsConfig {
        PhysicsConfig {
            dt: self.dt(),
            substeps: self.substeps.clamp(1, 60),
            solver_iterations: self.iterations.clamp(1, 100),
            stabilization_iterations: self.relax.min(10),
            sor_omega: self.over_relax,
            sleep_threshold: self.sleep,
            gravity: self.gravity,
            damping: self.damping,
            contact_friction: self.friction,
            contact_restitution: self.bounce,
            contact_rolling_friction: self.rolling,
            rigid_bilateral_solver: match self.joint_solver {
                JointSolver::Direct => physics::RigidBilateralSolver::Direct,
                JointSolver::Pgs => physics::RigidBilateralSolver::Pgs,
                JointSolver::Cg => physics::RigidBilateralSolver::ConjugateGradient,
            },
            cg_max_iter: self.cg_iterations,
            constraint_gamma: self.joint_gamma,
            use_acceleration: self.accelerate,
            acceleration_rho: self.rho,
            warmstart_gamma: self.warm_start,
            post_stabilize: self.post_stabilize,
            solver: SolverKind::from_name(&self.solver).unwrap_or_default(),
            soft_solver: SoftSolverKind::from_name(&self.soft_solver).unwrap_or_default(),
            avbd_penalty: self.penalty,
            contact_margin: self.margin,
            contact_max_correction: self.max_push,
            dim2: self.flat,
            ..PhysicsConfig::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct SkyPart {
    pub preset: String,
    pub strength: f32,
    /// In degrees, counterclockwise from above.
    pub turn: f32,
    pub sun: bool,
    pub background: bool,
    pub blur: f32,
    pub top: Color,
    pub bottom: Color,
    /// An own picture, as the bytes of a `.hdr` file.
    #[json(skip_if = Option::is_none)]
    pub picture: Option<super::sky::Picture>,
}

impl Default for SkyPart {
    fn default() -> Self {
        Self {
            preset: "studio".into(),
            strength: 1.0,
            turn: 0.0,
            sun: true,
            background: true,
            blur: 0.0,
            top: Color([0x2a, 0x2d, 0x3b]),
            bottom: Color([0x12, 0x13, 0x1a]),
            picture: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Render {
    pub shading: String,
    pub tone_map: String,
    pub exposure: f32,
    pub grid: bool,
    pub grid_step: f32,
    pub wireframe: bool,
    pub shadows: bool,
    pub shadow_softness: f32,
    pub occlusion: f32,
    pub bloom: f32,
    pub multisample: bool,
    pub fxaa: bool,
    /// Pixels of the screen per pixel of the picture, or 0.
    pub pixel_art: f32,
}

impl Default for Render {
    fn default() -> Self {
        Self {
            shading: "pbr".into(),
            tone_map: "aces".into(),
            exposure: 0.0,
            grid: true,
            grid_step: 1.0,
            wireframe: false,
            shadows: true,
            shadow_softness: 1.5,
            occlusion: 0.6,
            bloom: 0.15,
            multisample: true,
            fxaa: false,
            pixel_art: 0.0,
        }
    }
}

/// Id, label and hint of each way to shade, in the order of [`Shading`].
/// The shading of a material that has none of its own.
pub const AS_SCENE: &str = "scene";

/// Nothing for [`AS_SCENE`].
pub fn shading_named(id: &str) -> Option<Shading> {
    SHADINGS.iter().find(|s| s.0 == id).map(|s| s.3)
}

/// Id, label, hint and what the renderer calls it.
pub const SHADINGS: [(&str, &str, &str, Shading); 20] = [
    (
        "pbr",
        "Realistic",
        "Light, metal, gloss and the sky",
        Shading::Pbr,
    ),
    ("matte", "Matte", "Diffuse light only", Shading::Matte),
    ("phong", "Phong", "The classic highlights", Shading::Phong),
    (
        "toon",
        "Toon",
        "A few steps of light and an outline",
        Shading::Toon,
    ),
    (
        "gooch",
        "Gooch",
        "Warm in the light and cool in the shade, for drawings of machines",
        Shading::Gooch,
    ),
    (
        "hatching",
        "Hatching",
        "Strokes of a pen",
        Shading::Hatching,
    ),
    (
        "ink",
        "Watercolor",
        "Washes of color with ink borders",
        Shading::Ink,
    ),
    ("halftone", "Halftone", "Printed dots", Shading::Halftone),
    (
        "blueprint",
        "Blueprint",
        "White lines on blue paper",
        Shading::Blueprint,
    ),
    ("xray", "X-ray", "Clear with bright edges", Shading::XRay),
    (
        "clay",
        "Clay",
        "Gray material, to judge the shape",
        Shading::Clay,
    ),
    ("flat", "Flat", "One normal per triangle", Shading::Flat),
    ("albedo", "Color", "Colors without light", Shading::Albedo),
    (
        "normals",
        "Normals",
        "Direction of the surface",
        Shading::Normals,
    ),
    ("depth", "Depth", "Distance to the camera", Shading::Depth),
    (
        "roughness",
        "Roughness",
        "Smooth is dark",
        Shading::Roughness,
    ),
    ("metallic", "Metal", "Metal is bright", Shading::Metallic),
    ("uv", "UV", "Texture coordinates as a checker", Shading::Uv),
    ("id", "Objects", "One color per object", Shading::Id),
    (
        "environment",
        "Reflection",
        "What a mirror would show",
        Shading::Environment,
    ),
];

pub const TONE_MAPS: [(&str, &str, ToneMap); 5] = [
    ("aces", "ACES", ToneMap::Aces),
    ("agx", "AgX", ToneMap::Agx),
    ("neutral", "Neutral", ToneMap::Neutral),
    ("reinhard", "Reinhard", ToneMap::Reinhard),
    ("linear", "Linear", ToneMap::Linear),
];

impl Document {
    pub fn view(&self) -> ViewSettings {
        let r = &self.render;
        let shading = shading_named(&r.shading).unwrap_or(Shading::Pbr);
        let tone_map = TONE_MAPS
            .iter()
            .find(|t| t.0 == r.tone_map)
            .map_or(ToneMap::Aces, |t| t.2);
        ViewSettings {
            shading,
            tone_map,
            exposure: r.exposure,
            environment: self.sky.strength,
            environment_turn: self.sky.turn.to_radians(),
            background: self.sky.background,
            background_blur: self.sky.blur,
            backdrop: [self.sky.top.linear(), self.sky.bottom.linear()],
            wireframe: r.wireframe,
            grid: r.grid,
            grid_step: r.grid_step,
            shadows: r.shadows,
            shadow_softness: r.shadow_softness,
            occlusion: r.occlusion,
            bloom: r.bloom,
            samples: if r.multisample { 4 } else { 1 },
            fxaa: r.fxaa,
            pixel_art: r.pixel_art,
            ..ViewSettings::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Offline {
    pub width: u32,
    pub height: u32,
    pub samples: u32,
    pub bounces: u32,
    pub integrator: String,
    pub mixing: String,
    /// Noise at which a part of the picture is done, or 0 to give all parts the same samples.
    pub noise: f32,
    pub photons: u32,
    pub gather: f32,
    pub sampler: String,
    pub filter: String,
    pub clamp: f32,
    pub seed: u32,
    pub denoise: bool,
    pub transparent: bool,
    /// Light that glass and water gather on a floor.
    pub caustics: bool,
    pub aperture: f32,
    pub focus: f32,
    pub shutter: f32,
    pub reach: f32,
}

impl Default for Offline {
    fn default() -> Self {
        Self {
            width: 1280,
            height: 720,
            samples: 256,
            bounces: 8,
            integrator: "path".into(),
            mixing: "power".into(),
            noise: 0.0,
            photons: 0,
            gather: 0.0,
            sampler: "sobol".into(),
            filter: "gaussian".into(),
            clamp: 10.0,
            seed: 1,
            denoise: true,
            transparent: false,
            caustics: false,
            aperture: 0.0,
            focus: 0.0,
            shutter: 0.0,
            reach: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum FluidView {
    #[default]
    Off,
    Speed,
    Crowding,
    Thickness,
    Heat,
}

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Debug {
    pub contacts: bool,
    pub forces: bool,
    pub islands: bool,
    pub boxes: bool,
    pub tree: bool,
    pub joints: bool,
    /// Lines of the magnetic field.
    pub field: bool,
    pub centers: bool,
    pub velocities: bool,
    pub sleeping: bool,
    pub tets: bool,
    pub colliders: bool,
    pub seams: bool,
    /// What the drops of liquids show.
    pub fluid: FluidView,
    /// Length of an arrow for 1 m/s, and for 100 N, in meters.
    pub arrows: f32,
}

impl Default for Debug {
    fn default() -> Self {
        Self {
            contacts: false,
            forces: false,
            islands: false,
            boxes: false,
            tree: false,
            joints: false,
            field: false,
            centers: false,
            velocities: false,
            sleeping: false,
            tets: false,
            colliders: false,
            seams: false,
            fluid: FluidView::Off,
            arrows: 0.2,
        }
    }
}
