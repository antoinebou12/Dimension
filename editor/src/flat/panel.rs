//! The inspector of the 2D space as data.

use super::Flat;
use super::document::{Document, Kind, Link, Motion, Node};
use super::fields::{self as f, Prop, pointer};
use super::shape;
use super::sim::Part;
use crate::space::{Field, Panel, Section, Tab, gravity_presets, quality_presets};
use parse::json::{ToJson, Value, json};
use physics::flat::{Kind as Body, Shape};

const fn tab(id: &'static str, label: &'static str, icon: &'static str) -> Tab {
    Tab { id, label, icon }
}

const SCENE_TABS: [Tab; 3] = [
    tab("world", "World", "world"),
    tab("render", "Render", "render"),
    tab("debug", "Debug", "debug"),
];

pub fn tabs(doc: &Document, selection: &[u32]) -> Vec<Tab> {
    let mut tabs = Vec::new();
    if let Some(node) = selection.first().and_then(|&id| doc.node(id)) {
        let [_, icon] = node.kind.names();
        tabs.push(tab("object", "Object", icon));
        if !matches!(node.kind, Kind::Group) {
            tabs.push(tab("material", "Material", "material"));
        }
        let moves = node.joint().is_none_or(|j| j.link.has_parts());
        if moves && !matches!(node.kind, Kind::Group) {
            tabs.push(tab("physics", "Physics", "physics"));
        }
    }
    tabs.extend(SCENE_TABS);
    tabs
}

fn section(
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    fields: Vec<Field>,
) -> Section {
    Section {
        id,
        label,
        icon,
        fields,
    }
}

/// Reads values out of the JSON of a node or of the document.
struct Reader {
    id: Option<u32>,
    now: Value,
    standard: Value,
}

impl Reader {
    fn new(id: Option<u32>, now: impl ToJson, standard: impl ToJson) -> Self {
        Self {
            id,
            now: now.to_json(),
            standard: standard.to_json(),
        }
    }

    /// Only the properties that the object has.
    fn fields(&self, props: &[Prop]) -> Vec<Field> {
        props.iter().filter_map(|p| self.field(p)).collect()
    }

    fn field(&self, prop: &Prop) -> Option<Field> {
        let at = pointer(prop.path);
        let value = self.now.pointer(&at)?.clone();
        // The shape of a new node says nothing about this one.
        let known = !at.starts_with("/kind/");
        let default = known.then(|| self.standard.pointer(&at).cloned()).flatten();
        Some(prop.field(self.id, value, default))
    }

    fn pick(&self, props: &[Prop], paths: &[&str]) -> Vec<Field> {
        let wanted = props.iter().filter(|p| paths.contains(&p.path));
        wanted.filter_map(|p| self.field(p)).collect()
    }
}

fn info(label: &'static str, icon: &'static str, text: String) -> Field {
    Field {
        kind: "info",
        label,
        icon,
        value: json!(text),
        ..Field::default()
    }
}

fn short(value: f32) -> String {
    match value.abs() {
        v if v >= 1000.0 => format!("{value:.0}"),
        v if v >= 10.0 => format!("{value:.1}"),
        v if v >= 0.1 || v == 0.0 => format!("{value:.2}"),
        _ => format!("{value:.4}"),
    }
}

pub fn inspect(space: &Flat, tab: &str, selection: &[u32]) -> Result<Panel, String> {
    let doc = &space.document;
    let scene = || {
        Reader::new(
            None,
            doc,
            Document {
                name: doc.name.clone(),
                ..Document::default()
            },
        )
    };
    let panel = |title: &str, icon, sections| Panel {
        title: title.into(),
        icon,
        sections,
    };
    match tab {
        "world" => Ok(panel("World", "world", world(space, &scene()))),
        "render" => {
            let s = scene();
            Ok(panel(
                "Look",
                "render",
                vec![
                    section("look", "Look", "material", s.fields(f::RENDER)),
                    section("outline", "Shapes", "polygon", s.fields(f::OUTLINE)),
                    section("grid", "Grid", "grid", s.fields(f::GRID)),
                ],
            ))
        }
        "debug" => {
            let s = scene();
            Ok(panel(
                "Debug view",
                "debug",
                vec![
                    section(
                        "contacts",
                        "Contacts",
                        "contact",
                        s.fields(f::DEBUG_CONTACTS),
                    ),
                    section("bodies", "Bodies", "island", s.fields(f::DEBUG_BODIES)),
                ],
            ))
        }
        "object" | "material" | "physics" => {
            let id = *selection.first().ok_or("Nothing is selected")?;
            let node = doc.get(id)?;
            if !tabs(doc, selection).iter().any(|t| t.id == tab) {
                return Err(format!("{} has no tab \"{tab}\"", node.name));
            }
            let reader = Reader::new(Some(id), &**node, Node::default());
            let sections = match tab {
                "object" => object(space, node, &reader),
                "material" => material(node, &reader),
                _ => physics(space, node, &reader),
            };
            Ok(panel(&node.name, node.kind.names()[1], sections))
        }
        _ => Err(format!("There is no tab \"{tab}\" in 2D")),
    }
}

fn world(space: &Flat, s: &Reader) -> Vec<Section> {
    let best = super::document::Rules::default();
    let quality = quality_presets(|share, rate| {
        let substeps = (best.substeps as f32 * share).round().clamp(1.0, 32.0);
        vec![
            ("world.rate", json!(rate)),
            ("world.substeps", json!(substeps as u32)),
        ]
    });
    let mut gravity = s.fields(f::GRAVITY);
    gravity.extend(gravity_presets(|g| json!([0.0, -g])));
    let mut sections = vec![
        section("quality", "Quality", "speed", quality.into()),
        section("gravity", "Gravity", "gravity", gravity),
        section("solver", "Time and solver", "step", s.fields(f::SOLVER)),
        section("contacts", "Contacts", "contact", s.fields(f::CONTACT)),
        section("joints", "Joints", "joint", s.fields(f::JOINTS)),
        section("sleep", "Sleeping", "moon", s.fields(f::SLEEP)),
    ];
    if space
        .document
        .nodes
        .iter()
        .any(|n| matches!(n.kind, Kind::Water { .. }))
    {
        sections.push(section("water", "Water", "water", s.fields(f::WATER)));
    }
    sections
}

fn transform(node: &Node, reader: &Reader) -> Section {
    let place = [
        Prop {
            path: "transform.position",
            label: "Position",
            icon: "move",
            form: f::Form::Pair(-1000.0, 1000.0, 0.01, "m"),
            hint: "At the start",
        },
        Prop {
            path: "transform.rotation",
            label: "Rotation",
            icon: "rotate",
            form: f::Form::Slider(-180.0, 180.0, 1.0, "°"),
            hint: "Counterclockwise",
        },
        Prop {
            path: "transform.scale",
            label: "Scale",
            icon: "scale",
            form: f::Form::Pair(0.01, 100.0, 0.01, "×"),
            hint: "",
        },
    ];
    let count = if matches!(node.kind, Kind::Group) {
        2
    } else {
        3
    };
    section("transform", "Place", "move", reader.fields(&place[..count]))
}

fn object(space: &Flat, node: &Node, reader: &Reader) -> Vec<Section> {
    if let Some(joint) = node.joint() {
        let names: Vec<String> = joint
            .ends()
            .into_iter()
            .map(|end| match end.id.and_then(|id| space.document.node(id)) {
                Some(node) => node.name.clone(),
                None if end.loose => "nothing".into(),
                None => "the world".into(),
            })
            .collect();
        let mut first = vec![info(
            "Holds",
            "link",
            format!("{} and {}", names[0], names[1]),
        )];
        if let Some(force) = space.force(node.id) {
            first.push(info("Force", "gravity", format!("{} N", short(force))));
        }
        let line = matches!(joint.link, Link::Spring | Link::Cord) || joint.link.has_parts();
        if line {
            first.extend(reader.fields(f::LENGTH));
        }
        if joint.link.has_parts() {
            first.extend(reader.fields(f::PARTS));
        }
        let mut sections = vec![section("joint", "Joint", node.kind.names()[1], first)];
        if matches!(joint.link, Link::Spring | Link::Hinge | Link::Weld) {
            sections.push(section(
                "spring",
                "Spring",
                "spring",
                reader.fields(f::SPRINGY),
            ));
        }
        if joint.link == Link::Hinge {
            sections.push(section("motor", "Motor", "motor", reader.fields(f::MOTOR)));
            sections.push(section(
                "limits",
                "Limits",
                "lock",
                reader.fields(f::LIMITS),
            ));
        }
        sections.push(section(
            "strength",
            "Strength",
            "fracture",
            reader.fields(f::BREAKS),
        ));
        return sections;
    }
    let mut sections = vec![transform(node, reader)];
    let mut fields = reader.fields(f::SHAPE);
    if matches!(node.kind, Kind::Polygon { .. } | Kind::Jelly { .. }) {
        let corners = match &node.kind {
            Kind::Polygon { outlines, holes } => outlines.iter().chain(holes).map(Vec::len).sum(),
            Kind::Jelly { net } => net.points.len(),
            _ => 0,
        };
        fields.push(info("Corners", "vertex", corners.to_string()));
    }
    if node.kind.is_solid() {
        let area: f32 = shape::shapes(node)
            .iter()
            .map(|s: &Shape| s.moments().area)
            .sum();
        fields.push(info("Area", "polygon", format!("{} m²", short(area))));
    }
    if node.cuts > 0 {
        fields.push(info("Cuts", "cut", node.cuts.to_string()));
    }
    if !fields.is_empty() {
        sections.push(section("shape", "Shape", node.kind.names()[1], fields));
    }
    sections
}

fn material(node: &Node, reader: &Reader) -> Vec<Section> {
    let paths: &[&str] = match node.kind {
        Kind::Water { .. } | Kind::Joint(_) => &["material.color"],
        _ if node.is_soft() => &["material.color", "material.opacity", "material.border"],
        _ => &[
            "material.color",
            "material.pattern",
            "material.opacity",
            "material.border",
        ],
    };
    let paint = section("paint", "Paint", "palette", reader.pick(f::MATERIAL, paths));
    if node.kind.is_solid() {
        let made_of = section("matter", "Made of", "material", reader.fields(f::MATTER));
        vec![made_of, paint]
    } else {
        vec![paint]
    }
}

fn physics(space: &Flat, node: &Node, reader: &Reader) -> Vec<Section> {
    if matches!(node.kind, Kind::Water { .. }) {
        let start = reader.pick(f::DRAG, &["physics.velocity"]);
        let scene = Reader::new(None, &space.document, Document::default());
        return vec![
            section("water", "Water", "water", scene.fields(f::WATER)),
            section("start", "Start", "velocity", start),
        ];
    }
    let soft = node.is_soft();
    let fixed = node.physics.motion == Motion::Static && !soft;
    let chain = node.joint().is_some();
    let mut sections = Vec::new();
    if node.kind.is_solid() {
        sections.push(section("motion", "Motion", "pin", reader.fields(f::MOTION)));
    }
    let mass = space.mass(node.id);
    if !fixed {
        let mut fields = Vec::new();
        if let (Some(mass), false, false) = (mass, soft, chain) {
            let value = parse::json::from_str(&short(mass)).unwrap_or(json!(mass));
            fields.push(f::MASS[0].field(Some(node.id), value, None));
        } else if let Some(mass) = mass {
            fields.push(info("Mass", "mass", format!("{} kg", short(mass))));
        }
        let paths: &[&str] = if soft {
            &["physics.density"]
        } else {
            &["physics.density", "physics.gravity"]
        };
        fields.extend(reader.pick(f::MASS, paths));
        sections.push(section("mass", "Mass", "mass", fields));
    }
    let mut surface = vec!["physics.friction"];
    if !soft {
        surface.push("physics.bounce");
    }
    if !soft && !chain {
        surface.extend(["physics.rolling", "physics.directional", "physics.belt"]);
        if node.physics.directional {
            surface.push("physics.backward");
        }
    }
    sections.push(section(
        "surface",
        "Surface",
        "friction",
        reader.pick(f::SURFACE, &surface),
    ));
    if !soft && !chain {
        let mut fields = reader.fields(f::BREAKING);
        fields.truncate(if node.physics.breaks { fields.len() } else { 1 });
        let pieces = space.sim().pieces(node.id);
        if pieces > 0 {
            fields.push(info("Broken", "shell", format!("{pieces} pieces")));
        }
        sections.push(section("breaking", "Breaking", "fracture", fields));
    }
    if soft {
        let cut = matches!(node.kind, Kind::Jelly { .. });
        let mut paths = vec!["soft.stiffness", "soft.area", "soft.damping"];
        if matches!(node.kind, Kind::Strip { .. }) {
            paths = vec![
                "soft.stiffness",
                "soft.bending",
                "soft.damping",
                "soft.pinned",
            ];
        } else if !cut {
            paths.extend(["soft.spacing", "soft.pinned"]);
        }
        sections.push(section(
            "soft",
            "Soft",
            "jelly",
            reader.pick(f::SOFT, &paths),
        ));
    }
    if !fixed {
        let paths: &[&str] = if soft {
            &["physics.velocity"]
        } else if chain {
            &["physics.damping", "physics.spin_damping"]
        } else {
            &[
                "physics.velocity",
                "physics.spin",
                "physics.damping",
                "physics.spin_damping",
            ]
        };
        sections.push(section(
            "drag",
            "Speed and air",
            "velocity",
            reader.pick(f::DRAG, paths),
        ));
    }
    if !soft {
        sections.push(section(
            "layers",
            "Layers",
            "layers",
            reader.fields(f::LAYERS),
        ));
    }
    if let Some(Part::Body { body, .. }) = space.sim().item(node.id).map(|i| &i.part) {
        let own = &space.sim().world.bodies[*body];
        if own.kind != Body::Static {
            let state = if own.awake { "awake" } else { "asleep" };
            sections.push(section(
                "now",
                "Now",
                "clock",
                vec![
                    info(
                        "Speed",
                        "speed",
                        format!("{:.2} m/s", own.velocity.length()),
                    ),
                    info(
                        "Spin",
                        "rotate",
                        format!("{:.0} °/s", own.spin.to_degrees()),
                    ),
                    info("State", "moon", state.into()),
                ],
            ));
        }
    }
    sections
}
