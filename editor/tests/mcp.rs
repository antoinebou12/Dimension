//! The MCP server as a client sees it: messages in, messages out.

use editor::mcp::{HANDSHAKE_VERSIONS, McpServer, PROTOCOL_VERSION};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// A client of 2025-11-25 that already shook hands.
struct Client(McpServer);

impl Client {
    fn new() -> Self {
        let mut client = Self(McpServer::new());
        let answer = client.request("initialize", hello("2025-11-25"));
        assert_eq!(answer["result"]["protocolVersion"], "2025-11-25");
        client
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let request = json!({"jsonrpc": "2.0", "id": 5, "method": method, "params": params});
        let answer = self.0.handle(&request.to_string()).unwrap();
        assert!(!answer.contains('\n'), "one message is one line");
        let answer: Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(answer["id"], 5);
        answer
    }

    /// The JSON that a tool returns, or what it says about a mistake.
    fn try_tool(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
        let answer = self.request("tools/call", json!({"name": name, "arguments": arguments}));
        let result = &answer["result"];
        let mut blocks = result["content"].as_array().unwrap().iter();
        let text = blocks.find_map(|b| b["text"].as_str()).unwrap();
        match result["isError"].as_bool().unwrap() {
            true => Err(text.to_string()),
            false => Ok(serde_json::from_str(text).unwrap()),
        }
    }

    fn tool(&mut self, name: &str, arguments: Value) -> Value {
        let answer = self.try_tool(name, arguments.clone());
        answer.unwrap_or_else(|e| panic!("{name} {arguments}: {e}"))
    }

    /// Runs commands as one step and returns their results.
    fn edit(&mut self, commands: Value) -> Value {
        self.tool("edit_scene", json!({"commands": commands}))["results"].clone()
    }

    /// The whole scene file.
    fn scene(&mut self, id: &str) -> Value {
        self.resource(&format!("studio://scene/{id}"))
    }

    fn position(&mut self, id: &Value) -> [f64; 3] {
        let node = self.tool("get_node", json!({"id": id}));
        serde_json::from_value(node["position"].clone()).unwrap()
    }

    fn resource(&mut self, uri: &str) -> Value {
        let answer = self.request("resources/read", json!({"uri": uri}));
        let text = answer["result"]["contents"][0]["text"].as_str();
        serde_json::from_str(text.unwrap_or_else(|| panic!("{uri}: {answer}"))).unwrap()
    }
}

fn hello(version: &str) -> Value {
    json!({"protocolVersion": version, "capabilities": {},
        "clientInfo": {"name": "test", "version": "1"}})
}

#[test]
fn messages_get_the_answer_that_the_protocol_asks_for() {
    let mut server = McpServer::new();
    let mut code = |message: &str| {
        let answer: Value = serde_json::from_str(&server.handle(message).unwrap()).unwrap();
        (
            answer["error"]["code"].as_i64().unwrap(),
            answer["id"].clone(),
        )
    };
    // Deep nesting must not overflow the stack.
    for text in ["{\"id\": 1, ", "hello", &"[".repeat(100_000)] {
        assert_eq!(code(text), (-32700, Value::Null));
    }
    for (text, expected, id) in [
        (
            r#"[{"jsonrpc":"2.0","id":1,"method":"ping"}]"#,
            -32600,
            json!(null),
        ),
        (r#"{"id":"a-7","method":"ping"}"#, -32600, json!("a-7")),
        (
            r#"{"jsonrpc":"2.0","id":1.5,"method":"ping"}"#,
            -32600,
            json!(null),
        ),
        (r#"{"jsonrpc":"2.0","id":1,"method":7}"#, -32600, json!(1)),
        (
            r#"{"jsonrpc":"2.0","id":1,"method":"ping","params":[1]}"#,
            -32602,
            json!(1),
        ),
        // Neither a handshake nor a version.
        (
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
            -32602,
            json!(1),
        ),
    ] {
        assert_eq!(code(text), (expected, id), "{text}");
    }

    for (asked, answered) in [
        ("2024-11-05", "2024-11-05"),
        ("2025-06-18", "2025-06-18"),
        ("1999-01-01", HANDSHAKE_VERSIONS[0]),
    ] {
        let answer = Client(McpServer::new()).request("initialize", hello(asked));
        assert_eq!(answer["result"]["protocolVersion"], answered);
        let name = &answer["result"]["serverInfo"]["name"];
        assert_eq!(name, "dimension-studio-mcp");
    }

    let mut client = Client::new();
    for (method, params, expected) in [
        ("scenes/burn", json!({}), -32601),
        ("tools/call", json!({"name": "rm"}), -32602),
        (
            "tools/call",
            json!({"name": "list_scenes", "arguments": [1]}),
            -32602,
        ),
        ("tools/list", json!({"cursor": "2"}), -32602),
        (
            "resources/read",
            json!({"uri": "file:///etc/passwd"}),
            -32002,
        ),
        (
            "resources/read",
            json!({"uri": "studio://scene/../schema"}),
            -32002,
        ),
    ] {
        let answer = client.request(method, params);
        assert_eq!(answer["error"]["code"], expected, "{answer}");
    }

    // Without an id there is no answer, and nothing happens.
    let open = json!({"name": "new_scene", "arguments": {}});
    for message in [
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        json!({"jsonrpc": "2.0", "method": "tools/call", "params": open}),
        json!({"jsonrpc": "2.0", "id": 3, "result": {}}),
    ] {
        assert_eq!(client.0.handle(&message.to_string()), None, "{message}");
    }
    let scenes = client.tool("list_scenes", json!({}))["scenes"].clone();
    assert_eq!(scenes.as_array().unwrap().len(), 1, "{scenes}");
}

#[test]
fn the_revision_without_a_handshake_works() {
    let mut client = Client(McpServer::new());
    let mut ask = |method: &str, mut params: Value, version: &str| {
        params["_meta"] = json!({
            "io.modelcontextprotocol/protocolVersion": version,
            "io.modelcontextprotocol/clientCapabilities": {},
        });
        client.request(method, params)
    };
    let found = &ask("server/discover", json!({}), PROTOCOL_VERSION)["result"];
    assert_eq!(found["resultType"], "complete");
    assert_eq!(found["supportedVersions"][0], PROTOCOL_VERSION);
    assert!(found["ttlMs"].as_u64() > Some(0));

    let open = json!({"name": "new_scene", "arguments": {}});
    let opened = &ask("tools/call", open, PROTOCOL_VERSION)["result"];
    assert_eq!(opened["isError"], false);
    let live = json!({"uri": "studio://scene/scene-2/stats"});
    let live = &ask("resources/read", live, PROTOCOL_VERSION)["result"];
    // Numbers of a scene that runs must not come from a cache.
    assert_eq!(
        (&live["ttlMs"], &live["cacheScope"]),
        (&json!(0), &json!("private"))
    );

    let other = &ask("tools/list", json!({}), "2030-01-01")["error"];
    assert_eq!(other["code"], -32022);
    assert_eq!(other["data"]["supported"][0], PROTOCOL_VERSION);
}

#[test]
fn mistakes_are_explained_and_change_nothing() {
    let mut client = Client::new();
    // A floor, a cube and a camera.
    client.tool("load_preset", json!({"name": "sandbox"}));
    let before = client.scene("scene-2");
    let mut twins = before.clone();
    twins["nodes"][1]["id"] = twins["nodes"][0]["id"].clone();

    let edit = |commands: Value| ("edit_scene", json!({"commands": commands}));
    let import =
        |format: &str, text: &str| ("import_asset", json!({"format": format, "content": text}));
    let checks = [
        (
            ("step_simulation", json!({"steps": 1_000_000})),
            "from 1 to 1200",
        ),
        (("step_simulation", json!({"steps": "ten"})), "not \"ten\""),
        (
            ("step_simulation", json!({"stepz": 10})),
            "unknown argument",
        ),
        (("edit_scene", json!({})), "'commands' is missing"),
        (edit(json!([])), "a list of 1 to 500"),
        (edit(json!([{"type": "explode"}])), "one of: add, set"),
        (edit(json!([{"type": "add"}])), "add: 'kind' is missing"),
        (
            edit(json!([{"type": "add", "kind": "teapot"}])),
            "one of: box",
        ),
        (
            edit(json!([{"type": "add", "kind": "box", "at": [0, 1]}])),
            "3 numbers",
        ),
        (
            edit(json!([{"type": "add", "kind": "box", "colour": "red"}])),
            "commands[0]: add: unknown",
        ),
        // The first one is good, but all have to be.
        (
            edit(json!([{"type": "add", "kind": "box"},
            {"type": "add", "kind": "box", "set": {"physics.mass": -1}}])),
            "Command 2 of 2",
        ),
        (
            edit(json!([{"type": "set", "id": 2, "path": "physics.mas", "value": 1}])),
            "\"physics.mas\"",
        ),
        (
            edit(json!([{"type": "set", "id": 77, "path": "physics.mass", "value": 1}])),
            "no object 77",
        ),
        (edit(json!([{"type": "delete"}])), "Command 1 of 1"),
        (
            edit(json!([{"type": "reparent", "id": 2, "parent": 2}])),
            "below itself",
        ),
        (
            edit(json!([{"type": "joint", "a": 2, "b": 2, "kind": "ball"}])),
            "two different",
        ),
        (
            edit(json!([{"type": "cut", "origin": [0, 0, 0], "normal": [0, 0, 0]}])),
            "Command 1",
        ),
        (("get_node", json!({"id": 77})), "no object 77"),
        (
            ("load_preset", json!({"name": "atlantis"})),
            "one of: arm-pick-path",
        ),
        (
            ("render_screenshot", json!({"eye": [1, 1, 1]})),
            "belong together",
        ),
        (
            (
                "render_screenshot",
                json!({"eye": [1, 1, 1], "target": [1, 1, 1]}),
            ),
            "same point",
        ),
        (
            ("export_scene", json!({"output_path": "scene.exe"})),
            "end with .json",
        ),
        (
            ("export_scene", json!({"format": "glb"})),
            "needs an 'output_path'",
        ),
        (import("urdf", "<robot"), ""),
        (import("obj", "f 1 2 3"), ""),
        (import("stl", ""), ""),
        (import("json", "{\"nodes\": 3}"), ""),
        (import("json", &twins.to_string()), ""),
    ];
    for ((tool, mut arguments), expected) in checks {
        arguments["scene_id"] = "scene-2".into();
        let error = client.try_tool(tool, arguments.clone()).unwrap_err();
        assert!(
            !error.is_empty() && error.contains(expected),
            "{tool} {arguments}: {error}"
        );
    }
    assert_eq!(client.scene("scene-2"), before);
    client.tool("step_simulation", json!({"steps": 5}));
    let (tool, late) =
        edit(json!([{"type": "add", "kind": "box"}, {"type": "delete", "ids": [77]}]));
    let error = client.try_tool(tool, late).unwrap_err();
    assert!(error.contains("2 of 2"), "{error}");
    assert_eq!(client.scene("scene-2"), before);
    let now = client.tool("inspect_physics", json!({"scene_id": "scene-2"}));
    assert_eq!(now["steps"], 5, "the simulation goes on");

    // Whatever a value is, the server goes on. A panic would end the program.
    let odd = [
        json!(null),
        json!(true),
        json!(0),
        json!(1),
        json!(1e300),
        json!("ä".repeat(100)),
        json!([]),
        json!([0, 0, 0]),
        json!([1e30, -1e30, 0]),
        json!([[1, 2], 3]),
        json!({}),
    ];
    let good = json!({"a": 2, "b": 4, "id": 2, "kind": "sphere", "path": "transform.scale",
        "value": [1, 1, 1], "op": "union", "pieces": 3, "recipe": "wood", "method": "box",
        "name": "Thing", "normal": [1, 0, 0], "origin": [0, 0.5, 0]});
    let spare = json!([{"type": "add", "kind": "box", "at": [0.5, 0, 0]}]);
    client.edit(spare);
    let tools = client.request("tools/list", json!({}))["result"]["tools"].clone();
    for tool in tools.as_array().unwrap() {
        let name = tool["name"].as_str().unwrap();
        assert!(tool["description"].is_string() && tool["annotations"].is_object());
        for (param, schema) in tool["inputSchema"]["properties"].as_object().unwrap() {
            let known = schema["type"].is_string() && schema["description"].is_string();
            assert!(known, "{name}.{param}");
            for value in &odd {
                let _ = client.try_tool(name, json!({"scene_id": "scene-2", param: value}));
            }
        }
    }
    let edit_scene = tools
        .as_array()
        .unwrap()
        .iter()
        .find(|t| t["name"] == "edit_scene")
        .unwrap();
    let forms = &edit_scene["inputSchema"]["properties"]["commands"]["items"]["anyOf"];
    for form in forms.as_array().unwrap() {
        let params = form["properties"].as_object().unwrap();
        for param in params.keys().filter(|name| *name != "type") {
            for value in &odd {
                let mut command = json!({"type": form["properties"]["type"]["const"]});
                for name in params.keys().filter(|name| good.get(name).is_some()) {
                    command[name] = good[name].clone();
                }
                command[param] = value.clone();
                let step = json!({"scene_id": "scene-2", "commands": [command]});
                if client.try_tool("edit_scene", step).is_ok() {
                    client.tool("undo", json!({"scene_id": "scene-2"}));
                }
            }
        }
    }

    // Only so many scenes fit, and an old id never opens a new one.
    let more = (0..100).take_while(|_| client.try_tool("new_scene", json!({})).is_ok());
    assert!(more.count() < 32);
    let scenes = client.tool("list_scenes", json!({}))["scenes"].clone();
    let last = scenes.as_array().unwrap().last().unwrap()["scene_id"].clone();
    client.tool("close_scene", json!({"scene_id": last}));
    let next = client.tool("new_scene", json!({}))["scene_id"].clone();
    assert_ne!(next, last);
    let gone = client.try_tool("get_scene", json!({"scene_id": last}));
    let error = gone.unwrap_err();
    assert!(error.contains(next.as_str().unwrap()), "{error}");
}

#[test]
fn everything_that_the_schema_lists_can_be_added_and_set() {
    let mut client = Client::new();
    let schema = client.tool("studio_schema", json!({}));
    for (space, kinds) in schema["kinds"].as_object().unwrap() {
        client.tool("new_scene", json!({"space": space}));
        // On the floor, a joint of 2D fails.
        let y = if space == "2d" { 1.0 } else { 0.0 };
        for kind in kinds.as_object().unwrap().keys() {
            let about = client.tool("studio_schema", json!({"space": space, "kind": kind}));
            let properties = about["properties"].as_array().unwrap();
            assert!(!properties.is_empty(), "{space} {kind}");
            let set = properties
                .iter()
                .map(|p| (p["path"].as_str().unwrap().into(), p["value"].clone()));
            let set: serde_json::Map<_, _> = set.collect();
            let made =
                client.edit(json!([{"type": "add", "kind": kind, "at": [0, y, 0], "set": set}]));
            assert!(made[0]["ids"][0].is_number(), "{space} {kind}");
        }
        for property in client.tool("get_node", json!({}))["properties"]
            .as_array()
            .unwrap()
        {
            let [path, value] = [&property["path"], &property["value"]];
            client.edit(json!([{"type": "set", "path": path, "value": value}]));
        }
    }
    for preset in schema["presets"].as_array().unwrap() {
        let [name, space] = [&preset["name"], &preset["space"]];
        let opened = client.tool("load_preset", json!({"name": name, "space": space}));
        assert_eq!(&opened["space"], space, "{name}");
        client.tool("close_scene", json!({}));
    }
}

const TETRAHEDRON: [[[u8; 3]; 3]; 4] = [
    [[0, 0, 0], [0, 1, 0], [1, 0, 0]],
    [[0, 0, 0], [1, 0, 0], [0, 0, 1]],
    [[1, 0, 0], [0, 1, 0], [0, 0, 1]],
    [[0, 1, 0], [0, 0, 0], [0, 0, 1]],
];

const URDF: &str = r#"<robot name="lamp">
  <link name="foot"><visual><geometry><box size="0.4 0.4 0.1"/></geometry></visual></link>
  <link name="arm"><visual><origin xyz="0 0 0.3"/><geometry><cylinder radius="0.05" length="0.6"/></geometry></visual></link>
  <joint name="knee" type="continuous"><parent link="foot"/><child link="arm"/><axis xyz="1 0 0"/></joint>
</robot>"#;

#[test]
fn a_3d_scene_can_be_built_run_looked_at_and_taken_out() {
    let mut client = Client::new();
    client.tool("new_scene", json!({"name": "Workbench"}));
    let ball = json!({"shape.radius": 0.25, "physics.mass": 2, "material.color": "#ef6b73"});
    let made = client.edit(json!([
        {"type": "set", "path": "world.gravity", "value": [0, -5, 0]},
        {"type": "add", "kind": "sphere", "name": "Ball", "at": [4, 2.75, 0], "set": ball},
        // Without ids, a command works on what the one before made.
        {"type": "duplicate"},
        {"type": "add", "kind": "torus", "at": [0, 2, 4]},
        {"type": "smooth"},
        {"type": "tetrahedralize", "amount": 6},
        {"type": "add", "kind": "box", "at": [0, 0, -4]},
        {"type": "fracture", "pieces": 5},
        {"type": "add", "kind": "box", "at": [-4, 1, 0], "set": {"physics.motion": "static"}},
        {"type": "add", "kind": "cylinder", "at": [-4, 0, 0]},
    ]));
    let id = |i: usize| made[i]["ids"][0].clone();
    let [ball, copy, box_id, cylinder] = [id(1), id(2), id(8), id(9)];
    assert_eq!(made[7]["ids"].as_array().unwrap().len(), 5, "{made}");
    let hinge = json!([{"type": "joint", "a": box_id, "b": cylinder, "kind": "hinge", "limits": [-30, 30]}]);
    let hinge = client.edit(hinge)[0]["ids"][0].clone();
    let shown = client.tool("get_node", json!({"id": hinge}));
    assert_eq!(
        (&shown["kind"], &shown["parent"]),
        (&json!("hinge"), &box_id)
    );

    let shown = client.tool("get_node", json!({"id": ball}));
    assert_eq!(shown["name"], "Ball");
    assert_eq!(shown["position"], json!([4.0, 3.0, 0.0]));
    assert_eq!(shown["box"]["low"][1], 2.75);
    let mut properties = shown["properties"].as_array().unwrap().iter();
    let mass = properties.find(|p| p["path"] == "physics.mass").unwrap();
    assert_eq!((&mass["value"], &mass["unit"]), (&json!(2.0), &json!("kg")));
    assert!(mass["max"].is_number());

    client.tool("step_simulation", json!({"steps": 30}));
    let y = client.position(&ball)[1];
    // Half a second of free fall: 3 m − ½ · 5 m/s² · (0.5 s)².
    assert!((y - 2.375).abs() < 0.06, "y = {y}");
    client.tool("step_simulation", json!({"steps": 300}));
    let y = client.position(&ball)[1];
    assert!((y - 0.25).abs() < 0.02, "it rests on the floor, y = {y}");
    let health = client.tool("inspect_physics", json!({}));
    assert!(health["contacts"].as_u64() >= Some(4), "{health}");
    assert_eq!(health["warnings"], json!([]));
    let mut bodies = health["body_list"].as_array().unwrap().iter();
    let row = bodies.find(|b| b["id"] == ball).unwrap();
    assert_eq!(row["position"][1].as_f64(), Some(y));

    // An edit does not stop the simulation, and each call is a step of undo of its own.
    let color = |color: &str| json!([{"type": "set", "id": copy, "path": "material.color", "value": color}]);
    client.edit(color("#112233"));
    client.edit(color("#445566"));
    client.tool("undo", json!({}));
    let mut nodes = client.scene("scene-2")["nodes"]
        .as_array()
        .unwrap()
        .clone()
        .into_iter();
    let copied = nodes.find(|n| n["id"] == copy).unwrap();
    assert_eq!(copied["material"]["color"], "#112233");
    client.tool("redo", json!({}));
    assert!((client.position(&ball)[1] - y).abs() < 1e-3);
    let cut = client
        .edit(json!([{"type": "cut", "origin": [4, 0.25, 0], "normal": [1, 0, 0], "ids": [ball]}]));
    assert_eq!(cut[0]["ids"].as_array().unwrap().len(), 2, "{cut}");
    let again = client.tool("reset_simulation", json!({}));
    assert_eq!(again["time"], 0.0);

    let folder = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("studio-mcp");
    let _ = std::fs::remove_dir_all(&folder);
    let file = |name: &str| folder.join(name);
    let png = file("new/view.png");
    let picture = json!({"width": 96, "height": 64, "samples": 1, "output_path": png});
    let call = json!({"name": "render_screenshot", "arguments": picture});
    let answer = client.request("tools/call", call);
    let image = &answer["result"]["content"][1];
    assert_eq!(
        (&image["type"], &image["mimeType"]),
        (&json!("image"), &json!("image/png")),
        "{answer}"
    );
    // The start of a PNG file: its signature, then 96 and 64 pixels.
    let start = "iVBORw0KGgoAAAANSUhEUgAAAGAAAABA";
    assert!(image["data"].as_str().unwrap().starts_with(start));
    assert_eq!(&std::fs::read(&png).unwrap()[1..4], b"PNG");

    for (format, name, start) in [
        ("glb", "scene.glb", "glTF"),
        ("usdz", "scene.usdz", "PK"),
        ("usda", "scene.usda", "#usda"),
        ("ecs", "scene.ecs.json", "{"),
        ("obj", "scene.zip", "PK"),
        ("stl", "scene.stl", "Written by"),
        ("csv", "scene.csv", "time,"),
    ] {
        let options = json!({"format": format, "output_path": file(name)});
        let written = client.tool("export_scene", options);
        let bytes = std::fs::read(file(name)).unwrap();
        assert_eq!(written["bytes"], bytes.len(), "{format}");
        let head = String::from_utf8_lossy(&bytes[..start.len()]).into_owned();
        assert_eq!(head, start, "{format}");
    }
    let scene = client.scene("scene-2");
    let saved = file("scene.dimension.json");
    let done = client.tool("export_scene", json!({"output_path": saved}));
    let link = done["share_url"].as_str().unwrap();
    let (page, code) = link.split_once("#s=").unwrap();
    assert!(
        page.starts_with("https://") && code.len() < scene.to_string().len(),
        "{link}"
    );
    assert!(
        code.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-_".contains(&b)),
        "{link}"
    );
    // A file that exists stays as it is, unless the call says otherwise.
    std::fs::write(&saved, "mine").unwrap();
    let refused = client.try_tool("export_scene", json!({"output_path": saved}));
    assert!(refused.unwrap_err().contains("overwrite"));
    assert_eq!(std::fs::read_to_string(&saved).unwrap(), "mine");
    client.tool(
        "export_scene",
        json!({"output_path": saved, "overwrite": true}),
    );

    // The scene file opens in another scene and turns it into a 3D one.
    client.tool("new_scene", json!({"space": "2d"}));
    let read = |name: &str| std::fs::read_to_string(file(name)).unwrap();
    let text = read("scene.dimension.json");
    client.tool("import_asset", json!({"format": "json", "content": text}));
    assert_eq!(client.scene("scene-3"), scene);
    client.tool("new_scene", json!({}));
    let corners = TETRAHEDRON.map(|t| t.map(|[x, y, z]| format!("vertex {x} {y} {z}\n")).concat());
    let facets = corners.map(|c| format!("facet normal 0 0 0\nouter loop\n{c}endloop\nendfacet\n"));
    let stl = format!("solid t\n{}endsolid t\n", facets.concat());
    let obj = "v 0 0 0\nv 1 0 0\nv 0 1 0\nv 0 0 1\nf 1 3 2\nf 1 2 4\nf 2 3 4\nf 3 1 4\n";
    for (format, content) in [
        ("urdf", URDF),
        ("obj", obj),
        ("stl", &stl),
        ("usda", &read("scene.usda")),
        ("ecs", &read("scene.ecs.json")),
    ] {
        let import = json!({"format": format, "content": content, "name": "Thing"});
        let report = client.tool("import_asset", import);
        assert!(report["ids"][0].is_number(), "{format}: {report}");
    }

    let resources = client.request("resources/list", json!({}))["result"]["resources"].clone();
    for resource in resources.as_array().unwrap() {
        let uri = resource["uri"].as_str().unwrap();
        assert!(client.resource(uri).is_object(), "{uri}");
    }
}

#[test]
fn a_2d_scene_runs_and_says_that_it_has_no_picture() {
    let mut client = Client::new();
    client.tool("new_scene", json!({"space": "2d"}));
    let made = client.edit(json!([
        {"type": "add", "kind": "rectangle", "name": "Post", "at": [0, 3, 0],
         "set": {"physics.motion": "static"}},
        {"type": "add", "kind": "plank", "name": "Arm", "at": [0, 2, 0]},
        {"type": "joint", "a": 2, "b": 3, "kind": "motor", "anchor": [0, 3, 0]},
        {"type": "add", "kind": "circle", "name": "Wheel", "at": [8, 4, 0]},
    ]));
    let wheel = made[3]["ids"][0].clone();
    let start = client.position(&wheel)[1];
    let after = client.tool("step_simulation", json!({"steps": 20}));
    assert_eq!(after["steps_done"], 20);
    // ½ · 9.81 m/s² · (⅓ s)².
    let fell = start - client.position(&wheel)[1];
    assert!((fell - 0.545).abs() < 0.05, "{fell}");
    let y = client.position(&wheel)[1];
    let cut = client.edit(json!([{"type": "cut", "from": [6, y], "to": [10, y], "ids": [wheel]}]));
    assert_eq!(cut[0]["ids"].as_array().unwrap().len(), 2, "{cut}");
    let refused = client.try_tool("render_screenshot", json!({})).unwrap_err();
    assert!(refused.contains("only 3D scenes"), "{refused}");
    assert!(client.tool("export_scene", json!({}))["share_url"].is_string());
}

#[test]
fn the_program_talks_over_pipes_and_stops_when_the_input_ends() {
    let mut program = Command::new(env!("CARGO_BIN_EXE_dimension-studio-mcp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = program.stdin.take().unwrap();
    let mut lines = BufReader::new(program.stdout.take().unwrap()).lines();
    let mut ask = |message: Value| -> Value {
        // A line may end like on Windows.
        write!(input, "{message}\r\n").unwrap();
        serde_json::from_str(&lines.next().unwrap().unwrap()).unwrap()
    };
    let request = |id: Value, method: &str, params: Value| json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params});
    let answer = ask(request(json!(1), "initialize", hello("2025-11-25")));
    let name = &answer["result"]["serverInfo"]["name"];
    assert_eq!(name, "dimension-studio-mcp");
    assert_eq!(ask(json!("no request"))["error"]["code"], -32600);
    let open = json!({"name": "load_preset", "arguments": {"name": "sandbox"}});
    let answer = ask(request(json!("x"), "tools/call", open));
    assert_eq!(
        (&answer["id"], &answer["result"]["isError"]),
        (&json!("x"), &json!(false))
    );
    // The notification has no answer, so the next line belongs to the request after it.
    writeln!(
        input,
        "{}",
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"})
    )
    .unwrap();
    writeln!(input, "{}", request(json!(2), "ping", json!({}))).unwrap();
    drop(input);
    let rest: Vec<Value> = lines
        .map(|l| serde_json::from_str(&l.unwrap()).unwrap())
        .collect();
    assert_eq!(rest, [json!({"jsonrpc": "2.0", "id": 2, "result": {}})]);
    assert!(program.wait().unwrap().success());
}
