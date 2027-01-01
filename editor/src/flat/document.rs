//! The scene file of the 2D space, `dimension.studio.flat/v1`.

use super::matter::Matter;
use super::shape;
use crate::outline::Ring;
use parse::json::{FromJson, JsonError, ToJson, Value};
use physics::flat::{Place, Vec2, vec2};
use std::collections::HashSet;
use std::sync::Arc;

pub const SCHEMA: &str = "dimension.studio.flat/v1";
/// More drops than this are too slow for a browser.
const MOST_DROPS: f32 = 12_000.0;
/// How deep objects may hang below each other.
const MOST_LEVELS: usize = 64;

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Document {
    pub schema: String,
    pub name: String,
    #[json(skip_if = String::is_empty)]
    pub description: String,
    pub world: Rules,
    pub water: Water,
    pub render: Render,
    pub debug: Debug,
    /// Center and size of the part that the scene starts with.
    #[json(skip_if = Option::is_none)]
    pub start: Option<[[f32; 2]; 2]>,
    pub nodes: Vec<Arc<Node>>,
}

impl Default for Document {
    fn default() -> Self {
        Self {
            schema: SCHEMA.into(),
            name: "Untitled".into(),
            description: String::new(),
            world: Rules::default(),
            water: Water::default(),
            render: Render::default(),
            debug: Debug::default(),
            start: None,
            nodes: Vec::new(),
        }
    }
}

impl Document {
    /// Whether a simulation runs the same with the other document.
    pub fn moves_like(&self, other: &Self) -> bool {
        let physics = |(a, b): (&Arc<Node>, &Arc<Node>)| a.physics == b.physics;
        (self.world, self.water) == (other.world, other.water)
            && self.has_same_bodies(other)
            && self.nodes.iter().zip(&other.nodes).all(physics)
    }

    /// Whether a running simulation can go on with the other document.
    pub fn has_same_bodies(&self, other: &Self) -> bool {
        let water = |doc: &Self| (doc.water.spacing, doc.water.density);
        water(self) == water(other)
            && self.nodes.len() == other.nodes.len()
            && (self.nodes.iter().zip(&other.nodes))
                .all(|(a, b)| Arc::ptr_eq(a, b) || a.moves_like(b))
    }

    /// A floor and nothing else.
    pub fn sandbox() -> Self {
        let mut doc = Self::default();
        let mut floor = Node::new(1, "Ground", Kind::Ground { size: [40.0, 1.0] });
        floor.transform.position = [0.0, -0.5];
        floor.physics.motion = Motion::Static;
        floor.material.color = Color([0x5a, 0x64, 0x7e]);
        doc.nodes.push(Arc::new(floor));
        doc
    }

    pub fn next_id(&self) -> u32 {
        self.nodes.iter().map(|n| n.id).max().unwrap_or(0) + 1
    }

    pub fn node(&self, id: u32) -> Option<&Arc<Node>> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn node_mut(&mut self, id: u32) -> Option<&mut Node> {
        self.nodes
            .iter_mut()
            .find(|n| n.id == id)
            .map(Arc::make_mut)
    }

    pub fn get(&self, id: u32) -> Result<&Arc<Node>, String> {
        self.node(id)
            .ok_or_else(|| format!("There is no object {id}"))
    }

    pub fn get_mut(&mut self, id: u32) -> Result<&mut Node, String> {
        self.node_mut(id)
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
        let mut number = 2;
        while taken.contains(format!("{stem} {number}").as_str()) {
            number += 1;
        }
        format!("{stem} {number}")
    }

    /// Where the end of a joint is at the start.
    pub fn end_at(&self, end: &End) -> Vec2 {
        let at = Vec2::from(end.at);
        match end.id.and_then(|id| self.node(id)) {
            Some(node) => node.transform.apply(at),
            None => at,
        }
    }

    /// Both ends of a joint at the start. A hinge and a weld have only one point.
    pub fn ends(&self, joint: &Joint) -> [Vec2; 2] {
        let b = self.end_at(&joint.b);
        [
            if joint.link.is_line() {
                self.end_at(&joint.a)
            } else {
                b
            },
            b,
        ]
    }

    /// Finds what a broken or hostile file could contain.
    pub fn check(&self) -> Result<(), String> {
        if self.schema != SCHEMA {
            return Err(format!("schema: \"{}\" is not \"{SCHEMA}\"", self.schema));
        }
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
            if let Some(joint) = node.joint() {
                let ids: Vec<u32> = joint.ends().into_iter().filter_map(|end| end.id).collect();
                if let Some(id) = ids
                    .iter()
                    .find(|&&id| !self.node(id).is_some_and(|n| n.is_rigid()))
                {
                    return Err(format!("{}: {id} is not a rigid body", node.name));
                }
                if ids.is_empty() && !joint.link.has_parts() {
                    return Err(format!("{}: a joint needs a body", node.name));
                }
                if ids.len() == 2 && ids[0] == ids[1] {
                    return Err(format!("{}: a joint needs two different bodies", node.name));
                }
            }
            shape::check(node).map_err(|e| format!("{}: {e}", node.name))?;
        }
        self.check_water()
    }

    pub fn check_water(&self) -> Result<(), String> {
        let spacing = self.water.spacing;
        if !(0.02..=1.0).contains(&spacing) {
            return Err(format!(
                "water.spacing: {spacing} is not between 0.02 and 1"
            ));
        }
        let water = self
            .nodes
            .iter()
            .filter(|n| matches!(n.kind, Kind::Water { .. }));
        let area = |n: &Arc<Node>| {
            let around = shape::extent(n);
            (around.max.x - around.min.x) * (around.max.y - around.min.y)
        };
        let drops = water.map(area).sum::<f32>() / (spacing * spacing);
        if drops > MOST_DROPS {
            return Err(format!(
                "water.spacing: {spacing} makes more than {MOST_DROPS} drops"
            ));
        }
        Ok(())
    }

    pub fn settings(&self) -> physics::flat::Settings {
        let (rules, water) = (&self.world, &self.water);
        physics::flat::Settings {
            gravity: rules.gravity.into(),
            substeps: rules.substeps,
            contact_hertz: rules.contact_hertz,
            contact_damping: rules.contact_damping,
            push_speed: rules.push_speed,
            joint_hertz: rules.joint_hertz,
            joint_damping: rules.joint_damping,
            bounce_speed: rules.bounce_speed,
            speculative: rules.speculative,
            warm_start: rules.warm_start,
            sleep: rules.sleep,
            sleep_speed: rules.sleep_speed,
            sleep_time: rules.sleep_time,
            top_speed: rules.top_speed,
            water: physics::flat::Water {
                spacing: water.spacing,
                density: water.density,
                viscosity: water.viscosity,
                cohesion: water.cohesion,
                friction: water.friction,
                iterations: water.iterations,
            },
        }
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
    pub physics: Physics,
    pub soft: Soft,
    /// How often something was cut off or slit.
    #[json(skip_if = is_zero)]
    pub cuts: u32,
}

impl Node {
    /// Equal but for what a running simulation takes over.
    fn moves_like(&self, other: &Self) -> bool {
        let mut own = self.clone();
        own.name.clone_from(&other.name);
        own.material = other.material;
        (own.visible, own.locked, own.parent) = (other.visible, other.locked, other.parent);
        if !self.is_soft() && !other.is_soft() {
            own.physics = other.physics;
        }
        own == *other
    }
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
            physics: Physics::default(),
            soft: Soft::default(),
            cuts: 0,
        }
    }

    pub fn is_soft(&self) -> bool {
        match self.kind {
            Kind::Strip { .. } | Kind::Jelly { .. } => true,
            Kind::Group | Kind::Water { .. } | Kind::Joint(_) => false,
            _ => self.physics.motion == Motion::Soft,
        }
    }

    /// Whether a joint can hold it.
    pub fn is_rigid(&self) -> bool {
        self.kind.is_solid() && !self.is_soft()
    }

    pub fn joint(&self) -> Option<&Joint> {
        match &self.kind {
            Kind::Joint(joint) => Some(joint),
            _ => None,
        }
    }

    pub fn joint_mut(&mut self) -> Option<&mut Joint> {
        match &mut self.kind {
            Kind::Joint(joint) => Some(joint),
            _ => None,
        }
    }

    /// Part of the tree that it belongs to.
    pub fn group(&self) -> &'static str {
        match self.kind {
            Kind::Group => "empty",
            Kind::Ground { .. } | Kind::Hills { .. } => "environment",
            Kind::Water { .. } => "fluid",
            Kind::Joint(_) => "joint",
            _ if self.is_soft() => "soft",
            _ => "rigid",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Transform {
    pub position: [f32; 2],
    /// Degrees, counterclockwise.
    pub rotation: f32,
    pub scale: [f32; 2],
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            position: [0.0; 2],
            rotation: 0.0,
            scale: [1.0; 2],
        }
    }
}

impl Transform {
    pub fn place(&self) -> Place {
        Place::new(self.position.into(), self.rotation.to_radians())
    }

    pub fn scaled(&self, p: Vec2) -> Vec2 {
        vec2(p.x * self.scale[0], p.y * self.scale[1])
    }

    pub fn apply(&self, p: Vec2) -> Vec2 {
        self.place().apply(self.scaled(p))
    }

    pub fn undo(&self, p: Vec2) -> Vec2 {
        let local = self.place().undo(p);
        vec2(local.x / self.scale[0], local.y / self.scale[1])
    }
}

/// sRGB, `#rrggbb` in files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub [u8; 3]);

impl Color {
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

    pub fn rgb(self) -> [f32; 3] {
        self.0.map(|v| f32::from(v) / 255.0)
    }

    pub fn linear(self) -> [f32; 3] {
        self.rgb().map(|v| {
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        })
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

/// What is painted on a shape. A cut shows the inside of a fruit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Pattern {
    #[default]
    Plain,
    Stripes,
    Dots,
    Wood,
    Brick,
    Crate,
    Wheel,
    Melon,
    Citrus,
    Kiwi,
    Face,
    Steel,
    Ice,
    Rubber,
    Glass,
    Stone,
    Foam,
    Paper,
}

#[derive(Clone, Copy, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Material {
    pub color: Color,
    pub pattern: Pattern,
    pub opacity: f32,
    pub border: bool,
    /// Half size of the shape that the pattern was made for, or 0 for the present shape. Pieces of
    /// a cut keep the pattern of the whole.
    #[json(skip_if = is_nothing)]
    pub extent: [f32; 2],
    /// Middle of the pattern in the shape.
    #[json(skip_if = is_nothing)]
    pub middle: [f32; 2],
}

fn is_nothing(pair: &[f32; 2]) -> bool {
    *pair == [0.0; 2]
}

impl Default for Material {
    fn default() -> Self {
        Self {
            color: Color([0x5b, 0x8d, 0xef]),
            pattern: Pattern::Plain,
            opacity: 1.0,
            border: true,
            extent: [0.0; 2],
            middle: [0.0; 2],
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

#[derive(Clone, Copy, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Physics {
    pub motion: Motion,
    /// Where the numbers and the look came from. Each of them may be another one by now.
    pub material: Matter,
    /// Kilograms per square meter.
    pub density: f32,
    pub friction: f32,
    /// Another friction while the body slides towards its own left, like the hairs of a brush.
    pub directional: bool,
    pub backward: f32,
    pub bounce: f32,
    pub rolling: f32,
    /// Speed of the surface, for a conveyor belt.
    pub belt: f32,
    pub gravity: f32,
    pub damping: f32,
    pub spin_damping: f32,
    pub velocity: [f32; 2],
    /// Degrees per second.
    pub spin: f32,
    /// Bodies with the same number other than 0 pass through each other.
    pub layer: u32,
    /// Whether a hard hit breaks it.
    pub breaks: bool,
    /// Speed of a hit that it withstands.
    pub strength: f32,
    /// What it breaks into.
    pub pieces: u32,
    /// False lets everything pass through it.
    pub collides: bool,
}

impl Default for Physics {
    fn default() -> Self {
        Self {
            motion: Motion::Dynamic,
            material: Matter::Plain,
            density: 1000.0,
            friction: 0.6,
            directional: false,
            backward: 0.9,
            bounce: 0.1,
            rolling: 0.01,
            belt: 0.0,
            gravity: 1.0,
            damping: 0.0,
            spin_damping: 0.0,
            velocity: [0.0; 2],
            spin: 0.0,
            layer: 0,
            breaks: false,
            strength: 4.0,
            pieces: 10,
            collides: true,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Pinned {
    #[default]
    None,
    Left,
    Right,
    Ends,
    Top,
    Bottom,
}

#[derive(Clone, Copy, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Soft {
    /// Distance of the nodes in meters.
    pub spacing: f32,
    /// Stiffness of the springs in N/m.
    pub stiffness: f32,
    /// How much a triangle resists a change of its area.
    pub area: f32,
    pub bending: f32,
    pub damping: f32,
    pub pinned: Pinned,
}

impl Default for Soft {
    fn default() -> Self {
        Self {
            spacing: 0.16,
            stiffness: 40_000.0,
            area: 60_000.0,
            bending: 0.1,
            damping: 0.02,
            pinned: Pinned::None,
        }
    }
}

/// Nodes and triangles of a soft body that was cut, or that comes from a file.
#[derive(Clone, Debug, Default, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Net {
    pub points: Vec<[f32; 2]>,
    pub triangles: Vec<[usize; 3]>,
    pub links: Vec<[usize; 2]>,
    pub bends: Vec<[usize; 2]>,
    pub pinned: Vec<usize>,
    pub radius: f32,
}

/// Where a joint holds: a point of a body, or of the world without an `id`.
#[derive(Clone, Copy, Debug, Default, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct End {
    pub id: Option<u32>,
    pub at: [f32; 2],
    /// Holds nothing, like the lower end of a rope that hangs down.
    #[json(skip_if = std::ops::Not::not)]
    pub loose: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Link {
    #[default]
    Hinge,
    Weld,
    Spring,
    Rod,
    /// A line that only pulls.
    Cord,
    Rope,
    Chain,
    Bridge,
}

impl Link {
    /// Whether it goes from one point to another one.
    pub fn is_line(self) -> bool {
        !matches!(self, Self::Hinge | Self::Weld)
    }

    /// Whether it consists of small bodies.
    pub fn has_parts(self) -> bool {
        matches!(self, Self::Rope | Self::Chain | Self::Bridge)
    }
}

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Joint {
    pub link: Link,
    pub a: End,
    pub b: End,
    /// Length at rest, or 0 for the distance at the start.
    pub length: f32,
    /// Swings per second of a spring, or of a hinge that gives way. 0 is stiff.
    pub hertz: f32,
    pub damping: f32,
    pub motor: bool,
    /// Degrees per second.
    pub speed: f32,
    pub torque: f32,
    pub limited: bool,
    pub low: f32,
    pub high: f32,
    /// Parts of a rope, a chain or a bridge.
    pub parts: u32,
    pub thickness: f32,
    /// Largest torque with which a part resists turning against the next one.
    pub friction: f32,
    /// Force at which it breaks, or 0.
    pub breaks: f32,
    /// Whether the two bodies collide with each other.
    pub collide: bool,
    /// Numbers of the parts that were cut. A single joint has only the number 0.
    #[json(skip_if = Vec::is_empty)]
    pub snapped: Vec<u32>,
}

impl Default for Joint {
    fn default() -> Self {
        Self {
            link: Link::Hinge,
            a: End::default(),
            b: End::default(),
            length: 0.0,
            hertz: 0.0,
            damping: 0.5,
            motor: false,
            speed: 180.0,
            torque: 2000.0,
            limited: false,
            low: -45.0,
            high: 45.0,
            parts: 12,
            thickness: 0.12,
            friction: 0.0,
            breaks: 0.0,
            collide: false,
            snapped: Vec::new(),
        }
    }
}

impl Joint {
    pub fn ends(&self) -> [&End; 2] {
        [&self.a, &self.b]
    }

    pub fn ends_mut(&mut self) -> [&mut End; 2] {
        [&mut self.a, &mut self.b]
    }
}

/// Serde keeps the fields flat, so the path `shape.radius` is the key `radius` in here.
#[derive(Clone, Debug, Default, PartialEq, ToJson, FromJson)]
#[json(tag = "type", rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Group,
    Ground {
        size: [f32; 2],
    },
    Hills {
        size: [f32; 2],
        #[json(default, skip_if = Vec::is_empty)]
        offsets: Vec<f32>,
        waves: f32,
        seed: u32,
    },
    Rectangle {
        size: [f32; 2],
    },
    Circle {
        radius: f32,
    },
    Capsule {
        radius: f32,
        length: f32,
    },
    /// A regular polygon.
    Regular {
        sides: u32,
        radius: f32,
    },
    Star {
        tips: u32,
        radius: f32,
        inner: f32,
    },
    Gear {
        teeth: u32,
        radius: f32,
        depth: f32,
    },
    Ramp {
        size: [f32; 2],
    },
    Bowl {
        radius: f32,
        thickness: f32,
        /// Opening in degrees.
        angle: f32,
    },
    Cross {
        radius: f32,
        thickness: f32,
    },
    /// Free outlines, straight or curved. Several of them are one body.
    Polygon {
        outlines: Vec<Ring>,
        /// Each one is in the outline around it.
        #[json(default, skip_if = Vec::is_empty)]
        holes: Vec<Ring>,
    },
    /// A soft body with its own triangles.
    Jelly {
        net: Arc<Net>,
    },
    /// A strip of cloth, seen from its side.
    Strip {
        length: f32,
        thickness: f32,
    },
    Water {
        size: [f32; 2],
    },
    Joint(Joint),
}

impl Kind {
    /// One outline with corners.
    pub fn polygon(points: &[[f32; 2]]) -> Self {
        Self::Polygon {
            outlines: vec![points.iter().map(|&p| p.into()).collect()],
            holes: Vec::new(),
        }
    }

    /// Whether it has an outline of its own.
    pub fn is_solid(&self) -> bool {
        !matches!(
            self,
            Self::Group
                | Self::Jelly { .. }
                | Self::Strip { .. }
                | Self::Water { .. }
                | Self::Joint(_)
        )
    }

    /// Kind and icon in the tree.
    pub fn names(&self) -> [&'static str; 2] {
        match self {
            Self::Group => ["group", "group"],
            Self::Ground { .. } => ["ground", "ground"],
            Self::Hills { .. } => ["hills", "ground"],
            Self::Rectangle { .. } => ["rectangle", "rectangle"],
            Self::Circle { .. } => ["circle", "circle"],
            Self::Capsule { .. } => ["capsule", "capsule"],
            Self::Regular { .. } => ["regular", "polygon"],
            Self::Star { .. } => ["star", "star"],
            Self::Gear { .. } => ["gear", "gear"],
            Self::Ramp { .. } => ["ramp", "ramp"],
            Self::Bowl { .. } => ["bowl", "moon"],
            Self::Cross { .. } => ["cross", "plus"],
            Self::Polygon { .. } => ["polygon", "polygon"],
            Self::Jelly { .. } => ["jelly", "jelly"],
            Self::Strip { .. } => ["strip", "sheet"],
            Self::Water { .. } => ["water", "water"],
            Self::Joint(joint) => match joint.link {
                Link::Hinge if joint.motor => ["motor", "motor"],
                Link::Hinge => ["hinge", "hinge"],
                Link::Weld => ["weld", "weld"],
                Link::Spring => ["spring", "spring"],
                Link::Rod => ["rod", "rod"],
                Link::Cord => ["cord", "minus"],
                Link::Rope => ["rope", "rope"],
                Link::Chain => ["chain", "chain"],
                Link::Bridge => ["bridge", "stairs"],
            },
        }
    }
}

/// Settings of the solver.
#[derive(Clone, Copy, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Rules {
    pub gravity: [f32; 2],
    /// Steps per second.
    pub rate: f32,
    pub substeps: u32,
    pub contact_hertz: f32,
    pub contact_damping: f32,
    pub push_speed: f32,
    pub bounce_speed: f32,
    pub speculative: f32,
    pub joint_hertz: f32,
    pub joint_damping: f32,
    pub warm_start: bool,
    pub sleep: bool,
    pub sleep_speed: f32,
    pub sleep_time: f32,
    pub top_speed: f32,
}

impl Default for Rules {
    fn default() -> Self {
        let own = physics::flat::Settings::default();
        Self {
            gravity: own.gravity.into(),
            rate: 60.0,
            substeps: own.substeps,
            contact_hertz: own.contact_hertz,
            contact_damping: own.contact_damping,
            push_speed: own.push_speed,
            bounce_speed: own.bounce_speed,
            speculative: own.speculative,
            joint_hertz: own.joint_hertz,
            joint_damping: own.joint_damping,
            warm_start: own.warm_start,
            sleep: own.sleep,
            sleep_speed: own.sleep_speed,
            sleep_time: own.sleep_time,
            top_speed: own.top_speed,
        }
    }
}

/// All water in the scene is the same.
#[derive(Clone, Copy, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Water {
    pub spacing: f32,
    pub density: f32,
    pub viscosity: f32,
    pub cohesion: f32,
    pub friction: f32,
    pub iterations: u32,
}

impl Default for Water {
    fn default() -> Self {
        let own = physics::flat::Water::default();
        Self {
            spacing: own.spacing,
            density: own.density,
            viscosity: own.viscosity,
            cohesion: own.cohesion,
            friction: own.friction,
            iterations: own.iterations,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Style {
    #[default]
    Clean,
    Flat,
    Lines,
    Speed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    Night,
    Dusk,
    Paper,
    Mint,
    Blueprint,
}

#[derive(Clone, Copy, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Render {
    pub shading: Style,
    pub theme: Theme,
    pub shadow: f32,
    pub shine: f32,
    /// Width of the borders in meters.
    pub border: f32,
    /// Radius of the drawn corners in meters. Contacts use the sharp ones.
    pub round: f32,
    pub drops: bool,
    pub grid: bool,
    pub grid_step: f32,
}

impl Default for Render {
    fn default() -> Self {
        Self {
            shading: Style::Clean,
            theme: Theme::Night,
            shadow: 0.6,
            shine: 0.6,
            border: 0.035,
            round: 0.07,
            drops: false,
            grid: true,
            grid_step: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, ToJson, FromJson)]
#[json(default)]
pub struct Debug {
    pub contacts: bool,
    pub impulses: bool,
    pub islands: bool,
    pub sleeping: bool,
    pub boxes: bool,
    pub parts: bool,
    pub velocities: bool,
    pub centers: bool,
    pub joints: bool,
    /// Factor on the length of arrows.
    pub arrows: f32,
}

impl Default for Debug {
    fn default() -> Self {
        Self {
            contacts: false,
            impulses: false,
            islands: false,
            sleeping: false,
            boxes: false,
            parts: false,
            velocities: false,
            centers: false,
            joints: false,
            arrows: 1.0,
        }
    }
}
