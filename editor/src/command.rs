//! Everything that a menu, a key, a test or an AI assistant can ask for. See `docs/studio.md`.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SelectMode {
    #[default]
    Replace,
    Add,
    Toggle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tool {
    #[default]
    Select,
    Move,
    Rotate,
    Scale,
    Cut,
    Grab,
    Decal,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Command {
    NewScene {
        space: Option<String>,
    },
    LoadPreset {
        name: String,
        /// Some names exist in both spaces. Without this, the active one comes first.
        #[serde(default)]
        space: Option<String>,
    },
    Load {
        json: Value,
    },
    Space {
        space: String,
    },
    Undo,
    Redo,
    Select {
        ids: Vec<u32>,
        #[serde(default)]
        mode: SelectMode,
    },
    SelectAll,
    Add {
        kind: String,
        /// The point that the object rests on.
        at: Option<[f32; 3]>,
        name: Option<String>,
        /// Paths and values that apply right after adding.
        #[serde(default)]
        set: Option<Map<String, Value>>,
    },
    /// One step of undo, all or nothing.
    Batch {
        commands: Vec<Command>,
        label: Option<String>,
    },
    Duplicate {
        ids: Option<Vec<u32>>,
    },
    Delete {
        ids: Option<Vec<u32>>,
    },
    Rename {
        id: u32,
        name: String,
    },
    Reparent {
        id: u32,
        parent: Option<u32>,
    },
    Show {
        id: u32,
        value: bool,
    },
    Lock {
        id: u32,
        value: bool,
    },
    Set {
        id: Option<u32>,
        path: String,
        value: Value,
    },
    /// 3D uses `origin` and `normal`, 2D uses `from` and `to`.
    Cut {
        origin: Option<[f32; 3]>,
        normal: Option<[f32; 3]>,
        /// Direction in which the blade goes into the body. Chosen from the normal if missing.
        into: Option<[f32; 3]>,
        from: Option<[f32; 2]>,
        to: Option<[f32; 2]>,
        /// Share of the extent of the body along `into`.
        depth: Option<f32>,
        /// A point where the blade stops. It replaces `depth`.
        #[serde(default)]
        until: Option<[f32; 3]>,
        kerf: Option<f32>,
        ids: Option<Vec<u32>>,
    },
    Joint {
        a: u32,
        b: u32,
        kind: String,
        anchor: Option<[f32; 3]>,
        axis: Option<[f32; 3]>,
        limits: Option<[f32; 2]>,
    },
    Boolean {
        a: u32,
        b: u32,
        op: String,
    },
    Fracture {
        id: Option<u32>,
        pieces: u32,
        #[serde(default)]
        seed: u32,
    },
    Unwrap {
        id: Option<u32>,
        method: String,
    },
    Smooth {
        id: Option<u32>,
        amount: Option<f32>,
    },
    Subdivide {
        id: Option<u32>,
        amount: Option<f32>,
    },
    Decimate {
        id: Option<u32>,
        amount: Option<f32>,
    },
    Remesh {
        id: Option<u32>,
        amount: Option<f32>,
    },
    Tetrahedralize {
        id: Option<u32>,
        amount: Option<f32>,
    },
    Texture {
        id: Option<u32>,
        recipe: Value,
        slot: Option<String>,
    },
    Play,
    Pause,
    Reset,
    Step {
        count: Option<u32>,
        budget_ms: Option<f64>,
    },
    Timeline {
        enabled: Option<bool>,
        #[serde(rename = "loop")]
        looped: Option<bool>,
        speed: Option<f32>,
        clear: Option<bool>,
    },
    Seek {
        frame: u32,
    },
    Replay,
    Resume,
    Tool {
        name: Tool,
    },
    View {
        name: String,
    },
}
