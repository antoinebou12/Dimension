//! All properties that can be changed, with their ranges. The inspector and `set` read the same
//! table.

use super::matter;
use crate::space::{Choice, Field};
use parse::json::{Value, json};

#[derive(Clone, Copy, Debug)]
pub enum Form {
    /// Lowest, highest, step, unit.
    Slider(f32, f32, f32, &'static str),
    Number(f32, f32, f32, &'static str),
    Whole(u32, u32),
    Pair(f32, f32, f32, &'static str),
    Toggle,
    /// Value, label, icon.
    Choice(&'static [[&'static str; 3]]),
    Color,
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub path: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub form: Form,
    pub hint: &'static str,
}

const fn prop(
    path: &'static str,
    label: &'static str,
    icon: &'static str,
    form: Form,
    hint: &'static str,
) -> Prop {
    Prop {
        path,
        label,
        icon,
        form,
        hint,
    }
}

use Form::{Color, Number, Pair, Slider, Toggle, Whole};

pub const MATERIAL: &[Prop] = &[
    prop("material.color", "Color", "palette", Color, ""),
    prop(
        "material.pattern",
        "Pattern",
        "texture",
        Form::Choice(PATTERNS),
        "A cut shows the inside of a fruit",
    ),
    prop(
        "material.opacity",
        "Opacity",
        "eye",
        Slider(0.05, 1.0, 0.01, ""),
        "",
    ),
    prop("material.border", "Border", "circle", Toggle, ""),
];

const PATTERNS: &[[&str; 3]] = &[
    ["plain", "Plain", "paint"],
    ["stripes", "Stripes", "layers"],
    ["dots", "Dots", "particles"],
    ["wood", "Wood", "wood"],
    ["brick", "Brick", "brick"],
    ["crate", "Crate", "box-bounds"],
    ["wheel", "Wheel", "gear"],
    ["melon", "Melon", "circle"],
    ["citrus", "Orange", "sun"],
    ["kiwi", "Kiwi", "eye"],
    ["face", "Face", "star"],
    ["steel", "Steel", "metal"],
    ["ice", "Ice", "snow"],
    ["rubber", "Rubber", "rubber"],
    ["glass", "Glass", "glass"],
    ["stone", "Stone", "stone"],
    ["foam", "Foam", "foam"],
    ["paper", "Paper", "paper"],
];

pub const MATTER: &[Prop] = &[prop(
    "physics.material",
    "Material",
    "material",
    Form::Choice(matter::CHOICES),
    "Sets the weight, the friction, the bounce, the strength and the look",
)];

pub const BREAKING: &[Prop] = &[
    prop(
        "physics.breaks",
        "Breaks",
        "fracture",
        Toggle,
        "A hard hit breaks it while the simulation runs",
    ),
    prop(
        "physics.strength",
        "Strength",
        "shell",
        Slider(0.1, 50.0, 0.1, "m/s"),
        "Speed of a hit that it withstands. A fall from 1 m ends at 4.4 m/s",
    ),
    prop("physics.pieces", "Pieces", "tetra", Whole(2, 48), ""),
];

pub const MOTION: &[Prop] = &[prop(
    "physics.motion",
    "Motion",
    "pin",
    Form::Choice(&[
        ["dynamic", "Free", "physics"],
        ["static", "Fixed", "pin"],
        ["kinematic", "Driven", "move"],
        ["soft", "Soft", "jelly"],
    ]),
    "Fixed bodies never move. Driven ones keep their speed, whatever is in the way",
)];

pub const MASS: &[Prop] = &[
    prop(
        "physics.mass",
        "Mass",
        "mass",
        Number(1e-4, 1e7, 1.0, "kg"),
        "Changes the density",
    ),
    prop(
        "physics.density",
        "Density",
        "layers",
        Slider(10.0, 10_000.0, 10.0, "kg/m²"),
        "Water has 1000",
    ),
    prop(
        "physics.gravity",
        "Gravity",
        "gravity",
        Slider(-2.0, 4.0, 0.05, "×"),
        "Factor on the gravity of the scene",
    ),
];

pub const SURFACE: &[Prop] = &[
    prop(
        "physics.friction",
        "Friction",
        "friction",
        Slider(0.0, 2.0, 0.01, ""),
        "A pair takes the geometric mean",
    ),
    prop(
        "physics.directional",
        "Brush",
        "chevron-right",
        Toggle,
        "Another friction while it slides towards its own left",
    ),
    prop(
        "physics.backward",
        "Backward",
        "friction",
        Slider(0.0, 2.0, 0.01, ""),
        "Friction towards its own left",
    ),
    prop(
        "physics.bounce",
        "Bounce",
        "bounce",
        Slider(0.0, 1.0, 0.01, ""),
        "A pair takes the larger one",
    ),
    prop(
        "physics.rolling",
        "Rolling loss",
        "circle",
        Slider(0.0, 0.5, 0.005, ""),
        "Rolling resistance as a share of the radius",
    ),
    prop(
        "physics.belt",
        "Belt",
        "speed",
        Slider(-10.0, 10.0, 0.1, "m/s"),
        "Speed of the surface, for a conveyor belt",
    ),
];

pub const DRAG: &[Prop] = &[
    prop(
        "physics.velocity",
        "Velocity",
        "velocity",
        Pair(-100.0, 100.0, 0.1, "m/s"),
        "At the start",
    ),
    prop(
        "physics.spin",
        "Spin",
        "rotate",
        Slider(-1440.0, 1440.0, 5.0, "°/s"),
        "At the start",
    ),
    prop(
        "physics.damping",
        "Damping",
        "damping",
        Slider(0.0, 5.0, 0.01, "1/s"),
        "Loss of speed in air",
    ),
    prop(
        "physics.spin_damping",
        "Spin damping",
        "damping",
        Slider(0.0, 5.0, 0.01, "1/s"),
        "Loss of spin in air",
    ),
];

pub const LAYERS: &[Prop] = &[
    prop(
        "physics.layer",
        "Layer",
        "layers",
        Whole(0, 1000),
        "Bodies of the same layer pass through each other, except in layer 0",
    ),
    prop(
        "physics.collides",
        "Collides",
        "contact",
        Toggle,
        "Off, it passes through everything and falls through the floor. Joints and gravity stay",
    ),
];

pub const SOFT: &[Prop] = &[
    prop(
        "soft.stiffness",
        "Stiffness",
        "spring",
        Slider(500.0, 1_000_000.0, 500.0, "N/m"),
        "Springs along the triangles",
    ),
    prop(
        "soft.area",
        "Pressure",
        "bounce",
        Slider(500.0, 1_000_000.0, 500.0, "N/m"),
        "How much a triangle keeps its area",
    ),
    prop(
        "soft.bending",
        "Bending",
        "sheet",
        Slider(0.0, 1.0, 0.01, ""),
        "How much a strip stays straight",
    ),
    prop(
        "soft.damping",
        "Damping",
        "damping",
        Slider(0.0, 0.2, 0.001, "s"),
        "Time in which the springs lose their swing",
    ),
    prop(
        "soft.spacing",
        "Detail",
        "remesh",
        Slider(0.06, 0.6, 0.01, "m"),
        "Distance of the nodes",
    ),
    prop(
        "soft.pinned",
        "Pinned",
        "pin",
        Form::Choice(&[
            ["none", "Nowhere", "gravity"],
            ["left", "Left", "chevron-right"],
            ["right", "Right", "chevron-right"],
            ["ends", "Both ends", "rod"],
            ["top", "Top", "chevron-down"],
            ["bottom", "Bottom", "ground"],
        ]),
        "Nodes that never move",
    ),
];

pub const SPRINGY: &[Prop] = &[
    prop(
        "joint.hertz",
        "Stiffness",
        "spring",
        Slider(0.0, 30.0, 0.1, "Hz"),
        "Swings per second. 0 is stiff",
    ),
    prop(
        "joint.damping",
        "Damping",
        "damping",
        Slider(0.0, 2.0, 0.01, ""),
        "1 comes to rest without a swing",
    ),
];

pub const LENGTH: &[Prop] = &[prop(
    "joint.length",
    "Length",
    "ruler",
    Slider(0.0, 40.0, 0.01, "m"),
    "At rest. 0 for the distance at the start",
)];

pub const MOTOR: &[Prop] = &[
    prop(
        "joint.motor",
        "Motor",
        "motor",
        Toggle,
        "Turns the second body against the first one",
    ),
    prop(
        "joint.speed",
        "Speed",
        "speed",
        Slider(-1440.0, 1440.0, 5.0, "°/s"),
        "",
    ),
    prop(
        "joint.torque",
        "Torque",
        "rotate",
        Slider(0.0, 100_000.0, 10.0, "N·m"),
        "The most that the motor can do",
    ),
];

pub const LIMITS: &[Prop] = &[
    prop("joint.limited", "Limits", "lock", Toggle, ""),
    prop(
        "joint.low",
        "Lowest",
        "rotate",
        Slider(-360.0, 360.0, 1.0, "°"),
        "From the angle at the start",
    ),
    prop(
        "joint.high",
        "Highest",
        "rotate",
        Slider(-360.0, 360.0, 1.0, "°"),
        "From the angle at the start",
    ),
];

pub const PARTS: &[Prop] = &[
    prop("joint.parts", "Parts", "chain", Whole(1, 200), ""),
    prop(
        "joint.thickness",
        "Thickness",
        "ruler",
        Slider(0.02, 1.0, 0.01, "m"),
        "",
    ),
    prop(
        "joint.friction",
        "Friction",
        "friction",
        Slider(0.0, 1000.0, 1.0, "N·m"),
        "Keeps the parts from rattling",
    ),
];

pub const BREAKS: &[Prop] = &[
    prop(
        "joint.breaks",
        "Breaks at",
        "fracture",
        Number(0.0, 1e7, 100.0, "N"),
        "Force at which it breaks, or 0",
    ),
    prop(
        "joint.collide",
        "Touch",
        "contact",
        Toggle,
        "Lets the two bodies touch each other",
    ),
];

pub const GRAVITY: &[Prop] = &[
    prop(
        "world.gravity",
        "Gravity",
        "gravity",
        Pair(-50.0, 50.0, 0.1, "m/s²"),
        "To the right and up",
    ),
    prop(
        "world.top_speed",
        "Top speed",
        "speed",
        Slider(10.0, 1000.0, 10.0, "m/s"),
        "Nothing gets faster than this",
    ),
];

pub const SOLVER: &[Prop] = &[
    prop(
        "world.rate",
        "Steps",
        "step",
        Slider(20.0, 480.0, 10.0, "1/s"),
        "Steps per second",
    ),
    prop(
        "world.substeps",
        "Substeps",
        "layers",
        Whole(1, 32),
        "Parts of a step. More make stacks and joints stiffer",
    ),
    prop(
        "world.warm_start",
        "Warm start",
        "sun",
        Toggle,
        "Starts each step with the impulses of the last one",
    ),
];

pub const CONTACT: &[Prop] = &[
    prop(
        "world.contact_hertz",
        "Stiffness",
        "contact",
        Slider(5.0, 240.0, 1.0, "Hz"),
        "Swings per second of a soft contact",
    ),
    prop(
        "world.contact_damping",
        "Damping ratio",
        "damping",
        Slider(0.0, 40.0, 0.5, ""),
        "High values push bodies apart without a bounce",
    ),
    prop(
        "world.push_speed",
        "Push speed",
        "velocity",
        Slider(0.0, 20.0, 0.1, "m/s"),
        "Fastest speed at which overlapping bodies go apart",
    ),
    prop(
        "world.bounce_speed",
        "Bounce from",
        "bounce",
        Slider(0.0, 10.0, 0.1, "m/s"),
        "Slower bodies do not bounce",
    ),
    prop(
        "world.speculative",
        "Margin",
        "box-bounds",
        Slider(0.001, 0.2, 0.001, "m"),
        "Gap at which a contact starts",
    ),
];

pub const JOINTS: &[Prop] = &[
    prop(
        "world.joint_hertz",
        "Stiffness",
        "joint",
        Slider(5.0, 240.0, 1.0, "Hz"),
        "Of all stiff joints",
    ),
    prop(
        "world.joint_damping",
        "Damping ratio",
        "damping",
        Slider(0.0, 20.0, 0.1, ""),
        "",
    ),
];

pub const SLEEP: &[Prop] = &[
    prop(
        "world.sleep",
        "Sleeping",
        "moon",
        Toggle,
        "Bodies at rest cost nothing",
    ),
    prop(
        "world.sleep_speed",
        "Below",
        "speed",
        Slider(0.0, 1.0, 0.005, "m/s"),
        "Slower bodies can fall asleep",
    ),
    prop(
        "world.sleep_time",
        "After",
        "clock",
        Slider(0.0, 5.0, 0.1, "s"),
        "How long a whole island must be slow",
    ),
];

pub const WATER: &[Prop] = &[
    prop(
        "water.spacing",
        "Drop size",
        "particles",
        Slider(0.05, 0.4, 0.005, "m"),
        "Smaller drops need more time",
    ),
    prop(
        "water.density",
        "Density",
        "mass",
        Slider(50.0, 5000.0, 10.0, "kg/m²"),
        "Lighter bodies float",
    ),
    prop(
        "water.viscosity",
        "Viscosity",
        "damping",
        Slider(0.0, 1.0, 0.01, ""),
        "Honey has a lot",
    ),
    prop(
        "water.cohesion",
        "Cohesion",
        "water",
        Slider(0.0, 1.0, 0.01, ""),
        "Pulls drops together",
    ),
    prop(
        "water.friction",
        "Friction",
        "friction",
        Slider(0.0, 1.0, 0.01, ""),
        "On bodies",
    ),
    prop(
        "water.iterations",
        "Rounds",
        "loop",
        Whole(1, 10),
        "More make it less springy",
    ),
];

pub const SHADINGS: &[[&str; 3]] = &[
    ["clean", "Clean", "paint"],
    ["flat", "Flat", "palette"],
    ["lines", "Lines", "wireframe"],
    ["speed", "Speed", "speed"],
];

pub const RENDER: &[Prop] = &[
    prop(
        "render.shading",
        "Look",
        "material",
        Form::Choice(SHADINGS),
        "",
    ),
    prop(
        "render.theme",
        "Background",
        "sky",
        Form::Choice(&[
            ["night", "Night", "moon"],
            ["dusk", "Dusk", "light"],
            ["paper", "Paper", "sun"],
            ["mint", "Mint", "wind"],
            ["blueprint", "Blueprint", "ruler"],
        ]),
        "",
    ),
    prop(
        "render.drops",
        "Drops",
        "particles",
        Toggle,
        "Shows each drop of the water",
    ),
];

pub const OUTLINE: &[Prop] = &[
    prop(
        "render.border",
        "Border",
        "circle",
        Slider(0.0, 0.2, 0.005, "m"),
        "",
    ),
    prop(
        "render.round",
        "Corners",
        "smooth",
        Slider(0.0, 0.4, 0.01, "m"),
        "Only the picture is round. Contacts use the exact corners",
    ),
    prop(
        "render.shine",
        "Shine",
        "light",
        Slider(0.0, 1.0, 0.01, ""),
        "",
    ),
    prop(
        "render.shadow",
        "Shadow",
        "shadow",
        Slider(0.0, 1.0, 0.01, ""),
        "",
    ),
];

pub const GRID: &[Prop] = &[
    prop("render.grid", "Grid", "grid", Toggle, ""),
    prop(
        "render.grid_step",
        "Step",
        "ruler",
        Slider(0.1, 10.0, 0.1, "m"),
        "",
    ),
];

pub const DEBUG_CONTACTS: &[Prop] = &[
    prop(
        "debug.contacts",
        "Points",
        "contact",
        Toggle,
        "At most two for each pair of convex parts",
    ),
    prop(
        "debug.impulses",
        "Forces",
        "gravity",
        Toggle,
        "Red pushes, and yellow is friction",
    ),
];

pub const DEBUG_BODIES: &[Prop] = &[
    prop(
        "debug.islands",
        "Islands",
        "island",
        Toggle,
        "Bodies that touch or hang together have the same color",
    ),
    prop(
        "debug.sleeping",
        "Asleep",
        "moon",
        Toggle,
        "Bodies at rest turn gray",
    ),
    prop(
        "debug.boxes",
        "Boxes",
        "box-bounds",
        Toggle,
        "What the search for pairs sees",
    ),
    prop(
        "debug.parts",
        "Convex parts",
        "tetra",
        Toggle,
        "How concave shapes are split",
    ),
    prop(
        "debug.centers",
        "Centers",
        "axes",
        Toggle,
        "Centers of mass",
    ),
    prop("debug.velocities", "Velocities", "velocity", Toggle, ""),
    prop("debug.joints", "Joints", "joint", Toggle, ""),
    prop(
        "debug.arrows",
        "Arrow length",
        "ruler",
        Slider(0.1, 10.0, 0.1, "×"),
        "",
    ),
];

const NODE: &[&[Prop]] = &[
    MATERIAL, MATTER, MOTION, MASS, SURFACE, BREAKING, DRAG, LAYERS, SOFT, SPRINGY, LENGTH, MOTOR,
    LIMITS, PARTS, BREAKS, SHAPE,
];
const SCENE: &[&[Prop]] = &[
    GRAVITY,
    SOLVER,
    CONTACT,
    JOINTS,
    SLEEP,
    WATER,
    RENDER,
    OUTLINE,
    GRID,
    DEBUG_CONTACTS,
    DEBUG_BODIES,
];

const SIZE: Form = Slider(0.05, 100.0, 0.01, "m");

/// Not every shape has all of them.
pub const SHAPE: &[Prop] = &[
    prop(
        "shape.size",
        "Size",
        "ruler",
        Pair(0.02, 1000.0, 0.01, "m"),
        "",
    ),
    prop("shape.radius", "Radius", "circle", SIZE, ""),
    prop("shape.length", "Length", "ruler", SIZE, ""),
    prop(
        "shape.thickness",
        "Thickness",
        "ruler",
        Slider(0.02, 10.0, 0.01, "m"),
        "",
    ),
    prop("shape.sides", "Sides", "polygon", Whole(3, 40), ""),
    prop("shape.tips", "Tips", "star", Whole(2, 40), ""),
    prop(
        "shape.inner",
        "Inner radius",
        "star",
        Slider(0.1, 0.98, 0.01, "×"),
        "Share of the outer radius",
    ),
    prop("shape.teeth", "Teeth", "gear", Whole(3, 60), ""),
    prop(
        "shape.depth",
        "Depth",
        "gear",
        Slider(0.01, 2.0, 0.01, "m"),
        "Length of a tooth",
    ),
    prop(
        "shape.angle",
        "Opening",
        "rotate",
        Slider(20.0, 340.0, 1.0, "°"),
        "",
    ),
    prop(
        "shape.waves",
        "Waves",
        "noise",
        Slider(0.2, 12.0, 0.1, ""),
        "",
    ),
    prop("shape.seed", "Seed", "noise", Whole(0, 9999), "Other hills"),
];

pub fn find(path: &str, node: bool) -> Option<&'static Prop> {
    let lists = if node { NODE } else { SCENE };
    lists
        .iter()
        .flat_map(|list| list.iter())
        .find(|p| p.path == path)
}

/// Where a path is in the JSON of a node or of the document.
pub fn pointer(path: &str) -> String {
    let path = path.replace('.', "/");
    match path.split_once('/') {
        Some(("shape" | "joint", rest)) => format!("/kind/{rest}"),
        _ => format!("/{path}"),
    }
}

fn number(path: &str, value: &Value, low: f32, high: f32) -> Result<f64, String> {
    let wrong = || format!("{path}: {value} is not between {low} and {high}");
    let v = value
        .as_f64()
        .ok_or_else(|| format!("{path}: {value} is not a number"))?;
    let inside = v >= f64::from(low) - 1e-6 && v <= f64::from(high) + 1e-6;
    if inside {
        Ok(v.clamp(f64::from(low), f64::from(high)))
    } else {
        Err(wrong())
    }
}

/// Reads `[x, y]`, and also `[x, y, z]` as the viewport sends it.
pub fn pair(path: &str, value: &Value, low: f32, high: f32) -> Result<[f32; 2], String> {
    let list = value.as_array().filter(|l| l.len() == 2 || l.len() == 3);
    let list = list.ok_or_else(|| format!("{path}: {value} is not a list of two numbers"))?;
    Ok([
        number(path, &list[0], low, high)? as f32,
        number(path, &list[1], low, high)? as f32,
    ])
}

impl Prop {
    /// The value as it goes into the document.
    pub fn read(&self, value: &Value) -> Result<Value, String> {
        let path = self.path;
        Ok(match self.form {
            Slider(low, high, ..) | Number(low, high, ..) => json!(number(path, value, low, high)?),
            Whole(low, high) => {
                let v = number(path, value, low as f32, high as f32)?;
                if v.fract() != 0.0 {
                    return Err(format!("{path}: {value} is not a whole number"));
                }
                json!(v as u32)
            }
            Pair(low, high, ..) => json!(pair(path, value, low, high)?),
            Toggle => {
                json!(
                    value
                        .as_bool()
                        .ok_or_else(|| format!("{path}: {value} is not true or false"))?
                )
            }
            Form::Choice(options) => {
                let known = |v: &&str| options.iter().any(|o| o[0] == *v);
                match value.as_str().filter(known) {
                    Some(v) => json!(v),
                    None => {
                        let all: Vec<&str> = options.iter().map(|o| o[0]).collect();
                        return Err(format!("{path}: {value} is not one of {}", all.join(", ")));
                    }
                }
            }
            Color => match value.as_str().and_then(super::document::Color::parse) {
                Some(color) => json!(color.hex()),
                None => return Err(format!("{path}: {value} is not a color like #5b8def")),
            },
        })
    }

    pub fn field(&self, id: Option<u32>, value: Value, default: Option<Value>) -> Field {
        let mut field = Field {
            path: self.path.into(),
            id,
            label: self.label,
            icon: self.icon,
            hint: self.hint,
            value,
            default,
            ..Field::default()
        };
        let mut range = |min: f32, max: f32, step: f32, unit: &'static str| {
            (field.min, field.max, field.step) = (Some(min), Some(max), Some(step));
            field.unit = unit;
        };
        field.kind = match self.form {
            Slider(min, max, step, unit) => {
                range(min, max, step, unit);
                "slider"
            }
            Number(min, max, step, unit) => {
                range(min, max, step, unit);
                "number"
            }
            Whole(min, max) => {
                range(min as f32, max as f32, 1.0, "");
                if max > 100 { "number" } else { "slider" }
            }
            Pair(min, max, step, unit) => {
                range(min, max, step, unit);
                "vector"
            }
            Toggle => "toggle",
            Form::Choice(options) => {
                field.options = options
                    .iter()
                    .map(|[value, label, icon]| Choice {
                        value: (*value).into(),
                        label: (*label).into(),
                        icon,
                    })
                    .collect();
                "choice"
            }
            Color => "color",
        };
        field
    }
}
