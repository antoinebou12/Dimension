//! Every setting that one can see and change. The inspector and `set` read the same tables, so what
//! is listed can always be set, and only within its range.

use super::document::{Document, Follow, Joined, Kind, Lamp, Material, Node, Physics, Soft, Uv};
use crate::space::{Choice, Field};
use crate::texture::Recipe;
use parse::json::{FromJson, ToJson, Value, json};

/// Value, label and icon.
pub type Options = &'static [(&'static str, &'static str, &'static str)];

#[derive(Clone, Copy, Debug)]
pub enum Control {
    Slider(f32, f32, f32, &'static str),
    Number(f32, f32, f32, &'static str),
    Count(u32, u32),
    /// Smallest, largest, step, unit and the number of parts.
    Vector(f32, f32, f32, &'static str, usize),
    Toggle,
    Color,
    Texture,
    /// A line of up to 24 letters.
    Text,
    Choice(Options),
    /// Points as `[[x, y, z], …]`.
    Points,
    /// The number of a path, or `none`.
    Path,
}

#[derive(Clone, Copy, Debug)]
pub struct Prop {
    pub path: &'static str,
    pub label: &'static str,
    pub icon: &'static str,
    pub hint: &'static str,
    pub control: Control,
}

const fn prop(
    path: &'static str,
    label: &'static str,
    icon: &'static str,
    hint: &'static str,
    control: Control,
) -> Prop {
    Prop {
        path,
        label,
        icon,
        hint,
        control,
    }
}

use Control::{Color, Count, Number as Num, Slider, Texture, Toggle, Vector};

const M: &str = "m";
const FAR: f32 = 10_000.0;

pub const TRANSFORM: [Prop; 3] = [
    prop(
        "transform.position",
        "Position",
        "move",
        "Center in the world",
        Vector(-FAR, FAR, 0.01, M, 3),
    ),
    prop(
        "transform.rotation",
        "Rotation",
        "rotate",
        "About X, then Y, then Z",
        Vector(-360.0, 360.0, 1.0, "°", 3),
    ),
    prop(
        "transform.scale",
        "Scale",
        "scale",
        "Along its own axes",
        Vector(0.001, 1000.0, 0.01, "×", 3),
    ),
];

const SIZE: Control = Vector(0.01, 1000.0, 0.01, M, 3);
const LENGTH: Control = Slider(0.01, 50.0, 0.01, M);

const GROUND: &[Prop] = &[prop(
    "shape.size",
    "Shown size",
    "ground",
    "From there on it fades into the sky. It holds everything, however far",
    Slider(1.0, 500.0, 1.0, M),
)];
const TERRAIN: &[Prop] = &[
    prop("shape.land", "Land", "terrain", "", Control::Choice(LANDS)),
    prop(
        "shape.size",
        "Size",
        "ruler",
        "Width, height between the lowest and the highest place, and depth",
        Vector(0.1, 1000.0, 0.1, M, 3),
    ),
    prop(
        "shape.hills",
        "Hills",
        "layers",
        "How many fit along the longer side",
        Slider(0.5, 16.0, 0.1, ""),
    ),
    prop(
        "shape.rough",
        "Rough",
        "noise",
        "How strong the small hills on the large ones are",
        Slider(0.1, 0.8, 0.01, ""),
    ),
    prop(
        "shape.rain",
        "Rain",
        "water",
        "Water carves valleys and leaves its sand below",
        Slider(0.0, 1.0, 0.05, ""),
    ),
    prop("shape.seed", "Seed", "dice", "", Count(0, 9999)),
    prop(
        "shape.cells",
        "Cells",
        "grid",
        "Along the longer side",
        Count(8, super::land::MOST),
    ),
    prop(
        "shape.cover",
        "Cover",
        "color",
        "Colors by height and slope",
        Control::Choice(COVERS),
    ),
];
const LANDS: Options = &[
    ("hills", "Hills", "terrain"),
    ("mountains", "Mountains", "mountain"),
    ("dunes", "Dunes", "dunes"),
    ("volcano", "Volcano", "lava"),
    ("island", "Island", "isle"),
    ("canyon", "Canyon", "canyon"),
    ("flat", "Flat", "ground"),
];
const COVERS: Options = &[
    ("meadow", "Meadow", "terrain"),
    ("snow", "Snow", "mountain"),
    ("desert", "Desert", "dunes"),
    ("ash", "Ash", "lava"),
    ("none", "None", "material"),
];
const BOX: &[Prop] = &[prop("shape.size", "Size", "ruler", "", SIZE)];
const SPHERE: &[Prop] = &[prop("shape.radius", "Radius", "ruler", "", LENGTH)];
const ROUND: &[Prop] = &[
    prop("shape.radius", "Radius", "ruler", "", LENGTH),
    prop("shape.height", "Height", "ruler", "", LENGTH),
];
const TORUS: &[Prop] = &[
    prop(
        "shape.radius",
        "Radius",
        "ruler",
        "To the middle of the tube",
        LENGTH,
    ),
    prop(
        "shape.tube",
        "Tube",
        "ruler",
        "Radius of the tube",
        Slider(0.005, 10.0, 0.005, M),
    ),
];
const TUBE_RADIUS: Control = Slider(0.005, 10.0, 0.005, M);
const PRISM: &[Prop] = &[
    prop("shape.radius", "Radius", "ruler", "", LENGTH),
    prop(
        "shape.top",
        "Top",
        "ruler",
        "Radius at the top, 0 for a pyramid",
        Slider(0.0, 50.0, 0.01, M),
    ),
    prop("shape.height", "Height", "ruler", "", LENGTH),
    prop("shape.sides", "Sides", "polygon", "", Count(3, 64)),
];
const TUBE: &[Prop] = &[
    prop("shape.radius", "Radius", "ruler", "", LENGTH),
    prop("shape.hole", "Hole", "circle", "Radius of the hole", LENGTH),
    prop("shape.height", "Height", "ruler", "", LENGTH),
];
const ROUNDED: &[Prop] = &[
    prop("shape.size", "Size", "ruler", "", SIZE),
    prop("shape.corner", "Corners", "smooth", "Radius", TUBE_RADIUS),
];
const SUPERQUAD: &[Prop] = &[
    prop("shape.size", "Size", "ruler", "", SIZE),
    prop(
        "shape.up",
        "From the side",
        "superquad",
        "Near 0 is a box, 1 is round, 2 is a pyramid",
        Slider(0.1, 2.0, 0.01, ""),
    ),
    prop(
        "shape.around",
        "From above",
        "superquad",
        "Near 0 is a square, 1 is a circle",
        Slider(0.1, 2.0, 0.01, ""),
    ),
];
const FACES: Options = &[
    ("4", "4 triangles", "platonic"),
    ("6", "6 squares", "cube"),
    ("8", "8 triangles", "platonic"),
    ("12", "12 pentagons", "polygon"),
    ("20", "20 triangles", "platonic"),
];
const PLATONIC: &[Prop] = &[
    prop("shape.radius", "Radius", "ruler", "To the corners", LENGTH),
    prop(
        "shape.faces",
        "Faces",
        "platonic",
        "",
        Control::Choice(FACES),
    ),
];
const HELIX: &[Prop] = &[
    prop("shape.radius", "Radius", "ruler", "", LENGTH),
    prop(
        "shape.tube",
        "Tube",
        "ruler",
        "Radius of the tube",
        TUBE_RADIUS,
    ),
    prop("shape.height", "Height", "ruler", "", LENGTH),
    prop(
        "shape.turns",
        "Turns",
        "helix",
        "",
        Slider(0.25, 40.0, 0.25, ""),
    ),
];
const KNOT: &[Prop] = &[
    prop("shape.radius", "Radius", "ruler", "", LENGTH),
    prop(
        "shape.tube",
        "Tube",
        "ruler",
        "Radius of the tube",
        TUBE_RADIUS,
    ),
    prop(
        "shape.p",
        "Around",
        "rotate",
        "Turns about the axis",
        Count(1, 12),
    ),
    prop(
        "shape.q",
        "Through",
        "knot",
        "Turns through the hole",
        Count(1, 12),
    ),
];
const TEXT: &[Prop] = &[
    prop("shape.text", "Text", "text", "", Control::Text),
    prop(
        "shape.height",
        "Height",
        "ruler",
        "Height of a capital letter",
        LENGTH,
    ),
    prop("shape.depth", "Depth", "ruler", "", LENGTH),
    prop(
        "shape.bold",
        "Bold",
        "circle",
        "Width of the strokes",
        Slider(0.06, 0.3, 0.01, ""),
    ),
];
const STAIRS: &[Prop] = &[
    prop("shape.size", "Size", "ruler", "", SIZE),
    prop("shape.steps", "Steps", "stairs", "", Count(1, 64)),
];
const ARCH: &[Prop] = &[
    prop("shape.size", "Size", "ruler", "", SIZE),
    prop("shape.thickness", "Wall", "ruler", "", LENGTH),
];
const GEAR: &[Prop] = &[
    prop("shape.radius", "Radius", "ruler", "", LENGTH),
    prop(
        "shape.hole",
        "Hole",
        "circle",
        "Radius of the hole, 0 for none",
        Slider(0.0, 50.0, 0.01, M),
    ),
    prop("shape.thickness", "Thickness", "ruler", "", LENGTH),
    prop("shape.teeth", "Teeth", "gear", "", Count(3, 64)),
];
const TABLE: &[Prop] = &[
    prop("shape.size", "Size", "ruler", "", SIZE),
    prop(
        "shape.top",
        "Top",
        "ruler",
        "Thickness of the top",
        Slider(0.005, 5.0, 0.005, M),
    ),
    prop(
        "shape.leg",
        "Legs",
        "ruler",
        "Width of a leg",
        Slider(0.005, 5.0, 0.005, M),
    ),
];
pub const VOXEL_OPS: Options = &[
    ("subtract", "Difference", "difference"),
    ("union", "Union", "union"),
    ("intersect", "Intersection", "intersection"),
];
pub const VOXEL_SHAPES: Options = &[
    ("box", "Box", "cube"),
    ("sphere", "Sphere", "sphere"),
    ("cylinder", "Cylinder", "cylinder"),
    ("torus", "Torus", "torus"),
];
const VOXEL: &[Prop] = &[
    prop(
        "shape.op",
        "Operation",
        "difference",
        "",
        Control::Choice(VOXEL_OPS),
    ),
    prop(
        "shape.a",
        "First shape",
        "cube",
        "",
        Control::Choice(VOXEL_SHAPES),
    ),
    prop(
        "shape.b",
        "Second shape",
        "sphere",
        "",
        Control::Choice(VOXEL_SHAPES),
    ),
    prop(
        "shape.smooth",
        "Smoothing",
        "smooth",
        "How often the cells are blurred",
        Count(0, 8),
    ),
    prop(
        "shape.cell",
        "Cell",
        "grid",
        "Edge of a cell",
        Slider(0.02, 0.5, 0.005, M),
    ),
];
const SHEET: &[Prop] = &[
    prop(
        "sheet.size",
        "Size",
        "ruler",
        "",
        Vector(0.1, 20.0, 0.01, M, 2),
    ),
    prop(
        "sheet.thickness",
        "Thickness",
        "ruler",
        "",
        Slider(0.01, 0.5, 0.005, M),
    ),
    prop(
        "sheet.cells",
        "Cells",
        "grid",
        "Along the longer side",
        Count(2, 40),
    ),
    prop(
        "sheet.pins",
        "Held",
        "pin",
        "Until it is cut",
        Control::Choice(PINS),
    ),
];
const PINS: Options = &[
    ("none", "Nowhere", "gravity"),
    ("corners", "At the corners", "pin"),
    ("edge", "Along one edge", "pin"),
];
/// The parts of [`WATER`]: the block, how it flows, and its heat.
pub const LIQUID: [&[Prop]; 3] = {
    let (shape, rest) = WATER.split_at(4);
    let (flow, heat) = rest.split_at(5);
    [shape, flow, heat]
};
const FLUID_VIEWS: Options = &[
    ("off", "As it looks", "eye"),
    ("speed", "Speed", "speed"),
    ("crowding", "Crowding", "particles"),
    ("thickness", "Thickness", "honey"),
    ("heat", "Heat", "lava"),
];
const WATER: &[Prop] = &[
    prop(
        "water.count",
        "Particles",
        "particles",
        "Along each axis",
        Vector(1.0, 40.0, 1.0, "", 3),
    ),
    prop(
        "water.spacing",
        "Spacing",
        "ruler",
        "Between two particles",
        Slider(0.02, 0.5, 0.005, M),
    ),
    prop(
        "water.density",
        "Density",
        "mass",
        "Water has 1000",
        Slider(100.0, 5000.0, 10.0, "kg/m³"),
    ),
    prop(
        "water.drops",
        "As drops",
        "particles",
        "Shows its particles instead of its surface",
        Toggle,
    ),
    prop(
        "water.thickness",
        "Thickness",
        "honey",
        "Viscosity: water 0.001, oil 0.08, honey 10",
        Control::Number(0.0, 100_000.0, 0.001, "Pa·s"),
    ),
    prop(
        "water.yield_stress",
        "Holds",
        "pin",
        "Below this stress it stands like a solid: ketchup 20",
        Control::Number(0.0, 100_000.0, 1.0, "Pa"),
    ),
    prop(
        "water.power",
        "Stirred",
        "speed",
        "Below 1 it gets thinner when it is stirred, above 1 thicker",
        Slider(0.1, 3.0, 0.01, ""),
    ),
    prop(
        "water.grip",
        "Sticks",
        "friction",
        "0 slides along walls, 1 holds on to them",
        PART,
    ),
    prop(
        "water.viscosity",
        "Calms",
        "damping",
        "Share of small whirls that it loses in each substep",
        Slider(0.0, 1.0, 0.005, ""),
    ),
    prop(
        "water.temperature",
        "At first",
        "lava",
        "",
        Control::Number(-50.0, 3000.0, 10.0, "°C"),
    ),
    prop(
        "water.decade",
        "Stiffens",
        "damping",
        "So much colder makes it ten times as thick, 0 for never",
        Control::Number(0.0, 1000.0, 5.0, "°C"),
    ),
    prop(
        "water.cooling",
        "Cools",
        "wind",
        "Share of its heat that the surface loses in a second",
        Slider(0.0, 5.0, 0.01, "1/s"),
    ),
];
const SPRING: &[Prop] = &[
    prop(
        "spring.length",
        "Length",
        "ruler",
        "At rest",
        Slider(0.05, 20.0, 0.01, M),
    ),
    prop(
        "spring.stiffness",
        "Stiffness",
        "spring",
        "",
        Slider(0.1, 100_000.0, 1.0, "N/m"),
    ),
    prop(
        "spring.damping",
        "Damping",
        "damping",
        "",
        Slider(0.0, 1000.0, 0.1, "N·s/m"),
    ),
    prop(
        "spring.bob",
        "Weight",
        "sphere",
        "Radius of the ball that hangs on it",
        Slider(0.02, 5.0, 0.01, M),
    ),
    prop("spring.snapped", "Snapped", "cut", "", Toggle),
];
const STYLES: Options = &[
    ("rope", "Rope", "rope"),
    ("chain", "Chain", "chain"),
    ("rod", "Rod", "rod"),
];
const ROPE: &[Prop] = &[
    prop("rope.style", "Kind", "rope", "", Control::Choice(STYLES)),
    prop("rope.segments", "Links", "link", "", Count(1, 80)),
    prop(
        "rope.length",
        "Length",
        "ruler",
        "",
        Slider(0.05, 50.0, 0.01, M),
    ),
    prop(
        "rope.radius",
        "Radius",
        "ruler",
        "",
        Slider(0.005, 1.0, 0.005, M),
    ),
    prop("rope.hangs", "Fixed at the top", "pin", "", Toggle),
];
const CAMERA: &[Prop] = &[
    prop(
        "camera.fov",
        "Field of view",
        "camera",
        "From top to bottom",
        Slider(5.0, 120.0, 1.0, "°"),
    ),
    prop(
        "camera.target",
        "Looks at",
        "focus",
        "",
        Vector(-FAR, FAR, 0.01, M, 3),
    ),
    prop(
        "camera.active",
        "In use",
        "eye",
        "The view starts here",
        Toggle,
    ),
    prop(
        "camera.depth",
        "Depth",
        "ruler",
        "How far it measures distances, for SLAM. 0 for a plain camera",
        Slider(0.0, 40.0, 0.5, M),
    ),
];
const CHASSIS: Options = &[("car", "Car", "car"), ("rover", "Robot", "rover")];
const DRIVES: Options = &[
    ("explore", "Explore", "focus"),
    ("path", "Path", "path"),
    ("stop", "Stand", "stop"),
];
pub const VEHICLE: &[Prop] = &[
    prop(
        "vehicle.chassis",
        "Kind",
        "car",
        "",
        Control::Choice(CHASSIS),
    ),
    prop(
        "vehicle.size",
        "Size",
        "ruler",
        "Length, height and width",
        Vector(0.05, 50.0, 0.01, M, 3),
    ),
    prop(
        "vehicle.wheel",
        "Wheels",
        "circle",
        "Radius",
        Slider(0.02, 5.0, 0.01, M),
    ),
];
pub const DRIVE: Prop = prop(
    "vehicle.drive",
    "Drives",
    "marker",
    "Explore goes where there is room",
    Control::Choice(DRIVES),
);
pub const ROUTE: Prop = prop(
    "vehicle.path",
    "Path",
    "path",
    "Move its points to change the way",
    Control::Path,
);
pub const PACE: &[Prop] = &[
    prop(
        "vehicle.speed",
        "Speed",
        "speed",
        "",
        Slider(0.0, 20.0, 0.05, "m/s"),
    ),
    prop(
        "vehicle.turning",
        "Turning",
        "rotate",
        "How fast it turns at most",
        Slider(5.0, 360.0, 1.0, "°/s"),
    ),
];
const DRIVES_BY: &[Prop] = &[DRIVE, ROUTE, PACE[0], PACE[1]];
const LIDAR: &[Prop] = &[
    prop(
        "lidar.beams",
        "Beams",
        "lidar",
        "In one turn",
        Count(8, 720),
    ),
    prop(
        "lidar.channels",
        "Rings",
        "layers",
        "One above the other. SLAM uses the middle one",
        Count(1, 16),
    ),
    prop(
        "lidar.fov",
        "Angle",
        "rotate",
        "Its middle is straight ahead",
        Slider(10.0, 360.0, 1.0, "°"),
    ),
    prop(
        "lidar.vertical",
        "Up & down",
        "swap",
        "Angle from the lowest ring to the highest",
        Slider(0.0, 90.0, 1.0, "°"),
    ),
    prop(
        "lidar.range",
        "Range",
        "ruler",
        "",
        Slider(0.5, 100.0, 0.5, M),
    ),
    prop(
        "lidar.rate",
        "Rate",
        "clock",
        "Turns per second",
        Slider(1.0, 30.0, 1.0, "Hz"),
    ),
    prop(
        "lidar.noise",
        "Error",
        "dice",
        "Typical error of a distance",
        Slider(0.0, 0.3, 0.005, M),
    ),
    prop("lidar.points", "Show points", "dots", "", Toggle),
];
const SENSORS: Options = &[("lidar", "LiDAR", "lidar"), ("camera", "Camera", "camera")];
const AGAINST: Options = &[
    ("wheels", "Wheels", "circle"),
    ("matching", "Walls", "wall"),
    ("loops", "Loops", "loop"),
];
const SLAM: &[Prop] = &[
    prop(
        "slam.method",
        "Trusts",
        "slam",
        "Its wheels, also the walls it sees, or also places that it knows",
        Control::Choice(AGAINST),
    ),
    prop(
        "slam.sensor",
        "Sees with",
        "eye",
        "Without one of this kind it takes the other",
        Control::Choice(SENSORS),
    ),
    prop(
        "slam.wheel_error",
        "Wheel error",
        "dice",
        "Share of each motion that the wheels get wrong",
        Slider(0.0, 0.3, 0.01, ""),
    ),
    prop(
        "slam.cell",
        "Cell",
        "grid",
        "Side of a cell of the map",
        Slider(0.05, 0.5, 0.01, M),
    ),
    prop(
        "slam.key_distance",
        "Keep every",
        "marker",
        "Way between two scans that it keeps",
        Slider(0.2, 5.0, 0.1, M),
    ),
    prop(
        "slam.loop_radius",
        "Looks around",
        "loop",
        "Known places within this distance are tried",
        Slider(0.5, 10.0, 0.1, M),
    ),
    prop("slam.map", "Show map", "slam", "", Toggle),
    prop(
        "slam.ways",
        "Show ways",
        "path",
        "Green: true. Red: what the wheels say. Blue: what the robot thinks",
        Toggle,
    ),
];
const FIGURE: &[Prop] = &[
    prop(
        "figure.arm",
        "Arm muscles",
        "energy",
        "How far the arms bend",
        Slider(-1.0, 1.0, 0.01, ""),
    ),
    prop(
        "figure.leg",
        "Leg muscles",
        "energy",
        "How far the legs bend",
        Slider(-1.0, 1.0, 0.01, ""),
    ),
    prop(
        "figure.stiffness",
        "Strength",
        "energy",
        "Stronger muscles bend further",
        Slider(4.0, 120.0, 1.0, ""),
    ),
];
const ROBOT: &[Prop] = &[
    prop(
        "robot.ik",
        "Follow the path",
        "robot",
        "The gripper goes from point to point",
        Toggle,
    ),
    prop(
        "robot.path_speed",
        "Speed",
        "speed",
        "Points per second",
        Slider(0.0, 5.0, 0.01, "1/s"),
    ),
    prop(
        "robot.waypoints",
        "Path",
        "marker",
        "Points in the world, as [[x, y, z], …]",
        Control::Points,
    ),
];
const CURVES: Options = &[
    ("straight", "Straight", "line"),
    ("smooth", "Smooth", "path"),
    ("loose", "Loose", "curve-bell"),
];
const PATH: &[Prop] = &[
    prop(
        "path.curve",
        "Curve",
        "path",
        "Smooth goes through the points, loose goes near them",
        Control::Choice(CURVES),
    ),
    prop("path.closed", "Closed", "loop", "", Toggle),
    prop(
        "path.points",
        "Points",
        "marker",
        "Seen from the place of the path, as [[x, y, z], …]",
        Control::Points,
    ),
];
pub const FOLLOWED: Prop = prop(
    "follow.path",
    "Path",
    "path",
    "It moves along this path and pushes what is in its way",
    Control::Path,
);
pub const FOLLOW: &[Prop] = &[
    prop(
        "follow.speed",
        "Speed",
        "speed",
        "Below 0 it goes the other way",
        Slider(-20.0, 20.0, 0.05, "m/s"),
    ),
    prop(
        "follow.start",
        "Start",
        "start",
        "Share of the path. Dragging the object changes it too",
        PART,
    ),
    prop(
        "follow.height",
        "Height",
        "ruler",
        "Above the path",
        Control::Number(-100.0, 100.0, 0.05, M),
    ),
    prop(
        "follow.turn",
        "Look ahead",
        "rotate",
        "Turns with the path",
        Toggle,
    ),
    prop(
        "follow.back",
        "There and back",
        "swap",
        "At the end of an open path",
        Toggle,
    ),
];
const LAMPS: Options = &[
    ("sun", "Sun", "sun"),
    ("point", "Point", "point"),
    ("spot", "Spot", "spot"),
];
const SUN: &[Prop] = &[
    prop("light.kind", "Kind", "light", "", Control::Choice(LAMPS)),
    prop("light.color", "Color", "palette", "", Color),
    prop(
        "light.intensity",
        "Strength",
        "sun",
        "",
        Slider(0.0, 50.0, 0.05, "lx"),
    ),
    prop("light.shadow", "Shadow", "shadow", "", Toggle),
];
const POINT: &[Prop] = &[
    prop("light.kind", "Kind", "light", "", Control::Choice(LAMPS)),
    prop("light.color", "Color", "palette", "", Color),
    prop(
        "light.intensity",
        "Strength",
        "point",
        "",
        Slider(0.0, 2000.0, 1.0, "cd"),
    ),
    prop(
        "light.range",
        "Range",
        "ruler",
        "Where it ends, 0 for no end",
        Slider(0.0, 200.0, 0.1, M),
    ),
];
const SPOT: &[Prop] = &[
    prop("light.kind", "Kind", "light", "", Control::Choice(LAMPS)),
    prop("light.color", "Color", "palette", "", Color),
    prop(
        "light.intensity",
        "Strength",
        "spot",
        "",
        Slider(0.0, 2000.0, 1.0, "cd"),
    ),
    prop(
        "light.range",
        "Range",
        "ruler",
        "Where it ends, 0 for no end",
        Slider(0.0, 200.0, 0.1, M),
    ),
    prop(
        "light.angle",
        "Angle",
        "cone",
        "Half of the cone",
        Slider(1.0, 85.0, 0.5, "°"),
    ),
    prop(
        "light.blend",
        "Soft edge",
        "cone",
        "",
        Slider(0.0, 1.0, 0.01, ""),
    ),
    prop("light.shadow", "Shadow", "shadow", "", Toggle),
];
const HAZES: Options = &[("cloud", "Cloud", "cloud"), ("fog", "Fog", "fog")];
const CLOUD: &[Prop] = &[
    prop("cloud.kind", "Kind", "cloud", "", Control::Choice(HAZES)),
    prop("cloud.size", "Size", "ruler", "", SIZE),
    prop("cloud.color", "Color", "palette", "", Color),
    prop(
        "cloud.density",
        "Density",
        "fluid",
        "Light that is lost per meter",
        Slider(0.0, 40.0, 0.01, "/m"),
    ),
    prop("cloud.cover", "Coverage", "layers", "", PART),
    prop(
        "cloud.scale",
        "Pattern",
        "noise",
        "Width of the pattern",
        Slider(0.1, 200.0, 0.1, M),
    ),
    prop(
        "cloud.softness",
        "Softness",
        "smooth",
        "Of the border",
        PART,
    ),
    prop(
        "cloud.forward",
        "Forward",
        "sun",
        "How bright it is in front of a light",
        Slider(0.0, 0.95, 0.01, ""),
    ),
    prop(
        "cloud.wind",
        "Wind",
        "wind",
        "Moves the pattern while the simulation runs",
        Vector(-50.0, 50.0, 0.1, "m/s", 3),
    ),
    prop(
        "cloud.steps",
        "Steps",
        "layers",
        "More are finer and slower",
        Count(8, 128),
    ),
];
const DECAL: &[Prop] = &[
    prop("decal.picture", "Picture", "image", "", Texture),
    prop(
        "decal.size",
        "Size",
        "ruler",
        "",
        Slider(0.01, 20.0, 0.01, M),
    ),
    prop(
        "decal.depth",
        "Reach",
        "ruler",
        "How far it follows a bent surface",
        Slider(0.01, 10.0, 0.01, M),
    ),
    prop(
        "decal.wide",
        "On neighbors",
        "group",
        "Also on the other bodies that its box touches",
        Toggle,
    ),
    prop(
        "decal.layer",
        "Layer",
        "layers",
        "Higher ones cover lower ones",
        Count(0, 20),
    ),
];
const JOINT_KINDS: Options = &[
    ("ball", "Ball", "ball"),
    ("hinge", "Hinge", "hinge"),
    ("weld", "Weld", "weld"),
    ("motor", "Motor", "motor"),
    ("spring", "Spring", "spring"),
];
const JOINT: Prop = prop(
    "joint.kind",
    "Kind",
    "joint",
    "",
    Control::Choice(JOINT_KINDS),
);
const AXIS: Prop = prop(
    "joint.axis",
    "Axis",
    "axes",
    "In the coordinates of the joint",
    Vector(-1.0, 1.0, 0.01, "", 3),
);
const BREAKS: Prop = prop(
    "joint.breaks",
    "Breaks at",
    "fracture",
    "Force, 0 for never",
    Slider(0.0, 100_000.0, 1.0, "N"),
);
const SNAPPED: Prop = prop("joint.snapped", "Snapped", "cut", "", Toggle);
const BALL_JOINT: &[Prop] = &[JOINT, SNAPPED];
const WELD_JOINT: &[Prop] = &[JOINT, BREAKS, SNAPPED];
const HINGE_JOINT: &[Prop] = &[
    JOINT,
    AXIS,
    prop("joint.limited", "Limits", "lock", "", Toggle),
    prop(
        "joint.low",
        "From",
        "rotate",
        "",
        Slider(-180.0, 180.0, 1.0, "°"),
    ),
    prop(
        "joint.high",
        "To",
        "rotate",
        "",
        Slider(-180.0, 180.0, 1.0, "°"),
    ),
    BREAKS,
    SNAPPED,
];
const MOTOR_JOINT: &[Prop] = &[
    JOINT,
    AXIS,
    prop(
        "joint.speed",
        "Speed",
        "speed",
        "",
        Slider(-3600.0, 3600.0, 1.0, "°/s"),
    ),
    prop(
        "joint.torque",
        "Torque",
        "motor",
        "The most it can give",
        Slider(0.0, 100_000.0, 1.0, "N·m"),
    ),
    BREAKS,
    SNAPPED,
];
const SPRING_JOINT: &[Prop] = &[
    JOINT,
    prop(
        "joint.stiffness",
        "Stiffness",
        "spring",
        "",
        Slider(0.1, 100_000.0, 1.0, "N/m"),
    ),
    prop(
        "joint.damping",
        "Damping",
        "damping",
        "",
        Slider(0.0, 1000.0, 0.1, "N·s/m"),
    ),
    SNAPPED,
];

/// What only this kind of object has.
pub fn of_kind(kind: &Kind) -> &'static [Prop] {
    match kind {
        Kind::Group | Kind::Mesh => &[],
        Kind::Ground { .. } => GROUND,
        Kind::Terrain { .. } => TERRAIN,
        Kind::Box { .. } | Kind::Ramp { .. } => BOX,
        Kind::Sphere { .. } => SPHERE,
        Kind::Capsule { .. } | Kind::Cylinder { .. } | Kind::Cone { .. } => ROUND,
        Kind::Torus { .. } => TORUS,
        Kind::Stairs { .. } => STAIRS,
        Kind::Arch { .. } | Kind::Bracket { .. } => ARCH,
        Kind::Gear { .. } => GEAR,
        Kind::Table { .. } => TABLE,
        Kind::Voxel { .. } => VOXEL,
        Kind::Prism { .. } => PRISM,
        Kind::Tube { .. } => TUBE,
        Kind::Rounded { .. } => ROUNDED,
        Kind::Superquad { .. } => SUPERQUAD,
        Kind::Platonic { .. } => PLATONIC,
        Kind::Helix { .. } => HELIX,
        Kind::Knot { .. } => KNOT,
        Kind::Text { .. } => TEXT,
        Kind::Sheet { .. } => SHEET,
        Kind::Water { .. } => WATER,
        Kind::Spring { .. } => SPRING,
        Kind::Rope { .. } => ROPE,
        Kind::Camera { .. } => CAMERA,
        Kind::Cloud { .. } => CLOUD,
        Kind::Figure { .. } => FIGURE,
        Kind::Robot { .. } => ROBOT,
        Kind::Path { .. } => PATH,
        Kind::Vehicle { .. } => VEHICLE,
        Kind::Lidar { .. } => LIDAR,
        Kind::Slam { .. } => SLAM,
        Kind::Decal { .. } => DECAL,
        Kind::Light { lamp, .. } => match lamp {
            Lamp::Sun => SUN,
            Lamp::Point => POINT,
            Lamp::Spot => SPOT,
        },
        Kind::Joint { joint, .. } => match joint {
            Joined::Ball => BALL_JOINT,
            Joined::Hinge => HINGE_JOINT,
            Joined::Weld => WELD_JOINT,
            Joined::Motor => MOTOR_JOINT,
            Joined::Spring => SPRING_JOINT,
        },
    }
}

const PART: Control = Slider(0.0, 1.0, 0.01, "");

pub const SURFACE: &[Prop] = &[
    prop("material.color", "Color", "palette", "", Color),
    prop(
        "material.roughness",
        "Roughness",
        "material",
        "0 for a mirror, 1 for chalk",
        PART,
    ),
    prop("material.metal", "Metal", "metal", "", PART),
    prop(
        "material.coat",
        "Clear coat",
        "shell",
        "A thin layer of varnish",
        PART,
    ),
    prop(
        "material.coat_roughness",
        "Coat roughness",
        "shell",
        "",
        PART,
    ),
    prop("material.opacity", "Opacity", "eye", "", PART),
    prop(
        "material.glow",
        "Glow",
        "light",
        "Light that it sends out",
        Slider(0.0, 50.0, 0.1, "×"),
    ),
    prop("material.glow_color", "Glow color", "palette", "", Color),
];
pub const SHADING: Prop = prop(
    "material.shading",
    "Shading",
    "render",
    "Of this object only",
    Control::Choice(OWN_SHADINGS),
);
pub const PICTURE: &[Prop] = &[
    prop("material.texture", "Texture", "texture", "", Texture),
    prop(
        "uv.repeat",
        "Repeat",
        "grid",
        "",
        Slider(0.01, 50.0, 0.01, "×"),
    ),
    prop(
        "material.bump",
        "Bumps",
        "noise",
        "Strength of the normal map",
        Slider(0.0, 4.0, 0.01, "×"),
    ),
];
pub const GLASS: &[Prop] = &[
    prop(
        "material.glass",
        "Glass",
        "cube",
        "Share of the light that goes through",
        PART,
    ),
    prop(
        "material.ior",
        "Refraction",
        "light",
        "Water 1.33, glass 1.5, diamond 2.4",
        Slider(1.0, 3.0, 0.01, ""),
    ),
    prop(
        "material.clear",
        "Depth of color",
        "water",
        "Way through it that gives light the color, 0 for any way",
        Slider(0.0, 20.0, 0.01, M),
    ),
];

const UV_METHODS: Options = &[
    ("own", "Of the shape", "mesh"),
    ("charts", "Unwrap", "uv"),
    ("box", "Box", "cube"),
    ("planar", "Planar", "rectangle"),
    ("cylinder", "Cylinder", "cylinder"),
    ("sphere", "Sphere", "sphere"),
];
pub const UV: &[Prop] = &[
    prop(
        "uv.method",
        "Method",
        "uv",
        "How the picture lies on the surface",
        Control::Choice(UV_METHODS),
    ),
    prop(
        "uv.repeat",
        "Repeat",
        "grid",
        "",
        Slider(0.01, 50.0, 0.01, "×"),
    ),
    prop(
        "uv.angle",
        "Bend",
        "edge",
        "Charts end at sharper bends",
        Slider(10.0, 89.0, 1.0, "°"),
    ),
    prop(
        "uv.padding",
        "Gap",
        "ruler",
        "Between two charts",
        Slider(0.0, 0.1, 0.001, ""),
    ),
];
pub const SMOOTH: &[Prop] = &[prop(
    "uv.smooth",
    "Smooth edges",
    "smooth",
    "Flatter edges than this look round",
    Slider(0.0, 180.0, 1.0, "°"),
)];

const MOTIONS: Options = &[
    ("dynamic", "Moves", "physics"),
    ("static", "Fixed", "pin"),
    ("kinematic", "Driven", "speed"),
    ("soft", "Soft", "soft"),
];
const MAGNETIC: Options = &[
    ("none", "No", "minus"),
    ("magnet", "Magnet", "magnet"),
    ("iron", "Iron", "iron"),
];
const POLES: Options = &[
    ("right", "Right", "axes"),
    ("left", "Left", "axes"),
    ("up", "Up", "axes"),
    ("down", "Down", "axes"),
    ("front", "Front", "axes"),
    ("back", "Back", "axes"),
];
pub const MAGNET: Prop = prop(
    "physics.magnet",
    "Magnetic",
    "magnet",
    "Magnets pull at each other and at iron",
    Control::Choice(MAGNETIC),
);
pub const POLED: &[Prop] = &[
    prop(
        "physics.pull",
        "Pull",
        "energy",
        "How firmly it holds on to a thick plate of iron. 10 N carry 1 kg",
        Control::Number(0.0, 100_000.0, 1.0, "N"),
    ),
    prop(
        "physics.north",
        "North pole",
        "north",
        "The side with the north pole, before the object is turned",
        Control::Choice(POLES),
    ),
];
pub const MOTION: Prop = prop(
    "physics.motion",
    "Motion",
    "pin",
    "Driven bodies keep their speed, whatever is in the way",
    Control::Choice(MOTIONS),
);
pub const BY_DENSITY: Prop = prop(
    "physics.by_density",
    "Mass from density",
    "mass",
    "",
    Toggle,
);
pub const MASS: Prop = prop(
    "physics.mass",
    "Mass",
    "mass",
    "",
    Num(0.001, 100_000.0, 0.1, "kg"),
);
pub const DENSITY: Prop = prop(
    "physics.density",
    "Density",
    "mass",
    "Wood 700, steel 7800",
    Num(1.0, 30_000.0, 10.0, "kg/m³"),
);
pub const TOUCH: &[Prop] = &[
    prop(
        "physics.friction",
        "Friction",
        "friction",
        "Ice 0.03, rubber 1",
        Slider(0.0, 2.0, 0.01, ""),
    ),
    prop(
        "physics.rolling",
        "Rolling friction",
        "friction",
        "Times that of the world",
        Slider(0.0, 20.0, 0.1, "×"),
    ),
    prop("physics.bounce", "Bounce", "bounce", "", PART),
];
pub const DIRECTIONAL: Prop = prop(
    "physics.directional",
    "One-way friction",
    "friction",
    "Like the hairs of a brush",
    Toggle,
);
pub const WAYS: &[Prop] = &[
    prop(
        "physics.forward",
        "Forward",
        "friction",
        "Along its own X axis",
        Slider(0.0, 2.0, 0.01, ""),
    ),
    prop(
        "physics.backward",
        "Backward",
        "friction",
        "Against its own X axis",
        Slider(0.0, 2.0, 0.01, ""),
    ),
];
pub const FORCES: &[Prop] = &[
    prop(
        "physics.gravity",
        "Gravity",
        "gravity",
        "0 to float, below 0 to rise",
        Slider(-2.0, 5.0, 0.05, "×"),
    ),
    prop(
        "physics.damping",
        "Damping",
        "damping",
        "Slows it down, like air",
        Slider(0.0, 20.0, 0.01, "1/s"),
    ),
    prop(
        "physics.spin_damping",
        "Spin damping",
        "damping",
        "",
        Slider(0.0, 20.0, 0.01, "1/s"),
    ),
];
pub const START: &[Prop] = &[
    prop(
        "physics.velocity",
        "Speed",
        "velocity",
        "",
        Vector(-200.0, 200.0, 0.1, "m/s", 3),
    ),
    prop(
        "physics.spin",
        "Spin",
        "rotate",
        "",
        Vector(-7200.0, 7200.0, 1.0, "°/s", 3),
    ),
    prop(
        "physics.asleep",
        "Starts asleep",
        "moon",
        "Waits until something touches it",
        Toggle,
    ),
];
const COLLIDES: Options = &[
    ("all", "All layers", "layers"),
    ("others", "Other layers", "layers"),
    ("same", "Its own layer", "layers"),
    ("none", "Nothing", "eye-off"),
];
pub const LAYERS: &[Prop] = &[
    prop("physics.layer", "Layer", "layers", "", Count(0, 15)),
    prop(
        "physics.collides",
        "Collides with",
        "contact",
        "With nothing, it passes through everything and falls through the floor. Joints and gravity stay",
        Control::Choice(COLLIDES),
    ),
];
pub const FRAGILE: Prop = prop(
    "physics.breaks",
    "Breaks",
    "fracture",
    "A hard hit breaks it while the simulation runs",
    Toggle,
);
pub const SHARDS: &[Prop] = &[
    prop(
        "physics.strength",
        "Strength",
        "shell",
        "Speed of a hit that it withstands. A fall from 1 m ends at 4.4 m/s",
        Slider(0.1, 50.0, 0.1, "m/s"),
    ),
    prop("physics.pieces", "Pieces", "fracture", "", Count(2, 48)),
];
pub const WEAR: Prop = prop(
    "physics.wear",
    "Wears off",
    "wear",
    "Friction takes the paint away",
    Toggle,
);
pub const WEARS: &[Prop] = &[
    prop(
        "physics.hardness",
        "Hardness",
        "wear",
        "Plastic 0.2, steel 2",
        Slider(0.01, 20.0, 0.01, "GPa"),
    ),
    prop(
        "physics.wear_rate",
        "Rate",
        "speed",
        "Sped up, because real wear takes hours",
        Slider(0.0, 100.0, 0.1, "×"),
    ),
    prop(
        "physics.paint",
        "Paint",
        "paint",
        "Thickness",
        Slider(0.0, 200.0, 1.0, "µm"),
    ),
    prop(
        "physics.peaks",
        "Peaks",
        "noise",
        "Height of the bumps that touch first",
        Slider(0.1, 100.0, 0.1, "µm"),
    ),
];
pub const SOFT: &[Prop] = &[
    prop(
        "soft.detail",
        "Detail",
        "tetra",
        "Tetrahedra along the longest side",
        Count(1, 24),
    ),
    prop(
        "soft.young",
        "Stiffness",
        "soft",
        "Jelly 10⁴, rubber 10⁶",
        Num(100.0, 1e8, 1000.0, "Pa"),
    ),
    prop(
        "soft.poisson",
        "Keeps its volume",
        "cube",
        "Poisson ratio",
        Slider(0.0, 0.49, 0.01, ""),
    ),
    prop(
        "soft.density",
        "Density",
        "mass",
        "",
        Num(1.0, 30_000.0, 10.0, "kg/m³"),
    ),
    prop(
        "soft.damping",
        "Damping",
        "damping",
        "",
        Slider(0.0, 20.0, 0.01, "1/s"),
    ),
    prop(
        "soft.drag",
        "Air drag",
        "damping",
        "The air slows down what moves across its surface. A flat sheet glides, one on its edge does not",
        Slider(0.0, 5.0, 0.01, "1/s"),
    ),
    prop(
        "soft.self_collision",
        "Feels itself",
        "contact",
        "Slower",
        Toggle,
    ),
];

const SOLVERS: Options = &[
    ("soft-step", "Soft step", "physics"),
    ("xpbd", "XPBD", "physics"),
    ("avbd", "AVBD", "physics"),
];
const SOFT_SOLVERS: Options = &[
    ("vbd", "VBD", "soft"),
    ("xpbd", "XPBD", "soft"),
    ("neural", "Neural", "soft"),
];
const JOINT_SOLVERS: Options = &[
    ("direct", "All at once", "joint"),
    ("pgs", "Gauss-Seidel", "joint"),
    ("cg", "Conjugate gradient", "joint"),
];

/// Id, label, icon and settings of the sections of a tab.
pub type Section = (&'static str, &'static str, &'static str, &'static [Prop]);

pub const WORLD: &[Section] = &[
    (
        "time",
        "Time and forces",
        "gravity",
        &[
            prop(
                "world.gravity",
                "Gravity",
                "gravity",
                "",
                Vector(-100.0, 100.0, 0.1, "m/s²", 3),
            ),
            prop(
                "world.rate",
                "Steps",
                "clock",
                "",
                Slider(20.0, 480.0, 1.0, "1/s"),
            ),
            prop(
                "world.damping",
                "Air",
                "wind",
                "Slows down everything",
                Slider(0.0, 10.0, 0.01, "1/s"),
            ),
            prop(
                "world.flat",
                "Stay in the plane",
                "rectangle",
                "Nothing moves along Z",
                Toggle,
            ),
        ],
    ),
    (
        "contact",
        "Contact",
        "contact",
        &[
            prop(
                "world.friction",
                "Friction",
                "friction",
                "Times that of each pair",
                Slider(0.0, 4.0, 0.01, "×"),
            ),
            prop("world.rolling", "Rolling friction", "friction", "", PART),
            prop("world.bounce", "Least bounce", "bounce", "", PART),
            prop(
                "world.margin",
                "Margin",
                "ruler",
                "Contacts start this early",
                Slider(0.0, 0.1, 0.001, M),
            ),
            prop(
                "world.max_push",
                "Largest push",
                "ruler",
                "Per substep, 0 for no limit",
                PART,
            ),
            prop(
                "world.sleep",
                "Sleep below",
                "moon",
                "0 to stay awake",
                Slider(0.0, 1.0, 0.01, "m/s"),
            ),
        ],
    ),
    (
        "solver",
        "Solver",
        "physics",
        &[
            prop(
                "world.solver",
                "Rigid bodies",
                "physics",
                "",
                Control::Choice(SOLVERS),
            ),
            prop("world.substeps", "Substeps", "step", "", Count(1, 60)),
            prop(
                "world.iterations",
                "Iterations",
                "replay",
                "",
                Count(1, 100),
            ),
            prop(
                "world.relax",
                "Relax",
                "replay",
                "Rounds that take out added speed",
                Count(0, 10),
            ),
            prop(
                "world.warm_start",
                "Warm start",
                "energy",
                "Share of the last impulses",
                PART,
            ),
            prop(
                "world.over_relax",
                "Over-relax",
                "energy",
                "",
                Slider(0.1, 1.9, 0.01, ""),
            ),
            prop(
                "world.post_stabilize",
                "Stabilize after",
                "check",
                "",
                Toggle,
            ),
            prop(
                "world.accelerate",
                "Accelerate",
                "speed",
                "Chebyshev, for XPBD",
                Toggle,
            ),
            prop(
                "world.rho",
                "Spectral radius",
                "speed",
                "For the acceleration",
                Slider(0.0, 0.99, 0.01, ""),
            ),
            prop(
                "world.penalty",
                "Stiffness",
                "spring",
                "Of contacts, where AVBD starts",
                Num(1.0, 1e9, 1000.0, "N/m"),
            ),
        ],
    ),
    (
        "others",
        "Joints and soft bodies",
        "joint",
        &[
            prop(
                "world.joint_solver",
                "Joints",
                "joint",
                "All at once keeps a chain with a heavy load tight",
                Control::Choice(JOINT_SOLVERS),
            ),
            prop(
                "world.cg_iterations",
                "Gradient steps",
                "replay",
                "",
                Count(1, 500),
            ),
            prop(
                "world.joint_gamma",
                "Joint stabilization",
                "joint",
                "",
                PART,
            ),
            prop(
                "world.soft_solver",
                "Soft bodies",
                "soft",
                "",
                Control::Choice(SOFT_SOLVERS),
            ),
        ],
    ),
];

/// The first one is only for objects.
const OWN_SHADINGS: Options = &[
    ("scene", "As the scene", "world"),
    ("pbr", "Realistic", "material"),
    ("matte", "Matte", "material"),
    ("phong", "Phong", "sphere"),
    ("toon", "Toon", "palette"),
    ("gooch", "Gooch", "gear"),
    ("hatching", "Hatching", "pencil"),
    ("ink", "Watercolor", "paint"),
    ("halftone", "Halftone", "dots"),
    ("blueprint", "Blueprint", "grid"),
    ("xray", "X-ray", "shell"),
    ("clay", "Clay", "sphere"),
    ("flat", "Flat", "face"),
    ("albedo", "Color", "palette"),
    ("normals", "Normals", "axes"),
    ("depth", "Depth", "layers"),
    ("roughness", "Roughness", "noise"),
    ("metallic", "Metal", "metal"),
    ("uv", "UV", "uv"),
    ("id", "Objects", "select"),
    ("environment", "Reflection", "sky"),
];
const SHADINGS: Options = OWN_SHADINGS.split_at(1).1;
const TONES: Options = &[
    ("aces", "ACES", "film"),
    ("agx", "AgX", "film"),
    ("neutral", "Neutral", "film"),
    ("reinhard", "Reinhard", "film"),
    ("linear", "Linear", "film"),
];

pub const RENDER: &[Section] = &[
    (
        "picture",
        "Picture",
        "render",
        &[
            prop(
                "render.shading",
                "Shading",
                "render",
                "",
                Control::Choice(SHADINGS),
            ),
            prop(
                "render.tone_map",
                "Tone mapping",
                "film",
                "How bright light fits on the screen",
                Control::Choice(TONES),
            ),
            prop(
                "render.exposure",
                "Exposure",
                "sun",
                "",
                Slider(-8.0, 8.0, 0.1, "EV"),
            ),
            prop("render.bloom", "Bloom", "star", "Bright spots glow", PART),
            prop(
                "render.pixel_art",
                "Pixel art",
                "grid",
                "Size of a pixel, 0 for off",
                Slider(0.0, 16.0, 1.0, "px"),
            ),
        ],
    ),
    (
        "depth",
        "Shadows",
        "shadow",
        &[
            prop("render.shadows", "Shadows", "shadow", "", Toggle),
            prop(
                "render.shadow_softness",
                "Softness",
                "shadow",
                "",
                Slider(0.0, 10.0, 0.1, ""),
            ),
            prop(
                "render.occlusion",
                "Corners",
                "cube",
                "Ambient occlusion",
                PART,
            ),
        ],
    ),
    (
        "helpers",
        "Helpers",
        "grid",
        &[
            prop("render.grid", "Grid", "grid", "", Toggle),
            prop(
                "render.grid_step",
                "Grid step",
                "ruler",
                "",
                Slider(0.05, 100.0, 0.05, M),
            ),
            prop("render.wireframe", "Wireframe", "wireframe", "", Toggle),
            prop(
                "render.multisample",
                "Multisampling",
                "edge",
                "Smooth edges, 4 samples",
                Toggle,
            ),
            prop(
                "render.fxaa",
                "FXAA",
                "edge",
                "Smooth edges in the finished picture",
                Toggle,
            ),
        ],
    ),
];

const INTEGRATORS: Options = &[
    ("path", "Path tracing", "light-path"),
    ("photons", "Photon mapping", "particles"),
    ("naive", "Without light sampling", "light-blind"),
    ("direct", "Direct light", "sun"),
    ("whitted", "Whitted", "light-mirror"),
    ("occlusion", "Occlusion", "shadow"),
];
const MIXINGS: Options = &[
    ("power", "Power heuristic", "union"),
    ("balance", "Balance heuristic", "union"),
    ("lights", "Only toward lamps", "light"),
    ("surfaces", "Only by chance", "dice"),
];
const SAMPLERS: Options = &[
    ("sobol", "Sobol", "grid"),
    ("blue_noise", "Blue noise", "dots"),
    ("random", "Random", "dice"),
];
const FILTERS: Options = &[
    ("gaussian", "Gaussian", "curve-bell"),
    ("tent", "Tent", "curve-tent"),
    ("box", "Box", "curve-box"),
];

/// Id, label and icon, then samples, bounces and caustics.
type Quality = (&'static str, &'static str, &'static str, [u32; 2], bool);
pub const QUALITIES: [Quality; 4] = [
    ("draft", "Draft", "clock", [32, 4], false),
    ("good", "Good", "check", [256, 8], false),
    ("fine", "Fine", "star", [1024, 12], false),
    ("glass", "Glass and water", "crystal", [2048, 16], true),
];

pub fn quality_of(doc: &Document) -> &'static str {
    let now = &doc.offline;
    let same = |q: &&Quality| (q.3, q.4) == ([now.samples, now.bounces], now.caustics);
    QUALITIES.iter().find(same).map_or("custom", |q| q.0)
}

fn set_quality(doc: &mut Document, value: &Value) -> Result<(), String> {
    if value == "custom" {
        return Ok(());
    }
    let found = QUALITIES.iter().find(|q| value == q.0);
    let Some(&(_, _, _, [samples, bounces], caustics)) = found else {
        let ids = QUALITIES.map(|q| q.0).join(", ");
        return Err(format!("offline.quality: {value} is not one of {ids}"));
    };
    let now = &mut doc.offline;
    (now.samples, now.bounces, now.caustics) = (samples, bounces, caustics);
    Ok(())
}

pub const OFFLINE: &[Section] = &[
    (
        "size",
        "Picture",
        "image",
        &[
            prop("offline.width", "Width", "ruler", "Pixels", Count(16, 4096)),
            prop(
                "offline.height",
                "Height",
                "ruler",
                "Pixels",
                Count(16, 4096),
            ),
            prop(
                "offline.samples",
                "Samples",
                "particles",
                "Per pixel",
                Count(1, 65_536),
            ),
            prop(
                "offline.transparent",
                "Without sky",
                "eye-off",
                "The background stays clear",
                Toggle,
            ),
        ],
    ),
    (
        "light",
        "Light",
        "light",
        &[
            prop(
                "offline.integrator",
                "Method",
                "light",
                "",
                Control::Choice(INTEGRATORS),
            ),
            prop(
                "offline.mixing",
                "Finds lamps",
                "union",
                "How random paths and rays to the lamps share the work",
                Control::Choice(MIXINGS),
            ),
            prop("offline.bounces", "Bounces", "bounce", "", Count(0, 64)),
            prop(
                "offline.photons",
                "Photons",
                "particles",
                "Per round of photon mapping, 0 for automatic",
                Count(0, 10_000_000),
            ),
            prop(
                "offline.gather",
                "First radius",
                "circle",
                "For photon mapping, 0 for automatic",
                Slider(0.0, 10.0, 0.001, M),
            ),
            prop(
                "offline.caustics",
                "Caustics",
                "water",
                "Light that glass and water gather on a floor. It needs many samples",
                Toggle,
            ),
            prop(
                "offline.reach",
                "Reach",
                "ruler",
                "For occlusion",
                Slider(0.01, 100.0, 0.01, M),
            ),
            prop(
                "offline.clamp",
                "Clamp",
                "sun",
                "Cuts off bright dots, 0 for never",
                Slider(0.0, 1000.0, 0.5, ""),
            ),
        ],
    ),
    (
        "noise",
        "Noise",
        "noise",
        &[
            prop(
                "offline.sampler",
                "Sampler",
                "noise",
                "",
                Control::Choice(SAMPLERS),
            ),
            prop(
                "offline.filter",
                "Filter",
                "smooth",
                "",
                Control::Choice(FILTERS),
            ),
            prop(
                "offline.noise",
                "Good enough",
                "check",
                "Noise at which a part of the picture stops early, 0 for never",
                Slider(0.0, 1.0, 0.001, ""),
            ),
            prop("offline.denoise", "Denoise", "smooth", "", Toggle),
            prop("offline.seed", "Seed", "dice", "", Count(0, 9999)),
        ],
    ),
    (
        "lens",
        "Lens",
        "camera",
        &[
            prop(
                "offline.aperture",
                "Aperture",
                "circle",
                "Radius, 0 for all sharp",
                Slider(0.0, 1.0, 0.001, M),
            ),
            prop(
                "offline.focus",
                "Focus",
                "focus",
                "Distance, 0 for the target",
                Slider(0.0, 1000.0, 0.1, M),
            ),
            prop(
                "offline.shutter",
                "Shutter",
                "clock",
                "Blurs what moves in this time",
                Slider(0.0, 10.0, 0.001, "s"),
            ),
        ],
    ),
];

pub const DEBUG: &[Section] = &[
    (
        "contact",
        "Contacts",
        "contact",
        &[
            prop(
                "debug.contacts",
                "Contacts",
                "contact",
                "Points and normals",
                Toggle,
            ),
            prop(
                "debug.forces",
                "Forces",
                "energy",
                "Arrows as long as the force",
                Toggle,
            ),
            prop(
                "debug.boxes",
                "Boxes",
                "box-bounds",
                "Box around each body",
                Toggle,
            ),
            prop(
                "debug.tree",
                "Tree of boxes",
                "tree",
                "What the broad phase uses",
                Toggle,
            ),
        ],
    ),
    (
        "bodies",
        "Bodies",
        "cube",
        &[
            prop(
                "debug.islands",
                "Islands",
                "island",
                "One color per group that touches",
                Toggle,
            ),
            prop(
                "debug.sleeping",
                "Asleep",
                "moon",
                "Bodies that rest get dark",
                Toggle,
            ),
            prop("debug.velocities", "Speeds", "velocity", "", Toggle),
            prop("debug.centers", "Centers of mass", "mass", "", Toggle),
            prop("debug.joints", "Joints", "joint", "", Toggle),
            prop(
                "debug.field",
                "Magnetic field",
                "magnet",
                "Lines from the north poles to the south poles",
                Toggle,
            ),
            prop(
                "debug.arrows",
                "Arrows",
                "ruler",
                "Length for 1 m/s or 100 N",
                Slider(0.01, 2.0, 0.01, M),
            ),
        ],
    ),
    (
        "shapes",
        "Shapes",
        "mesh",
        &[
            prop("debug.colliders", "Collision shapes", "shell", "", Toggle),
            prop("debug.tets", "Tetrahedra", "tetra", "", Toggle),
            prop("debug.seams", "UV seams", "uv", "", Toggle),
        ],
    ),
    (
        "liquids",
        "Liquids",
        "water",
        &[prop(
            "debug.fluid",
            "Drops show",
            "water",
            "Blue is little, red is much",
            Control::Choice(FLUID_VIEWS),
        )],
    ),
];

pub const SKY: &[Prop] = &[
    prop(
        "sky.strength",
        "Strength",
        "sun",
        "",
        Slider(0.0, 10.0, 0.01, "×"),
    ),
    prop(
        "sky.turn",
        "Turn",
        "rotate",
        "",
        Slider(-360.0, 360.0, 1.0, "°"),
    ),
    prop(
        "sky.sun",
        "Sun with shadow",
        "shadow",
        "The brightest spot is a light of its own",
        Toggle,
    ),
];
pub const BACKGROUND: &[Prop] = &[
    prop("sky.background", "Show the sky", "sky", "", Toggle),
    prop("sky.blur", "Blur", "smooth", "", PART),
    prop("sky.top", "Top", "palette", "Without the sky", Color),
    prop("sky.bottom", "Bottom", "palette", "Without the sky", Color),
];

fn all_of(sections: &'static [Section]) -> impl Iterator<Item = &'static Prop> {
    sections.iter().flat_map(|s| s.3)
}

/// Finds a setting of the scene.
fn scene_prop(path: &str) -> Result<&'static Prop, String> {
    let all = || {
        [WORLD, RENDER, OFFLINE, DEBUG]
            .into_iter()
            .flat_map(all_of)
            .chain(SKY)
            .chain(BACKGROUND)
    };
    all()
        .find(|p| p.path == path)
        .ok_or_else(|| unknown(path, all()))
}

/// Everything that can be set on this object, seen in the inspector or not.
fn node_props(node: &Node) -> impl Iterator<Item = &'static Prop> {
    const OTHERS: [&[Prop]; 19] = [
        &TRANSFORM,
        SURFACE,
        &[SHADING],
        PICTURE,
        GLASS,
        UV,
        SMOOTH,
        &[MOTION, BY_DENSITY, MASS, DENSITY],
        TOUCH,
        &[DIRECTIONAL, FRAGILE, WEAR, MAGNET],
        POLED,
        WAYS,
        FORCES,
        START,
        LAYERS,
        SHARDS,
        WEARS,
        &[FOLLOWED],
        FOLLOW,
    ];
    let own = of_kind(&node.kind).iter();
    let drives: &[Prop] = match node.kind {
        Kind::Vehicle { .. } => DRIVES_BY,
        _ => &[],
    };
    own.chain(drives)
        .chain(OTHERS.into_iter().flatten())
        .chain(SOFT)
}

fn unknown<'a>(path: &str, all: impl Iterator<Item = &'a Prop>) -> String {
    let start = path.split('.').next().unwrap_or_default();
    let mut known: Vec<&str> = all
        .map(|p| p.path)
        .filter(|p| p.split('.').next() == Some(start))
        .collect();
    known.dedup();
    if known.is_empty() {
        format!("There is no setting \"{path}\"")
    } else {
        format!("There is no setting \"{path}\", but {}", known.join(", "))
    }
}

/// The part of an object that the first word of a path names.
fn node_part(node: &Node, word: &str) -> Value {
    match word {
        "transform" => ToJson::to_json(&node.transform),
        "material" => ToJson::to_json(&node.material),
        "uv" => ToJson::to_json(&node.uv),
        "physics" => ToJson::to_json(&node.physics),
        "soft" => ToJson::to_json(&node.soft),
        "follow" => ToJson::to_json(&node.follow),
        _ => {
            // What was dug by hand can be large, and nothing here looks at it.
            let mut kind = node.kind.clone();
            super::land::take_hand(&mut kind);
            ToJson::to_json(&kind)
        }
    }
}

fn scene_part(doc: &Document, word: &str) -> Value {
    match word {
        "world" => ToJson::to_json(&doc.world),
        "render" => ToJson::to_json(&doc.render),
        "offline" => ToJson::to_json(&doc.offline),
        "debug" => ToJson::to_json(&doc.debug),
        _ => {
            // The picture can be large, and nothing here looks at it.
            let sky = super::document::SkyPart {
                picture: None,
                ..doc.sky.clone()
            };
            ToJson::to_json(&sky)
        }
    }
}

fn key_of(path: &str) -> (&str, &str) {
    path.split_once('.').unwrap_or((path, ""))
}

fn field(prop: &Prop, id: Option<u32>, value: Value, default: Option<Value>) -> Field {
    let mut field = Field {
        path: prop.path.into(),
        id,
        label: prop.label,
        icon: prop.icon,
        hint: prop.hint,
        value,
        default,
        ..Field::default()
    };
    let mut range = |kind, low, high, step, unit| {
        field.kind = kind;
        (field.min, field.max, field.step) = (Some(low), Some(high), Some(step));
        field.unit = unit;
    };
    match prop.control {
        Control::Slider(low, high, step, unit) => range("slider", low, high, step, unit),
        Control::Number(low, high, step, unit) => range("number", low, high, step, unit),
        Control::Count(low, high) => range("slider", low as f32, high as f32, 1.0, ""),
        Control::Vector(low, high, step, unit, _) => range("vector", low, high, step, unit),
        Control::Toggle => field.kind = "toggle",
        Control::Color => field.kind = "color",
        Control::Points => field.kind = "text",
        Control::Path => {
            field.kind = "choice";
            field.value = match &field.value {
                Value::Null => "none".into(),
                id => id.to_string().into(),
            };
            field.default = Some("none".into());
        }
        Control::Texture => field.kind = "texture",
        Control::Text => field.kind = "text",
        Control::Choice(options) => {
            field.kind = "choice";
            field.options = options
                .iter()
                .map(|(value, label, icon)| Choice {
                    value: (*value).into(),
                    label: (*label).into(),
                    icon,
                })
                .collect();
        }
    }
    if let (Control::Points, Value::Array(_)) = (prop.control, &field.value) {
        field.value = field.value.to_string().into();
    }
    field
}

pub struct Reader<'a> {
    node: Option<&'a Node>,
    doc: &'a Document,
    word: &'static str,
    now: Value,
    usual: Value,
}

impl<'a> Reader<'a> {
    pub fn new(doc: &'a Document, node: Option<&'a Node>) -> Self {
        Self {
            node,
            doc,
            word: "",
            now: Value::Null,
            usual: Value::Null,
        }
    }

    pub fn field(&mut self, prop: &Prop) -> Field {
        let (word, key) = {
            let (word, key) = prop.path.split_once('.').unwrap_or((prop.path, ""));
            (word, key)
        };
        if self.word != word {
            self.word = word;
            self.usual = usual(word);
            self.now = match self.node {
                Some(node) => node_part(node, word),
                None => scene_part(self.doc, word),
            };
        }
        let default = self.usual.get(key).cloned();
        let id = self.node.map(|n| n.id);
        let mut field = field(
            prop,
            id,
            self.now.get(key).cloned().unwrap_or_default(),
            default,
        );
        if let Control::Path = prop.control {
            let choice = |value: String, label: &str, icon| Choice {
                value,
                label: label.into(),
                icon,
            };
            field.options = vec![choice("none".into(), "None", "minus")];
            let nodes = self.doc.nodes.iter();
            let paths = nodes.filter(|n| matches!(n.kind, Kind::Path { .. }));
            let paths = paths.map(|n| choice(n.id.to_string(), &n.name, "path"));
            field.options.extend(paths);
        }
        field
    }

    pub fn fields(&mut self, props: &[Prop]) -> Vec<Field> {
        props.iter().map(|p| self.field(p)).collect()
    }
}

/// Values that the page offers to set back.
fn usual(word: &str) -> Value {
    let doc = Document::default;
    match word {
        "material" => ToJson::to_json(&Material::default()),
        "uv" => ToJson::to_json(&Uv::default()),
        "physics" => ToJson::to_json(&Physics::default()),
        "soft" => ToJson::to_json(&Soft::default()),
        "follow" => ToJson::to_json(&Follow::default()),
        "world" => ToJson::to_json(&doc().world),
        "render" => ToJson::to_json(&doc().render),
        "offline" => ToJson::to_json(&doc().offline),
        "debug" => ToJson::to_json(&doc().debug),
        "sky" => ToJson::to_json(&doc().sky),
        _ => Value::Null,
    }
}

fn number_within(path: &str, value: &Value, low: f32, high: f32) -> Result<f64, String> {
    let number = value
        .as_f64()
        .ok_or_else(|| format!("{path}: {value} is not a number"))?;
    // The ends of the range were rounded to 32 bits, so a value that is one of them must pass.
    let narrow = number as f32;
    if (low..=high).contains(&narrow) {
        Ok(number)
    } else {
        let [low, high] = [low, high].map(number_text);
        Err(format!("{path}: {value} is not between {low} and {high}"))
    }
}

fn number_text(value: f32) -> String {
    value.to_string()
}

/// Checks a value and returns it in the form that the document stores.
fn accept(prop: &Prop, value: &Value) -> Result<Value, String> {
    let path = prop.path;
    let count = |value: &Value, low: f32, high: f32| {
        number_within(path, value, low, high).map(|n| json!(n.round() as u64))
    };
    match prop.control {
        Control::Slider(low, high, ..) | Control::Number(low, high, ..) => {
            number_within(path, value, low, high).map(|n| json!(n))
        }
        Control::Count(low, high) => count(value, low as f32, high as f32),
        Control::Vector(low, high, step, _, parts) => {
            let list = value.as_array().filter(|l| l.len() == parts);
            let list =
                list.ok_or_else(|| format!("{path}: {value} is not a list of {parts} numbers"))?;
            let whole = step >= 1.0 && low == 1.0;
            let part = |v| {
                if whole {
                    count(v, low, high)
                } else {
                    number_within(path, v, low, high).map(|n| json!(n))
                }
            };
            list.iter()
                .map(part)
                .collect::<Result<Vec<_>, _>>()
                .map(Value::from)
        }
        Control::Toggle => value
            .as_bool()
            .map(Value::from)
            .ok_or_else(|| format!("{path}: {value} is not true or false")),
        Control::Color => {
            let color = value.as_str().and_then(super::document::Color::parse);
            color
                .map(|c| json!(c.hex()))
                .ok_or_else(|| format!("{path}: {value} is not a color like #ff8800"))
        }
        Control::Texture => recipe(path, value).map(|r| ToJson::to_json(&r)),
        Control::Text => {
            let text = value.as_str().map(str::trim);
            let fits = |t: &&str| !t.is_empty() && t.chars().count() <= 24;
            text.filter(fits)
                .map(Value::from)
                .ok_or_else(|| format!("{path}: {value} is not a line of 1 to 24 letters"))
        }
        Control::Choice(options) => {
            let known = value.as_str().filter(|v| options.iter().any(|o| o.0 == *v));
            known.map(Value::from).ok_or_else(|| {
                let ids: Vec<&str> = options.iter().map(|o| o.0).collect();
                format!("{path}: {value} is not one of {}", ids.join(", "))
            })
        }
        Control::Points => points(path, value),
        Control::Path => {
            let id = match value.as_str() {
                Some("none") => return Ok(Value::Null),
                Some(text) => text.parse().ok(),
                None if value.is_null() => return Ok(Value::Null),
                None => value.as_u64().and_then(|id| u32::try_from(id).ok()),
            };
            id.map(|id: u32| json!(id))
                .ok_or_else(|| format!("{path}: {value} is not the number of a path"))
        }
    }
}

/// A recipe, the id of one, or null.
pub fn recipe(path: &str, value: &Value) -> Result<Option<Recipe>, String> {
    match value {
        Value::Null => Ok(None),
        Value::String(id) => Recipe::preset(id)
            .map(Some)
            .ok_or_else(|| format!("{path}: there is no texture \"{id}\"")),
        _ => FromJson::from_json(value.clone())
            .map(Some)
            .map_err(|e| format!("{path}: {e}")),
    }
}

fn points(path: &str, value: &Value) -> Result<Value, String> {
    let bad = || format!("{path}: {value} is not a list of up to 200 points [x, y, z]");
    let read: Option<Value> = value
        .as_str()
        .map(parse::json::from_str)
        .transpose()
        .map_err(|_| bad())?;
    let list = read
        .as_ref()
        .unwrap_or(value)
        .as_array()
        .filter(|l| l.len() <= 200)
        .ok_or_else(bad)?;
    for point in list {
        let point = point.as_array().filter(|p| p.len() == 3).ok_or_else(bad)?;
        for part in point {
            number_within(path, part, -FAR, FAR)?;
        }
    }
    Ok(list.to_vec().into())
}

fn write<T: ToJson + FromJson>(part: &mut T, path: &str, value: Value) -> Result<(), String> {
    let mut json = part.to_json();
    json[key_of(path).1] = value;
    *part = FromJson::from_json(json).map_err(|e| format!("{path}: {e}"))?;
    Ok(())
}

pub fn set_node(node: &mut Node, path: &str, value: &Value) -> Result<(), String> {
    let prop = node_props(node)
        .find(|p| p.path == path)
        .ok_or_else(|| unknown(path, node_props(node)))?;
    let value = accept(prop, value)?;
    if value.is_null() && prop.path.starts_with("decal.") {
        return Err(format!("{path}: a decal needs a picture"));
    }
    match key_of(path).0 {
        "transform" => write(&mut node.transform, path, value),
        "material" => write(&mut node.material, path, value),
        "uv" => write(&mut node.uv, path, value),
        "physics" => write(&mut node.physics, path, value),
        "soft" => write(&mut node.soft, path, value),
        "follow" => write(&mut node.follow, path, value),
        _ => {
            let hand = super::land::take_hand(&mut node.kind);
            let done = write(&mut node.kind, path, value);
            if path == "shape.land" && done.is_ok() {
                super::land::dress(&mut node.kind);
            }
            super::land::give_hand(&mut node.kind, hand);
            done
        }
    }
}

/// Finds values of a file that are out of their range.
pub fn check(doc: &Document) -> Result<(), String> {
    for node in &doc.nodes {
        let mut word = "";
        let mut part = Value::Null;
        for prop in node_props(node) {
            let (first, key) = key_of(prop.path);
            if first != word {
                part = node_part(node, first);
                word = first;
            }
            accept(prop, &part[key]).map_err(|e| format!("{}: {e}", node.name))?;
        }
    }
    let scenes = [WORLD, RENDER, OFFLINE, DEBUG].into_iter().flat_map(all_of);
    for prop in scenes.chain(SKY).chain(BACKGROUND) {
        let (first, key) = key_of(prop.path);
        accept(prop, &scene_part(doc, first)[key])?;
    }
    Ok(())
}

pub fn set_scene(doc: &mut Document, path: &str, value: &Value) -> Result<(), String> {
    if path == "offline.quality" {
        return set_quality(doc, value);
    }
    if path == "sky.preset" {
        if value == "own" && doc.sky.picture.is_some() {
            return Ok(());
        }
        let id = value
            .as_str()
            .filter(|v| super::sky::names().any(|n| n == *v));
        let id = id.ok_or_else(|| {
            let ids: Vec<&str> = super::sky::names().collect();
            format!("{path}: {value} is not one of {}", ids.join(", "))
        })?;
        doc.sky.preset = id.into();
        doc.sky.picture = None;
        return Ok(());
    }
    let prop = scene_prop(path)?;
    let value = accept(prop, value)?;
    if path == "world.solver" {
        doc.world.use_solver(value.as_str().unwrap_or_default());
        return Ok(());
    }
    match key_of(path).0 {
        "world" => write(&mut doc.world, path, value),
        "render" => write(&mut doc.render, path, value),
        "offline" => write(&mut doc.offline, path, value),
        "debug" => write(&mut doc.debug, path, value),
        _ => {
            let picture = doc.sky.picture.take();
            let result = write(&mut doc.sky, path, value);
            doc.sky.picture = picture;
            result
        }
    }
}
