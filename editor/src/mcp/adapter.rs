//! What the tools do. This is the only file of the server that knows the studio.

use super::params::{Args, Form};
use crate::command::{Command, SelectMode};
use crate::export::FORMATS;
use crate::flat::Flat;
use crate::solid::Solid;
use crate::space::{Catalog, CatalogItem, Space};
use crate::studio::Studio;
use parse::json::{FromJson, Map, Value, json};
use std::time::{Duration, Instant};

/// An open scene with its simulation. Each one has a studio of its own.
pub(super) type Scene = Studio;

type Answer = Result<Value, String>;

/// A call stops after this time, so that a heavy scene cannot block the client.
const LONGEST_RUN: Duration = Duration::from_secs(20);
const LONGEST_PICTURE: Duration = Duration::from_secs(10);

macro_rules! scenarios {
    ($($name:literal),*) => {
        [$(($name, include_str!(concat!("../../scenarios/", $name, ".dimension.json")))),*]
    };
}

/// Scenes that the calls in `calls/` built with these tools.
const SCENARIOS: [(&str, &str); 7] = scenarios![
    "arm-pick-path",
    "cans-and-balls",
    "domino-curve",
    "lava-valley",
    "sheet-over-ball",
    "stairs-fall",
    "three-materials"
];

// ---- What there is

fn catalogs() -> [(&'static str, Catalog); 2] {
    [
        (Solid::NAME, Solid::catalog()),
        (Flat::NAME, Flat::catalog()),
    ]
}

fn items(catalog: Catalog) -> impl Iterator<Item = CatalogItem> {
    catalog.groups.into_iter().flat_map(|group| group.items)
}

/// The ids without doubles: some belong to both spaces.
fn ids(items: impl Iterator<Item = CatalogItem>) -> Vec<&'static str> {
    let mut ids = Vec::new();
    for item in items {
        if !ids.contains(&item.id) {
            ids.push(item.id);
        }
    }
    ids
}

pub(super) fn spaces() -> Vec<&'static str> {
    catalogs().map(|(name, _)| name).to_vec()
}

pub(super) fn kinds() -> Vec<&'static str> {
    ids(catalogs().into_iter().flat_map(|(_, all)| items(all)))
}

/// What a body of the 2D space can be made of.
pub(super) fn materials() -> Vec<&'static str> {
    crate::flat::matter::CHOICES.iter().map(|c| c[0]).collect()
}

pub(super) fn presets() -> Vec<&'static str> {
    let core = catalogs().into_iter().flat_map(|(_, all)| all.presets);
    let own = SCENARIOS.iter().map(|(name, _)| *name);
    own.chain(ids(core)).collect()
}

/// Pictures come from `render_screenshot`.
pub(super) fn formats() -> Vec<&'static str> {
    FORMATS
        .iter()
        .map(|f| f.id)
        .filter(|id| *id != "png")
        .collect()
}

pub(super) fn imports() -> Vec<&'static str> {
    vec!["urdf", "usda", "gltf", "obj", "stl", "ecs", "json"]
}

pub(super) fn scenario(name: &str) -> Option<&'static str> {
    SCENARIOS.iter().find(|s| s.0 == name).map(|s| s.1)
}

/// Names of the scenarios and what they show.
pub(super) fn scenarios() -> impl Iterator<Item = (&'static str, String)> {
    SCENARIOS.iter().map(|(name, text)| {
        let scene: Value = parse::json::from_str(text).unwrap_or_default();
        let [title, about] = ["name", "description"].map(|k| scene[k].as_str().unwrap_or_default());
        (*name, format!("{title}. {about}"))
    })
}

/// All that a client can use, or the properties of one kind of object.
pub(super) fn schema(args: &Args, commands: &[Form]) -> Answer {
    if let Some(kind) = args.text("kind") {
        return properties_of(kind, args.text("space"));
    }
    let mut kinds = Map::new();
    let mut presets: Vec<Value> = scenarios()
        .map(|(name, about)| json!({"name": name, "space": Solid::NAME, "about": about}))
        .collect();
    for (space, mut catalog) in catalogs() {
        for i in std::mem::take(&mut catalog.presets) {
            let about = format!("{}. {}", i.label, i.hint);
            presets.push(json!({"name": i.id, "space": space, "about": about}));
        }
        let about = |i: CatalogItem| if i.hint.is_empty() { i.label } else { i.hint };
        let rows = items(catalog).map(|i| (i.id.into(), about(i).into()));
        kinds.insert(space.into(), Value::Object(rows.collect()));
    }
    let pictures = crate::texture::catalog();
    let [textures, decals] = [false, true].map(|decal| {
        pictures
            .iter()
            .filter(|p| p.decal == decal)
            .map(|p| p.id)
            .collect::<Vec<_>>()
    });
    let skies = Solid::catalog().skies;
    let formats = FORMATS.iter().filter(|f| f.id != "png");
    let command = |form: &Form| {
        let takes = form.takes.iter().copied().flatten().map(|p| p.name);
        json!({"type": form.name, "about": form.about, "takes": takes.collect::<Vec<_>>()})
    };
    Ok(json!({
        "units": "m, kg, s and degrees; y is up. 2D lies in the plane z = 0, and its vectors have two numbers.",
        "kinds": kinds,
        "presets": presets,
        "textures": textures,
        "decals": decals,
        "skies": skies.iter().map(|s| s.id).collect::<Vec<_>>(),
        "commands": commands.iter().map(command).collect::<Vec<_>>(),
        "formats": formats.map(|f| (f.id.into(), f.hint.into())).collect::<Map>(),
        "imports": imports(),
    }))
}

fn properties_of(kind: &str, space: Option<&str>) -> Answer {
    let mut known = catalogs()
        .into_iter()
        .filter(|(name, _)| space.is_none_or(|s| s == *name));
    let known = known.find_map(|(name, all)| items(all).any(|i| i.id == kind).then_some(name));
    let space = known.ok_or_else(|| {
        let space = space.unwrap_or_default();
        format!("the space {space} has no '{kind}'")
    })?;
    let mut scene = Scene::new();
    scene.run(Command::Space {
        space: space.into(),
    })?;
    let added = scene.run(Command::Add {
        kind: kind.into(),
        at: Some([0.0; 3]),
        name: None,
        set: None,
    })?;
    let first = Map::from_iter([("id".into(), added["ids"][0].clone())]);
    let properties = node(&mut scene, &Args(&first))?["properties"].take();
    Ok(json!({"kind": kind, "space": space, "properties": properties}))
}

// ---- Scenes

/// A scene with a floor and nothing else.
pub(super) fn blank(args: &Args) -> Result<Scene, String> {
    let mut scene = Scene::new();
    if let Some(space) = args.text("space") {
        scene.run(Command::Space {
            space: space.into(),
        })?;
    }
    if let Some(name) = args.text("name") {
        scene.run(Command::Set {
            id: None,
            path: "name".into(),
            value: name.into(),
        })?;
    }
    Ok(scene)
}

pub(super) fn open(args: &Args) -> Result<Scene, String> {
    let name = args.text("name").unwrap_or_default();
    let space = args.text("space");
    let own = scenario(name).filter(|_| space != Some(Flat::NAME));
    let mut scene = Scene::new();
    scene.run(match own {
        Some(text) => Command::Load {
            json: parse::json::from_str(text).map_err(|e| e.to_string())?,
        },
        None => Command::LoadPreset {
            name: name.into(),
            space: space.map(Into::into),
        },
    })?;
    Ok(scene)
}

/// The scene as the text of a scene file.
pub(super) fn text(scene: &Scene) -> String {
    scene.document()
}

fn list(value: &Value) -> &[Value] {
    value.as_array().unwrap_or(&[])
}

/// Numbers with five digits after the point, which is enough to read.
fn tidy(value: Value) -> Value {
    match value {
        Value::Number(n) if n.fract() != 0.0 => json!((n * 1e5).round() / 1e5),
        Value::Array(list) => list.into_iter().map(tidy).collect(),
        Value::Object(map) => Value::Object(map.into_iter().map(|(k, v)| (k, tidy(v))).collect()),
        other => other,
    }
}

/// The parts of an object with these names, as far as they are there.
fn pick(from: &Value, names: &[&str]) -> Value {
    let found = names
        .iter()
        .filter_map(|name| Some(((*name).into(), from.get(name)?.clone())));
    tidy(Value::Object(found.collect()))
}

fn number_of(value: &Value) -> u32 {
    value.as_u64().unwrap_or_default() as u32
}

/// Ids that a command without its own works on. Each call starts with none.
fn select(scene: &mut Scene, ids: Vec<u32>) -> Result<(), String> {
    let mode = SelectMode::Replace;
    scene.run(Command::Select { ids, mode }).map(|_| ())
}

fn fields(panel: &Value) -> impl Iterator<Item = &Value> {
    list(&panel["sections"])
        .iter()
        .flat_map(|s| list(&s["fields"]))
}

/// The values of an object by their paths.
fn values(scene: &Scene, id: &Value) -> Map {
    let panel = scene
        .inspect("object", Some(number_of(id)))
        .unwrap_or_default();
    let pair = |f: &Value| Some((f["path"].as_str()?.to_string(), tidy(f["value"].clone())));
    fields(&panel).filter_map(pair).collect()
}

pub(super) fn title(scene: &Scene) -> Value {
    let state = scene.state();
    let mut title = pick(&state, &["name", "space"]);
    title["objects"] = list(&state["tree"]).len().into();
    title["time"] = tidy(state["timeline"]["time"].clone());
    title
}

pub(super) fn describe(scene: &mut Scene, args: &Args) -> Answer {
    let (state, bodies) = (scene.state(), scene.bodies());
    let rows = args.page(list(&state["tree"])).iter();
    let mut all = title(scene);
    all["nodes"] = rows
        .map(|node| summary(scene, node, list(&bodies)))
        .collect();
    if state["can_undo"] == true {
        all["undo"] = state["undo_label"].clone();
    }
    Ok(all)
}

/// A row of the tree, with where the object is now.
fn summary(scene: &Scene, node: &Value, bodies: &[Value]) -> Value {
    let mut row = pick(node, &["id", "name", "kind"]);
    if node["parent"].is_number() {
        row["parent"] = node["parent"].clone();
    }
    if node["visible"] == false {
        row["visible"] = false.into();
    }
    let own: Vec<_> = bodies.iter().filter(|b| b["id"] == node["id"]).collect();
    if let [body] = own[..] {
        for name in ["position", "velocity", "awake"] {
            row[name] = tidy(body[name].clone());
        }
    } else if let Some(position) = values(scene, &node["id"]).remove("transform.position") {
        row["position"] = position;
    }
    row
}

/// The tabs of an object, or of the scene.
fn tabs(scene: &mut Scene, id: Option<u32>) -> Result<Vec<Value>, String> {
    let mut of = |ids| {
        select(scene, ids)?;
        Ok::<_, String>(list(&scene.state()["tabs"]).to_vec())
    };
    let own = of(id.into_iter().collect())?;
    let of_scene = of(Vec::new())?;
    let keep = |tab: &Value| id.is_none() || !of_scene.contains(tab);
    Ok(own.into_iter().filter(keep).collect())
}

pub(super) fn node(scene: &mut Scene, args: &Args) -> Answer {
    let id = args.whole("id").map(|id| id as u32);
    let mut properties: Vec<Value> = Vec::new();
    let mut facts = Map::new();
    for tab in tabs(scene, id)? {
        let panel = scene.inspect(tab["id"].as_str().unwrap_or_default(), id)?;
        for field in fields(&panel) {
            let path = &field["path"];
            if field["type"] == "info" {
                facts.insert(
                    field["label"].as_str().unwrap_or_default().into(),
                    field["value"].clone(),
                );
            } else if path != ""
                // Some tabs of an object also show settings of the scene.
                && (id.is_none() || field["id"].is_number())
                && !properties.iter().any(|p| p["path"] == *path)
            {
                properties.push(property(field));
            }
        }
    }
    let Some(id) = id else {
        let scene: Value = parse::json::from_str(&scene.document()).unwrap_or_default();
        let mut all = pick(&scene, &["name", "description"]);
        all["properties"] = properties.into();
        return Ok(all);
    };
    let (state, bodies) = (scene.state(), scene.bodies());
    let mut nodes = list(&state["tree"]).iter();
    let row = nodes.find(|n| n["id"] == id).ok_or("no such object")?;
    let mut all = summary(scene, row, list(&bodies));
    if let Some([low, high]) = scene.bounds(id) {
        all["box"] = tidy(json!({"low": low, "high": high}));
    }
    all["facts"] = facts.into();
    all["properties"] = properties.into();
    Ok(all)
}

/// A field of the inspector without what only a page needs.
fn property(field: &Value) -> Value {
    let mut row = pick(
        field,
        &["path", "type", "value", "min", "max", "unit", "hint"],
    );
    if let Some(options) = field["options"].as_array() {
        row["options"] = options.iter().map(|o| o["value"].clone()).collect();
    }
    row
}

// ---- Changes

pub(super) fn edit(scene: &mut Scene, args: &Args) -> Answer {
    let commands = args.0.get("commands").cloned().unwrap_or_default();
    let commands: Vec<Command> =
        FromJson::from_json(commands).map_err(|e| format!("commands: {e}"))?;
    let label = args.text("label").map(Into::into);
    select(scene, Vec::new())?;
    let done = scene.run(Command::Batch { commands, label });
    // Changes of the same property would count as one step of undo, as long as no time passes.
    scene.tick(1e3);
    let mut all = title(scene);
    all["results"] = tidy(done?);
    Ok(all)
}

pub(super) fn travel(scene: &mut Scene, back: bool) -> Answer {
    let done = scene.run(if back { Command::Undo } else { Command::Redo })?;
    let mut all = title(scene);
    all[if back { "undone" } else { "done" }] = done["label"].clone();
    Ok(all)
}

pub(super) fn import(scene: &mut Scene, args: &Args) -> Answer {
    let ending = match args.text("format").unwrap_or_default() {
        "ecs" => "ecs.json",
        format => format,
    };
    let name = format!("{}.{ending}", args.text("name").unwrap_or("Import"));
    let content = args.text("content").unwrap_or_default();
    let done = scene.import_file(&name, content.as_bytes())?;
    let mut all = title(scene);
    all["ids"] = done["ids"].clone();
    all["message"] = done["message"].clone();
    Ok(all)
}

// ---- The simulation

pub(super) fn step(scene: &mut Scene, args: &Args) -> Answer {
    /// So often it looks whether the numbers are still finite.
    const SLICE: u64 = 10;
    let wanted = args.whole("steps").unwrap_or(60);
    let before = scene.stats()["energy"].as_f64().unwrap_or_default();
    let started = Instant::now();
    let mut done = 0;
    while done < wanted && started.elapsed() < LONGEST_RUN {
        let left = LONGEST_RUN.saturating_sub(started.elapsed());
        let ran = scene.run(Command::Step {
            count: Some((wanted - done).min(SLICE) as u32),
            budget_ms: Some(left.as_secs_f64() * 1e3),
        })?;
        done += ran["steps"].as_u64().unwrap_or_default();
        if scene.stats()["energy"].is_null() {
            reset(scene, args)?;
            return Err(format!(
                "the simulation blew up before step {done} and is back at its start. More \
                 world.substeps, a higher world.rate or less stiffness can help"
            ));
        }
    }
    let mut all = live(scene);
    all["steps_done"] = done.into();
    let after = all["energy"].as_f64().unwrap_or_default();
    if after > before + 0.05 * before.abs() + 1.0
        && let Some(warnings) = all["warnings"].as_array_mut()
    {
        warnings.push(
            format!(
                "the energy grew from {before:.1} to {after:.1} J. Motors, springs and driven bodies \
                 may do that, otherwise the simulation is not stable"
            )
            .into(),
        );
    }
    if done < wanted {
        all["stopped"] = "20 s of computing are over; call again to go on".into();
    }
    Ok(all)
}

pub(super) fn reset(scene: &mut Scene, _: &Args) -> Answer {
    scene.run(Command::Reset)?;
    Ok(live(scene))
}

/// What a client wants to know after the simulation ran, with a warning for all that is odd.
fn live(scene: &Scene) -> Value {
    const MOST_WARNINGS: usize = 10;
    let (stats, state, bodies) = (scene.stats(), scene.state(), scene.bodies());
    let grounds = list(&state["tree"])
        .iter()
        .filter(|n| n["kind"] == "ground");
    let heights = grounds.filter_map(|n| values(scene, &n["id"])["transform.position"][1].as_f64());
    let floor = heights.reduce(f64::min).unwrap_or(f64::NEG_INFINITY);
    let mut warnings = Vec::new();
    let mut moving = 0;
    let mut fastest = (0.0, Value::Null);
    for body in list(&bodies) {
        let speed = list(&body["velocity"]).iter().filter_map(Value::as_f64);
        let speed = speed.map(|v| v * v).sum::<f64>().sqrt();
        moving += usize::from(speed >= 0.02);
        if speed > fastest.0 {
            fastest = (
                speed,
                json!({"id": body["id"], "name": body["name"], "speed": speed}),
            );
        }
        let height = body["position"][1].as_f64().unwrap_or_default();
        if height < floor - 0.01 {
            let [id, name] = [&body["id"], &body["name"]];
            warnings.push(format!(
                "object {id} {name} is below the floor (y = {height:.2} m)"
            ));
        }
    }
    let more = warnings.len().saturating_sub(MOST_WARNINGS);
    if more > 0 {
        warnings.truncate(MOST_WARNINGS);
        warnings.push(format!("and {more} more"));
    }
    let mut all = pick(&stats, &["time", "steps", "energy"]);
    all["moving"] = moving.into();
    all["resting"] = (list(&bodies).len() - moving).into();
    all["fastest"] = tidy(fastest.1);
    all["warnings"] = warnings.into();
    all
}

pub(super) fn statistics(scene: &Scene) -> Value {
    let mut all = live(scene);
    let counts = [
        "nodes",
        "bodies",
        "awake",
        "particles",
        "soft_bodies",
        "tets",
        "joints",
        "contacts",
        "islands",
        "solver",
    ];
    if let (Some(all), Value::Object(counts)) = (all.as_object_mut(), pick(&scene.stats(), &counts))
    {
        all.extend(counts);
    }
    all
}

/// [`statistics`] with all bodies.
pub(super) fn inspect(scene: &mut Scene, args: &Args) -> Answer {
    let mut all = statistics(scene);
    all["body_list"] = args
        .page(list(&scene.bodies()))
        .iter()
        .cloned()
        .map(tidy)
        .collect();
    Ok(all)
}

// ---- Pictures and files

/// Eye, target and field of view of the camera in use.
fn active_camera(scene: &Scene) -> Option<[Value; 3]> {
    let state = scene.state();
    let cameras = list(&state["tree"])
        .iter()
        .filter(|n| n["kind"] == "camera");
    let mut cameras = cameras.map(|n| values(scene, &n["id"]));
    let camera = cameras.find(|c| c["camera.active"] == true)?;
    Some(["transform.position", "camera.target", "camera.fov"].map(|path| camera[path].clone()))
}

/// Where a picture is taken from, as the path tracer wants it.
fn camera(scene: &Scene, args: &Args) -> Result<Map, String> {
    let mut camera = args.only(&["view", "eye", "target", "fov"]);
    let [view, eye, target] = ["view", "eye", "target"].map(|name| args.0.contains_key(name));
    if eye != target || (eye && view) {
        return Err("'eye' and 'target' belong together, and replace 'view'".into());
    }
    if view || eye {
        return Ok(camera);
    }
    match active_camera(scene) {
        Some([eye, target, fov]) => {
            camera.insert("eye".into(), eye);
            camera.insert("target".into(), target);
            camera.entry("fov".into()).or_insert(fov);
        }
        None => {
            camera.insert("view".into(), "all".into());
        }
    }
    Ok(camera)
}

pub(super) fn render(scene: &mut Scene, args: &Args) -> Result<(Vec<u8>, Value), String> {
    /// Enough to see how long one takes.
    const FEW: u64 = 2;
    if scene.state()["space"] == Flat::NAME {
        return Err(
            "render_screenshot draws only 3D scenes. For a 2D scene, get_scene and inspect_physics \
             say where everything is, and the link of export_scene opens it in the studio"
                .into(),
        );
    }
    let camera = camera(scene, args)?;
    let size = |name, usual| args.whole(name).unwrap_or(usual);
    let (width, height) = (size("width", 640), size("height", 400));
    let wanted = size("samples", 64);
    let mut trace = |samples: u64, most: Duration| -> Answer {
        let options =
            json!({"width": width, "height": height, "samples": samples, "camera": camera});
        scene.offline_start(&options, None)?;
        let started = Instant::now();
        loop {
            let now = scene.offline_sample(100.0)?;
            if now["done"] == true || started.elapsed() > most {
                return Ok(now);
            }
        }
    };
    let started = Instant::now();
    let mut now = trace(wanted.min(FEW), LONGEST_PICTURE)?;
    let took = started.elapsed();
    let left = LONGEST_PICTURE.saturating_sub(took);
    // Only a finished picture gets its noise taken out. So ask for as many samples as fit.
    let fit = (0.9 * FEW as f64 * left.as_secs_f64() / took.as_secs_f64()) as u64;
    if now["done"] == true && fit.min(wanted) > FEW {
        now = trace(fit.min(wanted), left.mul_f64(1.3))?;
    }
    if now["samples"] == 0 {
        return Err("this picture takes too long, make it smaller".into());
    }
    let png = scene.export_file("png", "{}")?;
    let mut value = json!({
        "width": width, "height": height, "camera": camera,
        "samples": now["samples"], "denoised": now["done"],
        "time": tidy(scene.stats()["time"].clone()),
    });
    if now["samples"].as_u64() < Some(wanted) {
        value["note"] =
            format!("{wanted} samples do not fit into 10 s; a smaller picture gets more").into();
    }
    Ok((png, value))
}

pub(super) fn file(scene: &mut Scene, format: &str, args: &Args) -> Result<Vec<u8>, String> {
    let ids: Vec<u32> = args
        .0
        .get("ids")
        .map(|ids| list(ids).iter().map(number_of).collect())
        .unwrap_or_default();
    let mut options = args.only(&["animation", "fps", "textures", "texture_size"]);
    if format == "json" && !(options.is_empty() && ids.is_empty()) {
        return Err("json always has the whole scene, so it takes no 'ids' and no options".into());
    }
    options.insert("selection".into(), (!ids.is_empty()).into());
    select(scene, ids)?;
    let bytes = scene.export_file(format, &Value::Object(options).to_string());
    select(scene, Vec::new())?;
    bytes
}

/// The scene for the address of the studio: raw DEFLATE (RFC 1951) in letters that need no escape.
pub(super) fn link_code(scene: &Scene) -> Result<String, String> {
    let scene: Value = parse::json::from_str(&scene.document()).map_err(|e| e.to_string())?;
    let code = exchange::base64::encode(&exchange::deflate(scene.to_string().as_bytes()));
    Ok(code
        .trim_end_matches('=')
        .replace('+', "-")
        .replace('/', "_"))
}
