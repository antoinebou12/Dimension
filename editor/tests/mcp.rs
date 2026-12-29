use editor::{EditorSession, StudioMcpServer};
use serde_json::{Value, json};
use std::io::Write;
use std::process::{Command, Stdio};

fn call(server: &mut StudioMcpServer, id: u64, method: &str, params: Value) -> Value {
    let req = json!({
        "jsonrpc": "2.0",
        "id": id,
        "method": method,
        "params": params
    });
    let reply = server
        .handle_message(&req.to_string())
        .expect("expected JSON-RPC reply");
    serde_json::from_str(&reply).expect("valid JSON reply")
}

fn tool_call(server: &mut StudioMcpServer, id: u64, name: &str, args: Value) -> Value {
    call(
        server,
        id,
        "tools/call",
        json!({ "name": name, "arguments": args }),
    )
}

#[test]
fn mcp_handshake_resources_and_tool_catalog_conform() {
    let mut srv = StudioMcpServer::new();
    let init = call(&mut srv, 1, "initialize", json!({}));
    assert_eq!(init["result"]["protocolVersion"], "2024-11-05");
    assert_eq!(init["result"]["serverInfo"]["name"], "dimension-studio-mcp");

    // Notifications must return None.
    assert!(
        srv.handle_message(
            &json!({"jsonrpc": "2.0", "method": "notifications/initialized"}).to_string()
        )
        .is_none()
    );

    let ping = call(&mut srv, 2, "ping", json!({}));
    assert!(ping["result"].is_object());

    let tools = call(&mut srv, 3, "tools/list", json!({}));
    let list = tools["result"]["tools"].as_array().unwrap();
    assert!(
        list.len() >= 18,
        "expected >= 18 MCP tools, got {}",
        list.len()
    );
    for tool in list {
        assert!(tool["name"].is_string());
        assert!(tool["inputSchema"].is_object());
    }

    let resources = call(&mut srv, 4, "resources/list", json!({}));
    assert_eq!(
        resources["result"]["resources"].as_array().unwrap().len(),
        3
    );
    let schema_res = call(
        &mut srv,
        5,
        "resources/read",
        json!({ "uri": "studio://schema" }),
    );
    let schema_text = schema_res["result"]["contents"][0]["text"]
        .as_str()
        .unwrap();
    assert!(schema_text.contains("dimension.studio.scene/v2"));
}

#[test]
fn mcp_full_scenario_authoring_physics_audit_render_and_export() {
    let mut srv = StudioMcpServer::new();

    let created = tool_call(
        &mut srv,
        1,
        "new_scene",
        json!({ "name": "MCP Audit Scene", "mode": "3d", "with_ground": true, "with_studio_rig": true }),
    );
    assert_eq!(created["result"]["isError"], false);

    let added_csg = tool_call(
        &mut srv,
        2,
        "add_node",
        json!({
            "kind": "voxel-csg",
            "name": "Carved Block",
            "position": [0.0, 1.4, 0.0],
            "color": "#8b5cf6",
            "texture": "grid",
            "op": "subtract",
            "shape_a": "box",
            "shape_b": "sphere"
        }),
    );
    assert_eq!(added_csg["result"]["isError"], false);
    let payload: Value =
        serde_json::from_str(added_csg["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    let csg_id = payload["id"].as_u64().unwrap();

    let converted = tool_call(
        &mut srv,
        3,
        "mesh_edit",
        json!({ "id": csg_id, "action": "convert_voxel_to_soft", "resolution": 4 }),
    );
    assert_eq!(converted["result"]["isError"], false);

    let added_box = tool_call(
        &mut srv,
        4,
        "add_node",
        json!({
            "kind": "box",
            "name": "Asymmetric Slider",
            "position": [1.5, 0.5, 0.0],
            "color": "#f97316",
            "texture": "wood",
            "asymmetric_friction": true,
            "mu_forward": 0.08,
            "mu_backward": 0.92,
            "velocity": [3.0, 0.0, 0.0]
        }),
    );
    assert_eq!(added_box["result"]["isError"], false);

    let phys = tool_call(
        &mut srv,
        5,
        "set_physics",
        json!({ "solver": "avbd", "self_collision": true }),
    );
    assert_eq!(phys["result"]["isError"], false);

    let stepped = tool_call(&mut srv, 6, "step_simulation", json!({ "steps": 30 }));
    let step_json: Value =
        serde_json::from_str(stepped["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(step_json["all_finite"], true);

    let audit = tool_call(&mut srv, 7, "inspect_physics", json!({}));
    let audit_json: Value =
        serde_json::from_str(audit["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(audit_json["all_finite"], true);
    assert!(audit_json["stats"]["tet_count"].as_u64().unwrap() > 0);

    let shot = tool_call(
        &mut srv,
        8,
        "render_screenshot",
        json!({ "width": 128, "height": 84, "samples": 1 }),
    );
    assert_eq!(shot["result"]["isError"], false);
    let content = shot["result"]["content"].as_array().unwrap();
    assert_eq!(content.len(), 2);
    assert_eq!(content[1]["type"], "image");
    assert_eq!(content[1]["mimeType"], "image/png");
    let b64 = content[1]["data"].as_str().unwrap();
    assert!(b64.starts_with("iVBORw0KGgo"), "expected base64 PNG header");

    let exported = tool_call(&mut srv, 9, "export_scene", json!({}));
    let exp_json: Value =
        serde_json::from_str(exported["result"]["content"][0]["text"].as_str().unwrap()).unwrap();
    assert!(exp_json["share_url"].as_str().unwrap().contains("?scene="));
}

#[test]
fn mcp_error_handling_audit() {
    let mut srv = StudioMcpServer::new();
    let bad_json: Value = serde_json::from_str(&srv.handle_message("{broken").unwrap()).unwrap();
    assert_eq!(bad_json["error"]["code"], -32700);

    let bad_method = call(&mut srv, 1, "does/not/exist", json!({}));
    assert_eq!(bad_method["error"]["code"], -32601);

    let bad_tool = tool_call(&mut srv, 2, "no_such_tool", json!({}));
    assert_eq!(bad_tool["result"]["isError"], true);

    let bad_delete = tool_call(&mut srv, 3, "delete_node", json!({ "id": 999_999 }));
    assert_eq!(bad_delete["result"]["isError"], true);
}

#[test]
fn mcp_stdio_binary_roundtrip() {
    let exe = env!("CARGO_BIN_EXE_dimension-studio-mcp");
    let mut child = Command::new(exe)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn dimension-studio-mcp");

    {
        let stdin = child.stdin.as_mut().unwrap();
        writeln!(
            stdin,
            "{}",
            json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {}})
        )
        .unwrap();
        writeln!(
            stdin,
            "{}",
            json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "load_preset", "arguments": {"name": "robot-arm"}}})
        )
        .unwrap();
        writeln!(
            stdin,
            "{}",
            json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call", "params": {"name": "step_simulation", "arguments": {"steps": 25}}})
        )
        .unwrap();
        writeln!(
            stdin,
            "{}",
            json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call", "params": {"name": "render_screenshot", "arguments": {"width": 96, "height": 64, "samples": 1}}})
        )
        .unwrap();
    }

    let output = child.wait_with_output().expect("wait mcp process");
    assert!(output.status.success());
    let stdout = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<Value> = stdout
        .lines()
        .map(|l| serde_json::from_str(l).expect("valid JSON line"))
        .collect();
    assert_eq!(lines.len(), 4);
    assert_eq!(
        lines[0]["result"]["serverInfo"]["name"],
        "dimension-studio-mcp"
    );
    assert_eq!(lines[1]["result"]["isError"], false);
    assert_eq!(lines[2]["result"]["isError"], false);
    assert!(
        lines[3]["result"]["content"][1]["data"]
            .as_str()
            .unwrap()
            .starts_with("iVBORw0KGgo")
    );
}

#[test]
fn all_saved_showcase_scenarios_load_and_step_cleanly() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("scenarios");
    if !dir.exists() {
        return;
    }
    let mut count = 0usize;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        let mut session = EditorSession::new("sandbox");
        session
            .import_json(&text)
            .unwrap_or_else(|e| panic!("failed to load {}: {e}", path.display()));
        for _ in 0..60 {
            session.step(1.0 / 60.0);
        }
        assert!(
            session.packed_body_state().iter().all(|v| v.is_finite()),
            "scenario {} produced non-finite rigid state",
            path.display()
        );
        assert!(
            session.packed_soft_surfaces().iter().all(|v| v.is_finite()),
            "scenario {} produced non-finite soft state",
            path.display()
        );
        count += 1;
    }
    assert!(
        count >= 4,
        "expected at least 4 showcase scenarios in editor/scenarios/, found {count}"
    );
}
