//! The desk around a space: selection, tools, undo, and the clock with its recording.

use crate::clock;
use crate::command::{Brush, Command, ForceField, SelectMode, Tool};
use crate::space::{Choice, Drawing, Field, Panel, Section, Space, TreeNode};
use crate::texture;
use crate::timeline::{Mode, Tail, Timeline};
use crate::viewport::{Context, Pointer, PointerKind, Response, ToolOptions, Viewport};
use parse::json::{FromJson, Map, Value, json};
use std::collections::{HashSet, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};

mod playground;
use playground::{FieldTool, Stroke};

const MOST_UNDO: usize = 200;
/// A slider that rests this long in milliseconds ends its step of undo.
const PAUSE: f32 = 700.0;
/// Time per picture that the simulation may use, in milliseconds.
const BUDGET: f64 = 28.0;
const MOST_STEPS: u32 = 10_000;

struct Entry<D> {
    document: D,
    selection: Vec<u32>,
    label: String,
    ground: bool,
    bytes: usize,
}

type Keys = Vec<(Option<u32>, String)>;
/// Properties that change others, so they come first.
const WHOLE: [&str; 6] = [
    "physics.material",
    "material.preset",
    "material.texture",
    "shape.land",
    "water.liquid",
    "offline.quality",
];

pub struct Desk<S: Space> {
    pub space: S,
    pub view: Viewport,
    pub options: ToolOptions,
    pub tool: Tool,
    pub timeline: Timeline<S::Pose>,
    selection: Vec<u32>,
    undo: VecDeque<Entry<S::Document>>,
    redo: Vec<Entry<S::Document>>,
    /// What the last step of undo set. The same again belongs to the same step.
    open: Keys,
    rest: f32,
    /// A button of the mouse is down. However long that takes, a drag is one step of undo.
    held: bool,
    field: FieldTool,
    stroke: Stroke<S>,
    sculpt_ms: f64,
    sculpt_commits: u64,
    brush_notice: Option<String>,
    playing: bool,
    /// Time in seconds that passed but is not simulated yet.
    due: f32,
    time: f32,
    steps: u64,
    step_ms: f32,
    restarts: u64,
    /// Number of the objects that are shown.
    objects: u64,
    revision: u64,
    /// How many of the revisions left the picture as it was.
    quiet: u64,
    dirty: bool,
    /// Grows with each change of the document.
    edits: u64,
    /// A triangle of the texture map, with its object.
    face: Option<(u32, u32)>,
    /// What is locked, and the scenery, for this revision.
    fixed: Option<(u64, [Vec<u32>; 2])>,
}

impl<S: Space> Desk<S> {
    pub fn new(flat: bool) -> Self {
        let space = S::new();
        let mut desk = Self {
            restarts: space.restarts(),
            objects: space.objects(),
            space,
            view: Viewport::new(flat),
            options: ToolOptions::default(),
            tool: Tool::default(),
            timeline: Timeline::default(),
            selection: Vec::new(),
            undo: VecDeque::new(),
            redo: Vec::new(),
            open: Vec::new(),
            rest: 0.0,
            held: false,
            field: FieldTool::default(),
            stroke: Stroke::default(),
            sculpt_ms: 0.0,
            sculpt_commits: 0,
            brush_notice: None,
            playing: false,
            due: 0.0,
            time: 0.0,
            steps: 0,
            step_ms: 0.0,
            revision: 0,
            quiet: 0,
            dirty: false,
            edits: 0,
            face: None,
            fixed: None,
        };
        desk.look_home();
        desk
    }

    pub fn selection(&self) -> &[u32] {
        &self.selection
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    /// Changes whenever a picture without marks would look different. The part after the bar is the
    /// camera.
    pub fn picture_key(&self) -> String {
        let eye = self.view.eye();
        let changes = self.revision - self.quiet;
        let frame = self.timeline.shown;
        format!("{} {changes} {} {frame}|{eye:?}", S::NAME, self.steps)
    }

    /// The present state is in a file now.
    pub fn saved(&mut self) {
        self.dirty = false;
        self.revision += 1;
        self.quiet += 1;
    }

    /// Opens a scene that was open before, without a step of undo.
    pub fn restore(&mut self, json: &Value) -> Result<(), String> {
        self.space.load_json(json)?;
        self.stroke = Stroke::default();
        self.field.release();
        self.selection.clear();
        self.undo.clear();
        self.redo.clear();
        self.open.clear();
        self.playing = false;
        self.notice_restart();
        self.look_home();
        self.dirty = true;
        self.revision += 1;
        Ok(())
    }

    fn look_home(&mut self) {
        if self.view.view(&self.space, &[], "camera").is_err() {
            let _ = self.view.view(&self.space, &[], "home");
        }
        self.view.tick(f32::INFINITY);
    }

    // ---- Commands

    pub fn run(&mut self, command: Command) -> Result<Value, String> {
        if self.stroke.active() {
            self.finish_stroke(false)?;
        }
        if let Command::Field { .. } = &command {
            return self.field_command(&command);
        }
        if self.control(&command)? {
            self.revision += 1;
            self.quiet += u64::from(only_marks(&command));
            return Ok(Value::Null);
        }
        match command {
            Command::Undo if self.view.undo_sketch() => {
                self.revision += 1;
                Ok(json!({ "label": "Point" }))
            }
            Command::Undo => self.travel(true),
            Command::Redo => self.travel(false),
            Command::Step { count, budget_ms } => self.advance(count, budget_ms),
            Command::Set { path, value, .. } if path.starts_with("tool.") => {
                self.set_tool(&path, &value)?;
                self.revision += 1;
                Ok(Value::Null)
            }
            Command::Batch { commands, label } => {
                if commands.is_empty() {
                    return Err("batch: the list of commands is empty".into());
                }
                let label = label.unwrap_or_else(|| label_of(&commands[0]).into());
                self.change(label, &commands, true)
            }
            Command::CameraFromView => {
                let commands = self.camera_from_view()?;
                self.change("Place camera".into(), &commands, true)?;
                Ok(Value::Null)
            }
            other => self.change(label_of(&other).into(), std::slice::from_ref(&other), false),
        }
    }

    /// Commands that leave the document as it is. False if the command is none of them.
    fn control(&mut self, command: &Command) -> Result<bool, String> {
        match command {
            Command::Select { ids, mode } => self.select(ids, *mode)?,
            Command::SelectAll => {
                let tree = self.space.tree();
                let nodes = tree
                    .iter()
                    .filter(|n| !n.locked && n.group != "environment");
                self.selection = nodes.map(|n| n.id).collect();
            }
            Command::Play => self.play(),
            Command::Pause => self.playing = false,
            Command::Reset => {
                self.space.reset();
                self.playing = false;
                self.notice_restart();
            }
            Command::Timeline {
                enabled,
                looped,
                speed,
                clear,
            } => {
                if let Some(speed) = speed
                    && !(0.05..=8.0).contains(speed)
                {
                    return Err(format!("speed: {speed} is not between 0.05 and 8"));
                }
                self.timeline.speed = speed.unwrap_or(self.timeline.speed);
                self.timeline.looped = looped.unwrap_or(self.timeline.looped);
                if *clear == Some(true) || *enabled == Some(false) {
                    self.go_live();
                    self.timeline.clear();
                    self.timeline.replays = 0;
                }
                let was = self.timeline.enabled;
                self.timeline.enabled = enabled.unwrap_or(was);
                if !was && self.timeline.enabled && self.steps > 0 {
                    // So that one can come back to the moment in which it was switched on.
                    self.record();
                }
            }
            Command::Seek { frame, time } => {
                let count = self.timeline.frames().len();
                let frame = match (frame, time) {
                    (Some(frame), _) => *frame as usize,
                    (None, Some(time)) => self.timeline.at(*time),
                    (None, None) => return Err("seek: give a `frame` or a `time`".into()),
                };
                if frame >= count {
                    return Err(format!("frame: {frame} is not one of the {count} frames"));
                }
                self.playing = false;
                self.show(frame);
            }
            Command::Replay => {
                if self.timeline.frames().len() < 2 {
                    return Err("There is no recording yet. Press play first".into());
                }
                self.timeline.replays += 1;
                self.playing = true;
                self.show(0);
            }
            Command::Resume => {
                self.go_live();
                self.playing = true;
            }
            Command::Tool { name: Tool::Draw } if S::NAME != "2d" => {
                return Err("draw is a tool of the 2D space".into());
            }
            Command::Tool { name } => {
                self.field.release();
                self.tool = *name;
                self.view.drop_sketch();
            }
            Command::View { name } => self.view.view(&self.space, &self.selection, name)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn select(&mut self, ids: &[u32], mode: SelectMode) -> Result<(), String> {
        let known: HashSet<u32> = self.space.tree().iter().map(|n| n.id).collect();
        if let Some(id) = ids.iter().find(|id| !known.contains(id)) {
            return Err(format!("There is no object {id}"));
        }
        if mode == SelectMode::Replace {
            self.selection.clear();
        }
        let mut chosen: HashSet<u32> = self.selection.iter().copied().collect();
        for id in ids {
            if chosen.insert(*id) {
                self.selection.push(*id);
            } else if mode == SelectMode::Toggle {
                chosen.remove(id);
                self.selection.retain(|s| s != id);
            }
        }
        Ok(())
    }

    fn forget_lost(&mut self) {
        let known: HashSet<u32> = self.space.tree().iter().map(|n| n.id).collect();
        self.selection.retain(|id| known.contains(id));
    }

    /// Runs commands as one step of undo. If one fails, everything is as before.
    fn change(&mut self, label: String, commands: &[Command], list: bool) -> Result<Value, String> {
        let playing = self.playing;
        let mut tail = None;
        if commands.iter().any(moves_things) {
            tail = self.go_live();
        }
        let before = Entry {
            document: self.space.document().clone(),
            selection: self.selection.clone(),
            label,
            bytes: self.space.ground_bytes(),
            ground: matches!(
                commands,
                [Command::Sculpt { .. }
                    | Command::SetProfile { .. }
                    | Command::SetProfile3d { .. }]
            ),
        };
        // One property is checked before it changes anything.
        let checked = matches!(commands, [Command::Set { .. }]);
        let pose = (self.steps > 0 && !checked).then(|| self.space.capture());
        let many = commands.len() > 1 || matches!(commands, [Command::SetAll { .. }]);
        let gathers = many && commands.iter().all(is_property);
        let mut results = Vec::with_capacity(commands.len());
        self.space.gather(gathers);
        for (i, command) in commands.iter().enumerate() {
            match self.apply(command) {
                Ok(result) => results.push(result),
                Err(message) => {
                    self.space.gather(false);
                    self.put_back(before, pose);
                    // Nothing happened, so what was recorded after this frame stays, too.
                    if let Some(tail) = tail
                        && self.timeline.join(tail)
                    {
                        self.show(self.timeline.shown);
                        self.playing = playing;
                    }
                    return Err(if list {
                        format!("Command {} of {}: {message}", i + 1, commands.len())
                    } else {
                        message
                    });
                }
            }
        }
        self.space.gather(false);
        self.forget_lost();
        if *self.space.document() != before.document {
            let keys = keys_of(commands);
            let same = !keys.is_empty() && keys == self.open;
            if !same {
                self.undo.push_back(before);
                if self.undo.len() > MOST_UNDO {
                    self.undo.pop_front();
                }
            }
            self.open = keys;
            self.rest = 0.0;
            self.redo.clear();
            self.dirty = true;
            self.edits += 1;
            self.notice_restart();
            if commands.iter().any(opens_scene) {
                self.view.drop_sketch();
                self.look_home();
            }
            if let Some((kind, label)) = commands.iter().find_map(marker_of)
                && self.steps > 0
            {
                self.timeline.mark(self.steps, kind, label.into());
            }
        }
        self.revision += 1;
        Ok(if list {
            Value::Array(results)
        } else {
            results.pop().unwrap_or_default()
        })
    }

    /// Takes back what a change did before it failed. A running simulation goes on from `pose`.
    fn put_back(&mut self, before: Entry<S::Document>, pose: Option<S::Pose>) {
        let document = before.document;
        if *self.space.document() != document {
            self.space.set_document(document.clone());
            if let Some(pose) = pose {
                self.space.show(&pose);
                if self.timeline.mode != Mode::Replay {
                    self.space.resume();
                }
                if *self.space.document() == document {
                    self.restarts = self.space.restarts();
                } else {
                    self.space.set_document(document);
                    self.space.reset();
                }
            }
        }
        self.selection = before.selection;
        self.notice_restart();
        self.revision += 1;
    }

    /// Adds an object and changes its properties. If that changes its size, it still rests where it
    /// was put.
    fn add(
        &mut self,
        kind: &str,
        at: Option<[f32; 3]>,
        name: Option<&str>,
        set: &Map,
    ) -> Result<Vec<u32>, String> {
        const PLACE: &str = "transform.position";
        let ids = self.space.add_to(&self.selection, kind, at, name)?;
        let Some(&id) = ids.first().filter(|_| !set.is_empty()) else {
            return Ok(ids);
        };
        let low = |space: &S| Some(space.extent(id)?[0][1]);
        let before = low(&self.space);
        // A finish or a texture replaces the color, so it comes before a color of its own.
        let whole = |path: &str| WHOLE.contains(&path);
        let (first, rest): (Vec<_>, Vec<_>) = set.iter().partition(|(path, _)| whole(path));
        for (path, value) in first.into_iter().chain(rest) {
            self.space.set(Some(id), path, value)?;
        }
        let sunk = before.zip(low(&self.space)).map_or(0.0, |(a, b)| a - b);
        if sunk.abs() > 1e-5 && !set.keys().any(|path| path.starts_with(PLACE)) {
            let panel = self.space.inspect("object", &[id])?;
            let mut fields = panel.sections.into_iter().flat_map(|s| s.fields);
            if let Some(mut place) = fields.find(|f| f.path == PLACE).map(|f| f.value) {
                let height = place[1].as_f64().unwrap_or_default() as f32;
                place[1] = json!(height + sunk);
                self.space.set(Some(id), PLACE, &place)?;
            }
        }
        Ok(ids)
    }

    fn apply(&mut self, command: &Command) -> Result<Value, String> {
        match command {
            Command::NewScene { .. } => {
                self.space.set_document(S::new().document().clone());
                self.space.reset();
                self.selection.clear();
            }
            Command::LoadPreset { name, .. } => {
                self.space.load_preset(name)?;
                self.selection.clear();
            }
            Command::Load { json } => {
                self.space.load_json(json)?;
                self.selection.clear();
            }
            Command::Select { ids, mode } => self.select(ids, *mode)?,
            Command::Add {
                kind,
                at,
                name,
                set,
            } => {
                let none = Map::new();
                let set = set.as_ref().unwrap_or(&none);
                let ids = self.add(kind, *at, name.as_deref(), set)?;
                self.selection.clone_from(&ids);
                return Ok(json!({ "ids": ids }));
            }
            Command::Set { id, path, value } => self.space.set(*id, path, value)?,
            Command::SetAll { ids, path, value } => {
                let ids = ids.as_ref().unwrap_or(&self.selection);
                let (mut count, mut failed) = (0, None);
                for id in ids {
                    match self.space.set(Some(*id), path, value) {
                        Ok(()) => count += 1,
                        Err(e) => failed = failed.or(Some(e)),
                    }
                }
                if count == 0 {
                    return Err(failed.unwrap_or_else(|| "Select objects first".into()));
                }
                return Ok(json!({ "changed": count }));
            }
            Command::Group { ids } => return self.group(ids.as_deref()),
            Command::Ungroup { ids } => return self.ungroup(ids.as_deref()),
            Command::Batch { .. }
            | Command::Undo
            | Command::Redo
            | Command::Step { .. }
            | Command::Play
            | Command::Pause
            | Command::Reset
            | Command::Seek { .. }
            | Command::Replay
            | Command::Resume
            | Command::Timeline { .. }
            | Command::Tool { .. }
            | Command::View { .. }
            | Command::CameraFromView
            | Command::Space { .. }
            | Command::SelectAll => {
                return Err("only commands that change the scene can be in a batch".into());
            }
            other => {
                let result = self.space.edit(other, &self.selection)?;
                if let Some(ids) = result["ids"].as_array() {
                    let ids = ids.iter().filter_map(|id| u32::try_from(id.as_u64()?).ok());
                    self.selection = ids.collect();
                }
                return Ok(result);
            }
        }
        Ok(Value::Null)
    }

    /// Puts objects into a new group. What hangs below one of them comes along.
    fn group(&mut self, ids: Option<&[u32]>) -> Result<Value, String> {
        let tree = self.space.tree();
        let chosen: HashSet<u32> = ids.unwrap_or(&self.selection).iter().copied().collect();
        let parents: std::collections::HashMap<u32, Option<u32>> =
            tree.iter().map(|n| (n.id, n.parent)).collect();
        if let Some(id) = chosen.iter().find(|id| !parents.contains_key(id)) {
            return Err(format!("There is no object {id}"));
        }
        let above = |id: u32| parents.get(&id).copied().flatten();
        let inside = |id: u32| {
            std::iter::successors(above(id), |id| above(*id))
                .take(tree.len())
                .any(|id| chosen.contains(&id))
        };
        let free =
            |n: &&TreeNode| chosen.contains(&n.id) && n.group != "environment" && !inside(n.id);
        let tops: Vec<u32> = tree.iter().filter(free).map(|n| n.id).collect();
        let Some(&first) = tops.first() else {
            return Err("Select what belongs into the group first".into());
        };
        let boxes: Vec<_> = (tops.iter().take(500))
            .filter_map(|id| self.space.bounds(Some(*id)))
            .collect();
        let middle = crate::space::middle(boxes.iter().map(|b| b[0]));
        let made = self.space.add("group", Some(middle), None)?;
        let group = *made.first().ok_or("The group was not made")?;
        self.reparent(tops.clone(), Some(group))?;
        // A group of parts of one thing stays a part of it.
        let parent = above(first).filter(|p| tops.iter().all(|id| above(*id) == Some(*p)));
        if parent.is_some() {
            self.reparent(vec![group], parent)?;
        }
        self.selection = vec![group];
        Ok(json!({ "ids": [group] }))
    }

    /// Takes groups apart and selects what they held.
    fn ungroup(&mut self, ids: Option<&[u32]>) -> Result<Value, String> {
        let tree = self.space.tree();
        let chosen: HashSet<u32> = ids.unwrap_or(&self.selection).iter().copied().collect();
        let groups = tree
            .iter()
            .filter(|n| chosen.contains(&n.id) && n.kind == "group");
        let mut parts = Vec::new();
        let mut gone = Vec::new();
        for group in groups {
            let held = tree.iter().filter(|n| n.parent == Some(group.id));
            let held: Vec<u32> = held.map(|n| n.id).collect();
            if !held.is_empty() {
                // The group above may go, too.
                let parent = self.space.tree();
                let parent = parent.iter().find(|n| n.id == group.id);
                self.reparent(held.clone(), parent.and_then(|n| n.parent))?;
            }
            parts.extend(held);
            gone.push(group.id);
        }
        if gone.is_empty() {
            return Err("Select a group first".into());
        }
        self.space.edit(&Command::Delete { ids: Some(gone) }, &[])?;
        self.selection.clone_from(&parts);
        self.forget_lost();
        Ok(json!({ "ids": self.selection }))
    }

    fn reparent(&mut self, ids: Vec<u32>, parent: Option<u32>) -> Result<(), String> {
        let command = Command::Reparent {
            id: None,
            ids: Some(ids),
            parent,
        };
        self.space.edit(&command, &[]).map(|_| ())
    }

    /// Commands that put the camera of the scene where the view is, or a new camera.
    fn camera_from_view(&self) -> Result<Vec<Command>, String> {
        if self.view.eye().orthographic && S::NAME == "2d" {
            return Err("The 2D space has no camera".into());
        }
        let (at, target, angle) = self.view.stand();
        let values = [
            ("transform.position", json!(at)),
            ("camera.target", json!(target)),
            ("camera.fov", json!(angle.to_degrees().clamp(5.0, 120.0))),
            ("camera.active", json!(true)),
        ];
        let set = |id: u32, path: &str, value: Value| Command::Set {
            id: Some(id),
            path: path.into(),
            value,
        };
        let tree = self.space.tree();
        let value = |id: u32, path: &str| {
            let panel = self.space.inspect("object", &[id]).ok()?;
            let mut fields = panel.sections.into_iter().flat_map(|s| s.fields);
            fields.find(|f| f.path == path).map(|f| f.value)
        };
        let used = tree.iter().filter(|n| n.kind == "camera").map(|n| n.id);
        let used = used.filter(|id| value(*id, "camera.active") == Some(json!(true)));
        let mut used: Vec<u32> = used.collect();
        // A camera on a path stays on it.
        let free = |id: &u32| value(*id, "follow.speed").is_none();
        if let Some(place) = used.iter().position(free) {
            let id = used.remove(place);
            let set = |(path, value): (&str, Value)| set(id, path, value);
            let rest = used.iter().map(|id| Command::Set {
                id: Some(*id),
                path: "camera.active".into(),
                value: json!(false),
            });
            return Ok(rest.chain(values.map(set)).collect());
        }
        let mut commands: Vec<Command> = used
            .iter()
            .map(|id| set(*id, "camera.active", json!(false)))
            .collect();
        commands.push(Command::Add {
            kind: "camera".into(),
            at: Some(at),
            name: None,
            set: Some(
                values
                    .map(|(path, value)| (path.to_string(), value))
                    .into_iter()
                    .collect(),
            ),
        });
        Ok(commands)
    }

    /// Adds a file as one step of undo.
    pub fn import(&mut self, name: &str, bytes: &[u8]) -> Result<Value, String> {
        self.go_live();
        let before = Entry {
            document: self.space.document().clone(),
            selection: self.selection.clone(),
            label: "Import".into(),
            ground: false,
            bytes: self.space.ground_bytes(),
        };
        let result = self.space.import(name, bytes);
        if result.is_err() && *self.space.document() != before.document {
            self.space.set_document(before.document.clone());
        }
        self.notice_restart();
        self.revision += 1;
        let (ids, message) = result?;
        self.selection.clone_from(&ids);
        self.undo.push_back(before);
        self.redo.clear();
        self.open.clear();
        self.dirty = true;
        self.edits += 1;
        let _ = self.view.view(&self.space, &self.selection, "focus");
        Ok(json!({ "ids": ids, "message": message }))
    }

    fn travel(&mut self, back: bool) -> Result<Value, String> {
        let entry = if back {
            self.undo.pop_back()
        } else {
            self.redo.pop()
        };
        let Some(entry) = entry else {
            return Err(format!(
                "There is nothing to {}",
                if back { "undo" } else { "redo" }
            ));
        };
        let tail = if entry.ground || !self.space.moves_like(&entry.document) {
            self.go_live()
        } else {
            None
        };
        let now = Entry {
            document: self.space.document().clone(),
            selection: self.selection.clone(),
            label: entry.label.clone(),
            ground: entry.ground,
            bytes: self.space.ground_bytes(),
        };
        if entry.ground {
            if let Err(error) = self.space.restore_ground(&entry.document) {
                if back {
                    self.undo.push_back(entry);
                } else {
                    self.redo.push(entry);
                }
                self.restore_branch(tail);
                return Err(error);
            }
        } else {
            self.space.set_document(entry.document);
        }
        self.selection = entry.selection;
        if back {
            self.redo.push(now);
        } else {
            self.undo.push_back(now);
        }
        self.open.clear();
        self.dirty = true;
        self.edits += 1;
        self.notice_restart();
        self.revision += 1;
        Ok(json!({ "label": entry.label }))
    }

    // ---- Time

    /// Drops what is not there any more from the selection. True if other objects are shown.
    fn notice_objects(&mut self) -> bool {
        let objects = self.space.objects();
        if self.objects == objects {
            return false;
        }
        self.objects = objects;
        self.revision += 1;
        self.forget_lost();
        true
    }

    /// The simulation may have started again. Then the clock and the recording do so too.
    fn notice_restart(&mut self) {
        if self.restarts != self.space.restarts() {
            self.restarts = self.space.restarts();
            self.time = 0.0;
            self.steps = 0;
            self.due = 0.0;
            self.timeline.clear();
        }
        self.notice_objects();
    }

    fn play(&mut self) {
        let last = self.timeline.frames().len().saturating_sub(1);
        if self.timeline.mode == Mode::Replay && self.timeline.shown >= last {
            self.go_live();
        }
        self.due = 0.0;
        self.playing = true;
    }

    fn show(&mut self, frame: usize) {
        if let Some(shown) = self.timeline.frames().get(frame) {
            self.time = shown.time;
            self.steps = shown.step;
            self.space.show(&shown.pose);
            self.timeline.shown = frame;
            self.timeline.mode = Mode::Replay;
            self.notice_objects();
        }
    }

    /// Seconds since the start of the simulation, as it is shown now.
    pub fn time(&self) -> f32 {
        self.time
    }

    /// Goes on from the frame that is shown, and forgets the later ones.
    fn go_live(&mut self) -> Option<Tail<S::Pose>> {
        if self.timeline.mode != Mode::Replay {
            return None;
        }
        let tail = self.timeline.cut_after(self.timeline.shown);
        self.space.resume();
        self.due = 0.0;
        // At the first frame the space may start anew by itself. The clock stands there already.
        self.restarts = self.space.restarts();
        self.notice_objects();
        Some(tail)
    }

    fn step(&mut self) {
        if let Some(command) = self.field.continuous()
            && let Err(reason) = self.space.edit(&command, &[])
        {
            self.field.release();
            self.brush_notice = Some(reason);
        }
        self.step_with(S::step);
    }

    fn step_with(&mut self, apply: impl FnOnce(&mut S)) {
        if self.steps == 0 && self.timeline.frames().is_empty() {
            self.record();
        }
        apply(&mut self.space);
        self.steps += 1;
        self.time += self.space.dt();
        if self.notice_objects() {
            self.timeline.mark(self.steps, "fracture", "Break".into());
        }
        self.record();
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn gpu_due(&mut self, ms: f32) -> Result<bool, String> {
        if !self.playing || self.timeline.mode != Mode::Live {
            return Err("GPU playback stopped".into());
        }
        self.view.tick(ms);
        self.rest += ms;
        let dt = self.space.dt();
        self.due = (self.due + ms.clamp(0.0, 250.0) * 0.001 * self.timeline.speed).min(4.0 * dt);
        Ok(self.due >= dt)
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn gpu_step(&mut self, apply: impl FnOnce(&mut S)) {
        self.step_with(apply);
        self.due -= self.space.dt();
    }

    fn record(&mut self) {
        if self.timeline.wants(self.steps) {
            let pose = self.space.capture();
            let (bytes, shared) = (S::pose_bytes(&pose), S::shared_bytes(&pose));
            self.timeline
                .record(self.steps, self.time, pose, bytes, shared);
        }
    }

    fn advance(&mut self, count: Option<u32>, budget: Option<f64>) -> Result<Value, String> {
        let count = count.unwrap_or(1);
        if !(1..=MOST_STEPS).contains(&count) {
            return Err(format!("count: {count} is not between 1 and {MOST_STEPS}"));
        }
        let start = clock::now();
        let mut done = 0;
        if self.timeline.mode == Mode::Replay {
            let last = self.timeline.frames().len() - 1;
            let from = self.timeline.shown;
            self.show((from + count as usize).min(last));
            done = (self.timeline.shown - from) as u32;
        } else {
            while done < count && budget.is_none_or(|b| clock::now() - start < b) {
                self.step();
                done += 1;
            }
        }
        self.playing = false;
        self.revision += 1;
        Ok(json!({ "steps": done, "time": self.time, "ms": clock::now() - start }))
    }

    /// Lets `ms` milliseconds pass. True if there is something new to draw.
    pub fn tick(&mut self, ms: f32) -> bool {
        self.rest += ms;
        if self.rest > PAUSE && !self.held {
            self.open.clear();
        }
        let edited = self.flush_stroke();
        let moved = self.view.tick(ms) || edited;
        if !self.playing {
            return moved;
        }
        // A tab that was hidden for a minute does not catch up on it.
        self.due += ms.clamp(0.0, 250.0) * 0.001 * self.timeline.speed;
        if self.timeline.mode == Mode::Replay {
            self.tick_replay();
            return true;
        }
        let dt = self.space.dt();
        let start = clock::now();
        let mut done = 0;
        while self.due >= dt * 0.999 {
            self.step();
            self.due -= dt;
            done += 1;
            if clock::now() - start > BUDGET {
                self.due = self.due.min(dt);
                break;
            }
        }
        if done > 0 {
            let each = ((clock::now() - start) / f64::from(done)) as f32;
            self.step_ms += (each - self.step_ms) * if self.step_ms == 0.0 { 1.0 } else { 0.1 };
        }
        moved || done > 0
    }

    fn tick_replay(&mut self) {
        let goal = self.time + std::mem::take(&mut self.due);
        if goal < self.timeline.duration() {
            let frame = self.timeline.at(goal);
            if frame != self.timeline.shown {
                self.show(frame);
            }
            self.time = goal;
        } else if self.timeline.looped {
            self.timeline.replays += 1;
            self.show(0);
            self.revision += 1;
        } else {
            self.show(self.timeline.frames().len().saturating_sub(1));
            self.playing = false;
            self.revision += 1;
        }
    }

    // ---- The picture

    /// What is locked, and the scenery.
    fn fixed(&mut self) -> [Vec<u32>; 2] {
        if let Some((_, fixed)) = self.fixed.as_ref().filter(|f| f.0 == self.revision) {
            return fixed.clone();
        }
        let tree = self.space.tree();
        let ids = |which: fn(&&TreeNode) -> bool| tree.iter().filter(which).map(|n| n.id).collect();
        let fixed = [ids(|n| n.locked), ids(|n| n.group == "environment")];
        self.fixed = Some((self.revision, fixed.clone()));
        fixed
    }

    pub fn pointer(&mut self, input: Pointer) -> Result<Value, String> {
        if self.tool == Tool::Field
            && let Some(result) = self.field_pointer(input)
        {
            return result;
        }
        if self.tool == Tool::Sculpt && matches!(input.kind, PointerKind::Down) {
            self.finish_stroke(false)?;
            self.open.clear();
            self.brush_notice = None;
        }
        match input.kind {
            PointerKind::Down => self.held = true,
            PointerKind::Up | PointerKind::Leave => self.held = false,
            PointerKind::Move | PointerKind::Double => {}
        }
        let [locked, scenery] = self.fixed();
        let context = Context {
            tool: self.tool,
            options: &self.options,
            selection: &self.selection,
            running: self.playing,
            locked: &locked,
            scenery: &scenery,
        };
        let sketching = self.view.is_sketching();
        let Response {
            commands,
            grab,
            done,
            changed,
            cursor,
            popover,
            mut message,
            readout,
        } = self.view.pointer(&self.space, &context, input);
        // An open outline changes what Enter and Escape do.
        if self.view.is_sketching() != sketching {
            self.revision += 1;
        }
        let changed = changed || !commands.is_empty() || grab.is_some();
        for command in commands {
            if matches!(command, Command::Sculpt { .. }) {
                self.queue_dabs(command);
                continue;
            }
            match self.run(command) {
                Ok(result) => {
                    if let Some(text) = result["message"].as_str() {
                        message = Some(text.into());
                    }
                }
                Err(text) => message = Some(text),
            }
        }
        if let Some(grab) = grab {
            self.space.set_grab_stiffness(self.options.grab_stiffness);
            self.space.grab(grab);
        }
        if matches!(input.kind, PointerKind::Leave | PointerKind::Up) || done {
            self.finish_stroke(matches!(input.kind, PointerKind::Leave))?;
            self.open.clear();
        }
        let popover = popover.map(|(id, x, y)| json!({ "id": id, "x": x, "y": y }));
        Ok(json!({
            "changed": changed, "cursor": cursor, "popover": popover, "message": message,
            "readout": readout,
        }))
    }

    pub fn drawing(&mut self) -> Drawing {
        let [locked, scenery] = self.fixed();
        self.view.follow(&self.space);
        let mut drawing = Drawing {
            eye: self.view.eye().position,
            ..Drawing::default()
        };
        self.space.draw(&self.selection, &mut drawing);
        let context = Context {
            tool: self.tool,
            options: &self.options,
            selection: &self.selection,
            running: self.playing,
            locked: &locked,
            scenery: &scenery,
        };
        self.view.decorate(&self.space, &context, &mut drawing);
        self.field.draw(&mut drawing, S::NAME == "2d");
        let face = self.face.filter(|(id, _)| self.selection.contains(id));
        if let Some(face) = face.and_then(|(id, number)| self.space.face(id, number)) {
            self.view.mark(face.world, &mut drawing);
        }
        drawing
    }

    /// Marks the triangle of the texture map at a point of the map, or else at a point of the
    /// viewport. Returns its number and its corners in the map.
    pub fn mark_face(
        &mut self,
        id: u32,
        at: [f32; 2],
        on_map: bool,
    ) -> Option<(u32, usize, [[f32; 2]; 3])> {
        let number = if on_map {
            let all = self.space.faces_on_map(id, at);
            let last = self.face.filter(|f| f.0 == id).map(|f| f.1);
            // Where several lie over each other, another click takes the next one.
            let next = all.iter().find(|t| Some(**t) > last).or(all.first());
            next.copied()
        } else {
            let (origin, direction) = self.view.ray(at[0], at[1]);
            self.space.face_under(id, origin, direction)
        };
        self.face = number.map(|number| (id, number));
        let face = self.space.face(id, number?)?;
        let count = self.space.faces_on_map(id, face.inside()).len();
        Some((number?, count.max(1), face.map))
    }

    pub fn forget_face(&mut self) {
        self.face = None;
    }

    // ---- What the page shows

    /// Everything the page shows. Without the tree if that is still the one with this key.
    pub fn state(&self, known: Option<u64>) -> Value {
        let timeline = &self.timeline;
        let tree = self.space.tree();
        let key = key_of(&tree);
        let mut state = json!({
            "space": S::NAME,
            "tree_key": key,
            "name": self.space.title(),
            "revision": self.revision,
            "dirty": self.dirty,
            "can_undo": !self.undo.is_empty() || self.view.is_sketching(),
            "sketching": self.view.is_sketching(),
            "can_redo": !self.redo.is_empty(),
            "undo_label": self.undo.back().map(|e| &e.label),
            "redo_label": self.redo.last().map(|e| &e.label),
            "tool": self.tool,
            "selection": self.selection,
            "playing": self.playing,
            "tabs": self.space.tabs(&self.selection),
            "camera_view": self.view.is_camera(),
            "edits": self.edits,
            "flying": self.view.flying,
            "timeline": {
                "enabled": timeline.enabled,
                "mode": timeline.mode,
                "frame": timeline.frame(),
                "frames": timeline.frames().len(),
                "time": self.time,
                "start": timeline.start(),
                "duration": timeline.duration(),
                "replays": timeline.replays,
                "loop": timeline.looped,
                "speed": timeline.speed,
                "markers": timeline.markers(),
            },
        });
        if known != Some(key) {
            state["tree"] = json!(tree);
        }
        state
    }

    pub fn stats(&self) -> Value {
        let mut stats = json!(self.space.stats());
        let extra = json!({
            "time": self.time,
            "steps": self.steps,
            "frame": self.timeline.frame(),
            "frames": self.timeline.frames().len(),
            "replays": self.timeline.replays,
            "step_ms": self.step_ms,
            "sculpt_ms": self.sculpt_ms,
            "sculpt_commits": self.sculpt_commits,
            "restarts": self.restarts,
            "brush_notice": self.brush_notice,
            "undo_bytes": self.undo.iter().chain(&self.redo).map(|entry|entry.bytes).sum::<usize>(),
            "recording_bytes": self.timeline.bytes(),
            "recording_limit": self.timeline.limit(),
            "recording_stride": self.timeline.stride(),
            "playing": self.playing,
        });
        if let (Value::Object(stats), Value::Object(extra)) = (&mut stats, extra) {
            stats.extend(extra);
        }
        stats
    }

    pub fn inspect(&self, tab: &str, id: Option<u32>) -> Result<Panel, String> {
        if tab == "tool" {
            return Ok(self.tool_panel());
        }
        if let Some(id) = id
            && !self.space.tree().iter().any(|n: &TreeNode| n.id == id)
        {
            return Err(format!("There is no object {id}"));
        }
        let only = id.map(|id| [id]);
        self.space
            .inspect(tab, only.as_ref().map_or(&self.selection[..], |id| &id[..]))
    }

    fn tool_panel(&self) -> Panel {
        let o = &self.options;
        let first = ToolOptions::default();
        let slider =
            |path: &str, label, icon, value: f32, default: f32, range: [f32; 3], unit| Field {
                path: format!("tool.{path}"),
                label,
                kind: "slider",
                value: json!(value),
                default: Some(json!(default)),
                min: Some(range[0]),
                max: Some(range[1]),
                step: Some(range[2]),
                unit,
                icon,
                ..Field::default()
            };
        let snap = Field {
            path: "tool.snap.on".into(),
            label: "Snap",
            kind: "toggle",
            value: json!(o.snap),
            icon: "grid",
            hint: "Control turns it around while you drag",
            ..Field::default()
        };
        let grid = slider(
            "snap.move",
            "Grid",
            "ruler",
            o.snap_move,
            first.snap_move,
            [0.01, 5.0, 0.01],
            "m",
        );
        let (title, icon, fields) = match self.tool {
            Tool::Move => ("Move", "move", vec![snap, grid]),
            Tool::Rotate => {
                let angle = slider(
                    "snap.angle",
                    "Angle",
                    "rotate",
                    o.snap_angle,
                    first.snap_angle,
                    [1.0, 90.0, 1.0],
                    "°",
                );
                ("Rotate", "rotate", vec![snap, angle])
            }
            Tool::Scale => ("Scale", "scale", vec![snap]),
            Tool::Cut => {
                let mut depth = slider(
                    "cut.depth",
                    "Depth",
                    "cut",
                    o.cut_depth,
                    first.cut_depth,
                    [0.05, 1.0, 0.05],
                    "",
                );
                depth.hint = "1 cuts through. Less leaves a slit";
                let blade = slider(
                    "cut.kerf",
                    "Blade",
                    "ruler",
                    o.cut_kerf,
                    first.cut_kerf,
                    [0.002, 0.2, 0.002],
                    "m",
                );
                ("Cut", "cut", vec![depth, blade])
            }
            Tool::Grab => {
                let pull = slider(
                    "grab.stiffness",
                    "Pull",
                    "spring",
                    o.grab_stiffness,
                    first.grab_stiffness,
                    [0.05, 1.0, 0.05],
                    "",
                );
                ("Grab", "grab", vec![pull])
            }
            Tool::Decal => {
                let picture = Field {
                    path: "tool.decal.picture".into(),
                    label: "Picture",
                    kind: "choice",
                    value: json!(o.decal_picture),
                    icon: "image",
                    options: decal_pictures(),
                    ..Field::default()
                };
                let size = slider(
                    "decal.size",
                    "Size",
                    "scale",
                    o.decal_size,
                    first.decal_size,
                    [0.05, 5.0, 0.05],
                    "m",
                );
                ("Decal", "decal", vec![picture, size])
            }
            Tool::Field => {
                let kind = Field {
                    path: "tool.field.kind".into(),
                    label: "Field",
                    kind: "choice",
                    value: json!(self.field.kind),
                    default: Some(json!(ForceField::Gravity)),
                    icon: "field",
                    options: [
                        ("gravity", "Gravity well"),
                        ("repel", "Repulsion"),
                        ("vortex", "Vortex"),
                        ("wind", "Wind"),
                        ("pressure", "Pressure"),
                        ("impulse", "Impulse"),
                        ("probe", "Probe"),
                    ]
                    .into_iter()
                    .map(|(value, label)| Choice {
                        value: value.into(),
                        label: label.into(),
                        icon: "field",
                    })
                    .collect(),
                    ..Field::default()
                };
                let radius = slider(
                    "field.radius",
                    "Radius",
                    "ruler",
                    self.field.radius,
                    2.0,
                    [0.1, 20.0, 0.1],
                    "m",
                );
                let mut fields = vec![kind, radius];
                if self.field.kind != ForceField::Probe {
                    fields.push(slider(
                        "field.strength",
                        "Strength",
                        "force",
                        self.field.strength,
                        20.0,
                        [0.1, 100.0, 0.1],
                        if self.field.kind == ForceField::Impulse {
                            "N·s"
                        } else {
                            "m/s²"
                        },
                    ));
                }
                ("Local field", "field", fields)
            }
            Tool::Sculpt => {
                let choice = |value: Brush, label: &str, icon| Choice {
                    value: json!(value).as_str().unwrap_or_default().into(),
                    label: label.into(),
                    icon,
                };
                let brush = Field {
                    path: "tool.sculpt.brush".into(),
                    label: "Brush",
                    kind: "choice",
                    value: json!(o.brush),
                    default: Some(json!(first.brush)),
                    icon: "sculpt",
                    hint: "Control digs instead of raising, shift makes it smooth",
                    options: vec![
                        choice(Brush::Raise, "Raise", "mountain"),
                        choice(Brush::Lower, "Dig", "canyon"),
                        choice(Brush::Smooth, "Smooth", "smooth"),
                        choice(Brush::Flatten, "Flatten", "ground"),
                    ],
                    ..Field::default()
                };
                let radius = slider(
                    "sculpt.radius",
                    "Radius",
                    "ruler",
                    o.brush_radius,
                    first.brush_radius,
                    [0.1, 20.0, 0.1],
                    "m",
                );
                let strength = slider(
                    "sculpt.strength",
                    "Strength",
                    "force",
                    o.brush_strength,
                    first.brush_strength,
                    [0.05, 1.0, 0.05],
                    "",
                );
                ("Sculpt", "sculpt", vec![brush, radius, strength])
            }
            Tool::Draw => ("Draw", "draw", o.draw.fields()),
            Tool::Path => ("Path", "path", Vec::new()),
            Tool::Select => ("Select", "select", Vec::new()),
        };
        let section = Section {
            id: "tool",
            label: "Options",
            icon,
            fields,
        };
        let sections = if section.fields.is_empty() {
            Vec::new()
        } else {
            vec![section]
        };
        Panel {
            title: title.into(),
            icon,
            sections,
        }
    }

    fn set_tool(&mut self, path: &str, value: &Value) -> Result<(), String> {
        let number = |low: f32, high: f32| {
            let given = value.as_f64().map(|v| v as f32);
            given
                .filter(|v| (low..=high).contains(v))
                .ok_or_else(|| format!("{path}: {value} is not between {low} and {high}"))
        };
        let o = &mut self.options;
        match path {
            _ if path.starts_with("tool.draw.") => {
                o.draw.set(path, value)?;
                if path == "tool.draw.shape" {
                    self.view.drop_sketch();
                }
            }
            "tool.cut.depth" => o.cut_depth = number(0.05, 1.0)?,
            "tool.cut.kerf" => o.cut_kerf = number(0.002, 0.2)?,
            "tool.snap.move" => o.snap_move = number(0.01, 5.0)?,
            "tool.snap.angle" => o.snap_angle = number(1.0, 90.0)?,
            "tool.grab.stiffness" => o.grab_stiffness = number(0.05, 1.0)?,
            "tool.decal.size" => o.decal_size = number(0.05, 5.0)?,
            "tool.field.kind" => {
                self.field.kind =
                    FromJson::from_json(value.clone()).map_err(|e| format!("{path}: {e}"))?
            }
            "tool.field.radius" => self.field.radius = number(0.1, 20.0)?,
            "tool.field.strength" => self.field.strength = number(0.1, 100.0)?,
            "tool.sculpt.radius" => o.brush_radius = number(0.1, 20.0)?,
            "tool.sculpt.strength" => o.brush_strength = number(0.05, 1.0)?,
            "tool.sculpt.brush" => {
                o.brush = FromJson::from_json(value.clone())
                    .map_err(|e| format!("{path}: {value}: {e}"))?;
            }
            "tool.snap.on" => {
                o.snap = value
                    .as_bool()
                    .ok_or(format!("{path}: {value} is not true or false"))?;
            }
            "tool.decal.picture" => {
                let all = decal_pictures();
                let found = all.iter().find(|choice| value == choice.value.as_str());
                let found = found.ok_or_else(|| {
                    let ids: Vec<&str> = all.iter().map(|choice| choice.value.as_str()).collect();
                    format!("{path}: {value} is not one of {}", ids.join(", "))
                })?;
                o.decal_picture.clone_from(&found.value);
            }
            _ => return Err(format!("{path}: the tools have no such option")),
        }
        Ok(())
    }
}

fn decal_pictures() -> Vec<Choice> {
    let decals = texture::catalog().into_iter().filter(|kind| kind.decal);
    let choice = |kind: texture::TextureKind| Choice {
        value: kind.id.into(),
        label: kind.label.into(),
        icon: kind.icon,
    };
    decals.map(choice).collect()
}

/// Ids and paths, if the commands do nothing but set values.
fn keys_of(commands: &[Command]) -> Keys {
    let key = |command: &Command| match command {
        Command::Set { id, path, .. } => Some((*id, path.clone())),
        Command::SetAll { ids, path, .. } => Some((None, format!("{path} of {ids:?}"))),
        Command::Draw {
            id: id @ Some(_),
            cut: false,
            ..
        } => Some((*id, "draw".into())),
        Command::Sculpt { id, .. } => Some((*id, "sculpt".into())),
        _ => None,
    };
    commands
        .iter()
        .map(key)
        .collect::<Option<_>>()
        .unwrap_or_default()
}

/// Another number for another tree, small enough for JavaScript.
fn key_of(tree: &[TreeNode]) -> u64 {
    let mut hash = DefaultHasher::new();
    for n in tree {
        (n.id, n.parent, &n.name, n.kind, n.icon).hash(&mut hash);
        (n.group, n.visible, n.locked, &n.color).hash(&mut hash);
    }
    hash.finish() >> 12
}

/// Commands that change values and nothing else, so that many of them can reach the simulation
/// together.
fn is_property(command: &Command) -> bool {
    matches!(
        command,
        Command::Set { .. } | Command::SetAll { .. } | Command::Show { .. } | Command::Lock { .. }
    )
}

/// False for changes of the look, which leave a recording as it is.
fn moves_things(command: &Command) -> bool {
    const LOOKS: [&str; 14] = [
        "material.",
        "light.",
        "sky.",
        "render.",
        "debug.",
        "offline.",
        "camera.",
        "name",
        "visible",
        "locked",
        "comment",
        "description",
        "uv.",
        "decal.",
    ];
    match command {
        Command::Set { path, .. } | Command::SetAll { path, .. } => {
            !LOOKS.iter().any(|look| path.starts_with(look))
        }
        Command::Rename { .. }
        | Command::Lock { .. }
        | Command::Show { .. }
        | Command::Texture { .. } => false,
        _ => true,
    }
}

/// Commands that change what is marked or seen, but nothing in the scene.
fn only_marks(command: &Command) -> bool {
    matches!(
        command,
        Command::Select { .. } | Command::SelectAll | Command::Tool { .. } | Command::View { .. }
    )
}

fn opens_scene(command: &Command) -> bool {
    matches!(
        command,
        Command::NewScene { .. } | Command::LoadPreset { .. } | Command::Load { .. }
    )
}

fn marker_of(command: &Command) -> Option<(&'static str, &'static str)> {
    match command {
        Command::Cut { .. } | Command::Draw { cut: true, .. } => Some(("cut", "Cut")),
        Command::Draw { id: None, .. } => Some(("add", "Added")),
        Command::Fracture { .. } => Some(("fracture", "Fracture")),
        Command::Add { .. } => Some(("add", "Added")),
        Command::Delete { .. } => Some(("delete", "Deleted")),
        _ => None,
    }
}

fn label_of(command: &Command) -> &'static str {
    match command {
        Command::NewScene { .. } => "New scene",
        Command::LoadPreset { .. } | Command::Load { .. } => "Open scene",
        Command::Add { .. } => "Add",
        Command::MixPreset { .. } => "Mix preset",
        Command::Duplicate { .. } => "Duplicate",
        Command::Delete { .. } => "Delete",
        Command::Rename { .. } => "Rename",
        Command::Reparent { .. } => "Change parent",
        Command::Group { .. } => "Group",
        Command::Ungroup { .. } => "Ungroup",
        Command::Show { value: true, .. } => "Show",
        Command::Show { .. } => "Hide",
        Command::Lock { value: true, .. } => "Lock",
        Command::Lock { .. } => "Unlock",
        Command::Set { path, .. } => match path.as_str() {
            "transform.position" => "Move",
            "transform.rotation" => "Rotate",
            "transform.scale" => "Scale",
            _ => "Change",
        },
        Command::Cut { .. } => "Cut",
        Command::Draw { cut: true, .. } => "Cut out",
        Command::Draw { id: Some(_), .. } => "Change outline",
        Command::Draw { .. } => "Draw",
        Command::Joint { .. } => "Join",
        Command::Path { .. } => "Draw path",
        Command::Sculpt { .. } => "Sculpt",
        Command::SetProfile { .. } | Command::SetProfile3d { .. } => "Set profile",
        Command::Field { .. } => "Local field",
        Command::Heights { .. } => "Set heights",
        Command::Boolean { .. } => "Boolean",
        Command::Fracture { .. } => "Fracture",
        Command::Unwrap { .. } => "Unwrap",
        Command::Smooth { .. } => "Smooth",
        Command::Subdivide { .. } => "Subdivide",
        Command::Decimate { .. } => "Decimate",
        Command::Remesh { .. } => "Remesh",
        Command::Tetrahedralize { .. } => "Tetrahedralize",
        Command::Texture { .. } => "Texture",
        _ => "Change",
    }
}
