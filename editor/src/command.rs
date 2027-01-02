//! Everything that a menu, a key, a test or an AI assistant can ask for. See `docs/studio.md`.

use crate::outline::Ring;
use parse::json::{FromJson, Map, ToJson, Value};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum SelectMode {
    #[default]
    Replace,
    Add,
    Toggle,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Tool {
    #[default]
    Select,
    Move,
    Rotate,
    Scale,
    Cut,
    Grab,
    Decal,
    /// Draws paths.
    Path,
    Field,
    /// Raises and digs a terrain.
    Sculpt,
    /// Draws shapes in 2D.
    Draw,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum ForceField {
    #[default]
    Gravity,
    Repel,
    Vortex,
    Wind,
    Pressure,
    Impulse,
    Probe,
}

/// What a brush does to the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson, FromJson)]
#[json(rename_all = "snake_case")]
pub enum Brush {
    #[default]
    Raise,
    Lower,
    Smooth,
    Flatten,
}

#[derive(Clone, Debug, PartialEq, ToJson, FromJson)]
#[json(tag = "type", rename_all = "snake_case")]
pub enum Command {
    NewScene {
        space: Option<String>,
    },
    LoadPreset {
        name: String,
        /// Some names exist in both spaces. Without this, the active one comes first.
        #[json(default)]
        space: Option<String>,
    },
    MixPreset {
        name: String,
        offset: [f32; 3],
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
        #[json(default)]
        mode: SelectMode,
    },
    SelectAll,
    Add {
        kind: String,
        /// The point that the object rests on.
        at: Option<[f32; 3]>,
        name: Option<String>,
        /// Paths and values that apply right after adding.
        #[json(default)]
        set: Option<Map>,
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
        id: Option<u32>,
        /// Several at once, in place of `id`.
        #[json(default)]
        ids: Option<Vec<u32>>,
        parent: Option<u32>,
    },
    /// Puts objects into a new group.
    Group {
        ids: Option<Vec<u32>>,
    },
    /// Dissolves groups. What they hold stays.
    Ungroup {
        ids: Option<Vec<u32>>,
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
    /// Sets a property of several objects, as far as they have it: of these, or of the selected ones.
    SetAll {
        #[json(default)]
        ids: Option<Vec<u32>>,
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
        #[json(default)]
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
    /// 2D: makes a body of an outline in the world. A point is `[x, y]` for a corner, or
    /// `[x, y, ahead x, ahead y]` where the line is round, with the handle seen from the point.
    Draw {
        points: Ring,
        #[json(default)]
        holes: Vec<Ring>,
        /// Leads a round line through all points.
        #[json(default)]
        smooth: bool,
        /// This body gets the outline, in place of a new one.
        #[json(default)]
        id: Option<u32>,
        /// Takes the outline out of `id`, or of what it touches: the selected bodies first.
        #[json(default)]
        cut: bool,
        /// One of the materials of `physics.material`.
        #[json(default)]
        material: Option<String>,
        #[json(default)]
        name: Option<String>,
    },
    /// 3D: adds points to the end of a path, or makes a new path.
    Path {
        points: Vec<[f32; 3]>,
        #[json(default)]
        id: Option<u32>,
        #[json(default)]
        closed: Option<bool>,
    },
    Field {
        point: [f32; 3],
        field: ForceField,
        radius: f32,
        strength: f32,
        #[json(default)]
        direction: Option<[f32; 3]>,
    },
    /// Local top elevations, in order. Empty samples restore the generated profile.
    SetProfile {
        #[json(default)]
        id: Option<u32>,
        samples: Vec<[f32; 2]>,
    },
    SetProfile3d {
        #[json(default)]
        id: Option<u32>,
        heights: Vec<f32>,
    },
    /// Shapes fixed Hills in XY or a terrain in XZ.
    Sculpt {
        #[json(default)]
        id: Option<u32>,
        /// The brush goes along these, or rests on a single one.
        points: Vec<[f32; 3]>,
        #[json(default)]
        brush: Brush,
        /// In meters.
        #[json(default)]
        radius: Option<f32>,
        /// Meters to raise or lower, or the share from 0 to 1 to smooth or flatten.
        #[json(default)]
        amount: Option<f32>,
    },
    /// 3D: gives a terrain these heights in meters, row after row along x.
    Heights {
        #[json(default)]
        id: Option<u32>,
        count: [u32; 2],
        heights: Vec<f32>,
    },
    Boolean {
        a: u32,
        b: u32,
        op: String,
    },
    Fracture {
        id: Option<u32>,
        pieces: u32,
        #[json(default)]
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
        #[json(rename = "loop")]
        looped: Option<bool>,
        speed: Option<f32>,
        clear: Option<bool>,
    },
    Seek {
        frame: Option<u32>,
        /// Seconds, in place of `frame`.
        #[json(default)]
        time: Option<f32>,
    },
    Replay,
    Resume,
    Tool {
        name: Tool,
    },
    View {
        name: String,
    },
    /// The camera of the scene takes the place of the view.
    CameraFromView,
}
