//! Reads USD in its text form, `.usda`, as the scene is at the start.
//!
//! References to other files, variants and recordings stay behind.

use crate::error::{ExchangeError, file};
use crate::gltf_read::place_at;
use crate::pose::Affine;
use crate::stage::{Body, Light, LightKind, Material, Mesh, Node, Shape, Stage};
use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};

/// How deep objects and lists may go inside of each other.
const MOST_LEVELS: usize = 60;

#[derive(Clone, Debug, PartialEq)]
enum Value {
    Number(f64),
    Text(String),
    List(Vec<Value>),
    /// A dictionary, which nothing here needs.
    Skipped,
}

#[derive(Default)]
struct Prim {
    kind: String,
    name: String,
    facts: HashMap<String, Value>,
    values: HashMap<String, Value>,
    children: Vec<Prim>,
}

/// Commas and semicolons count as spaces, so that all lists look the same.
struct Text<'a> {
    bytes: &'a [u8],
    at: usize,
    level: usize,
}

type Read<T> = Result<T, ExchangeError>;

impl Text<'_> {
    fn space(&mut self) {
        while let Some(c) = self.bytes.get(self.at) {
            if *c == b'#' {
                while self.bytes.get(self.at).is_some_and(|c| *c != b'\n') {
                    self.at += 1;
                }
            } else if c.is_ascii_whitespace() || matches!(c, b',' | b';') {
                self.at += 1;
            } else {
                return;
            }
        }
    }

    fn peek(&mut self) -> Option<u8> {
        self.space();
        self.bytes.get(self.at).copied()
    }

    /// Goes on if this is the next letter.
    fn take(&mut self, letter: u8) -> bool {
        let found = self.peek() == Some(letter);
        self.at += usize::from(found);
        found
    }

    fn wrong<T>(&self, what: &str) -> Read<T> {
        let before = &self.bytes[..self.at.min(self.bytes.len())];
        let line = 1 + before.iter().filter(|c| **c == b'\n').count();
        file(format!("line {line}: {what}"))
    }

    fn word(&mut self) -> String {
        self.space();
        let start = self.at;
        let ends = |c: &u8| c.is_ascii_whitespace() || b"=(){},;\"'<>@".contains(c);
        while self.bytes.get(self.at).is_some_and(|c| !ends(c)) {
            self.at += 1;
        }
        String::from_utf8_lossy(&self.bytes[start..self.at]).into_owned()
    }

    fn until(&mut self, end: &[u8]) -> Read<String> {
        let start = self.at;
        while self.at < self.bytes.len() {
            if self.bytes[self.at..].starts_with(end) {
                let text = String::from_utf8_lossy(&self.bytes[start..self.at]).into_owned();
                self.at += end.len();
                return Ok(text);
            }
            self.at += if self.bytes[self.at] == b'\\' { 2 } else { 1 };
        }
        self.wrong("a text has no end")
    }

    fn value(&mut self) -> Read<Value> {
        let Some(first) = self.peek() else {
            return self.wrong("a value is missing");
        };
        let rest = &self.bytes[self.at..];
        match first {
            b'(' | b'[' => {
                self.at += 1;
                self.level += 1;
                if self.level > MOST_LEVELS {
                    return self.wrong("lists go too deep");
                }
                let mut list = Vec::new();
                while !self.take(if first == b'(' { b')' } else { b']' }) {
                    list.push(self.value()?);
                }
                self.level -= 1;
                Ok(Value::List(list))
            }
            b'{' => {
                self.at += 1;
                self.skip_dictionary()?;
                Ok(Value::Skipped)
            }
            b'"' | b'\'' => {
                let long = rest.starts_with(&[first; 3]);
                let quotes = vec![first; if long { 3 } else { 1 }];
                self.at += quotes.len();
                let text = self.until(&quotes)?;
                Ok(Value::Text(
                    text.replace("\\\"", "\"").replace("\\\\", "\\"),
                ))
            }
            b'<' | b'@' => {
                self.at += 1;
                self.until(if first == b'<' { b">" } else { b"@" })
                    .map(Value::Text)
            }
            _ => {
                let start = self.at;
                // A word that is no name of a setting may stand right before a bracket.
                while self
                    .bytes
                    .get(self.at)
                    .is_some_and(|c| !c.is_ascii_whitespace() && !b"=()[]{},;:\"'<>@".contains(c))
                {
                    self.at += 1;
                }
                if self.at == start {
                    return self.wrong("a value is missing");
                }
                let word = String::from_utf8_lossy(&self.bytes[start..self.at]).into_owned();
                Ok(word.parse().map_or(Value::Text(word), Value::Number))
            }
        }
    }

    /// Reads `{ time: value, time: value }` and keeps the first value.
    fn first_sample(&mut self) -> Read<Option<Value>> {
        if !self.take(b'{') {
            return self.wrong("a { is missing");
        }
        if self.take(b'}') {
            return Ok(None);
        }
        self.value()?;
        if !self.take(b':') {
            return self.wrong("a : is missing");
        }
        let first = self.value()?;
        self.skip_dictionary()?;
        Ok(Some(first))
    }

    fn skip_dictionary(&mut self) -> Read<()> {
        let mut level = 1;
        while level > 0 {
            match self.peek() {
                Some(b'"' | b'\'' | b'@') => {
                    self.value()?;
                }
                Some(c) => {
                    level += i32::from(c == b'{') - i32::from(c == b'}');
                    self.at += 1;
                }
                None => return self.wrong("a { has no end"),
            }
        }
        Ok(())
    }

    /// What stands in round brackets behind a name.
    fn facts(&mut self) -> Read<HashMap<String, Value>> {
        let mut facts = HashMap::new();
        if !self.take(b'(') {
            return Ok(facts);
        }
        while !self.take(b')') {
            if matches!(self.peek(), Some(b'"' | b'\'')) {
                self.value()?;
                continue;
            }
            let word = self.word();
            if word.is_empty() {
                return self.wrong("a setting is missing");
            }
            if self.take(b'=') {
                facts.insert(word, self.value()?);
            }
        }
        Ok(facts)
    }

    /// The objects and values up to the closing bracket or the end of the file.
    fn body(&mut self, prim: &mut Prim, level: usize) -> Read<()> {
        if level > MOST_LEVELS {
            return self.wrong("objects go too deep");
        }
        loop {
            match self.peek() {
                None if level == 0 => return Ok(()),
                None => return self.wrong("a { has no end"),
                Some(b'}') if level > 0 => {
                    self.at += 1;
                    return Ok(());
                }
                _ => {}
            }
            let word = self.word();
            match word.as_str() {
                "" => return self.wrong("this makes no sense here"),
                "def" | "over" | "class" => {
                    let mut child = Prim::default();
                    if !matches!(self.peek(), Some(b'"' | b'\'')) {
                        child.kind = self.word();
                    }
                    let Value::Text(name) = self.value()? else {
                        return self.wrong("an object has no name");
                    };
                    child.name = name;
                    child.facts = self.facts()?;
                    if !self.take(b'{') {
                        return self.wrong("a { is missing");
                    }
                    self.body(&mut child, level + 1)?;
                    if word == "def" {
                        prim.children.push(child);
                    }
                }
                "variantSet" => {
                    self.value()?;
                    if !self.take(b'=') || !self.take(b'{') {
                        return self.wrong("a variant is broken");
                    }
                    self.skip_dictionary()?;
                }
                "custom" | "uniform" | "varying" | "config" | "prepend" | "append" | "add"
                | "delete" | "reorder" => {}
                // The type comes first, then the name.
                _ => {
                    let name = self.word();
                    if name.is_empty() {
                        return self.wrong("a value has no name");
                    }
                    if self.take(b'=') {
                        if let Some(moving) = name.strip_suffix(".timeSamples") {
                            if let Some(first) = self.first_sample()? {
                                prim.values.entry(moving.into()).or_insert(first);
                            }
                            continue;
                        }
                        let value = self.value()?;
                        prim.values.insert(name.clone(), value);
                    }
                    let facts = self.facts()?;
                    if let Some(way) = facts.get("interpolation") {
                        prim.values
                            .insert(format!("{name}:interpolation"), way.clone());
                    }
                }
            }
        }
    }
}

impl Value {
    fn number(&self) -> Option<f64> {
        match self {
            Self::Number(value) => Some(*value),
            _ => None,
        }
    }

    fn text(&self) -> &str {
        match self {
            Self::Text(text) => text,
            _ => "",
        }
    }

    fn list(&self) -> &[Value] {
        match self {
            Self::List(list) => list,
            _ => &[],
        }
    }

    fn numbers<const N: usize>(&self) -> Option<[f64; N]> {
        let list = self.list();
        let mut out = [0.0; N];
        for (to, from) in out.iter_mut().zip(list) {
            *to = from.number()?;
        }
        (list.len() == N).then_some(out)
    }

    fn vectors<const N: usize>(&self) -> Vec<[f32; N]> {
        let vector = |v: &Value| v.numbers::<N>().map(|v| v.map(|x| x as f32));
        self.list().iter().filter_map(vector).collect()
    }

    fn indices(&self) -> Vec<u32> {
        self.list()
            .iter()
            .filter_map(|v| v.number().map(|v| v as u32))
            .collect()
    }
}

impl Prim {
    fn number(&self, name: &str) -> Option<f32> {
        self.values.get(name)?.number().map(|v| v as f32)
    }

    fn color(&self, name: &str) -> Option<[f32; 3]> {
        self.values
            .get(name)?
            .numbers()
            .map(|v| v.map(|x| x as f32))
    }

    fn text(&self, name: &str) -> &str {
        self.values.get(name).map_or("", Value::text)
    }

    fn has(&self, api: &str) -> bool {
        let apis = self.facts.get("apiSchemas").map_or(&[][..], Value::list);
        apis.iter().any(|a| a.text() == api)
    }

    fn title(&self) -> String {
        let own = self.facts.get("displayName").map_or("", Value::text);
        if own.is_empty() {
            self.name.clone()
        } else {
            own.into()
        }
    }

    fn place(&self) -> Option<Affine> {
        const STILL: [f32; 4] = [0.0, 0.0, 0.0, 1.0];
        let order = self.values.get("xformOpOrder")?.list();
        let mut place = Affine::new([0.0; 3], STILL, [1.0; 3]);
        for op in order.iter().map(Value::text) {
            // The way back of a pivot is known from the way there.
            let (back, op) = match op.strip_prefix("!invert!") {
                Some(op) => (true, op),
                None => (false, op),
            };
            let Some(value) = self.values.get(op) else {
                continue;
            };
            let numbers = value.numbers::<3>().map(|v| v.map(|x| x as f32));
            let sign = if back { -1.0 } else { 1.0 };
            let kind = op.split(':').nth(1).unwrap_or_default();
            let turn = |axis: usize, degrees: f32| {
                let (sin, cos) = (sign * degrees.to_radians() / 2.0).sin_cos();
                let mut q = [0.0, 0.0, 0.0, cos];
                q[axis] = sin;
                Affine::new([0.0; 3], q, [1.0; 3])
            };
            let step = match kind {
                "translate" => numbers.map(|v| Affine::new(v.map(|x| sign * x), STILL, [1.0; 3])),
                "scale" => numbers.map(|v| {
                    let size = if back { v.map(|x| 1.0 / x) } else { v };
                    Affine::new([0.0; 3], STILL, size)
                }),
                "orient" => value
                    .numbers::<4>()
                    .filter(|q| q.iter().any(|v| *v != 0.0))
                    .map(|q| {
                        let [w, x, y, z] = q.map(|v| v as f32);
                        Affine::new([0.0; 3], [sign * x, sign * y, sign * z, w], [1.0; 3])
                    }),
                "rotateX" | "rotateY" | "rotateZ" => value
                    .number()
                    .map(|degrees| turn((kind.as_bytes()[6] - b'X').into(), degrees as f32)),
                _ if kind.len() == 9 && kind.starts_with("rotate") => numbers.map(|v| {
                    // The first axis turns first, so it stands on the right.
                    let axes = kind
                        .bytes()
                        .skip(6)
                        .map(|c| usize::from(c.wrapping_sub(b'X') % 3));
                    let turns = axes.map(|axis| turn(axis, v[axis]));
                    turns
                        .reduce(|a, b| if back { a.then(&b) } else { b.then(&a) })
                        .unwrap_or(place)
                }),
                "transform" if !back => matrix(value),
                _ => None,
            };
            if let Some(step) = step {
                place = place.then(&step);
            }
        }
        Some(place)
    }
}

/// USD multiplies rows, so these are the columns of a place.
fn matrix(value: &Value) -> Option<Affine> {
    let row = |i: usize| {
        let [x, y, z, _] = value.list().get(i)?.numbers::<4>()?;
        Some([x, y, z])
    };
    Some(Affine {
        columns: [row(0)?, row(1)?, row(2)?],
        shift: row(3)?,
    })
}

/// Reads the scene of a `.usda` file.
pub fn read_usda(text: &str) -> Result<Stage, ExchangeError> {
    let mut reader = Text {
        bytes: text.as_bytes(),
        at: 0,
        level: 0,
    };
    let facts = reader.facts()?;
    let mut root = Prim::default();
    reader.body(&mut root, 0)?;
    if root.children.is_empty() {
        return file("there are no objects in it");
    }
    let mut builder = Builder::default();
    for child in &root.children {
        builder.look(child, "", true);
    }
    for child in &root.children {
        builder.look(child, "", false);
    }

    let size = facts
        .get("metersPerUnit")
        .and_then(Value::number)
        .unwrap_or(1.0) as f32;
    let lies = facts.get("upAxis").is_some_and(|v| v.text() == "Z");
    if lies || (size - 1.0).abs() > 1e-6 {
        let half = -FRAC_PI_2 / 2.0;
        builder.stage.nodes.push(Node {
            name: "Scene".into(),
            rotation: if lies {
                [half.sin(), 0.0, 0.0, half.cos()]
            } else {
                [0.0, 0.0, 0.0, 1.0]
            },
            scale: [size; 3],
            ..Node::default()
        });
    }
    let top = builder.stage.nodes.len().checked_sub(1);
    builder.unit = top;
    for child in &root.children {
        builder.prim(child, top, false);
    }
    Ok(builder.stage)
}

#[derive(Default)]
struct Builder {
    stage: Stage,
    /// Materials and physics materials by their path.
    looks: HashMap<String, usize>,
    grips: HashMap<String, [f32; 2]>,
    /// Node that turns the scene upright and into meters.
    unit: Option<usize>,
}

/// Kinds that hold others or only describe them.
fn is_silent(prim: &Prim) -> bool {
    matches!(
        prim.kind.as_str(),
        "Material" | "Shader" | "PhysicsScene" | "GeomSubset" | "Camera"
    )
}

impl Builder {
    fn look(&mut self, prim: &Prim, above: &str, materials: bool) {
        let path = format!("{above}/{}", prim.name);
        if materials && prim.kind == "Material" {
            let grip = prim
                .number("physics:dynamicFriction")
                .or(prim.number("physics:staticFriction"));
            let bounce = prim.number("physics:restitution");
            if grip.is_some() || bounce.is_some() {
                self.grips
                    .insert(path.clone(), [grip.unwrap_or(0.5), bounce.unwrap_or(0.0)]);
            }
            if let Some(shader) = preview(prim) {
                let [r, g, b] = shader.color("inputs:diffuseColor").unwrap_or([0.8; 3]);
                self.looks.insert(path.clone(), self.stage.materials.len());
                self.stage.materials.push(Material {
                    name: prim.title(),
                    base_color: [r, g, b, shader.number("inputs:opacity").unwrap_or(1.0)],
                    metallic: shader.number("inputs:metallic").unwrap_or(0.0),
                    roughness: shader.number("inputs:roughness").unwrap_or(0.5),
                    emissive: shader.color("inputs:emissiveColor").unwrap_or([0.0; 3]),
                    clearcoat: shader.number("inputs:clearcoat").unwrap_or(0.0),
                    ..Material::default()
                });
            }
        }
        if !materials && prim.kind == "PhysicsScene" {
            let way = prim
                .color("physics:gravityDirection")
                .unwrap_or([0.0, -1.0, 0.0]);
            let strength = prim.number("physics:gravityMagnitude").unwrap_or(9.81);
            self.stage.gravity = way.map(|v| v * strength);
        }
        for child in &prim.children {
            self.look(child, &path, materials);
        }
    }

    /// With `shares`, a mesh without a place of its own belongs to the object above.
    fn prim(&mut self, prim: &Prim, parent: Option<usize>, shares: bool) {
        let only_looks = |p: &Prim| {
            !p.children.is_empty() && p.children.iter().all(is_silent) && p.kind != "Mesh"
        };
        if is_silent(prim) || only_looks(prim) || prim.kind == "DomeLight" {
            return;
        }
        let place = prim.place();
        let is_top =
            parent.is_none_or(|p| self.stage.nodes[p].parent.is_none() && self.unit == Some(p));
        // A mesh without a place of its own belongs to the object above.
        let above = parent.filter(|p| {
            let above = &self.stage.nodes[*p];
            let is_light = prim.kind.ends_with("Light");
            let free = if is_light {
                above.light.is_none()
            } else {
                above.mesh.is_none()
            };
            shares
                && free
                && place.is_none()
                && prim.children.iter().all(is_silent)
                && prim.kind != "Xform"
                && prim.kind != "Scope"
        });
        let node = above.unwrap_or_else(|| {
            let mut node = Node {
                name: prim.title(),
                parent,
                ..Node::default()
            };
            if let Some(place) = &place {
                place_at(&mut node, place);
            }
            self.stage.nodes.push(node);
            self.stage.nodes.len() - 1
        });
        self.fill(prim, node);
        let is_seen =
            |p: &&Prim| p.kind != "Xform" && !is_silent(p) && p.text("purpose") != "guide";
        let alone = prim.children.iter().filter(is_seen).count() <= 1;
        let shares = alone && (!is_top || prim.has("PhysicsRigidBodyAPI"));
        for child in &prim.children {
            self.prim(child, Some(node), shares);
        }
    }

    fn fill(&mut self, prim: &Prim, node: usize) {
        if prim.text("visibility") == "invisible" {
            self.stage.nodes[node].visible = false;
        }
        let radius = prim.number("radius");
        let height = prim.number("height");
        let (mesh, shape) = match prim.kind.as_str() {
            "Mesh" => (mesh(prim), Shape::Hull),
            "Cube" => {
                let half = 0.5 * prim.number("size").unwrap_or(2.0);
                (Some(cube(half)), Shape::Box { half: [half; 3] })
            }
            "Sphere" => {
                let radius = radius.unwrap_or(1.0);
                (Some(capsule(radius, 0.0)), Shape::Sphere { radius })
            }
            "Capsule" => {
                let (radius, half_height) = (radius.unwrap_or(0.5), 0.5 * height.unwrap_or(1.0));
                let shape = Shape::Capsule {
                    radius,
                    half_height,
                };
                (Some(capsule(radius, half_height)), shape)
            }
            "Cylinder" | "Cone" => {
                let (r, h) = (radius.unwrap_or(1.0), 0.5 * height.unwrap_or(2.0));
                let top = if prim.kind == "Cone" { 0.0 } else { r };
                (
                    Some(lathe(&[
                        [0.0, -h],
                        [r, -h],
                        [r, -h],
                        [top, h],
                        [top, h],
                        [0.0, h],
                    ])),
                    Shape::Hull,
                )
            }
            "Plane" => (None, Shape::Plane),
            _ => (None, Shape::Hull),
        };
        // Round shapes stand along Z in USD if nothing else is said.
        let round = matches!(prim.kind.as_str(), "Capsule" | "Cylinder" | "Cone");
        let mesh = mesh.map(|mut mesh| {
            let axis = prim.text("axis");
            if round && axis != "Y" {
                let turned =
                    |[x, y, z]: [f32; 3]| if axis == "X" { [y, -x, z] } else { [x, -z, y] };
                mesh.positions.iter_mut().for_each(|p| *p = turned(*p));
                mesh.normals.iter_mut().for_each(|n| *n = turned(*n));
            }
            mesh
        });
        let shape = if round && prim.text("axis") != "Y" {
            Shape::Hull
        } else {
            shape
        };

        let moves = prim.has("PhysicsRigidBodyAPI");
        let is_guide = prim.text("purpose") == "guide";
        if moves || mesh.is_some() || prim.has("PhysicsCollisionAPI") {
            let grip = self
                .grips
                .get(prim.text("material:binding:physics"))
                .copied();
            let node = &mut self.stage.nodes[node];
            let body = node.body.get_or_insert(Body {
                shape: Shape::Hull,
                dynamic: false,
                mass: 0.0,
                friction: 0.5,
                restitution: 0.0,
                velocity: [0.0; 3],
            });
            if mesh.is_some() || prim.kind == "Plane" {
                body.shape = shape;
            }
            if let Some([friction, restitution]) = grip {
                (body.friction, body.restitution) = (friction, restitution);
            }
            body.dynamic |= moves;
            body.mass = prim.number("physics:mass").unwrap_or(body.mass);
            body.velocity = prim.color("physics:velocity").unwrap_or(body.velocity);
        }
        if let Some(mut mesh) = mesh.filter(|_| !is_guide) {
            mesh.name = prim.title();
            let look = self.looks.get(prim.text("material:binding")).copied();
            let look = look.or_else(|| {
                let color = prim.values.get("primvars:displayColor")?.vectors::<3>();
                let [r, g, b] = *color.first()?;
                self.stage.materials.push(Material {
                    name: prim.title(),
                    base_color: [r, g, b, 1.0],
                    ..Material::default()
                });
                Some(self.stage.materials.len() - 1)
            });
            self.stage.meshes.push(mesh);
            let node = &mut self.stage.nodes[node];
            node.mesh = Some(self.stage.meshes.len() - 1);
            node.material = look;
        }
        if let Some(kind) = light(prim) {
            let brighter = 2.0_f32.powf(prim.number("inputs:exposure").unwrap_or(0.0));
            self.stage.lights.push(Light {
                kind,
                color: prim.color("inputs:color").unwrap_or([1.0; 3]),
                intensity: prim.number("inputs:intensity").unwrap_or(1.0) * brighter,
                range: 0.0,
            });
            self.stage.nodes[node].light = Some(self.stage.lights.len() - 1);
        }
    }
}

fn preview(material: &Prim) -> Option<&Prim> {
    let is_it = |p: &&Prim| p.text("info:id") == "UsdPreviewSurface";
    let direct = material.children.iter().find(is_it);
    direct.or_else(|| material.children.iter().find_map(preview))
}

fn light(prim: &Prim) -> Option<LightKind> {
    match prim.kind.as_str() {
        "DistantLight" => Some(LightKind::Sun),
        "SphereLight" | "DiskLight" | "RectLight" => {
            Some(match prim.number("inputs:shaping:cone:angle") {
                Some(degrees) if degrees < 90.0 => {
                    let outer = degrees.to_radians();
                    let soft = prim.number("inputs:shaping:cone:softness").unwrap_or(0.0);
                    LightKind::Spot {
                        inner: outer * (1.0 - soft.clamp(0.0, 1.0)),
                        outer,
                    }
                }
                _ => LightKind::Point,
            })
        }
        _ => None,
    }
}

/// Polygons become fans of triangles.
fn mesh(prim: &Prim) -> Option<Mesh> {
    let list = |name: &str| prim.values.get(name);
    let points = list("points")?.vectors::<3>();
    let corners = list("faceVertexIndices")?.indices();
    let counts = list("faceVertexCounts")?.indices();
    let normals = list("normals")
        .or(list("primvars:normals"))
        .map_or(Vec::new(), Value::vectors::<3>);
    let mut uvs = list("primvars:st").map_or(Vec::new(), Value::vectors::<2>);
    if let Some(order) = list("primvars:st:indices") {
        uvs = order
            .indices()
            .iter()
            .filter_map(|i| uvs.get(*i as usize).copied())
            .collect();
    }
    if corners.iter().any(|i| *i as usize >= points.len()) {
        return None;
    }
    let mut mesh = Mesh::default();
    // A value for each corner of each face, or for each point.
    let of_corner = |count: usize| count == corners.len() && count != points.len();
    let split = of_corner(normals.len()) || of_corner(uvs.len());
    let (own_normals, own_uvs) = (
        normals.len() == corners.len() || normals.len() == points.len(),
        uvs.len() == corners.len() || uvs.len() == points.len(),
    );
    let upright = |[u, v]: [f32; 2]| [u, 1.0 - v];
    if split {
        for (k, point) in corners.iter().map(|i| *i as usize).enumerate() {
            mesh.positions.push(points[point]);
            if own_normals {
                mesh.normals
                    .push(normals[if of_corner(normals.len()) { k } else { point }]);
            }
            if own_uvs {
                mesh.uvs
                    .push(upright(uvs[if of_corner(uvs.len()) { k } else { point }]));
            }
        }
    } else {
        mesh.positions = points;
        if own_normals {
            mesh.normals = normals;
        }
        if own_uvs {
            mesh.uvs = uvs.into_iter().map(upright).collect();
        }
    }
    let flips = prim.text("orientation") == "leftHanded";
    let mut first = 0;
    for count in counts.into_iter().map(|n| n as usize) {
        if first + count > corners.len() {
            break;
        }
        for k in 1..count.saturating_sub(1) {
            let mut t = [first, first + k, first + k + 1];
            if flips {
                t.swap(1, 2);
            }
            mesh.triangles
                .push(t.map(|i| if split { i as u32 } else { corners[i] }));
        }
        first += count;
    }
    (!mesh.triangles.is_empty()).then_some(mesh)
}

fn cube(half: f32) -> Mesh {
    let mut mesh = Mesh::default();
    for axis in 0..3 {
        for side in [-1.0, 1.0] {
            let start = mesh.positions.len() as u32;
            for [u, v] in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]] {
                let (mut p, mut n) = ([0.0; 3], [0.0; 3]);
                p[axis] = side * half;
                p[(axis + 1) % 3] = u * side * half;
                p[(axis + 2) % 3] = v * half;
                n[axis] = side;
                mesh.positions.push(p);
                mesh.normals.push(n);
                mesh.uvs.push([(u + 1.0) / 2.0, (1.0 - v) / 2.0]);
            }
            mesh.triangles
                .extend([[start, start + 1, start + 2], [start, start + 2, start + 3]]);
        }
    }
    mesh
}

fn capsule(radius: f32, half_height: f32) -> Mesh {
    const STEPS: usize = 12;
    let mut line = Vec::new();
    for side in [-1.0, 1.0] {
        for i in 0..=STEPS {
            let share = i as f32 / STEPS as f32;
            let angle = FRAC_PI_2 * if side < 0.0 { share - 1.0 } else { share };
            line.push([
                radius * angle.cos(),
                radius * angle.sin() + side * half_height,
            ]);
        }
    }
    line.dedup();
    let mut mesh = lathe(&line);
    for (n, p) in mesh.normals.iter_mut().zip(&mesh.positions) {
        let y = p[1] - p[1].clamp(-half_height, half_height);
        *n = [p[0] / radius, y / radius, p[2] / radius];
    }
    mesh
}

/// Turns a line of `[radius, height]` around +Y, from the bottom to the top.
fn lathe(line: &[[f32; 2]]) -> Mesh {
    const SIDES: usize = 32;
    let mut mesh = Mesh::default();
    for (i, [r, y]) in line.iter().enumerate() {
        // Doubled points make an edge: the first belongs to the part below.
        let near = if i % 2 == 0 { i + 1 } else { i - 1 };
        let other = line.get(near).copied().unwrap_or([*r, *y]);
        let sign = if near > i { 1.0 } else { -1.0 };
        let way = [sign * (other[0] - r), sign * (other[1] - y)];
        let long = way[0].hypot(way[1]).max(1e-9);
        for k in 0..=SIDES {
            let angle = TAU * k as f32 / SIDES as f32;
            let (sin, cos) = angle.sin_cos();
            mesh.positions.push([r * cos, *y, -r * sin]);
            mesh.normals
                .push([way[1] / long * cos, -way[0] / long, -way[1] / long * sin]);
            mesh.uvs
                .push([angle / TAU, 1.0 - i as f32 / (line.len() - 1) as f32]);
        }
    }
    let row = SIDES as u32 + 1;
    for i in 0..line.len() as u32 - 1 {
        for k in 0..SIDES as u32 {
            let [a, b] = [i * row + k, (i + 1) * row + k];
            for t in [[a, a + 1, b + 1], [a, b + 1, b]] {
                let [p, q, r] = t.map(|i| mesh.positions[i as usize]);
                if p != q && q != r && r != p {
                    mesh.triangles.push(t);
                }
            }
        }
    }
    mesh
}
