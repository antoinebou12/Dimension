//! The scenarios of the studio: their calls build the stored scenes, and their physics is right.
//! Everything goes through the tools of the MCP server, as a client would do it.
//!
//! After a change of `editor/src/mcp/calls/<name>.json`, write the scenes again with
//! `DIMENSION_WRITE_SCENARIOS=1 cargo test -p editor --test scenarios the_calls`. To look at them, give
//! the test of the pictures a folder in `DIMENSION_SHOTS`.

use editor::mcp::McpServer;
use parse::json::{FromJson, Value, json};
use std::collections::HashMap;
use std::path::PathBuf;

type Point = [f64; 3];

/// With the step that makes a good picture.
const SCENARIOS: [(&str, u32); 7] = [
    ("arm-pick-path", 60),
    ("cans-and-balls", 36),
    ("domino-curve", 62),
    ("lava-valley", 240),
    ("sheet-over-ball", 300),
    ("stairs-fall", 54),
    ("three-materials", 54),
];

/// A client with one scene.
struct Run {
    server: McpServer,
    /// No scene may ever have more energy than this, in J.
    most_energy: f64,
}

impl Run {
    fn new() -> Self {
        let mut run = Self {
            server: McpServer::new(),
            most_energy: f64::INFINITY,
        };
        let hello = json!({"protocolVersion": "2025-11-25", "capabilities": {}, "clientInfo": {}});
        run.request("initialize", hello);
        run
    }

    fn open(name: &str) -> Self {
        let mut run = Self::new();
        run.tool("load_preset", json!({"name": name}));
        let energy = &run.tool("inspect_physics", json!({}))["energy"];
        run.most_energy = 1.01 * energy.as_f64().unwrap() + 0.5;
        run
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let call = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let answer = self.server.handle(&call.to_string()).unwrap();
        let mut answer: Value = parse::json::from_str(&answer).unwrap();
        answer["result"].take()
    }

    fn tool(&mut self, name: &str, arguments: Value) -> Value {
        let answer = self.request("tools/call", json!({"name": name, "arguments": arguments}));
        let text = answer["content"][0]["text"].as_str().unwrap();
        assert_eq!(answer["isError"], false, "{name}: {text}");
        parse::json::from_str(text).unwrap()
    }

    /// The whole scene file.
    fn doc(&mut self) -> Value {
        let answer = self.request("resources/read", json!({"uri": "studio://scene"}));
        parse::json::from_str(answer["contents"][0]["text"].as_str().unwrap()).unwrap()
    }

    /// Goes on by some steps of 1/60 s. Nothing may fall through the floor or gain energy.
    fn steps(&mut self, steps: usize) {
        let now = self.tool("step_simulation", json!({"steps": steps}));
        assert_eq!(now["warnings"], json!([]), "{now}");
        assert!(now["energy"].as_f64().unwrap() <= self.most_energy, "{now}");
    }

    fn nodes(&mut self) -> Vec<Value> {
        let scene = self.tool("get_scene", json!({}));
        scene["nodes"].as_array().unwrap().to_vec()
    }

    /// All about the object with this name.
    fn node(&mut self, name: &str) -> Value {
        let id = self.nodes().iter().find(|n| n["name"] == name).unwrap()["id"].clone();
        self.tool("get_node", json!({"id": id}))
    }

    /// Where every object is, by its name.
    fn places(&mut self) -> HashMap<String, Point> {
        let nodes = self.nodes().into_iter();
        let place = |n: Value| Some((n["name"].as_str()?.to_string(), point(&n["position"])?));
        nodes.filter_map(place).collect()
    }
}

fn point(value: &Value) -> Option<Point> {
    FromJson::from_json(value.clone()).ok()
}

fn apart(a: Point, b: Point) -> f64 {
    let squares = a.iter().zip(b).map(|(a, b)| (a - b).powi(2));
    squares.sum::<f64>().sqrt()
}

fn path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(name)
}

fn read(name: &str) -> Value {
    let text = std::fs::read_to_string(path(name));
    parse::json::from_str(&text.unwrap_or_else(|e| panic!("{name}: {e}"))).unwrap()
}

/// JSON with one object per line, so that a diff shows what changed.
fn pretty(scene: &Value) -> String {
    let lines = scene.as_object().unwrap().iter();
    let lines = lines.map(|(key, value)| match value.as_array() {
        Some(items) if key == "nodes" => {
            let items: Vec<_> = items.iter().map(|v| format!("    {v}")).collect();
            format!("  \"{key}\": [\n{}\n  ]", items.join(",\n"))
        }
        _ => format!("  \"{key}\": {value}"),
    });
    format!("{{\n{}\n}}\n", lines.collect::<Vec<_>>().join(",\n"))
}

#[test]
fn the_calls_build_the_stored_scenes() {
    for (name, _) in SCENARIOS {
        let mut run = Run::new();
        for call in read(&format!("src/mcp/calls/{name}.json"))
            .as_array()
            .unwrap()
        {
            run.tool(call["tool"].as_str().unwrap(), call["arguments"].clone());
        }
        let scene = run.doc();
        let file = format!("scenarios/{name}.dimension.json");
        if std::env::var_os("DIMENSION_WRITE_SCENARIOS").is_some() {
            std::fs::write(path(&file), pretty(&scene)).unwrap();
            continue;
        }
        assert_eq!(scene["schema"], "dimension.studio.scene/v3");
        assert!(
            scene == read(&file),
            "{name}: write it again, see the top of this file"
        );
    }
}

#[test]
fn every_scenario_has_a_camera_and_a_picture() {
    let folder = std::env::var_os("DIMENSION_SHOTS").map(PathBuf::from);
    for (name, steps) in SCENARIOS {
        let mut run = Run::open(name);
        run.tool("step_simulation", json!({"steps": steps}));
        let picture = match &folder {
            Some(folder) => {
                let file = folder.join(format!("{name}.png"));
                json!({"output_path": file, "overwrite": true})
            }
            None => json!({"width": 48, "height": 30, "samples": 1}),
        };
        let shown = run.tool("render_screenshot", picture);
        println!("{name}: {shown}");
        assert!(shown["camera"]["eye"].is_array(), "{shown}");
    }
}

#[test]
fn cans_stand_until_a_ball_hits_them() {
    let mut run = Run::open("cans-and-balls");
    let start = run.places();
    let moved = |run: &mut Run, far: f64| {
        let now = run.places();
        let cans = start.iter().filter(|(name, _)| name.starts_with("Can "));
        cans.filter(|(name, at)| apart(now[*name], **at) > far)
            .count()
    };
    run.steps(18);
    assert_eq!(moved(&mut run, 0.01), 0, "the pyramid stands on its own");
    run.steps(460);
    let fell = moved(&mut run, 0.2);
    assert!(
        fell >= 7,
        "the balls knock most of the ten cans over, not {fell}"
    );
}

#[test]
fn the_arm_reaches_every_point_of_its_path() {
    let mut run = Run::open("arm-pick-path");
    // The motors put energy in.
    run.most_energy = f64::INFINITY;
    let scene = run.doc();
    let mut nodes = scene["nodes"].as_array().unwrap().iter();
    let path = nodes.find_map(|n| n["kind"]["waypoints"].as_array());
    let points = path.expect("the robot has a path").iter();
    let mut points: Vec<_> = points.map(|p| (point(p).unwrap(), f64::INFINITY)).collect();
    assert_eq!(points.len(), 6);
    // 0.9 points per second, so one round takes 6.7 s.
    for _ in 0..402 {
        run.steps(1);
        let now = run.places();
        for (at, nearest) in &mut points {
            *nearest = nearest.min(apart(now["gripper"], *at));
        }
        let forearm = apart(now["gripper"], now["forearm"]);
        assert!(
            (forearm - 0.39).abs() < 0.01,
            "the links stay together: {forearm} m"
        );
    }
    assert!(
        points.iter().all(|(_, nearest)| *nearest < 0.01),
        "{points:?}"
    );
}

#[test]
fn the_sheet_hangs_over_the_ball() {
    let mut run = Run::open("sheet-over-ball");
    let height = |run: &mut Run| {
        let sheet = run.node("Sheet");
        let corner = |name: &str| point(&sheet["box"][name]).unwrap()[1];
        (corner("low"), corner("high"))
    };
    run.steps(1);
    let (low, high) = height(&mut run);
    let thickness = high - low;
    assert!(thickness < 0.2, "it starts flat: {thickness} m");
    run.steps(480);
    let (low, high) = height(&mut run);
    // The top of the ball is at 1.4 m.
    let above = high - 1.4;
    assert!(
        above > 0.8 * thickness,
        "the ball does not come through: {above} m"
    );
    assert!(
        above < 1.2 * thickness + 0.02,
        "the sheet does not hover: {above} m"
    );
    assert!(low > 0.0 && low < 1.0, "the corners hang down: {low} m");
}

#[test]
fn lava_and_water_meet_in_the_valley() {
    let mut run = Run::open("lava-valley");
    let bounds = |run: &mut Run, name: &str| {
        let node = run.node(name);
        ["low", "high"].map(|end| point(&node["box"][end]).unwrap())
    };
    let land = bounds(&mut run, "Land");
    run.steps(300);
    let (lava, water) = (bounds(&mut run, "Lava"), bounds(&mut run, "Water"));
    assert!(lava[1][0] > 0.0, "the lava reaches the lake: {lava:?}");
    assert!(water[0][0] < 0.5, "the water reaches the lake: {water:?}");
    for (low, high) in [(lava[0], lava[1]), (water[0], water[1])] {
        assert!(
            low[0] > land[0][0] && high[0] < land[1][0] && low[1] > 0.0,
            "both stay on the land: {low:?} {high:?}"
        );
    }
}

#[test]
fn the_dominoes_fall_one_after_the_other() {
    let mut run = Run::open("domino-curve");
    let mut fell = [f64::INFINITY; 24];
    for step in 0..360 {
        run.steps(1);
        let now = run.places();
        for (i, when) in fell.iter_mut().enumerate() {
            // A domino is 0.72 m high, so its middle starts at 0.36 m.
            if when.is_infinite() && now[&format!("Domino {}", i + 1)][1] < 0.33 {
                *when = f64::from(step) / 60.0;
            }
        }
    }
    assert!(fell[0] > 0.1, "the first one stands until the ball comes");
    assert!(
        fell[23].is_finite(),
        "the push reaches the last one: {fell:?}"
    );
    assert!(fell.is_sorted(), "{fell:?}");
}

#[test]
fn blocks_slide_as_their_friction_says() {
    let mut run = Run::open("three-materials");
    let start = run.places();
    run.steps(60);
    let now = run.places();
    let way = |name: &str| apart(now[name], start[name]);
    // s = ½ g (sin θ − μ cos θ) t², with θ = 25° and t = 1 s.
    let (sin, cos) = 25.0_f64.to_radians().sin_cos();
    for (name, mu) in [("Ice", 0.1), ("Wood", 0.3)] {
        let (way, theory) = (way(name), 0.5 * 9.81 * (sin - mu * cos));
        assert!(
            (way / theory - 1.0).abs() < 0.02,
            "{name}: {way} m, not {theory} m"
        );
    }
    assert!(
        way("Rubber") < 0.01,
        "rubber stays, but it moved {} m",
        way("Rubber")
    );
}

#[test]
fn the_figure_falls_down_the_stairs_in_one_piece() {
    let mut run = Run::open("stairs-fall");
    let start = run.places();
    let limbs = [
        ("Chest", "Head"),
        ("Hip", "Chest"),
        ("Thigh left", "Shin left"),
        ("Upper arm right", "Forearm right"),
    ];
    for _ in 0..240 {
        run.steps(2);
        let now = run.places();
        for (a, b) in limbs {
            // Bending brings two parts closer, only a broken joint takes them apart.
            let more = apart(now[a], now[b]) - apart(start[a], start[b]);
            assert!(more < 0.04, "{a} and {b} come apart by {more} m");
        }
    }
    let now = run.places();
    assert!(
        start["Head"][1] > 2.5 && now["Head"][1] < 0.6,
        "the head is down"
    );
    assert!(
        now["Hip"][0] - start["Hip"][0] > 1.0,
        "it left the platform"
    );
}
