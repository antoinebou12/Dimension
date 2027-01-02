//! The tools and resources of the server. [`TOOLS`] is the one table that says what there is, and
//! [`COMMANDS`] is the one for `edit_scene`.

use super::adapter::{self, Scene};
use super::params::{
    Args, Form, ID, Kind::*, Param, Params, check_object, may, must, object_schema,
};
use parse::json::{Map, Value, json};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::Path;

const MOST_SCENES: usize = 16;
const MOST_STEPS: u64 = 1_200;

/// The studio on the web, which opens the scene that comes after `#s=`.
const STUDIO_PAGE: &str = "https://antoinebou12.github.io/Dimension/editor/";

/// The studio makes no longer links either.
const LONGEST_LINK: usize = 100_000;

/// What a tool returns: JSON, and perhaps a picture as a PNG file.
pub(super) struct Output {
    pub(super) value: Value,
    pub(super) png: Option<Vec<u8>>,
}

impl From<Value> for Output {
    fn from(value: Value) -> Self {
        Self { value, png: None }
    }
}

type Answer = Result<Value, String>;

/// What a tool does to the scenes, for the hints that a client gets.
#[derive(Clone, Copy, PartialEq)]
enum Effect {
    Reads,
    Adds,
    /// The same call again changes nothing more.
    Sets,
    Destroys,
}
use Effect::*;

enum Run {
    /// Works with all open scenes.
    All(fn(&mut Scenes, &Args) -> Answer),
    /// Works with one of them.
    One(fn(&mut Scene, &Args) -> Answer),
    Picture(fn(&mut Scene, &Args) -> Result<Output, String>),
}
use Run::*;

pub(super) struct Tool {
    name: &'static str,
    about: &'static str,
    effect: Effect,
    takes: Params,
    run: Run,
}

const SCENE: &[Param] = &[may(
    "scene_id",
    Text(40),
    "The scene, normally the one that was opened last.",
)];

const PAGE: &[Param] = &[
    may("first", Whole(0, 1_000_000), "How many rows to skip."),
    may(
        "count",
        Whole(1, 1_000),
        "How many rows at most, normally 100.",
    ),
];

#[rustfmt::skip]
const FILE: &[Param] = &[
    may("output_path", Text(1_000), "File on the computer of the server. Its folder is made if it is missing."),
    may("overwrite", Flag, "Replace the file if it exists. Without this, an existing file is an error."),
];

const FAR: f64 = 10_000.0;

/// One object, or what the command before made.
const LAST: &[Param] = &[may(
    "id",
    ID,
    "Normally what the command before in this list made.",
)];

const IDS: &[Param] = &[may(
    "ids",
    Ids(10_000),
    "Normally what the command before in this list made.",
)];

/// Everything that `edit_scene` can do.
#[rustfmt::skip]
const COMMANDS: &[Form] = &[
    Form {
        name: "add",
        about: "Adds an object. The answer has its id, or several ids for a set such as a wall, the group first.",
        takes: &[&[
            must("kind", Choice(adapter::kinds), "What to add. studio_schema says which kinds belong to 3D and to 2D."),
            may("at", Numbers(3, -FAR, FAR), "The point [x, y, z] in m that it rests on, so [0, 0, 0] stands on the floor. z is 0 in 2D, where hinge, motor, weld, spring, rod and cord hold the bodies under this point (not the floor), or bring a body of their own if the place is empty. To give the center instead, set transform.position."),
            may("name", Text(200), "Name in the tree."),
            may("set", Values, "Properties of the first new object as {path: value}, such as {\"shape.size\": [1, 0.2, 2], \"physics.mass\": 3, \"physics.motion\": \"static\", \"material.color\": \"#ef6b73\"}. studio_schema with this kind lists the paths. They apply in the order of the alphabet, so material.preset and material.texture replace a color from the same list: tint those with a 'set' command afterwards."),
        ]],
    },
    Form {
        name: "set",
        about: "Changes one property of an object, or of the scene if there is no id.",
        takes: &[&[
            may("id", ID, "The object. Leave it out for a property of the scene, such as world.gravity, world.solver, sky.preset, offline.quality or description."),
            must("path", Text(100), "As get_node and studio_schema list it. Every object also has name, visible (true or false) and, in 3D, comment."),
            must("value", Any, "A number, a text, true or false, or a list, as get_node shows it. Colors are \"#rrggbb\", angles are degrees."),
        ]],
    },
    Form {
        name: "mix_preset",
        about: "Append a preset from the current space and select its roots. Keeps the current world settings.",
        takes: &[&[
            must("name", Text(100), "Preset id in this space."),
            must("offset", Numbers(3, -FAR, FAR), "Translation in metres [x, y, z]. 2D ignores z."),
        ]],
    },
    Form { name: "duplicate", about: "Copies objects with everything below them and the joints between them. The copies stand to the right of them (+x).", takes: &[IDS] },
    Form { name: "delete", about: "Deletes objects with everything below them and their joints.", takes: &[IDS] },
    Form {
        name: "rename", about: "Gives an object another name.",
        takes: &[&[must("id", ID, "The object."), must("name", Text(200), "The new name.")]],
    },
    Form {
        name: "reparent", about: "Puts objects below another one in the tree, such as into a group. They stay where they are.",
        takes: &[&[
            may("id", ID, "The object."),
            may("ids", Ids(10_000), "Several objects, instead of id."),
            may("parent", ID, "The new parent. Without it, they go to the top."),
        ]],
    },
    Form { name: "group", about: "Puts objects into a new group, where they are. The answer has the id of the group.", takes: &[IDS] },
    Form { name: "ungroup", about: "Takes groups apart. What they held stays where it is.", takes: &[IDS] },
    Form {
        name: "joint",
        about: "Joins two rigid bodies. They do not collide with each other any more. Strength, speed and limits are properties of the joint, see get_node with its id.",
        takes: &[&[
            must("a", ID, "First body. It may be static."),
            must("b", ID, "Second body."),
            must("kind", Choice(|| vec!["ball", "hinge", "motor", "fixed", "spring", "distance", "cord"]), "ball turns freely, hinge about one axis, motor drives a hinge, fixed is stiff. distance (a rod) and cord exist only in 2D, where ball is a hinge."),
            may("anchor", Numbers(3, -FAR, FAR), "Where they are joined, [x, y, z] in m in the world. Normally in the middle between them."),
            may("axis", Numbers(3, -1.0, 1.0), "Axis of a hinge or motor in 3D, normally [0, 0, 1]."),
            may("limits", Numbers(2, -360.0, 360.0), "Smallest and largest angle of a hinge in degrees."),
        ]],
    },
    Form {
        name: "cut",
        about: "Cuts bodies where they are now, through or as a slit. 3D needs origin and normal, 2D needs from and to. The pieces are objects of their own.",
        takes: &[&[
            may("origin", Numbers(3, -FAR, FAR), "3D: a point on the plane of the blade."),
            may("normal", Numbers(3, -1.0, 1.0), "3D: direction across the blade."),
            may("into", Numbers(3, -1.0, 1.0), "3D: direction in which the blade goes in. Matters for a slit."),
            may("until", Numbers(3, -FAR, FAR), "3D: a point where the blade stops, instead of depth."),
            may("from", Numbers(2, -FAR, FAR), "2D: start of the cut [x, y]."),
            may("to", Numbers(2, -FAR, FAR), "2D: end of the cut [x, y]."),
            may("depth", Number(0.0, 1.0), "How far the blade goes in. 1 cuts through, which is normal."),
            may("kerf", Number(0.0, 1.0), "Thickness of the blade in m."),
            may("ids", Ids(10_000), "Which objects. Normally what the command before made, or everything in the way."),
        ]],
    },
    Form {
        name: "draw",
        about: "2D: makes a body of any outline, also with corners that point inside, round sides and holes. With id it changes the outline of a body, with cut it takes the outline out of bodies. All of it works while the simulation runs.",
        takes: &[&[
            must("points", Any, "The outline in m in the world, 3 or more points in order: [x, y] is a corner. [x, y, hx, hy] is a round point, where the line leaves along (hx, hy) and arrives from the other side, a third of the way to the next point is usual."),
            may("holes", Any, "Outlines inside of the first one, each a list of points like it."),
            may("smooth", Flag, "Leads a round line through all points, so that they need no handles."),
            may("material", Choice(adapter::materials), "Sets density, friction, bounce, strength and look. Change it later with physics.material."),
            may("name", Text(200), "Name in the tree."),
            may("id", ID, "This body gets the outline, instead of a new one."),
            may("cut", Flag, "Takes the outline out of id, or else out of all bodies that it touches."),
        ]],
    },
    Form {
        name: "set_all",
        about: "Changes one property of several objects, as far as they have it.",
        takes: &[&[
            may("ids", Ids(10_000), "Normally what the command before in this list made."),
            must("path", Text(100), "Such as physics.material, physics.friction or material.color."),
            must("value", Any, "As for set."),
        ]],
    },
    Form {
        name: "path",
        about: "3D: draws a curve that objects can follow. Set follow.path of a body, group, light or camera to its id, then follow.speed (m/s), follow.start (0 to 1), follow.height, follow.turn and follow.back.",
        takes: &[&[
            must("points", Points(200, FAR), "The points [x, y, z] in m that it goes through, in order."),
            may("id", ID, "A path that gets these points at its end. Without it, a new path is made."),
            may("closed", Flag, "Whether it goes back to its first point."),
        ]],
    },
    Form {
        name: "field",
        about: "Apply one local field step or inspect nearby bodies.",
        takes: &[&[
            must("point", Numbers(3, -FAR, FAR), "World centre in m. In 2D use z = 0."),
            must("field", Choice(|| vec!["gravity","repel","vortex","pressure","wind","impulse","probe"]), "Field action."),
            must("radius", Number(0.01, 1000.0), "Radius in metres."),
            must("strength", Number(0.0, 1000.0), "Strength at the centre."),
            may("direction", Numbers(3, -FAR, FAR), "Direction for wind or impulse."),
        ]],
    },
    Form {
        name: "set_profile",
        about: "2D: replace the selected fixed Hills profile or clear its edits.",
        takes: &[LAST, &[must("samples", Any, "Left-to-right local [x, y] in metres on the existing grid, or [] to clear.")]],
    },
    Form {
        name: "set_profile3d",
        about: "3D: replace the local elevations on a terrain grid.",
        takes: &[LAST, &[must("heights", Any, "Local metres, x first then z, or [] to clear.")]],
    },
    Form {
        name: "sculpt",
        about: "Shapes fixed 2D Hills or 3D terrain along a line. The numbers of the land, such as shape.land, shape.seed and shape.rain, can still change, and what was dug stays.",
        takes: &[LAST, &[
            must("points", Points(200, FAR), "The points [x, y, z] in m that the brush goes along, or a single one. Use [x, y, 0] in 2D. In 3D, y only matters for flatten."),
            may("brush", Choice(|| vec!["raise", "lower", "smooth", "flatten"]), "Normally raise."),
            may("radius", Number(0.01, 1_000.0), "Of the brush in m. Normally a 10th of the longer side of the terrain."),
            may("amount", Number(0.0, 1_000.0), "raise and lower: m in the middle of the line. smooth and flatten: from 0 to 1, normally 0.5."),
        ]],
    },
    Form {
        name: "heights",
        about: "3D: gives a terrain these heights instead of its land, such as from a map.",
        takes: &[LAST, &[
            must("count", Numbers(2, 2.0, 257.0), "How many heights along x and along z."),
            must("heights", Any, "count[0] times count[1] numbers in m, row after row along x, from the smallest z on. The bottom of the land is 0."),
        ]],
    },
    Form {
        name: "boolean", about: "3D: joins two solids into one new solid.",
        takes: &[&[
            must("a", ID, "First solid."),
            must("b", ID, "Second solid."),
            must("op", Choice(|| vec!["union", "subtract", "intersect"]), "subtract takes b out of a."),
        ]],
    },
    Form {
        name: "fracture", about: "Breaks a rigid body into pieces.",
        takes: &[LAST, &[
            must("pieces", Whole(2, 64), "How many."),
            may("seed", Whole(0, u32::MAX as u64), "Another number breaks it in another way."),
        ]],
    },
    Form {
        name: "texture", about: "3D: puts a pattern on an object, or changes the picture of a decal.",
        takes: &[LAST, &[
            must("recipe", Any, "A texture or decal of studio_schema, such as \"wood\", null for none, or a whole recipe, as get_node shows it."),
        ]],
    },
    Form {
        name: "unwrap", about: "3D: lays the surface flat for its texture.",
        takes: &[LAST, &[
            must("method", Choice(|| vec!["charts", "box", "planar", "cylinder", "sphere", "own"]), "own takes the coordinates of the shape."),
        ]],
    },
    Form { name: "smooth", about: "3D: takes bumps out of a mesh.", takes: &[LAST, &[may("amount", Number(0.0, 1.0), "Normally 0.5.")]] },
    Form { name: "subdivide", about: "3D: makes four triangles from each.", takes: &[LAST, &[may("amount", Whole(1, 4), "Rounds, normally 1.")]] },
    Form { name: "decimate", about: "3D: leaves fewer triangles.", takes: &[LAST, &[may("amount", Number(0.01, 1.0), "Share that stays, normally 0.5.")]] },
    Form { name: "remesh", about: "3D: makes new triangles of the same size.", takes: &[LAST, &[may("amount", Number(0.01, 0.5), "Length of an edge as a share of the object, normally 0.05.")]] },
    Form { name: "tetrahedralize", about: "3D: fills a closed body with tetrahedra, so that it is soft.", takes: &[LAST, &[may("amount", Whole(2, 16), "Tetrahedra along the longest side.")]] },
];

/// Every tool, in the order in which a client lists them.
#[rustfmt::skip]
const TOOLS: &[Tool] = &[
    Tool {
        name: "studio_schema", effect: Reads,
        about: "Lists what there is: kinds of objects and presets of 3D and 2D, textures, skies, file formats and the commands of edit_scene. With 'kind', it lists all properties of such an object instead, with path, value, range and unit, so that you know what 'set' takes.",
        takes: &[&[
            may("kind", Choice(adapter::kinds), "A kind of object."),
            may("space", Choice(adapter::spaces), "For a kind that both spaces have, normally 3d."),
        ]],
        run: All(|_, args| adapter::schema(args, COMMANDS)),
    },
    Tool {
        name: "list_scenes", effect: Reads, takes: &[],
        about: "Lists all open scenes.",
        run: All(Scenes::list),
    },
    Tool {
        name: "new_scene", effect: Adds,
        about: "Opens a new scene with nothing but a floor at y = 0, and returns its scene_id with a summary.",
        takes: &[&[
            may("space", Choice(adapter::spaces), "Normally 3d. 2D scenes are fast and have their own shapes and joints, but no render_screenshot."),
            may("name", Text(200), "Name of the scene."),
        ]],
        run: All(|scenes, args| scenes.open(adapter::blank(args)?)),
    },
    Tool {
        name: "load_preset", effect: Adds,
        about: "Opens a ready scene as a new one, and returns its scene_id with a summary.",
        takes: &[&[
            must("name", Choice(adapter::presets), "studio_schema says what each one shows."),
            may("space", Choice(adapter::spaces), "For a name that both spaces have, normally 3d."),
        ]],
        run: All(|scenes, args| scenes.open(adapter::open(args)?)),
    },
    Tool {
        name: "close_scene", effect: Destroys, takes: &[SCENE],
        about: "Closes a scene. What was not exported is lost.",
        run: All(Scenes::close),
    },
    Tool {
        name: "get_scene", effect: Reads, takes: &[SCENE, PAGE],
        about: "The objects of a scene with id, name, kind, parent and position, as they are at this moment of the simulation. Those that can move also have a velocity.",
        run: One(adapter::describe),
    },
    Tool {
        name: "get_node", effect: Reads,
        about: "All properties of an object, or of the scene without an id: path, value, range, unit and hint. edit_scene sets them by the same path. An object also has the box around it as it is now.",
        takes: &[SCENE, &[may("id", ID, "The object. Leave it out for the settings of the scene: world, sky, render, offline and debug.")]],
        run: One(adapter::node),
    },
    Tool {
        name: "edit_scene", effect: Destroys,
        about: "Changes the scene with a list of commands, which is one step of undo. If one fails, none of them counts. New ids count up from the highest id in the scene. A command without id or ids works on what the command before it made. The answer has one result per command, with the ids that it made. The simulation goes on from where it is; use reset_simulation to start again.",
        takes: &[SCENE, &[
            must("commands", Forms(500, COMMANDS), "What to do, one after the other."),
            may("label", Text(80), "Name of this step for undo."),
        ]],
        run: One(adapter::edit),
    },
    Tool {
        name: "undo", effect: Destroys, takes: &[SCENE],
        about: "Takes back the last edit_scene or import_asset. The simulation starts again if bodies change.",
        run: One(|scene, _| adapter::travel(scene, true)),
    },
    Tool {
        name: "redo", effect: Destroys, takes: &[SCENE],
        about: "Does again what undo took back.",
        run: One(|scene, _| adapter::travel(scene, false)),
    },
    Tool {
        name: "step_simulation", effect: Adds,
        about: "Runs the simulation and says how it goes: time, energy, the fastest body, and warnings if a body is below the floor or the energy grew. If it blows up, that is an error and it goes back to the start. It stops early after 20 s of computing.",
        takes: &[SCENE, &[may("steps", Whole(1, MOST_STEPS), "Normally 60. A step is 1/60 s unless world.rate says otherwise.")]],
        run: One(adapter::step),
    },
    Tool {
        name: "reset_simulation", effect: Sets, takes: &[SCENE],
        about: "Puts everything back to its start and the time to 0.",
        run: One(adapter::reset),
    },
    Tool {
        name: "inspect_physics", effect: Reads, takes: &[SCENE, PAGE],
        about: "Health of the simulation: warnings, energy, counts of bodies, contacts, joints and groups that touch each other, and every body with position, velocity and rotation as a quaternion [w, x, y, z]. A rope or a chain has one row per link.",
        run: One(adapter::inspect),
    },
    Tool {
        name: "render_screenshot", effect: Destroys,
        about: "Draws a 3D scene as it is now with the path tracer, and returns a PNG picture. It takes up to 10 s; the answer says how many samples per pixel it reached. The settings of the scene count too, such as offline.bounces, offline.caustics and offline.aperture. It draws no 2D scenes.",
        takes: &[SCENE, &[
            may("width", Whole(16, 1_920), "Pixels, normally 640."),
            may("height", Whole(16, 1_920), "Pixels, normally 400."),
            may("samples", Whole(1, 1_024), "Samples per pixel, normally 64. A small picture reaches more of them in time."),
            may("view", Choice(|| vec!["all", "front", "right", "top"]), "Shows the whole scene from there. Normally the active camera of the scene looks, or 'all' if there is none."),
            may("eye", Numbers(3, -FAR, FAR), "Place of the camera instead of a view, together with target."),
            may("target", Numbers(3, -FAR, FAR), "What the camera looks at."),
            may("fov", Number(1.0, 170.0), "Height of the picture in degrees, normally 45."),
        ], FILE],
        run: Picture(picture),
    },
    Tool {
        name: "export_scene", effect: Destroys,
        about: "Writes the scene to a file. For json, the format that opens again here and in Dimension Studio, it also returns a link that opens the scene in the studio on the web; then output_path is optional.",
        takes: &[SCENE, &[
            may("format", Choice(adapter::formats), "Normally json. studio_schema says what each one holds. The path ends with it, but with .zip for obj and .json for ecs."),
            may("ids", Ids(10_000), "Only these objects. Not for json."),
            may("animation", Flag, "glb, usda, usdz: what was simulated since the start as an animation, normally true."),
            may("fps", Number(1.0, 240.0), "Pictures per second of the animation, normally 30."),
            may("textures", Flag, "Normally true."),
            may("texture_size", Whole(8, 4_096), "Longest side of a texture in pixels, normally 1024."),
            may("base_url", Text(400), "Address of another studio for the link, such as http://localhost:3000/editor/."),
        ], FILE],
        run: One(export),
    },
    Tool {
        name: "import_asset", effect: Destroys,
        about: "Adds a model from its text: a robot (urdf), a USD stage (usda), glTF with its data inside (gltf), a mesh (obj, stl as text) or a table of entities (ecs). A scene file (json) replaces the whole scene. Pass the text itself, the server reads no files.",
        takes: &[SCENE, &[
            must("format", Choice(adapter::imports), "Format of the text."),
            must("content", Text(8_000_000), "The text."),
            may("name", Text(80), "Name in the tree."),
        ]],
        run: One(adapter::import),
    },
];

fn picture(scene: &mut Scene, args: &Args) -> Result<Output, String> {
    check_path(args, ".png")?;
    let (png, mut value) = adapter::render(scene, args)?;
    value["output_path"] = save(args, &png)?;
    let png = Some(png);
    Ok(Output { value, png })
}

fn export(scene: &mut Scene, args: &Args) -> Answer {
    let format = args.text("format").unwrap_or("json");
    let ending = match format {
        "obj" => ".zip",
        "ecs" => ".json",
        _ => &format!(".{format}"),
    };
    check_path(args, ending)?;
    if format != "json" && args.text("output_path").is_none() {
        return Err(format!(
            "{format} needs an 'output_path' that ends with {ending}"
        ));
    }
    let bytes = adapter::file(scene, format, args)?;
    let mut value = json!({"format": format, "bytes": bytes.len()});
    if format == "json" {
        let page = args.text("base_url").unwrap_or(STUDIO_PAGE);
        let code = adapter::link_code(scene)?;
        if code.len() <= LONGEST_LINK {
            value["share_url"] = format!("{page}#s={code}").into();
        } else {
            value["warning"] =
                "The scene is too large for a link. Open the file in the studio.".into();
        }
    }
    value["output_path"] = save(args, &bytes)?;
    Ok(value)
}

fn check_path(args: &Args, ending: &str) -> Result<(), String> {
    match args.text("output_path") {
        Some(path) if !path.to_ascii_lowercase().ends_with(ending) => {
            Err(format!("'output_path' has to end with {ending}"))
        }
        _ => Ok(()),
    }
}

/// Writes a file if the call asks for one, and returns its full path.
fn save(args: &Args, bytes: &[u8]) -> Answer {
    let Some(given) = args.text("output_path") else {
        return Ok(Value::Null);
    };
    let write = || {
        let path = std::path::absolute(given)?;
        fs::create_dir_all(path.parent().unwrap_or(Path::new("")))?;
        let mut options = OpenOptions::new();
        options.write(true).create(true).truncate(true);
        options
            .create_new(!args.flag("overwrite"))
            .open(&path)?
            .write_all(bytes)?;
        Ok(path.display().to_string().into())
    };
    write().map_err(|e: std::io::Error| match e.kind() {
        ErrorKind::AlreadyExists => {
            format!("'{given}' exists already; set 'overwrite' to replace it")
        }
        _ => format!("cannot write '{given}': {e}"),
    })
}

pub(super) fn list() -> Vec<Value> {
    let one = |tool: &Tool| {
        json!({
            "name": tool.name,
            "description": tool.about,
            "inputSchema": object_schema(tool.takes),
            "annotations": {
                "readOnlyHint": tool.effect == Reads,
                "destructiveHint": tool.effect == Destroys,
                "idempotentHint": matches!(tool.effect, Reads | Sets),
                "openWorldHint": false,
            },
        })
    };
    TOOLS.iter().map(one).collect()
}

pub(super) fn find(name: &str) -> Option<&'static Tool> {
    TOOLS.iter().find(|tool| tool.name == name)
}

/// The resources that are always there. More open scenes are not among them, because the protocol
/// wants this list to be the same whatever a client did before; see [`resource_templates`].
#[rustfmt::skip]
pub(super) fn resources() -> Vec<Value> {
    let one = |uri: &str, name: &str, about: &str| json!({"uri": uri, "name": name, "description": about, "mimeType": "application/json"});
    let mut all = vec![
        one("studio://schema", "schema", "What studio_schema returns."),
        one("studio://scene", "scene", "The scene that was opened last, as a scene file."),
        one("studio://stats", "stats", "Counts, time, energy and warnings of that scene."),
    ];
    let scenarios = adapter::scenarios();
    all.extend(scenarios.map(|(name, _, about)| one(&format!("studio://scenario/{name}"), name, &about)));
    all
}

#[rustfmt::skip]
pub(super) fn resource_templates() -> Vec<Value> {
    let one = |uri: &str, name: &str, about: &str| json!({"uriTemplate": uri, "name": name, "description": about, "mimeType": "application/json"});
    vec![
        one("studio://scene/{scene_id}", "scene", "An open scene as a scene file."),
        one("studio://scene/{scene_id}/stats", "stats", "Counts, time, energy and warnings of an open scene."),
    ]
}

/// The open scenes.
pub(super) struct Scenes {
    open: BTreeMap<u64, Scene>,
    /// How many were ever opened. The next id is one more, so none is used twice.
    opened: u64,
}

impl Default for Scenes {
    /// One scene is open from the start, so every tool and resource works at once.
    fn default() -> Self {
        Self {
            open: BTreeMap::from([(1, Scene::default())]),
            opened: 1,
        }
    }
}

impl Scenes {
    pub(super) fn run(&mut self, tool: &Tool, given: &Map) -> Result<Output, String> {
        check_object(tool.takes, given)?;
        let args = &Args(given);
        let mut output = match tool.run {
            All(run) => return run(self, args).map(Output::from),
            Picture(run) => run(self.scene(args)?, args)?,
            One(run) => run(self.scene(args)?, args)?.into(),
        };
        let id = self.find(args.text("scene_id"))?;
        output.value["scene_id"] = format!("scene-{id}").into();
        Ok(output)
    }

    fn scene(&mut self, args: &Args) -> Result<&mut Scene, String> {
        let id = self.find(args.text("scene_id"))?;
        self.open.get_mut(&id).ok_or("no such scene".into())
    }

    /// Content of a resource, and whether it always stays the same.
    pub(super) fn resource(&mut self, uri: &str) -> Option<(String, bool)> {
        let path = uri.strip_prefix("studio://")?;
        if let Some(name) = path.strip_prefix("scenario/") {
            return Some((adapter::scenario(name)?.into(), true));
        }
        let (id, stats) = match path {
            "schema" => {
                let schema = adapter::schema(&Args(&Map::new()), COMMANDS).ok()?;
                return Some((schema.to_string(), true));
            }
            "scene" => (None, false),
            "stats" => (None, true),
            _ => {
                let id = path.strip_prefix("scene/")?;
                let of_stats = id.strip_suffix("/stats");
                (Some(of_stats.unwrap_or(id)), of_stats.is_some())
            }
        };
        let scene = self.open.get(&self.find(id).ok()?)?;
        let text = match stats {
            true => adapter::statistics(scene).to_string(),
            false => adapter::text(scene),
        };
        Some((text, false))
    }

    /// The number of a scene; without an id, of the one that was opened last.
    fn find(&self, id: Option<&str>) -> Result<u64, String> {
        let open: Vec<_> = self.open.keys().map(|id| format!("scene-{id}")).collect();
        let place = match id {
            Some(id) => open.iter().position(|o| o == id),
            None => open.len().checked_sub(1),
        };
        let found = place.and_then(|i| self.open.keys().nth(i).copied());
        found.ok_or_else(|| {
            let id = id.unwrap_or_default();
            let open = open.join(", ");
            format!("no scene '{id}', open are: [{open}]. new_scene and load_preset open one.")
        })
    }

    fn open(&mut self, mut scene: Scene) -> Answer {
        if self.open.len() >= MOST_SCENES {
            return Err(format!(
                "{MOST_SCENES} scenes are open; close one with close_scene"
            ));
        }
        let mut value = adapter::describe(&mut scene, &Args(&Map::new()))?;
        self.opened += 1;
        value["scene_id"] = format!("scene-{}", self.opened).into();
        self.open.insert(self.opened, scene);
        Ok(value)
    }

    fn list(&mut self, _: &Args) -> Answer {
        let row = |(id, scene)| {
            let mut row = adapter::title(scene);
            row["scene_id"] = format!("scene-{id}").into();
            row
        };
        Ok(json!({"scenes": self.open.iter().map(row).collect::<Vec<_>>()}))
    }

    fn close(&mut self, args: &Args) -> Answer {
        let id = self.find(args.text("scene_id"))?;
        self.open.remove(&id);
        Ok(json!({"closed": format!("scene-{id}")}))
    }
}
