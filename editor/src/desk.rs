//! The desk around a space: selection, tools, undo, and the clock with its recording.

use crate::clock;
use crate::command::{Brush, Command, SelectMode, Tool};
use crate::space::{Choice, Drawing, Field, Panel, Section, Space, TreeNode};
use crate::texture;
use crate::timeline::{Mode, Timeline};
use crate::viewport::{Context, Pointer, PointerKind, Response, ToolOptions, Viewport};
use parse::json::{FromJson, Map, Value, json};
use std::collections::VecDeque;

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
}

type Keys = Vec<(Option<u32>, String)>;
/// Properties that change others, so they come first.
const WHOLE: [&str; 5] = [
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
            playing: false,
            due: 0.0,
            time: 0.0,
            steps: 0,
            step_ms: 0.0,
            revision: 0,
            quiet: 0,
            dirty: false,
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

    /// Changes whenever a picture without marks would look different.
    pub fn picture_key(&self) -> String {
        let eye = self.view.eye();
        let changes = self.revision - self.quiet;
        let frame = self.timeline.shown;
        format!("{changes} {} {frame} {eye:?}", self.steps)
    }

    /// The present state is in a file now.
    pub fn saved(&mut self) {
        self.dirty = false;
        self.revision += 1;
        self.quiet += 1;
    }

    fn look_home(&mut self) {
        if self.view.view(&self.space, &[], "camera").is_err() {
            let _ = self.view.view(&self.space, &[], "home");
        }
        self.view.tick(f32::INFINITY);
    }

    // ---- Commands

    pub fn run(&mut self, command: Command) -> Result<Value, String> {
        if self.control(&command)? {
            self.revision += 1;
            self.quiet += u64::from(only_marks(&command));
            return Ok(Value::Null);
        }
        match command {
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
                self.timeline.enabled = enabled.unwrap_or(self.timeline.enabled);
            }
            Command::Seek { frame } => {
                let count = self.timeline.frames().len();
                if *frame as usize >= count {
                    return Err(format!("frame: {frame} is not one of the {count} frames"));
                }
                self.playing = false;
                self.show(*frame as usize);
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
            Command::Tool { name } => self.tool = *name,
            Command::View { name } => self.view.view(&self.space, &self.selection, name)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn select(&mut self, ids: &[u32], mode: SelectMode) -> Result<(), String> {
        let tree = self.space.tree();
        if let Some(id) = ids.iter().find(|id| !tree.iter().any(|n| n.id == **id)) {
            return Err(format!("There is no object {id}"));
        }
        if mode == SelectMode::Replace {
            self.selection.clear();
        }
        for id in ids {
            match self.selection.iter().position(|s| s == id) {
                Some(place) if mode == SelectMode::Toggle => {
                    self.selection.remove(place);
                }
                Some(_) => {}
                None => self.selection.push(*id),
            }
        }
        Ok(())
    }

    /// Runs commands as one step of undo. If one fails, everything is as before.
    fn change(&mut self, label: String, commands: &[Command], list: bool) -> Result<Value, String> {
        if self.timeline.mode == Mode::Replay && commands.iter().any(moves_things) {
            self.go_live();
        }
        let before = Entry {
            document: self.space.document().clone(),
            selection: self.selection.clone(),
            label,
        };
        let pose = (self.steps > 0).then(|| self.space.capture());
        let mut results = Vec::with_capacity(commands.len());
        for (i, command) in commands.iter().enumerate() {
            match self.apply(command) {
                Ok(result) => results.push(result),
                Err(message) => {
                    self.put_back(before, pose);
                    return Err(if list {
                        format!("Command {} of {}: {message}", i + 1, commands.len())
                    } else {
                        message
                    });
                }
            }
        }
        let tree = self.space.tree();
        self.selection.retain(|id| tree.iter().any(|n| n.id == *id));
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
            self.notice_restart();
            if commands.iter().any(opens_scene) {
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
        let ids = self.space.add(kind, at, name)?;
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

    /// Adds a file as one step of undo.
    pub fn import(&mut self, name: &str, bytes: &[u8]) -> Result<Value, String> {
        let before = Entry {
            document: self.space.document().clone(),
            selection: self.selection.clone(),
            label: "Import".into(),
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
        let now = Entry {
            document: self.space.document().clone(),
            selection: std::mem::replace(&mut self.selection, entry.selection),
            label: entry.label.clone(),
        };
        self.space.set_document(entry.document);
        if back {
            self.redo.push(now);
        } else {
            self.undo.push_back(now);
        }
        self.open.clear();
        self.dirty = true;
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
        let tree = self.space.tree();
        self.selection.retain(|id| tree.iter().any(|n| n.id == *id));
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

    /// Goes on from the frame that is shown, and forgets the later ones.
    fn go_live(&mut self) {
        if self.timeline.mode == Mode::Replay {
            self.timeline.cut_after(self.timeline.shown);
            self.space.resume();
            self.due = 0.0;
        }
    }

    fn step(&mut self) {
        if self.steps == 0 && self.timeline.frames().is_empty() {
            self.record();
        }
        self.space.step();
        self.steps += 1;
        self.time += self.space.dt();
        if self.notice_objects() {
            self.timeline.mark(self.steps, "fracture", "Break".into());
        }
        self.record();
    }

    fn record(&mut self) {
        if self.timeline.wants(self.steps) {
            let pose = self.space.capture();
            let bytes = S::pose_bytes(&pose);
            self.timeline.record(self.steps, self.time, pose, bytes);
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
        let moved = self.view.tick(ms);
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
    fn fixed(&self) -> [Vec<u32>; 2] {
        let tree = self.space.tree();
        let ids = |which: fn(&&TreeNode) -> bool| tree.iter().filter(which).map(|n| n.id).collect();
        [ids(|n| n.locked), ids(|n| n.group == "environment")]
    }

    pub fn pointer(&mut self, input: Pointer) -> Result<Value, String> {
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
        let changed = changed || !commands.is_empty() || grab.is_some();
        for command in commands {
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
        if done {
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
        drawing
    }

    // ---- What the page shows

    pub fn state(&self) -> Value {
        let timeline = &self.timeline;
        json!({
            "space": S::NAME,
            "name": self.space.title(),
            "revision": self.revision,
            "dirty": self.dirty,
            "can_undo": !self.undo.is_empty(),
            "can_redo": !self.redo.is_empty(),
            "undo_label": self.undo.back().map(|e| &e.label),
            "redo_label": self.redo.last().map(|e| &e.label),
            "tool": self.tool,
            "selection": self.selection,
            "playing": self.playing,
            "tree": self.space.tree(),
            "tabs": self.space.tabs(&self.selection),
            "timeline": {
                "enabled": timeline.enabled,
                "mode": timeline.mode,
                "frame": timeline.frame(),
                "frames": timeline.frames().len(),
                "time": self.time,
                "duration": timeline.duration(),
                "replays": timeline.replays,
                "loop": timeline.looped,
                "speed": timeline.speed,
                "markers": timeline.markers(),
            },
        })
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
            "recording_bytes": self.timeline.bytes(),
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
            "tool.cut.depth" => o.cut_depth = number(0.05, 1.0)?,
            "tool.cut.kerf" => o.cut_kerf = number(0.002, 0.2)?,
            "tool.snap.move" => o.snap_move = number(0.01, 5.0)?,
            "tool.snap.angle" => o.snap_angle = number(1.0, 90.0)?,
            "tool.grab.stiffness" => o.grab_stiffness = number(0.05, 1.0)?,
            "tool.decal.size" => o.decal_size = number(0.05, 5.0)?,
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
        Command::Sculpt { id, .. } => Some((*id, "sculpt".into())),
        _ => None,
    };
    commands
        .iter()
        .map(key)
        .collect::<Option<_>>()
        .unwrap_or_default()
}

/// False for changes of the look, which leave a recording as it is.
fn moves_things(command: &Command) -> bool {
    const LOOKS: [&str; 8] = [
        "material.",
        "light.",
        "sky.",
        "render.",
        "debug.",
        "offline.",
        "camera.",
        "name",
    ];
    match command {
        Command::Set { path, .. } => !LOOKS.iter().any(|look| path.starts_with(look)),
        Command::Rename { .. } | Command::Lock { .. } | Command::Texture { .. } => false,
        _ => true,
    }
}

/// Commands that change what is marked, but nothing in the scene.
fn only_marks(command: &Command) -> bool {
    matches!(
        command,
        Command::Select { .. } | Command::SelectAll | Command::Tool { .. }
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
        Command::Cut { .. } => Some(("cut", "Cut")),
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
        Command::Duplicate { .. } => "Duplicate",
        Command::Delete { .. } => "Delete",
        Command::Rename { .. } => "Rename",
        Command::Reparent { .. } => "Change parent",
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
        Command::Joint { .. } => "Join",
        Command::Path { .. } => "Draw path",
        Command::Sculpt { .. } => "Sculpt",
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
