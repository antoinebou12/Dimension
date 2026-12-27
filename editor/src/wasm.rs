//! WebAssembly bindings for the Dimension editor.

use crate::presets::{PRESET_NAMES, SAMPLE_URDF, SAMPLE_USDA};
use crate::session::EditorSession;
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

    /// Returns the list of built-in preset names as JSON.
    #[wasm_bindgen(js_name = presetNames)]
    #[must_use]
    pub fn preset_names() -> String {
        serde_json::to_string(PRESET_NAMES).unwrap_or_else(|_| "[]".to_string())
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

    /// Loads a named preset and resets simulation state.
    #[wasm_bindgen(js_name = loadPreset)]
    pub fn load_preset(&mut self, name: &str) {
        self.inner.load_preset(name);
    }

    /// Serializes the full editable scene document as compact JSON.
    #[wasm_bindgen(js_name = exportJson)]
    pub fn export_json(&self) -> Result<String, JsError> {
        self.inner.export_json().map_err(|e| JsError::new(&e))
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

    /// Adds a primitive node (`"box"`, `"sphere"`, `"capsule"`, `"cylinder"`, `"ramp"`).
    #[wasm_bindgen(js_name = addNode)]
    pub fn add_node(&mut self, kind: &str) -> u32 {
        self.inner.add_primitive(kind)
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
}
