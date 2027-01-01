//! The tree of objects and the tabs of the inspector.

use super::Solid;
use super::catalog::textured;
use super::crew::is_tuned;
use super::document::{
    Color, Document, Drive, FluidView, Kind, Magnetic, Material, Motion, Node, SHADINGS, UvMethod,
};
use super::liquid;
use super::props::{self, Prop, Reader};
use super::route;

use crate::space::{
    Choice, Field, Panel, Section, Tab, TreeNode, gravity_presets, quality_presets,
};
use parse::json::{Value, json};

const fn tab(id: &'static str, label: &'static str, icon: &'static str) -> Tab {
    Tab { id, label, icon }
}

const OF_SCENE: [Tab; 5] = [
    tab("world", "World", "world"),
    tab("sky", "Sky", "sky"),
    tab("render", "Render", "render"),
    tab("offline", "Offline", "offline"),
    tab("debug", "Debug", "debug"),
];

/// Id, label, icon and the numbers that make a material what it is.
struct Finish {
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    color: u32,
    /// Roughness, metal, coat, glass, glow.
    parts: [f32; 5],
}

const fn finish(
    id: &'static str,
    label: &'static str,
    icon: &'static str,
    color: u32,
    parts: [f32; 5],
) -> Finish {
    Finish {
        id,
        label,
        icon,
        color,
        parts,
    }
}

const FINISHES: [Finish; 11] = [
    finish(
        "plastic",
        "Plastic",
        "cube",
        0x5b8def,
        [0.45, 0.0, 0.0, 0.0, 0.0],
    ),
    finish(
        "lacquer",
        "Lacquer",
        "paint",
        0xc8202f,
        [0.45, 0.0, 1.0, 0.0, 0.0],
    ),
    finish(
        "rubber",
        "Rubber",
        "circle",
        0x2b2d33,
        [0.92, 0.0, 0.0, 0.0, 0.0],
    ),
    finish(
        "ceramic",
        "Ceramic",
        "sphere",
        0xf3efe6,
        [0.18, 0.0, 0.7, 0.0, 0.0],
    ),
    finish(
        "clay",
        "Clay",
        "torus",
        0xb9775a,
        [0.95, 0.0, 0.0, 0.0, 0.0],
    ),
    finish(
        "steel",
        "Steel",
        "metal",
        0xc4c8d0,
        [0.28, 1.0, 0.0, 0.0, 0.0],
    ),
    finish("gold", "Gold", "star", 0xffc857, [0.2, 1.0, 0.0, 0.0, 0.0]),
    finish(
        "copper",
        "Copper",
        "metal",
        0xe2936b,
        [0.32, 1.0, 0.0, 0.0, 0.0],
    ),
    finish(
        "glass",
        "Glass",
        "crystal",
        0xeaf6ff,
        [0.03, 0.0, 0.0, 0.95, 0.0],
    ),
    finish(
        "glowing",
        "Glowing",
        "light",
        0xffb45c,
        [0.6, 0.0, 0.0, 0.0, 6.0],
    ),
    finish("wood", "Wood", "wood", 0xffffff, [1.0, 1.0, 0.0, 0.0, 0.0]),
];

impl Finish {
    fn material(&self) -> Material {
        if self.id == "wood" {
            return textured("wood");
        }
        let [_, r, g, b] = self.color.to_be_bytes();
        let [roughness, metal, coat, glass, glow] = self.parts;
        Material {
            color: Color([r, g, b]),
            glow_color: Color([r, g, b]),
            roughness,
            metal,
            coat,
            glass,
            glow,
            ..Material::default()
        }
    }

    fn fits(&self, m: &Material) -> bool {
        let own = self.material();
        let same = |a: &Material, b: &Material| {
            (a.color, a.roughness, a.metal, a.coat) == (b.color, b.roughness, b.metal, b.coat)
                && (a.glass, a.glow) == (b.glass, b.glow)
        };
        same(&own, m)
            && own.texture.as_ref().map(|t| &t.kind) == m.texture.as_ref().map(|t| &t.kind)
    }
}

pub fn set_finish(material: &mut Material, value: &Value) -> Result<(), String> {
    if value == "custom" {
        return Ok(());
    }
    let found = FINISHES.iter().find(|f| value == f.id).ok_or_else(|| {
        let ids: Vec<&str> = FINISHES.iter().map(|f| f.id).collect();
        format!("material.preset: {value} is not one of {}", ids.join(", "))
    })?;
    *material = Material {
        opacity: material.opacity,
        ..found.material()
    };
    Ok(())
}

fn finish_field(node: &Node) -> Field {
    let now = FINISHES.iter().find(|f| f.fits(&node.material));
    let mut options: Vec<Choice> = FINISHES
        .iter()
        .map(|f| choice(f.id, f.label, f.icon))
        .collect();
    options.push(choice("custom", "Custom", "settings"));
    Field {
        path: "material.preset".into(),
        id: Some(node.id),
        label: "Preset",
        kind: "choice",
        value: now.map_or("custom", |f| f.id).into(),
        icon: "material",
        options,
        ..Field::default()
    }
}

fn liquid_field(node: &Node) -> Field {
    let all = liquid::NAMES
        .iter()
        .map(|(id, label, icon)| choice(id, label, icon));
    Field {
        path: "water.liquid".into(),
        id: Some(node.id),
        label: "Kind",
        hint: "Sets the flow, the heat and the look",
        kind: "choice",
        value: liquid::name_of(&node.kind).unwrap_or("custom").into(),
        icon: "water",
        options: all
            .chain([choice("custom", "Custom", "settings")])
            .collect(),
        ..Field::default()
    }
}

fn choice(value: &str, label: &str, icon: &'static str) -> Choice {
    Choice {
        value: value.into(),
        label: label.into(),
        icon,
    }
}

fn info(label: &'static str, icon: &'static str, value: impl Into<Value>) -> Field {
    Field {
        path: String::new(),
        label,
        kind: "info",
        icon,
        value: value.into(),
        ..Field::default()
    }
}

fn button(label: &'static str, icon: &'static str, hint: &'static str, command: Value) -> Field {
    Field {
        label,
        kind: "button",
        icon,
        hint,
        command,
        ..Field::default()
    }
}

/// A number with three digits that count.
fn short(value: f32) -> f32 {
    if value == 0.0 || !value.is_finite() {
        return 0.0;
    }
    let digits = 10_f64.powi(2 - f64::from(value).abs().log10().floor() as i32);
    ((f64::from(value) * digits).round() / digits) as f32
}

fn with_unit(value: f32, unit: &str) -> String {
    format!("{} {unit}", short(value))
}

struct Sheets<'a> {
    reader: Reader<'a>,
    sections: Vec<Section>,
}

impl Sheets<'_> {
    fn add(&mut self, id: &'static str, label: &'static str, icon: &'static str, props: &[Prop]) {
        let fields = self.reader.fields(props);
        self.push(id, label, icon, fields);
    }

    fn push(
        &mut self,
        id: &'static str,
        label: &'static str,
        icon: &'static str,
        fields: Vec<Field>,
    ) {
        if !fields.is_empty() {
            self.sections.push(Section {
                id,
                label,
                icon,
                fields,
            });
        }
    }
}

fn has_material(kind: &Kind) -> bool {
    !matches!(
        kind,
        Kind::Group
            | Kind::Light { .. }
            | Kind::Camera { .. }
            | Kind::Robot { .. }
            | Kind::Path { .. }
            | Kind::Cloud { .. }
            | Kind::Slam { .. }
    )
}

fn has_physics(kind: &Kind) -> bool {
    let bodiless = matches!(
        kind,
        Kind::Joint { .. } | Kind::Decal { .. } | Kind::Lidar { .. }
    );
    has_material(kind) && !bodiless
}

fn can_follow(node: &Node) -> bool {
    let free = matches!(
        node.kind,
        Kind::Group
            | Kind::Light { .. }
            | Kind::Camera { .. }
            | Kind::Cloud { .. }
            | Kind::Lidar { .. }
    );
    free || node.kind.is_body() && !node.is_soft()
}

fn has_uv(kind: &Kind) -> bool {
    kind.is_body() || matches!(kind, Kind::Ground { .. } | Kind::Terrain { .. })
}

impl Solid {
    pub(super) fn tree_nodes(&self) -> Vec<TreeNode> {
        let nodes = self.scene().nodes.iter();
        nodes
            .map(|old| {
                let node = self.doc.node(old.id).unwrap_or(old);
                let [kind, icon, group] = node.kind.words();
                let soft = node.is_soft();
                let color = match &node.kind {
                    Kind::Light { color, .. } | Kind::Cloud { color, .. } => *color,
                    _ => node.material.color,
                };
                TreeNode {
                    id: node.id,
                    parent: node.parent,
                    name: node.name.clone(),
                    kind,
                    icon,
                    group: if soft { "soft" } else { group },
                    visible: node.visible,
                    locked: node.locked,
                    color: color.hex(),
                }
            })
            .collect()
    }

    pub(super) fn tabs_for(&self, selection: &[u32]) -> Vec<Tab> {
        let mut tabs = Vec::new();
        let first = selection.first().and_then(|id| self.scene().node(*id));
        if let Some(node) = first {
            let kind = &node.kind;
            let icon = kind.words()[1];
            let mut add = |wanted: bool, id, label, icon| {
                if wanted {
                    tabs.push(tab(id, label, icon));
                }
            };
            add(true, "object", "Object", icon);
            add(
                matches!(kind, Kind::Light { .. }),
                "light",
                "Light",
                "light",
            );
            add(
                matches!(kind, Kind::Decal { .. }),
                "decal",
                "Decal",
                "decal",
            );
            add(has_material(kind), "material", "Material", "material");
            add(has_physics(kind), "physics", "Physics", "physics");
            add(kind.is_body(), "mesh", "Mesh", "mesh");
            add(has_uv(kind), "uv", "UV", "uv");
        }
        tabs.extend(OF_SCENE);
        tabs
    }

    pub(super) fn panel(&self, tab: &str, selection: &[u32]) -> Result<Panel, String> {
        if let Some(of_scene) = OF_SCENE.iter().find(|t| t.id == tab) {
            return Ok(Panel {
                title: of_scene.label.into(),
                icon: of_scene.icon,
                sections: self.scene_sections(tab),
            });
        }
        if ![
            "object", "light", "decal", "material", "physics", "mesh", "uv",
        ]
        .contains(&tab)
        {
            return Err(format!("There is no tab \"{tab}\""));
        }
        let id = *selection
            .first()
            .ok_or_else(|| format!("The tab {tab} needs a selected object"))?;
        let old = self.scene().get(id)?;
        let node = self.doc.node(id).unwrap_or(old);
        if !self.tabs_for(selection).iter().any(|t| t.id == tab) {
            return Err(format!("{} has no tab {tab}", node.name));
        }
        Ok(Panel {
            title: node.name.clone(),
            icon: node.kind.words()[1],
            sections: self.node_sections(tab, node),
        })
    }

    fn scene_sections(&self, tab: &str) -> Vec<Section> {
        let mut sheets = Sheets {
            reader: Reader::new(&self.doc, None),
            sections: Vec::new(),
        };
        let tables = match tab {
            "world" => props::WORLD,
            "render" => props::RENDER,
            "offline" => props::OFFLINE,
            "debug" => props::DEBUG,
            _ => {
                let mut fields = vec![self.sky_field()];
                fields.extend(sheets.reader.fields(props::SKY));
                sheets.push("light", "Light", "sky", fields);
                sheets.add("background", "Background", "image", props::BACKGROUND);
                return sheets.sections;
            }
        };
        if tab == "offline" {
            sheets.push("quality", "Quality", "star", vec![self.quality_field()]);
        }
        if tab == "world" {
            sheets.push("quality", "Quality", "speed", self.quality());
        }
        for (id, label, icon, table) in tables {
            sheets.add(id, label, icon, table);
        }
        let view = self.doc.debug.fluid;
        if tab == "debug" && view != FluidView::Off {
            let scale = info("Blue to red", "ruler", view.scale());
            sheets.push("scale", "Scale", "ruler", vec![scale]);
        }
        if tab == "debug" && !self.cast.notes.is_empty() {
            let problem = |(id, why): &(u32, String)| {
                let name = self.cast.doc.node(*id).map_or("", |n| n.name.as_str());
                info("Problem", "warning", format!("{name}: {why}"))
            };
            let all = self.cast.notes.iter().map(problem).collect();
            sheets.push("problems", "Problems", "warning", all);
        }
        if tab == "world" {
            let pulls = gravity_presets(|g| json!([0.0, -g, 0.0]));
            if let Some(time) = sheets.sections.iter_mut().find(|s| s.id == "time") {
                time.fields.extend(pulls);
            }
            let name = Field {
                path: "name".into(),
                label: "Name",
                kind: "text",
                icon: "file",
                value: self.doc.name.clone().into(),
                ..Field::default()
            };
            sheets.push("scene", "Scene", "world", vec![name]);
        }
        sheets.sections
    }

    fn quality_field(&self) -> Field {
        let all = props::QUALITIES.iter().map(|q| choice(q.0, q.1, q.2));
        Field {
            path: "offline.quality".into(),
            label: "Quality",
            hint: "Sets samples, bounces and caustics",
            kind: "choice",
            icon: "star",
            value: props::quality_of(&self.doc).into(),
            options: all
                .chain([choice("custom", "Custom", "settings")])
                .collect(),
            ..Field::default()
        }
    }

    fn quality(&self) -> Vec<Field> {
        let relax = super::document::World::default().relax;
        quality_presets(|share, rate| {
            let [substeps, iterations] =
                super::document::World::effort(&self.doc.world.solver, share);
            vec![
                ("world.rate", json!(rate)),
                ("world.substeps", json!(substeps)),
                ("world.iterations", json!(iterations)),
                ("world.relax", json!(relax)),
            ]
        })
        .into()
    }

    fn sky_field(&self) -> Field {
        let sky = &self.doc.sky;
        let mut options: Vec<Choice> = algorithms::rendering::sky::PRESETS
            .iter()
            .map(|(id, label)| choice(id, label, sky_icon(id)))
            .collect();
        let own = sky.picture.is_some();
        if own {
            options.push(choice("own", "Own picture", "image"));
        }
        Field {
            path: "sky.preset".into(),
            label: "Sky",
            kind: "choice",
            icon: "sky",
            value: if own { "own" } else { &sky.preset }.into(),
            default: Some(super::document::SkyPart::default().preset.into()),
            options,
            ..Field::default()
        }
    }

    fn node_sections(&self, tab: &str, node: &Node) -> Vec<Section> {
        let mut sheets = Sheets {
            reader: Reader::new(&self.doc, Some(node)),
            sections: Vec::new(),
        };
        match tab {
            "object" => self.object_sections(&mut sheets, node),
            "light" => sheets.add("light", "Light", "light", props::of_kind(&node.kind)),
            "decal" => sheets.add("decal", "Decal", "decal", props::of_kind(&node.kind)),
            "material" => {
                if !matches!(node.kind, Kind::Decal { .. }) {
                    let mut fields = vec![finish_field(node)];
                    fields.extend(sheets.reader.fields(&[props::SHADING]));
                    fields.extend(sheets.reader.fields(props::SURFACE));
                    sheets.push("surface", "Surface", "material", fields);
                    sheets.add("texture", "Texture", "texture", props::PICTURE);
                    sheets.add("glass", "Glass", "crystal", props::GLASS);
                } else {
                    sheets.add("surface", "Surface", "material", &props::SURFACE[3..]);
                }
            }
            "physics" => self.physics_sections(&mut sheets, node),
            "mesh" => self.mesh_sections(&mut sheets, node),
            _ => self.uv_sections(&mut sheets, node),
        }
        sheets.sections
    }

    fn object_sections(&self, sheets: &mut Sheets<'_>, node: &Node) {
        let mut fields = sheets.reader.fields(&props::TRANSFORM);
        if let Some(place) = self.place(node.id) {
            // While the simulation runs, this is where the object is now.
            let mut now = node.transform;
            if self.steps > 0 {
                place.write(&mut now);
            }
            fields[0].value = Value::from_iter(now.position.map(Value::from));
            fields[1].value = Value::from_iter(now.rotation.map(Value::from));
        }
        if matches!(
            node.kind,
            Kind::Light { .. }
                | Kind::Camera { .. }
                | Kind::Joint { .. }
                | Kind::Lidar { .. }
                | Kind::Slam { .. }
        ) {
            fields.pop();
        }
        // A brain has no place of its own.
        if !matches!(node.kind, Kind::Slam { .. }) {
            sheets.push("transform", "Transform", "move", fields);
        }
        if let Some(map) = self.map_reports().into_iter().find(|m| m.id == node.id) {
            let facts = vec![
                info("Is off by", "focus", with_unit(map.error, "m")),
                info("Wheels alone", "circle", with_unit(map.wheel_error, "m")),
                info("Remembers", "marker", format!("{} scans", map.key_frames)),
                info("Loops", "loop", map.loops),
            ];
            sheets.push("result", "Result", "check", facts);
        }
        let words = node.kind.words();
        if matches!(node.kind, Kind::Water { .. }) {
            let [shape, flow, heat] = props::LIQUID;
            let mut fields = vec![liquid_field(node)];
            fields.extend(sheets.reader.fields(shape));
            sheets.push("shape", "Liquid", "water", fields);
            sheets.add("flow", "Flow", "damping", flow);
            sheets.add("heat", "Heat", "lava", heat);
        } else if matches!(node.kind, Kind::Terrain { .. }) {
            let mut fields = sheets.reader.fields(props::of_kind(&node.kind));
            let sculpt = json!({ "type": "tool", "name": "sculpt" });
            let hint = "Raise, dig, smooth and flatten with a brush";
            fields.push(button("Sculpt", "sculpt", hint, sculpt));
            sheets.push("shape", "Land", "terrain", fields);
        } else if !matches!(node.kind, Kind::Light { .. } | Kind::Decal { .. }) {
            let (id, label) = match node.kind {
                Kind::Lidar { .. } => ("sensor", "Sensor"),
                Kind::Slam { .. } => ("slam", "SLAM"),
                _ => ("shape", "Shape"),
            };
            let mut fields = sheets.reader.fields(props::of_kind(&node.kind));
            if let Some(aim) = self.aim(node)
                && let Some(field) = fields.iter_mut().find(|f| f.path == "camera.target")
            {
                field.value = Value::from_iter(aim.map(Value::from));
            }
            sheets.push(id, label, words[1], fields);
        }
        if let Kind::Vehicle { drive, .. } = node.kind {
            let mut fields = sheets.reader.fields(&[props::DRIVE]);
            if drive == Drive::Path {
                fields.extend(sheets.reader.fields(&[props::ROUTE]));
            }
            if drive != Drive::Stop {
                fields.extend(sheets.reader.fields(props::PACE));
            }
            sheets.push("drive", "Driving", "speed", fields);
        }
        let paths = |doc: &Document| {
            doc.nodes
                .iter()
                .any(|n| matches!(n.kind, Kind::Path { .. }))
        };
        if can_follow(node) && paths(&self.doc) {
            let mut fields = sheets.reader.fields(&[props::FOLLOWED]);
            if node.follow.path.is_some() {
                fields.extend(sheets.reader.fields(props::FOLLOW));
            }
            sheets.push("follow", "Follow a path", "path", fields);
        }
        let mut about = Vec::new();
        let name = |id: Option<u32>| match id {
            Some(id) => self
                .doc
                .node(id)
                .map_or("missing".into(), |n| n.name.clone()),
            None => "the world".into(),
        };
        if let Kind::Joint { a, b, .. } = &node.kind {
            about.push(info(
                "Holds",
                "link",
                format!("{} and {}", name(*a), name(*b)),
            ));
        }
        if node.parent.is_some() {
            about.push(info("In", "group", name(node.parent)));
        }
        if let Some(route) = route::of(node) {
            about.push(info("Length", "ruler", with_unit(route.length(), "m")));
        }
        if node.cuts > 0 {
            about.push(info("Cuts", "cut", node.cuts));
        }
        if !node.source.is_empty() {
            about.push(info("From", "file", node.source.clone()));
        }
        if !node.comment.is_empty() {
            about.push(info("Note", "info", node.comment.clone()));
        }
        if let Some(note) = self.cast.note(node.id) {
            about.push(info("Problem", "warning", note));
        }
        sheets.push("about", "About", "info", about);
    }

    fn physics_sections(&self, sheets: &mut Sheets<'_>, node: &Node) {
        let p = &node.physics;
        let kind = &node.kind;
        let fixed = matches!(
            kind,
            Kind::Ground { .. } | Kind::Terrain { .. } | Kind::Figure { .. }
        );
        let soft = node.is_soft();
        if kind.is_body() {
            let mut fields = sheets.reader.fields(&[props::MOTION]);
            if p.motion == Motion::Dynamic {
                fields.extend(sheets.reader.fields(&[props::BY_DENSITY]));
                let mass = if p.by_density {
                    props::DENSITY
                } else {
                    props::MASS
                };
                fields.extend(sheets.reader.fields(&[mass]));
            }
            if let Some(mass) = self.cast.actor(node.id).map(|a| a.mass) {
                fields.push(info("Weighs", "mass", with_unit(mass, "kg")));
            }
            sheets.push("motion", "Motion", "physics", fields);
        } else if matches!(
            kind,
            Kind::Rope { .. } | Kind::Spring { .. } | Kind::Vehicle { .. }
        ) {
            sheets.add("motion", "Motion", "physics", &[props::MASS]);
        }
        if soft {
            sheets.add("soft", "Soft", "soft", props::SOFT);
        } else if !matches!(kind, Kind::Water { .. } | Kind::Vehicle { .. }) {
            let mut fields = sheets.reader.fields(props::TOUCH);
            if kind.is_body() {
                fields.extend(sheets.reader.fields(&[props::DIRECTIONAL]));
                if p.directional {
                    fields.extend(sheets.reader.fields(props::WAYS));
                }
            }
            sheets.push("contact", "Contact", "contact", fields);
        }
        if kind.is_body() && !soft {
            let mut fields = sheets.reader.fields(&[props::MAGNET]);
            if p.magnet == Magnetic::Magnet {
                fields.extend(sheets.reader.fields(props::POLED));
            }
            if let Some((force, field)) = self.magnetism(node.id) {
                fields.push(info("Is pulled with", "energy", with_unit(force, "N")));
                let field = with_unit(1000.0 * field, "mT");
                fields.push(info("Field of the others", "magnet", field));
            }
            sheets.push("magnet", "Magnet", "magnet", fields);
        }
        if !fixed && !soft && !matches!(kind, Kind::Water { .. }) && p.motion == Motion::Dynamic {
            sheets.add("forces", "Forces", "gravity", props::FORCES);
        }
        if !fixed && p.motion != Motion::Static {
            let count = if soft || matches!(kind, Kind::Water { .. }) {
                1
            } else {
                props::START.len()
            };
            sheets.add("start", "Start", "start", &props::START[..count]);
        }
        if !soft && !matches!(kind, Kind::Water { .. }) {
            sheets.add("layers", "Layers", "layers", props::LAYERS);
        }
        if kind.is_body() && !soft {
            let mut fields = sheets.reader.fields(&[props::FRAGILE]);
            if p.breaks {
                fields.extend(sheets.reader.fields(props::SHARDS));
            }
            sheets.push("breaking", "Breaking", "fracture", fields);
            let mut fields = sheets.reader.fields(&[props::WEAR]);
            if p.wear {
                fields.extend(sheets.reader.fields(props::WEARS));
                if let Some(wear) = self.wear.get(&node.id) {
                    let percent = |v: f32| format!("{} %", short(100.0 * v));
                    fields.push(info("Paint gone", "wear", percent(wear.map.worn())));
                    fields.push(info(
                        "Really touches",
                        "contact",
                        percent(wear.map.contact_ratio()),
                    ));
                    let volume = with_unit(1e9 * wear.map.volume(), "mm³");
                    fields.push(info("Worn off", "wear", volume));
                }
            }
            sheets.push("wear", "Wear", "wear", fields);
        }
    }

    fn mesh_sections(&self, sheets: &mut Sheets<'_>, node: &Node) {
        let mut facts = Vec::new();
        let actor = self.cast.actor(node.id);
        if let Some(form) = self.form_of(node) {
            let surface = &form.surface;
            facts.push(info("Triangles", "face", surface.triangles.len()));
            facts.push(info("Points", "vertex", surface.points.len()));
            facts.push(info(
                "Closed",
                "check",
                if form.is_closed() { "yes" } else { "no" },
            ));
            let [low, high] = form.bounds;
            let size = [0, 1, 2].map(|k| short((high[k] - low[k]) * node.transform.scale[k]));
            facts.push(info(
                "Size",
                "ruler",
                format!("{} × {} × {} m", size[0], size[1], size[2]),
            ));
            if form.is_closed() {
                let volume = surface.volume() * node.transform.scale.iter().product::<f32>();
                facts.push(info("Volume", "cube", with_unit(1000.0 * volume, "l")));
            }
        }
        if let Some(how) = actor.and_then(|a| a.how) {
            facts.push(info("Collides as", "shell", Self::collides_as(how)));
        }
        if let Some(soft) = actor.and_then(|a| a.soft.as_ref()) {
            facts.push(info("Tetrahedra", "tetra", soft.tets.data.tets.len()));
        }
        sheets.push("facts", "Facts", "info", facts);
        sheets.add("normals", "Edges", "smooth", props::SMOOTH);
        let id = node.id;
        let act = |kind: &str| json!({ "type": kind, "id": id });
        let tools = vec![
            button("Smooth", "smooth", "Takes out bumps", act("smooth")),
            button(
                "Subdivide",
                "subdivide",
                "Four triangles from each",
                act("subdivide"),
            ),
            button(
                "Decimate",
                "decimate",
                "Half of the triangles",
                act("decimate"),
            ),
            button(
                "Remesh",
                "remesh",
                "Triangles of the same size",
                act("remesh"),
            ),
            button(
                "Make soft",
                "tetra",
                "Fills it with tetrahedra",
                act("tetrahedralize"),
            ),
            button(
                "Fracture",
                "fracture",
                "Breaks it into 8 pieces",
                json!({ "type": "fracture", "id": id, "pieces": 8, "seed": node.cuts }),
            ),
        ];
        sheets.push("tools", "Tools", "settings", tools);
    }

    fn uv_sections(&self, sheets: &mut Sheets<'_>, node: &Node) {
        let count = if node.uv.method == UvMethod::Charts {
            props::UV.len()
        } else {
            2
        };
        sheets.add("map", "Map", "uv", &props::UV[..count]);
        if node.kind.is_body() {
            let command = json!({ "type": "unwrap", "id": node.id, "method": "charts" });
            let fields = vec![button(
                "Unwrap",
                "uv",
                "Lays the surface flat in charts",
                command,
            )];
            sheets.push("tools", "Tools", "settings", fields);
        }
    }
}

fn sky_icon(id: &str) -> &'static str {
    match id {
        "day" => "sun",
        "sunset" | "dusk" => "sky",
        "overcast" => "smooth",
        "night" => "moon",
        "workshop" => "wall",
        "neon" => "energy",
        "white" => "circle",
        _ => "light",
    }
}

/// For the catalog: skies and shadings with the ids that `set` takes.
pub fn sky_items() -> Vec<crate::space::CatalogItem> {
    let skies = algorithms::rendering::sky::PRESETS.iter();
    skies
        .map(|(id, label)| crate::space::CatalogItem::new(id, label, sky_icon(id), ""))
        .collect()
}

pub fn shading_items() -> Vec<crate::space::CatalogItem> {
    let shadings = SHADINGS.iter();
    shadings
        .map(|(id, label, hint, _)| crate::space::CatalogItem::new(id, label, "render", hint))
        .collect()
}

/// Paths that change only what one sees.
pub fn is_look(path: &str) -> bool {
    const LOOKS: [&str; 6] = [
        "material.",
        "uv.",
        "camera.",
        "light.",
        "cloud.",
        "water.drops",
    ];
    LOOKS.iter().any(|start| path.starts_with(start)) || path.starts_with("decal.")
}

/// Whether two documents have the same bodies, so that the simulation can go on.
pub fn same_nodes(a: &Document, b: &Document) -> bool {
    let mut pairs = a.nodes.iter().zip(&b.nodes);
    a.nodes.len() == b.nodes.len()
        && pairs.all(|(a, b)| std::sync::Arc::ptr_eq(a, b) || same_node(a, b))
}

/// Whether two documents differ only in looks and in physical properties.
pub fn same_forms(a: &Document, b: &Document) -> bool {
    let same = |(a, b): (&std::sync::Arc<Node>, &std::sync::Arc<Node>)| {
        let mut own = Node::clone(a);
        own.physics.clone_from(&b.physics);
        if is_tuned(&a.kind, &b.kind) {
            own.kind = b.kind.clone();
            if !matches!(b.kind, Kind::Vehicle { .. }) {
                own.transform = b.transform;
            }
        }
        std::sync::Arc::ptr_eq(a, b) || same_node(&own, b)
    };
    a.nodes.len() == b.nodes.len() && a.nodes.iter().zip(&b.nodes).all(same)
}

fn same_node(a: &Node, b: &Node) -> bool {
    let kinds = match (&a.kind, &b.kind) {
        (a, b) if a.measures() || b.measures() => a == b,
        (Kind::Light { .. }, Kind::Light { .. })
        | (Kind::Camera { .. }, Kind::Camera { .. })
        | (Kind::Cloud { .. }, Kind::Cloud { .. })
        | (Kind::Decal { .. }, Kind::Decal { .. }) => {
            let still = a.follow.path.is_none() || a.transform == b.transform;
            return a.id == b.id && a.follow == b.follow && still;
        }
        (a, b) => a == b,
    };
    kinds
        && a.follow == b.follow
        && (a.id, a.parent, a.cuts) == (b.id, b.parent, b.cuts)
        && (a.transform, &a.physics, &a.soft) == (b.transform, &b.physics, &b.soft)
        && a.shape == b.shape
        && a.tets == b.tets
}
