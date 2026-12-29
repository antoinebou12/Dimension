//! WebAssembly bindings for Dimension Studio.

use crate::model_ops::BUILTIN_MODELS;
use crate::offline_render::render_offline_rgba;
use crate::presets::{PRESET_NAMES, SAMPLE_OBJ, SAMPLE_STL, SAMPLE_URDF, SAMPLE_USDA};
use crate::schema::studio_manifest_json;
use crate::session::EditorSession;
use crate::textures::{PROCEDURAL_TEXTURES, procedural_albedo_rgba, procedural_bump_rgba};
use wasm_bindgen::prelude::*;

/// Browser handle to an [`EditorSession`].
#[wasm_bindgen]
pub struct Editor {
    inner: EditorSession,
}

#[wasm_bindgen]
impl Editor {
    /// Creates a new editor loaded with the default `"friction-ramp"` preset.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(preset: Option<String>) -> Self {
        let name = preset.as_deref().unwrap_or("friction-ramp");
        Self {
            inner: EditorSession::new(name),
        }
    }

    /// Returns the self-describing JSON schema and command manifest for software/AI integration.
    #[wasm_bindgen(js_name = studioSchemaJson)]
    #[must_use]
    pub fn studio_schema_json() -> String {
        studio_manifest_json()
    }

    /// Returns the list of built-in preset names as JSON.
    #[wasm_bindgen(js_name = presetNames)]
    #[must_use]
    pub fn preset_names() -> String {
        serde_json::to_string(PRESET_NAMES).unwrap_or_else(|_| "[]".to_string())
    }

    /// Returns the list of built-in watertight model names as JSON.
    #[wasm_bindgen(js_name = builtinModelNames)]
    #[must_use]
    pub fn builtin_model_names() -> String {
        serde_json::to_string(BUILTIN_MODELS).unwrap_or_else(|_| "[]".to_string())
    }

    /// Returns the built-in sample URDF XML.
    #[wasm_bindgen(js_name = sampleUrdf)]
    #[must_use]
    pub fn sample_urdf() -> String {
        SAMPLE_URDF.to_string()
    }

    /// Returns the built-in sample ASCII USD (`.usda`).
    #[wasm_bindgen(js_name = sampleUsda)]
    #[must_use]
    pub fn sample_usda() -> String {
        SAMPLE_USDA.to_string()
    }

    /// Returns the built-in watertight ASCII STL sample.
    #[wasm_bindgen(js_name = sampleStl)]
    #[must_use]
    pub fn sample_stl() -> String {
        SAMPLE_STL.to_string()
    }

    /// Returns the built-in watertight Wavefront OBJ sample.
    #[wasm_bindgen(js_name = sampleObj)]
    #[must_use]
    pub fn sample_obj() -> String {
        SAMPLE_OBJ.to_string()
    }

    /// Loads a named preset and resets simulation state.
    #[wasm_bindgen(js_name = loadPreset)]
    pub fn load_preset(&mut self, name: &str) {
        self.inner.load_preset(name);
    }

    /// Switches project mode between `"2d"` and `"3d"`.
    #[wasm_bindgen(js_name = setMode)]
    pub fn set_mode(&mut self, mode: &str) {
        self.inner.set_mode(mode);
    }

    /// Slices soft sheets, soft tet bodies, springs, and rod links crossed by the plane.
    #[wasm_bindgen(js_name = cutPlane)]
    pub fn cut_plane(&mut self, ox: f32, oy: f32, oz: f32, nx: f32, ny: f32, nz: f32) -> String {
        let report = self.inner.cut_plane([ox, oy, oz], [nx, ny, nz]);
        serde_json::to_string(&report).unwrap_or_else(|_| "{}".to_string())
    }

    /// Serializes the full editable scene document as compact JSON.
    #[wasm_bindgen(js_name = exportJson)]
    pub fn export_json(&self) -> Result<String, JsError> {
        self.inner.export_json().map_err(|e| JsError::new(&e))
    }

    /// Serializes the full editable scene document as indented JSON for `.dimension.json` files.
    #[wasm_bindgen(js_name = exportPrettyJson)]
    pub fn export_pretty_json(&self) -> Result<String, JsError> {
        self.inner
            .export_pretty_json()
            .map_err(|e| JsError::new(&e))
    }

    /// Restores the full scene document from JSON.
    #[wasm_bindgen(js_name = importJson)]
    pub fn import_json(&mut self, json: &str) -> Result<(), JsError> {
        self.inner.import_json(json).map_err(|e| JsError::new(&e))
    }

    /// Advances the physics simulation by `dt` seconds.
    pub fn step(&mut self, dt: f32) {
        self.inner.step(dt);
    }

    /// Resets the simulation to its authored start pose.
    pub fn reset(&mut self) {
        self.inner.reset();
    }

    /// Adds a primitive node (`"box"`, `"sphere"`, `"capsule"`, `"cylinder"`, `"ramp"`, `"water"`, `"spring"`, `"rod"`, `"thin"`).
    #[wasm_bindgen(js_name = addNode)]
    pub fn add_node(&mut self, kind: &str) -> u32 {
        self.inner.add_primitive(kind)
    }

    /// Adds a built-in watertight model (`"torus"`, `"l-bracket"`, `"icosphere"`, `"cylinder"`, `"cube"`).
    #[wasm_bindgen(js_name = addBuiltinModel)]
    pub fn add_builtin_model(&mut self, name: &str) -> Result<u32, JsError> {
        self.inner
            .add_builtin_model(name)
            .map_err(|e| JsError::new(&e))
    }

    /// Tetrahedralizes a mesh node in place and returns its updated diagnostics JSON.
    #[wasm_bindgen(js_name = tetrahedralizeNode)]
    pub fn tetrahedralize_node(
        &mut self,
        id: u32,
        resolution: u32,
        simulate_soft: bool,
    ) -> Result<String, JsError> {
        let stats = self
            .inner
            .tetrahedralize_node(id, resolution as usize, simulate_soft)
            .map_err(|e| JsError::new(&e))?;
        serde_json::to_string(&stats).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Applies uniform Laplacian smoothing to a mesh node and returns updated diagnostics JSON.
    #[wasm_bindgen(js_name = smoothNode)]
    pub fn smooth_node(
        &mut self,
        id: u32,
        iterations: u32,
        lambda: f32,
    ) -> Result<String, JsError> {
        let stats = self
            .inner
            .smooth_node(id, iterations as usize, lambda)
            .map_err(|e| JsError::new(&e))?;
        serde_json::to_string(&stats).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Uniformly scales a mesh node's vertices and optionally re-centers them at the local origin.
    #[wasm_bindgen(js_name = scaleNodeMesh)]
    pub fn scale_node_mesh(
        &mut self,
        id: u32,
        factor: f32,
        center_to_origin: bool,
    ) -> Result<String, JsError> {
        let stats = self
            .inner
            .scale_node_mesh(id, factor, center_to_origin)
            .map_err(|e| JsError::new(&e))?;
        serde_json::to_string(&stats).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Returns geometry and tet diagnostics JSON for a mesh node (empty string if not a mesh).
    #[wasm_bindgen(js_name = nodeMeshStatsJson)]
    #[must_use]
    pub fn node_mesh_stats_json(&self, id: u32) -> String {
        self.inner
            .node_mesh_stats(id)
            .and_then(|s| serde_json::to_string(&s).ok())
            .unwrap_or_default()
    }

    /// Duplicates an existing node and returns the new node id (or 0 if not found).
    #[wasm_bindgen(js_name = duplicateNode)]
    pub fn duplicate_node(&mut self, id: u32) -> u32 {
        self.inner.duplicate_node(id).unwrap_or(0)
    }

    /// Deletes a node and its descendants.
    #[wasm_bindgen(js_name = deleteNode)]
    pub fn delete_node(&mut self, id: u32) -> bool {
        self.inner.delete_node(id)
    }

    /// Replaces a node from JSON and rebuilds physics.
    #[wasm_bindgen(js_name = updateNode)]
    pub fn update_node(&mut self, id: u32, json: &str) -> Result<(), JsError> {
        self.inner
            .update_node_json(id, json)
            .map_err(|e| JsError::new(&e))
    }

    /// Updates global simulation settings from JSON.
    #[wasm_bindgen(js_name = updateSim)]
    pub fn update_sim(&mut self, json: &str) -> Result<(), JsError> {
        self.inner
            .update_sim_json(json)
            .map_err(|e| JsError::new(&e))
    }

    /// Updates global rendering settings from JSON.
    #[wasm_bindgen(js_name = updateRender)]
    pub fn update_render(&mut self, json: &str) -> Result<(), JsError> {
        self.inner
            .update_render_json(json)
            .map_err(|e| JsError::new(&e))
    }

    /// Imports a URDF robot XML description and returns a JSON report.
    #[wasm_bindgen(js_name = importUrdf)]
    pub fn import_urdf(&mut self, xml: &str) -> Result<String, JsError> {
        let report = self.inner.import_urdf(xml).map_err(|e| JsError::new(&e))?;
        serde_json::to_string(&report).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Imports an ASCII USD (`.usda`) stage and returns a JSON report.
    #[wasm_bindgen(js_name = importUsda)]
    pub fn import_usda(&mut self, text: &str) -> Result<String, JsError> {
        let report = self.inner.import_usda(text).map_err(|e| JsError::new(&e))?;
        serde_json::to_string(&report).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Imports a Wavefront OBJ mesh and returns a JSON report.
    #[wasm_bindgen(js_name = importObj)]
    pub fn import_obj(&mut self, text: &str, name: &str) -> Result<String, JsError> {
        let report = self
            .inner
            .import_obj(text, name)
            .map_err(|e| JsError::new(&e))?;
        serde_json::to_string(&report).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Imports an ASCII or binary STL mesh and returns a JSON report.
    #[wasm_bindgen(js_name = importStl)]
    pub fn import_stl(&mut self, bytes: &[u8], name: &str) -> Result<String, JsError> {
        let report = self
            .inner
            .import_stl(bytes, name)
            .map_err(|e| JsError::new(&e))?;
        serde_json::to_string(&report).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Flat array of live body states (19 floats per body).
    #[wasm_bindgen(js_name = bodyState)]
    #[must_use]
    pub fn body_state(&self) -> Vec<f32> {
        self.inner.packed_body_state()
    }

    /// Flat array of fluid water particles `[x, y, z, radius, ...]`.
    #[wasm_bindgen(js_name = waterParticles)]
    #[must_use]
    pub fn water_particles(&self) -> Vec<f32> {
        self.inner.packed_water_particles()
    }

    /// Flat array of spring coil endpoints `[ax, ay, az, bx, by, bz, node_id, ...]`.
    #[wasm_bindgen(js_name = springSegments)]
    #[must_use]
    pub fn spring_segments(&self) -> Vec<f32> {
        self.inner.packed_springs()
    }

    /// Flat array of deformable soft-body triangles (12 floats per triangle).
    #[wasm_bindgen(js_name = softSurfaces)]
    #[must_use]
    pub fn soft_surfaces(&self) -> Vec<f32> {
        self.inner.packed_soft_surfaces()
    }

    /// Flat array of tetrahedral wireframe edge endpoints `[ax, ay, az, bx, by, bz, ...]`.
    #[wasm_bindgen(js_name = tetEdges)]
    #[must_use]
    pub fn tet_edges(&self) -> Vec<f32> {
        self.inner.packed_tet_edges()
    }

    /// Flat vertex coordinates `[x, y, z, ...]` for a mesh node.
    #[wasm_bindgen(js_name = meshVertices)]
    #[must_use]
    pub fn mesh_vertices(&self, id: u32) -> Vec<f32> {
        self.inner.mesh_vertices(id)
    }

    /// Flat triangle indices `[i0, i1, i2, ...]` for a mesh node.
    #[wasm_bindgen(js_name = meshIndices)]
    #[must_use]
    pub fn mesh_indices(&self, id: u32) -> Vec<u32> {
        self.inner.mesh_indices(id)
    }

    /// Live simulation stats as JSON.
    #[wasm_bindgen(js_name = statsJson)]
    #[must_use]
    pub fn stats_json(&self) -> String {
        serde_json::to_string(&self.inner.stats()).unwrap_or_else(|_| "{}".to_string())
    }

    /// Returns the supported procedural texture names as JSON.
    #[wasm_bindgen(js_name = proceduralTextureNames)]
    #[must_use]
    pub fn procedural_texture_names() -> String {
        serde_json::to_string(PROCEDURAL_TEXTURES).unwrap_or_else(|_| "[]".to_string())
    }

    /// Generates a tileable procedural RGBA albedo texture (`size x size x 4`).
    #[wasm_bindgen(js_name = proceduralTextureRgba)]
    #[must_use]
    pub fn procedural_texture_rgba(kind: &str, size: u32) -> Vec<u8> {
        procedural_albedo_rgba(kind, size as usize)
    }

    /// Generates a tileable procedural tangent-space bump normal map (`size x size x 4`).
    #[wasm_bindgen(js_name = proceduralBumpRgba)]
    #[must_use]
    pub fn procedural_bump_rgba(kind: &str, size: u32) -> Vec<u8> {
        procedural_bump_rgba(kind, size as usize)
    }

    /// Returns live contact clusters and simulation islands as JSON.
    #[wasm_bindgen(js_name = debugOverlaysJson)]
    #[must_use]
    pub fn debug_overlays_json(&self) -> String {
        self.inner.debug_overlays_json()
    }

    /// Grabs the nearest dynamic rigid body in the 2D XY plane for live dragging.
    #[wasm_bindgen(js_name = beginDrag2d)]
    pub fn begin_drag_2d(&mut self, x: f32, y: f32) -> u32 {
        self.inner.begin_drag_2d(x, y)
    }

    /// Updates the target position of the active 2D drag constraint.
    #[wasm_bindgen(js_name = moveDrag2d)]
    pub fn move_drag_2d(&mut self, x: f32, y: f32) {
        self.inner.move_drag_2d(x, y);
    }

    /// Releases the active 2D drag constraint.
    #[wasm_bindgen(js_name = endDrag2d)]
    pub fn end_drag_2d(&mut self) {
        self.inner.end_drag_2d();
    }

    /// Returns the active 2D drag tether segment `[ax, ay, az, tx, ty, tz]`.
    #[wasm_bindgen(js_name = dragSegment)]
    #[must_use]
    pub fn drag_segment(&self) -> Vec<f32> {
        self.inner.packed_drag_segment()
    }

    /// Replaces the URDF robot end-effector waypoint path from JSON (`[[x, y, z], ...]`).
    #[wasm_bindgen(js_name = setRobotWaypointsJson)]
    pub fn set_robot_waypoints_json(&mut self, json: &str) -> Result<(), JsError> {
        let wps: Vec<[f32; 3]> =
            serde_json::from_str(json).map_err(|e| JsError::new(&e.to_string()))?;
        self.inner.set_robot_waypoints(wps);
        Ok(())
    }

    /// Appends a world-space waypoint `[x, y, z]` to the URDF robot path.
    #[wasm_bindgen(js_name = appendRobotWaypoint)]
    pub fn append_robot_waypoint(&mut self, x: f32, y: f32, z: f32) {
        self.inner.append_robot_waypoint([x, y, z]);
    }

    /// Clears all URDF robot path waypoints.
    #[wasm_bindgen(js_name = clearRobotWaypoints)]
    pub fn clear_robot_waypoints(&mut self) {
        self.inner.clear_robot_waypoints();
    }

    /// Returns flat `[x, y, z, ...]` coordinates of the URDF robot waypoints.
    #[wasm_bindgen(js_name = robotPathPoints)]
    #[must_use]
    pub fn robot_path_points(&self) -> Vec<f32> {
        self.inner.packed_robot_path()
    }

    /// Converts a `VoxelCsg` node into a tetrahedralized soft-body `Mesh` node.
    #[wasm_bindgen(js_name = convertVoxelToSoft)]
    pub fn convert_voxel_to_soft(&mut self, id: u32, resolution: u32) -> Result<String, JsError> {
        let stats = self
            .inner
            .convert_voxel_to_soft_tet(id, resolution as usize)
            .map_err(|e| JsError::new(&e))?;
        serde_json::to_string(&stats).map_err(|e| JsError::new(&e.to_string()))
    }

    /// Renders the scene offline with soft shadows, bump textures, reflections, and mist.
    #[wasm_bindgen(js_name = renderOfflineRgba)]
    #[must_use]
    #[allow(clippy::too_many_arguments)]
    pub fn render_offline_rgba(
        &self,
        width: u32,
        height: u32,
        samples: u32,
        eye_x: f32,
        eye_y: f32,
        eye_z: f32,
        target_x: f32,
        target_y: f32,
        target_z: f32,
        fov_deg: f32,
    ) -> Vec<u8> {
        render_offline_rgba(
            &self.inner,
            width as usize,
            height as usize,
            samples,
            [eye_x, eye_y, eye_z],
            [target_x, target_y, target_z],
            fov_deg,
        )
    }
}
