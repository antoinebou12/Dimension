//! Zero-dependency Model Context Protocol (MCP 2024-11-05) JSON-RPC 2.0 server for
//! Dimension Studio.
//!
//! Drives [`EditorSession`] and [`crate::offline_render`] directly in-process so AI agents and
//! scripts can create scenes, edit physics/materials/textures/lights/cameras/URDF paths/voxels,
//! step simulations, audit contacts and islands, render Mist PNG screenshots, and export
//! `.dimension.json` files or static `?scene=` share links.

use crate::offline_render::{encode_png_rgba, render_offline_rgba};
use crate::presets::PRESET_NAMES;
use crate::scene::{NodeKind, SceneDoc, SceneNode};
use crate::schema::studio_manifest_json;
use crate::session::EditorSession;
use serde_json::{Value, json};
use std::collections::HashSet;

/// Stateful MCP JSON-RPC 2.0 server wrapping a live [`EditorSession`].
pub struct StudioMcpServer {
    /// Active Studio session mutated by MCP tool calls.
    pub session: EditorSession,
}

impl Default for StudioMcpServer {
    fn default() -> Self {
        Self::new()
    }
}

impl StudioMcpServer {
    /// Creates a new MCP server initialized with the `"friction-ramp"` preset.
    #[must_use]
    pub fn new() -> Self {
        Self {
            session: EditorSession::new("friction-ramp"),
        }
    }

    /// Processes one JSON-RPC 2.0 request or notification line and returns an optional response
    /// JSON line (`None` for notifications that expect no reply).
    pub fn handle_message(&mut self, line: &str) -> Option<String> {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            return None;
        }
        let msg: Value = match serde_json::from_str(trimmed) {
            Ok(v) => v,
            Err(e) => {
                return Some(error_response(
                    Value::Null,
                    -32700,
                    &format!("parse error: {e}"),
                ));
            }
        };
        let id = msg.get("id").cloned();
        let method = msg.get("method").and_then(Value::as_str).unwrap_or("");
        let params = msg.get("params").cloned().unwrap_or_else(|| json!({}));

        // Notifications carry no `id` and expect no reply.
        if id.is_none() || method.starts_with("notifications/") {
            return None;
        }
        let req_id = id.unwrap_or(Value::Null);

        let reply = match method {
            "initialize" => ok_response(
                req_id,
                json!({
                    "protocolVersion": "2024-11-05",
                    "serverInfo": {
                        "name": "dimension-studio-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "capabilities": {
                        "tools": {},
                        "resources": {}
                    }
                }),
            ),
            "ping" => ok_response(req_id, json!({})),
            "resources/list" => ok_response(
                req_id,
                json!({
                    "resources": [
                        {
                            "uri": "studio://schema",
                            "name": "Dimension Studio Schema",
                            "description": "Self-describing JSON schema covering solvers, node kinds, textures, presets, and commands.",
                            "mimeType": "application/json"
                        },
                        {
                            "uri": "studio://scene",
                            "name": "Active Scene Document",
                            "description": "Current .dimension.json scene document.",
                            "mimeType": "application/json"
                        },
                        {
                            "uri": "studio://stats",
                            "name": "Live Simulation Stats",
                            "description": "Current simulation time, step count, body/tet/particle counts, and energy.",
                            "mimeType": "application/json"
                        }
                    ]
                }),
            ),
            "resources/read" => {
                let uri = params.get("uri").and_then(Value::as_str).unwrap_or("");
                match uri {
                    "studio://schema" => ok_response(
                        req_id,
                        json!({
                            "contents": [{
                                "uri": uri,
                                "mimeType": "application/json",
                                "text": studio_manifest_json()
                            }]
                        }),
                    ),
                    "studio://scene" => ok_response(
                        req_id,
                        json!({
                            "contents": [{
                                "uri": uri,
                                "mimeType": "application/json",
                                "text": self.session.export_pretty_json().unwrap_or_else(|_| "{}".to_string())
                            }]
                        }),
                    ),
                    "studio://stats" => ok_response(
                        req_id,
                        json!({
                            "contents": [{
                                "uri": uri,
                                "mimeType": "application/json",
                                "text": serde_json::to_string_pretty(&self.session.stats()).unwrap_or_else(|_| "{}".to_string())
                            }]
                        }),
                    ),
                    _ => error_response(req_id, -32602, &format!("unknown resource URI: {uri}")),
                }
            }
            "tools/list" => ok_response(req_id, json!({ "tools": tool_definitions() })),
            "tools/call" => {
                let name = params.get("name").and_then(Value::as_str).unwrap_or("");
                let args = params
                    .get("arguments")
                    .cloned()
                    .unwrap_or_else(|| json!({}));
                let result = self.call_tool(name, &args);
                ok_response(req_id, result)
            }
            _ => error_response(req_id, -32601, &format!("method not found: {method}")),
        };
        Some(reply)
    }

    fn call_tool(&mut self, name: &str, args: &Value) -> Value {
        let outcome = match name {
            "studio_schema" => Ok(text_content(studio_manifest_json())),
            "load_preset" => self.tool_load_preset(args),
            "new_scene" => self.tool_new_scene(args),
            "get_scene" => self.tool_get_scene(),
            "add_node" => self.tool_add_node(args),
            "update_node" => self.tool_update_node(args),
            "delete_node" => self.tool_delete_node(args),
            "duplicate_node" => self.tool_duplicate_node(args),
            "add_builtin_model" => self.tool_add_builtin_model(args),
            "mesh_edit" => self.tool_mesh_edit(args),
            "import_asset" => self.tool_import_asset(args),
            "set_physics" => self.tool_set_physics(args),
            "set_render" => self.tool_set_render(args),
            "set_robot_path" => self.tool_set_robot_path(args),
            "step_simulation" => self.tool_step_simulation(args),
            "reset_simulation" => {
                self.session.reset();
                Ok(json_content(json!({
                    "reset": true,
                    "stats": self.session.stats()
                })))
            }
            "inspect_physics" => self.tool_inspect_physics(),
            "render_screenshot" => self.tool_render_screenshot(args),
            "export_scene" => self.tool_export_scene(args),
            other => Err(format!("unknown tool '{other}'")),
        };
        match outcome {
            Ok(content) => json!({ "content": content, "isError": false }),
            Err(err) => json!({
                "content": [{ "type": "text", "text": err }],
                "isError": true
            }),
        }
    }

    fn tool_load_preset(&mut self, args: &Value) -> Result<Value, String> {
        let name = args
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing required 'name' argument".to_string())?;
        if !PRESET_NAMES.contains(&name) {
            return Err(format!(
                "unknown preset '{name}'; valid presets: {PRESET_NAMES:?}"
            ));
        }
        self.session.load_preset(name);
        Ok(json_content(json!({
            "preset": name,
            "scene_name": self.session.doc.name,
            "mode": self.session.doc.mode,
            "node_ids": self.session.doc.nodes.iter().map(|n| json!({"id": n.id, "name": n.name})).collect::<Vec<_>>(),
            "stats": self.session.stats()
        })))
    }

    fn tool_new_scene(&mut self, args: &Value) -> Result<Value, String> {
        let name = args
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("MCP Studio Scene");
        let description = args
            .get("description")
            .and_then(Value::as_str)
            .unwrap_or("Programmatically authored Dimension Studio scenario.");
        let mode = args.get("mode").and_then(Value::as_str).unwrap_or("3d");
        let is_2d = mode == "2d";
        let with_ground = args
            .get("with_ground")
            .and_then(Value::as_bool)
            .unwrap_or(true);
        let with_studio_rig = args
            .get("with_studio_rig")
            .and_then(Value::as_bool)
            .unwrap_or(true);

        let mut doc = SceneDoc {
            name: name.to_string(),
            description: description.to_string(),
            mode: if is_2d { "2d" } else { "3d" }.to_string(),
            ..SceneDoc::default()
        };
        doc.sim.dim2 = is_2d;

        if with_ground {
            let gid = doc.next_id();
            let mut floor = SceneNode::new(gid, "Floor", NodeKind::Ground { y: 0.0 });
            floor.color = "#dfe6f0".to_string();
            floor.role = "ground".to_string();
            floor.physics.dynamic = false;
            floor.physics.friction = 0.55;
            doc.nodes.push(floor);
        }
        if with_studio_rig && !is_2d {
            let lid = doc.next_id();
            let mut light = SceneNode::new(
                lid,
                "Key Light",
                NodeKind::Light {
                    kind: "point".to_string(),
                    intensity: 1.65,
                    range: 20.0,
                },
            );
            light.position = [2.6, 4.2, 2.6];
            light.color = "#fff5dc".to_string();
            light.physics.dynamic = false;
            light.role = "light".to_string();
            doc.nodes.push(light);

            let cid = doc.next_id();
            let mut cam = SceneNode::new(
                cid,
                "Studio Camera",
                NodeKind::Camera {
                    fov_deg: 45.0,
                    target: [0.0, 1.0, 0.0],
                    active: true,
                },
            );
            cam.position = [4.6, 2.8, 5.6];
            cam.color = "#38bdf8".to_string();
            cam.physics.dynamic = false;
            cam.role = "camera".to_string();
            doc.nodes.push(cam);
        }
        self.session.doc = doc;
        self.session.reset();
        Ok(json_content(json!({
            "created": true,
            "name": self.session.doc.name,
            "mode": self.session.doc.mode,
            "stats": self.session.stats()
        })))
    }

    fn tool_get_scene(&self) -> Result<Value, String> {
        Ok(json_content(json!({
            "doc": self.session.doc,
            "stats": self.session.stats()
        })))
    }

    fn tool_add_node(&mut self, args: &Value) -> Result<Value, String> {
        let kind = args
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing required 'kind' argument".to_string())?;
        let id = self.session.add_primitive(kind);
        self.apply_node_patch(id, args)?;
        let node = self
            .session
            .doc
            .node(id)
            .cloned()
            .ok_or_else(|| format!("node {id} disappeared"))?;
        Ok(json_content(json!({
            "id": id,
            "node": node,
            "stats": self.session.stats()
        })))
    }

    fn tool_update_node(&mut self, args: &Value) -> Result<Value, String> {
        let id = args
            .get("id")
            .and_then(Value::as_u64)
            .map(|v| v as u32)
            .ok_or_else(|| "missing required numeric 'id' argument".to_string())?;
        let patch = args.get("patch").unwrap_or(args);
        self.apply_node_patch(id, patch)?;
        let node = self
            .session
            .doc
            .node(id)
            .cloned()
            .ok_or_else(|| format!("node {id} not found"))?;
        Ok(json_content(json!({ "id": id, "node": node })))
    }

    fn apply_node_patch(&mut self, id: u32, patch: &Value) -> Result<(), String> {
        let mut node = self
            .session
            .doc
            .node(id)
            .cloned()
            .ok_or_else(|| format!("node {id} not found"))?;

        if let Some(v) = patch.get("name").and_then(Value::as_str) {
            node.name = v.to_string();
        }
        if let Some(v) = patch.get("visible").and_then(Value::as_bool) {
            node.visible = v;
        }
        if let Some(v) = read_vec3(patch.get("position")) {
            node.position = v;
        }
        if let Some(v) = read_vec3(patch.get("rotation_deg")) {
            node.rotation_deg = v;
        }
        if let Some(v) = patch.get("color").and_then(Value::as_str) {
            node.color = v.to_string();
        }
        if let Some(v) = patch.get("texture").and_then(Value::as_str) {
            node.texture = v.to_string();
        }
        if let Some(v) = patch.get("bump_scale").and_then(Value::as_f64) {
            node.bump_scale = v as f32;
        }
        if let Some(v) = patch.get("roughness").and_then(Value::as_f64) {
            node.roughness = v as f32;
        }
        if let Some(v) = patch.get("metallic").and_then(Value::as_f64) {
            node.metallic = v as f32;
        }
        if let Some(v) = patch.get("role").and_then(Value::as_str) {
            node.role = v.to_string();
        }
        if let Some(v) = patch.get("comment").and_then(Value::as_str) {
            node.comment = v.to_string();
        }
        if let Some(v) = patch.get("dynamic").and_then(Value::as_bool) {
            node.physics.dynamic = v;
        }
        if let Some(v) = patch.get("mass").and_then(Value::as_f64) {
            node.physics.mass = v as f32;
        }
        if let Some(v) = patch.get("friction").and_then(Value::as_f64) {
            node.physics.friction = v as f32;
        }
        if let Some(v) = patch.get("restitution").and_then(Value::as_f64) {
            node.physics.restitution = v as f32;
        }
        if let Some(v) = read_vec3(patch.get("velocity")) {
            node.physics.velocity = v;
        }
        if let Some(v) = patch.get("asymmetric_friction").and_then(Value::as_bool) {
            node.physics.asymmetric_friction = v;
        }
        if let Some(v) = patch.get("mu_forward").and_then(Value::as_f64) {
            node.physics.mu_forward = v as f32;
        }
        if let Some(v) = patch.get("mu_backward").and_then(Value::as_f64) {
            node.physics.mu_backward = v as f32;
        }

        // Kind-specific optional overrides.
        match &mut node.kind {
            NodeKind::Box { half } => {
                if let Some(h) = read_vec3(patch.get("half")) {
                    *half = h;
                }
            }
            NodeKind::Sphere { radius } => {
                if let Some(r) = patch.get("radius").and_then(Value::as_f64) {
                    *radius = r as f32;
                }
            }
            NodeKind::Light {
                kind,
                intensity,
                range,
            } => {
                if let Some(lk) = patch.get("light_kind").and_then(Value::as_str) {
                    *kind = lk.to_string();
                }
                if let Some(i) = patch.get("intensity").and_then(Value::as_f64) {
                    *intensity = i as f32;
                }
                if let Some(r) = patch.get("range").and_then(Value::as_f64) {
                    *range = r as f32;
                }
            }
            NodeKind::Camera {
                fov_deg,
                target,
                active,
            } => {
                if let Some(f) = patch.get("fov_deg").and_then(Value::as_f64) {
                    *fov_deg = f as f32;
                }
                if let Some(t) = read_vec3(patch.get("target")) {
                    *target = t;
                }
                if let Some(a) = patch.get("active").and_then(Value::as_bool) {
                    *active = a;
                }
            }
            NodeKind::StickFigure {
                muscle_arm,
                muscle_leg,
                stiffness,
            } => {
                if let Some(a) = patch.get("muscle_arm").and_then(Value::as_f64) {
                    *muscle_arm = a as f32;
                }
                if let Some(l) = patch.get("muscle_leg").and_then(Value::as_f64) {
                    *muscle_leg = l as f32;
                }
                if let Some(s) = patch.get("stiffness").and_then(Value::as_f64) {
                    *stiffness = s as f32;
                }
            }
            NodeKind::VoxelCsg {
                op,
                shape_a,
                shape_b,
                smooth_passes,
                voxel_size,
            } => {
                if let Some(o) = patch.get("op").and_then(Value::as_str) {
                    *op = o.to_string();
                }
                if let Some(a) = patch.get("shape_a").and_then(Value::as_str) {
                    *shape_a = a.to_string();
                }
                if let Some(b) = patch.get("shape_b").and_then(Value::as_str) {
                    *shape_b = b.to_string();
                }
                if let Some(p) = patch.get("smooth_passes").and_then(Value::as_u64) {
                    *smooth_passes = p as u32;
                }
                if let Some(vs) = patch.get("voxel_size").and_then(Value::as_f64) {
                    *voxel_size = vs as f32;
                }
            }
            _ => {}
        }

        let encoded =
            serde_json::to_string(&node).map_err(|e| format!("failed to serialize node: {e}"))?;
        self.session.update_node_json(id, &encoded)
    }

    fn tool_delete_node(&mut self, args: &Value) -> Result<Value, String> {
        let id = args
            .get("id")
            .and_then(Value::as_u64)
            .map(|v| v as u32)
            .ok_or_else(|| "missing required numeric 'id' argument".to_string())?;
        if !self.session.delete_node(id) {
            return Err(format!("node {id} not found"));
        }
        Ok(json_content(json!({
            "deleted": id,
            "stats": self.session.stats()
        })))
    }

    fn tool_duplicate_node(&mut self, args: &Value) -> Result<Value, String> {
        let id = args
            .get("id")
            .and_then(Value::as_u64)
            .map(|v| v as u32)
            .ok_or_else(|| "missing required numeric 'id' argument".to_string())?;
        let copy = self
            .session
            .duplicate_node(id)
            .ok_or_else(|| format!("node {id} not found"))?;
        Ok(json_content(json!({
            "source_id": id,
            "new_id": copy,
            "stats": self.session.stats()
        })))
    }

    fn tool_add_builtin_model(&mut self, args: &Value) -> Result<Value, String> {
        let name = args
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing required 'name' argument".to_string())?;
        let id = self.session.add_builtin_model(name)?;
        self.apply_node_patch(id, args)?;
        Ok(json_content(json!({
            "id": id,
            "mesh_stats": self.session.node_mesh_stats(id)
        })))
    }

    fn tool_mesh_edit(&mut self, args: &Value) -> Result<Value, String> {
        let id = args
            .get("id")
            .and_then(Value::as_u64)
            .map(|v| v as u32)
            .ok_or_else(|| "missing required numeric 'id' argument".to_string())?;
        let action = args
            .get("action")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing required 'action' argument".to_string())?;
        let stats = match action {
            "tetrahedralize" => {
                let res = args.get("resolution").and_then(Value::as_u64).unwrap_or(5) as usize;
                let soft = args
                    .get("simulate_soft")
                    .and_then(Value::as_bool)
                    .unwrap_or(true);
                self.session.tetrahedralize_node(id, res, soft)?
            }
            "smooth" => {
                let iters = args.get("iterations").and_then(Value::as_u64).unwrap_or(2) as usize;
                let lambda = args.get("lambda").and_then(Value::as_f64).unwrap_or(0.35) as f32;
                self.session.smooth_node(id, iters, lambda)?
            }
            "scale" => {
                let factor = args.get("factor").and_then(Value::as_f64).unwrap_or(1.1) as f32;
                let center = args.get("center").and_then(Value::as_bool).unwrap_or(true);
                self.session.scale_node_mesh(id, factor, center)?
            }
            "convert_voxel_to_soft" => {
                let res = args.get("resolution").and_then(Value::as_u64).unwrap_or(4) as usize;
                self.session.convert_voxel_to_soft_tet(id, res)?
            }
            other => {
                return Err(format!(
                    "unknown mesh_edit action '{other}'; expected tetrahedralize, smooth, scale, or convert_voxel_to_soft"
                ));
            }
        };
        Ok(json_content(
            json!({ "id": id, "action": action, "mesh_stats": stats }),
        ))
    }

    fn tool_import_asset(&mut self, args: &Value) -> Result<Value, String> {
        let format = args
            .get("format")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing required 'format' argument".to_string())?;
        let content = args
            .get("content")
            .and_then(Value::as_str)
            .ok_or_else(|| "missing required 'content' argument".to_string())?;
        let name = args
            .get("name")
            .and_then(Value::as_str)
            .unwrap_or("Imported Asset");
        match format {
            "urdf" => Ok(json_content(json!(self.session.import_urdf(content)?))),
            "usda" => Ok(json_content(json!(self.session.import_usda(content)?))),
            "obj" => Ok(json_content(json!(self.session.import_obj(content, name)?))),
            "stl" => Ok(json_content(json!(
                self.session.import_stl(content.as_bytes(), name)?
            ))),
            "json" => {
                self.session.import_json(content)?;
                Ok(json_content(
                    json!({ "loaded": true, "stats": self.session.stats() }),
                ))
            }
            other => Err(format!("unsupported import format '{other}'")),
        }
    }

    fn tool_set_physics(&mut self, args: &Value) -> Result<Value, String> {
        let mut sim = self.session.doc.sim.clone();
        if let Some(v) = args.get("solver").and_then(Value::as_str) {
            sim.solver = v.to_string();
        }
        if let Some(v) = args.get("soft_solver").and_then(Value::as_str) {
            sim.soft_solver = v.to_string();
        }
        if let Some(v) = read_vec3(args.get("gravity")) {
            sim.gravity = v;
        }
        if let Some(v) = args.get("dt").and_then(Value::as_f64) {
            sim.dt = v as f32;
        }
        if let Some(v) = args.get("substeps").and_then(Value::as_u64) {
            sim.substeps = v as u32;
        }
        if let Some(v) = args.get("iterations").and_then(Value::as_u64) {
            sim.iterations = v as u32;
        }
        if let Some(v) = args.get("global_friction").and_then(Value::as_f64) {
            sim.global_friction = v as f32;
        }
        if let Some(v) = args.get("global_restitution").and_then(Value::as_f64) {
            sim.global_restitution = v as f32;
        }
        if let Some(v) = args.get("rolling_friction").and_then(Value::as_f64) {
            sim.rolling_friction = v as f32;
        }
        if let Some(v) = args.get("damping").and_then(Value::as_f64) {
            sim.damping = v as f32;
        }
        if let Some(v) = args.get("sleeping").and_then(Value::as_bool) {
            sim.sleeping = v;
        }
        if let Some(v) = args.get("dim2").and_then(Value::as_bool) {
            sim.dim2 = v;
            self.session.doc.mode = if v { "2d" } else { "3d" }.to_string();
        }
        if let Some(v) = args.get("self_collision").and_then(Value::as_bool) {
            sim.self_collision = v;
        }
        if let Some(v) = args.get("asymmetric_friction").and_then(Value::as_bool) {
            sim.asymmetric_friction = v;
        }
        if let Some(v) = args.get("mu_forward").and_then(Value::as_f64) {
            sim.mu_forward = v as f32;
        }
        if let Some(v) = args.get("mu_backward").and_then(Value::as_f64) {
            sim.mu_backward = v as f32;
        }
        let encoded = serde_json::to_string(&sim).map_err(|e| e.to_string())?;
        self.session.update_sim_json(&encoded)?;
        Ok(json_content(json!({ "sim": self.session.doc.sim })))
    }

    fn tool_set_render(&mut self, args: &Value) -> Result<Value, String> {
        let mut r = self.session.doc.render.clone();
        if let Some(v) = args.get("backend").and_then(Value::as_str) {
            r.backend = v.to_string();
        }
        if let Some(v) = args.get("algorithm").and_then(Value::as_str) {
            r.algorithm = v.to_string();
        }
        if let Some(v) = args.get("mist_density").and_then(Value::as_f64) {
            r.mist_density = v as f32;
        }
        if let Some(v) = args.get("bump_strength").and_then(Value::as_f64) {
            r.bump_strength = v as f32;
        }
        if let Some(v) = args.get("ambient").and_then(Value::as_f64) {
            r.ambient = v as f32;
        }
        if let Some(v) = args.get("light_azimuth_deg").and_then(Value::as_f64) {
            r.light_azimuth_deg = v as f32;
        }
        if let Some(v) = args.get("light_elevation_deg").and_then(Value::as_f64) {
            r.light_elevation_deg = v as f32;
        }
        if let Some(v) = args.get("show_contact_clusters").and_then(Value::as_bool) {
            r.show_contact_clusters = v;
        }
        if let Some(v) = args.get("show_islands").and_then(Value::as_bool) {
            r.show_islands = v;
        }
        if let Some(v) = args.get("show_tets").and_then(Value::as_bool) {
            r.show_tets = v;
        }
        if let Some(v) = args.get("show_lights").and_then(Value::as_bool) {
            r.show_lights = v;
        }
        if let Some(v) = args.get("show_cameras").and_then(Value::as_bool) {
            r.show_cameras = v;
        }
        let encoded = serde_json::to_string(&r).map_err(|e| e.to_string())?;
        self.session.update_render_json(&encoded)?;
        Ok(json_content(json!({ "render": self.session.doc.render })))
    }

    fn tool_set_robot_path(&mut self, args: &Value) -> Result<Value, String> {
        if let Some(v) = args.get("stiff_pd").and_then(Value::as_bool) {
            self.session.doc.robot_control.stiff_pd = v;
        }
        if let Some(v) = args.get("kinematic_path").and_then(Value::as_bool) {
            self.session.doc.robot_control.kinematic_path = v;
        }
        if let Some(v) = args.get("path_speed").and_then(Value::as_f64) {
            self.session.doc.robot_control.path_speed = v as f32;
        }
        if let Some(arr) = args.get("waypoints").and_then(Value::as_array) {
            let mut wps = Vec::with_capacity(arr.len());
            for item in arr {
                let p = read_vec3(Some(item))
                    .ok_or_else(|| "each waypoint must be a 3-element numeric array".to_string())?;
                wps.push(p);
            }
            self.session.set_robot_waypoints(wps);
        }
        Ok(json_content(json!({
            "robot_control": self.session.doc.robot_control
        })))
    }

    fn tool_step_simulation(&mut self, args: &Value) -> Result<Value, String> {
        let steps = args
            .get("steps")
            .and_then(Value::as_u64)
            .unwrap_or(1)
            .clamp(1, 600);
        let dt = args
            .get("dt")
            .and_then(Value::as_f64)
            .map_or(self.session.doc.sim.dt, |v| v as f32);
        for _ in 0..steps {
            self.session.step(dt);
        }
        let state = self.session.packed_body_state();
        let all_finite = state.iter().all(|v| v.is_finite())
            && self
                .session
                .packed_soft_surfaces()
                .iter()
                .all(|v| v.is_finite());
        Ok(json_content(json!({
            "steps_executed": steps,
            "all_finite": all_finite,
            "stats": self.session.stats()
        })))
    }

    fn tool_inspect_physics(&self) -> Result<Value, String> {
        let state = self.session.packed_body_state();
        let soft = self.session.packed_soft_surfaces();
        let all_finite = state.iter().all(|v| v.is_finite()) && soft.iter().all(|v| v.is_finite());
        let overlays: Value =
            serde_json::from_str(&self.session.debug_overlays_json()).unwrap_or_else(|_| json!({}));
        let bodies: Vec<Value> = state
            .as_chunks::<19>()
            .0
            .iter()
            .map(|r| {
                let id = r[0] as u32;
                let name = self
                    .session
                    .doc
                    .node(id)
                    .map_or("body", |n| n.name.as_str());
                json!({
                    "id": id,
                    "name": name,
                    "position": [r[2], r[3], r[4]],
                    "velocity": [r[16], r[17], r[18]],
                    "sleeping": r[15] > 0.5
                })
            })
            .collect();
        Ok(json_content(json!({
            "all_finite": all_finite,
            "stats": self.session.stats(),
            "overlays": overlays,
            "bodies": bodies
        })))
    }

    fn tool_render_screenshot(&self, args: &Value) -> Result<Value, String> {
        let width = args
            .get("width")
            .and_then(Value::as_u64)
            .unwrap_or(400)
            .clamp(64, 640) as usize;
        let height = args
            .get("height")
            .and_then(Value::as_u64)
            .unwrap_or(260)
            .clamp(48, 420) as usize;
        let samples = args
            .get("samples")
            .and_then(Value::as_u64)
            .unwrap_or(2)
            .clamp(1, 8) as u32;

        // Default camera: prefer an active NodeKind::Camera in the scene, else studio 3/4 view.
        let (default_eye, default_target, default_fov) = self
            .session
            .doc
            .nodes
            .iter()
            .find_map(|n| match &n.kind {
                NodeKind::Camera {
                    fov_deg,
                    target,
                    active: true,
                } if n.visible => Some((n.position, *target, *fov_deg)),
                _ => None,
            })
            .unwrap_or(([4.8, 2.9, 6.0], [0.0, 1.0, 0.0], 45.0));

        let eye = read_vec3(args.get("eye")).unwrap_or(default_eye);
        let target = read_vec3(args.get("target")).unwrap_or(default_target);
        let fov = args
            .get("fov_deg")
            .and_then(Value::as_f64)
            .map_or(default_fov, |v| v as f32);

        let rgba = render_offline_rgba(&self.session, width, height, samples, eye, target, fov);
        let distinct: HashSet<(u8, u8, u8)> = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .step_by(11)
            .map(|p| (p[0], p[1], p[2]))
            .collect();
        let png = encode_png_rgba(width as u32, height as u32, &rgba);

        let saved_path = args.get("output_path").and_then(Value::as_str);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = saved_path {
            if let Some(parent) = std::path::Path::new(path).parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create output dir: {e}"))?;
            }
            std::fs::write(path, &png).map_err(|e| format!("failed to write PNG '{path}': {e}"))?;
        }

        let summary = json!({
            "width": width,
            "height": height,
            "samples": samples,
            "distinct_colors": distinct.len(),
            "png_bytes": png.len(),
            "output_path": saved_path
        });
        Ok(json!([
            { "type": "text", "text": serde_json::to_string_pretty(&summary).unwrap_or_default() },
            { "type": "image", "mimeType": "image/png", "data": base64_standard(&png) }
        ]))
    }

    fn tool_export_scene(&self, args: &Value) -> Result<Value, String> {
        let pretty = self.session.export_pretty_json()?;
        let compact = self.session.export_json()?;
        let encoded = base64_url_nopad(compact.as_bytes());
        let base_url = args
            .get("base_url")
            .and_then(Value::as_str)
            .unwrap_or("https://antoinebou12.github.io/Dimension/editor/");
        let share_url = format!("{base_url}?scene={encoded}");

        let output_path = args.get("output_path").and_then(Value::as_str);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(path) = output_path {
            if let Some(parent) = std::path::Path::new(path).parent()
                && !parent.as_os_str().is_empty()
            {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create output dir: {e}"))?;
            }
            std::fs::write(path, &pretty)
                .map_err(|e| format!("failed to write scene '{path}': {e}"))?;
        }

        Ok(json_content(json!({
            "scene_name": self.session.doc.name,
            "output_path": output_path,
            "share_url": share_url,
            "json_bytes": pretty.len()
        })))
    }
}

fn read_vec3(v: Option<&Value>) -> Option<[f32; 3]> {
    let arr = v?.as_array()?;
    if arr.len() != 3 {
        return None;
    }
    Some([
        arr[0].as_f64()? as f32,
        arr[1].as_f64()? as f32,
        arr[2].as_f64()? as f32,
    ])
}

fn text_content(text: String) -> Value {
    json!([{ "type": "text", "text": text }])
}

fn json_content(v: Value) -> Value {
    text_content(serde_json::to_string_pretty(&v).unwrap_or_else(|_| "{}".to_string()))
}

fn ok_response(id: Value, result: Value) -> String {
    serde_json::to_string(&json!({
        "jsonrpc": "2.0",
        "id": id,
        "result": result
    }))
    .unwrap_or_else(|_| "{}".to_string())
}

fn error_response(id: Value, code: i32, message: &str) -> String {
    serde_json::to_string(&json!({
        "jsonrpc": "2.0",
        "id": id,
        "error": { "code": code, "message": message }
    }))
    .unwrap_or_else(|_| "{}".to_string())
}

/// Encodes bytes using standard RFC 4648 base64 with `=` padding (zero external dependencies).
#[must_use]
pub fn base64_standard(bytes: &[u8]) -> String {
    encode_base64_with(
        bytes,
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/",
        true,
    )
}

/// Encodes bytes using URL-safe base64 without padding (matches `?scene=` Studio share links).
#[must_use]
pub fn base64_url_nopad(bytes: &[u8]) -> String {
    encode_base64_with(
        bytes,
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_",
        false,
    )
}

fn encode_base64_with(bytes: &[u8], alphabet: &[u8; 64], pad: bool) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = if chunk.len() > 1 {
            u32::from(chunk[1])
        } else {
            0
        };
        let b2 = if chunk.len() > 2 {
            u32::from(chunk[2])
        } else {
            0
        };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(alphabet[((n >> 18) & 63) as usize] as char);
        out.push(alphabet[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(alphabet[((n >> 6) & 63) as usize] as char);
        } else if pad {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(alphabet[(n & 63) as usize] as char);
        } else if pad {
            out.push('=');
        }
    }
    out
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "studio_schema",
            "description": "Return the self-describing Dimension Studio JSON schema (solvers, node kinds, procedural textures, presets, and commands).",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "load_preset",
            "description": "Load one of the built-in 2D or 3D Dimension Studio scene presets.",
            "inputSchema": {
                "type": "object",
                "required": ["name"],
                "properties": { "name": { "type": "string" } }
            }
        },
        {
            "name": "new_scene",
            "description": "Create a clean 2D or 3D scene with optional ground floor and studio light/camera rig.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "name": { "type": "string" },
                    "description": { "type": "string" },
                    "mode": { "type": "string", "enum": ["2d", "3d"] },
                    "with_ground": { "type": "boolean" },
                    "with_studio_rig": { "type": "boolean" }
                }
            }
        },
        {
            "name": "get_scene",
            "description": "Return the full editable SceneDoc JSON and live SessionStats.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "add_node",
            "description": "Add a primitive, light, camera, stick-figure, voxel-csg, fluid, spring, rod, or thin sheet node with optional transforms, procedural texture, bump scale, and asymmetric friction.",
            "inputSchema": {
                "type": "object",
                "required": ["kind"],
                "properties": {
                    "kind": { "type": "string" },
                    "name": { "type": "string" },
                    "position": { "type": "array", "items": { "type": "number" } },
                    "rotation_deg": { "type": "array", "items": { "type": "number" } },
                    "color": { "type": "string" },
                    "texture": { "type": "string" },
                    "bump_scale": { "type": "number" },
                    "mass": { "type": "number" },
                    "friction": { "type": "number" },
                    "restitution": { "type": "number" },
                    "dynamic": { "type": "boolean" },
                    "asymmetric_friction": { "type": "boolean" },
                    "mu_forward": { "type": "number" },
                    "mu_backward": { "type": "number" },
                    "velocity": { "type": "array", "items": { "type": "number" } }
                }
            }
        },
        {
            "name": "update_node",
            "description": "Patch any existing node's properties, transform, texture, physics, or kind parameters by id.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": {
                    "id": { "type": "integer" },
                    "patch": { "type": "object" }
                }
            }
        },
        {
            "name": "delete_node",
            "description": "Delete a node and all of its descendants and attached joints.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": { "id": { "type": "integer" } }
            }
        },
        {
            "name": "duplicate_node",
            "description": "Duplicate a scene node and return the new node id.",
            "inputSchema": {
                "type": "object",
                "required": ["id"],
                "properties": { "id": { "type": "integer" } }
            }
        },
        {
            "name": "add_builtin_model",
            "description": "Add a built-in watertight CAD model (torus, l-bracket, icosphere, cylinder, cube).",
            "inputSchema": {
                "type": "object",
                "required": ["name"],
                "properties": {
                    "name": { "type": "string" },
                    "position": { "type": "array", "items": { "type": "number" } },
                    "color": { "type": "string" },
                    "texture": { "type": "string" }
                }
            }
        },
        {
            "name": "mesh_edit",
            "description": "Tetrahedralize, Laplacian-smooth, scale a mesh node, or convert a VoxelCsg node into a deformable FEM soft tet body.",
            "inputSchema": {
                "type": "object",
                "required": ["id", "action"],
                "properties": {
                    "id": { "type": "integer" },
                    "action": { "type": "string", "enum": ["tetrahedralize", "smooth", "scale", "convert_voxel_to_soft"] },
                    "resolution": { "type": "integer" },
                    "simulate_soft": { "type": "boolean" },
                    "iterations": { "type": "integer" },
                    "lambda": { "type": "number" },
                    "factor": { "type": "number" },
                    "center": { "type": "boolean" }
                }
            }
        },
        {
            "name": "import_asset",
            "description": "Import inline URDF, USDA, OBJ, STL, or .dimension.json text into the scene.",
            "inputSchema": {
                "type": "object",
                "required": ["format", "content"],
                "properties": {
                    "format": { "type": "string", "enum": ["urdf", "usda", "obj", "stl", "json"] },
                    "content": { "type": "string" },
                    "name": { "type": "string" }
                }
            }
        },
        {
            "name": "set_physics",
            "description": "Configure global rigid/soft solver (soft-step, pbd, xpbd, avbd, cg, cr), 2D/3D mode, self-collision, and asymmetric friction.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "set_render",
            "description": "Configure WebGPU/WebGL2 backend preference, shading mode, mist density, bump intensity, and cluster/island/light/camera overlays.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "set_robot_path",
            "description": "Configure stiff PD and 3D waypoint path following for an articulated URDF robot arm.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "waypoints": { "type": "array", "items": { "type": "array", "items": { "type": "number" } } },
                    "stiff_pd": { "type": "boolean" },
                    "kinematic_path": { "type": "boolean" },
                    "path_speed": { "type": "number" }
                }
            }
        },
        {
            "name": "step_simulation",
            "description": "Advance the physics simulation by 1..600 frames and verify all rigid/soft coordinates stay finite.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "steps": { "type": "integer" },
                    "dt": { "type": "number" }
                }
            }
        },
        {
            "name": "reset_simulation",
            "description": "Reset the active simulation to its authored initial pose.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "inspect_physics",
            "description": "Audit live physics health: finite check, contact clusters, simulation islands, and body poses/velocities.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "render_screenshot",
            "description": "Render the active scene using the pure-Rust Mist raytracer, optionally save PNG to disk, and return an MCP image block.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "width": { "type": "integer" },
                    "height": { "type": "integer" },
                    "samples": { "type": "integer" },
                    "eye": { "type": "array", "items": { "type": "number" } },
                    "target": { "type": "array", "items": { "type": "number" } },
                    "fov_deg": { "type": "number" },
                    "output_path": { "type": "string" }
                }
            }
        },
        {
            "name": "export_scene",
            "description": "Export the current scene as a reusable .dimension.json file and generate a static ?scene= share link.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "output_path": { "type": "string" },
                    "base_url": { "type": "string" }
                }
            }
        }
    ])
}
