//! Pointer strokes share one history entry. Fields act once per simulation step.
use super::{
    Command, Desk, Drawing, Entry, ForceField, Pointer, PointerKind, Space, Tail, Value, clock,
    json,
};
use render::studio::OverlayVertex;

pub(super) struct Stroke<S: Space> {
    pending: Option<Command>,
    before: Option<Entry<S::Document>>,
    tail: Option<Tail<S::Pose>>,
    dirty: bool,
}

impl<S: Space> Default for Stroke<S> {
    fn default() -> Self {
        Self {
            pending: None,
            before: None,
            tail: None,
            dirty: false,
        }
    }
}

impl<S: Space> Stroke<S> {
    pub(super) fn active(&self) -> bool {
        self.pending.is_some() || self.before.is_some()
    }
}

pub(super) struct FieldTool {
    pub kind: ForceField,
    pub radius: f32,
    pub strength: f32,
    point: Option<[f32; 3]>,
    pressed: bool,
}

impl Default for FieldTool {
    fn default() -> Self {
        Self {
            kind: ForceField::Gravity,
            radius: 2.,
            strength: 20.,
            point: None,
            pressed: false,
        }
    }
}

impl FieldTool {
    pub(super) fn release(&mut self) {
        self.point = None;
        self.pressed = false;
    }
    fn command(&self) -> Option<Command> {
        Some(Command::Field {
            point: self.point?,
            field: self.kind,
            radius: self.radius,
            strength: self.strength,
            direction: None,
        })
    }
    pub(super) fn continuous(&self) -> Option<Command> {
        if self.pressed && !matches!(self.kind, ForceField::Impulse | ForceField::Probe) {
            self.command()
        } else {
            None
        }
    }
    pub(super) fn draw(&self, out: &mut Drawing, flat: bool) {
        let Some(center) = self.point else { return };
        for plane in 0..if flat { 1 } else { 3 } {
            let vertex = |i: usize| {
                let (s, c) = (std::f32::consts::TAU * i as f32 / 48.).sin_cos();
                let mut position = center;
                position[plane] += self.radius * c;
                position[(plane + 1) % 3] += self.radius * s;
                OverlayVertex {
                    position,
                    color: [0.12, 0.82, 1., 0.85],
                }
            };
            for i in 0..48 {
                out.lines_on_top.extend([vertex(i), vertex(i + 1)]);
            }
        }
    }
}

impl<S: Space> Desk<S> {
    pub(super) fn restore_branch(&mut self, tail: Option<Tail<S::Pose>>) {
        if let Some(tail) = tail
            && self.timeline.join(tail)
        {
            self.show(self.timeline.shown);
        }
    }

    pub(super) fn queue_dabs(&mut self, command: Command) {
        const MAX: usize = 256;
        if let (
            Some(Command::Sculpt {
                id,
                points,
                brush,
                radius,
                amount,
            }),
            Command::Sculpt {
                id: next,
                points: more,
                brush: b,
                radius: r,
                amount: a,
            },
        ) = (&mut self.stroke.pending, &command)
        {
            if id == next && brush == b && radius == r && amount == a {
                if points.len() + more.len() <= MAX {
                    points.extend_from_slice(more);
                    return;
                }
                self.brush_notice = Some("Brush queue full. Move more slowly.".into());
            }
            self.flush_stroke();
        }
        self.stroke.pending = Some(command);
    }

    pub(super) fn flush_stroke(&mut self) -> bool {
        let Some(command) = self.stroke.pending.take() else {
            return false;
        };
        let start = clock::now();
        let tail = self.go_live();
        let original = self.stroke.before.is_none().then(|| Entry {
            document: self.space.document().clone(),
            selection: self.selection.clone(),
            label: "Sculpt".into(),
            ground: true,
            bytes: self.space.ground_bytes(),
        });
        let result = self.space.sculpt_dabs(&command, &self.selection);
        self.sculpt_ms = clock::now() - start;
        match result {
            Ok(value) => {
                if value["clamped"].as_bool() == Some(true) {
                    self.brush_notice = Some("Reached the terrain limit.".into());
                }
                if value["changed"].as_bool() == Some(false)
                    || original
                        .as_ref()
                        .is_some_and(|o| self.space.document() == &o.document)
                {
                    self.restore_branch(tail);
                    return false;
                }
                if original.is_some() {
                    self.stroke.before = original;
                    self.stroke.dirty = self.dirty;
                    self.stroke.tail = tail;
                }
                self.sculpt_commits += 1;
                self.edits += 1;
                self.revision += 1;
                self.dirty = true;
                self.notice_restart();
                true
            }
            Err(error) => {
                self.restore_branch(tail);
                self.brush_notice = Some(error);
                false
            }
        }
    }

    pub(super) fn finish_stroke(&mut self, cancel: bool) -> Result<(), String> {
        if !cancel {
            self.flush_stroke();
        }
        let stroke = std::mem::take(&mut self.stroke);
        let Some(before) = stroke.before else {
            return Ok(());
        };
        if cancel {
            self.space.restore_ground(&before.document)?;
            self.restore_branch(stroke.tail);
            self.dirty = stroke.dirty;
            self.edits += 1;
        } else {
            self.undo.push_back(before);
            if self.undo.len() > super::MOST_UNDO {
                self.undo.pop_front();
            }
            self.redo.clear();
        }
        self.open.clear();
        self.revision += 1;
        Ok(())
    }

    pub(super) fn field_command(&mut self, command: &Command) -> Result<Value, String> {
        if matches!(
            command,
            Command::Field {
                field: ForceField::Probe,
                ..
            }
        ) {
            return self.space.edit(command, &[]);
        }
        let tail = self.go_live();
        let result = self.space.edit(command, &[]);
        if result.is_err()
            || result
                .as_ref()
                .is_ok_and(|v| v["count"].as_u64() == Some(0))
        {
            self.restore_branch(tail);
        } else {
            self.revision += 1;
        }
        result
    }

    pub(super) fn field_pointer(&mut self, input: Pointer) -> Option<Result<Value, String>> {
        use PointerKind::*;
        if input.kind == Leave {
            self.field.release();
            return None;
        }
        if input.keys & 4 != 0
            || (input.kind == Down && input.button != 0)
            || (input.buttons & !1) != 0
        {
            self.field.release();
            return None;
        }
        self.field.point = self.view.place(&self.space, input.x, input.y);
        if input.kind == Up {
            self.field.pressed = false;
        }
        if input.kind == Down {
            self.field.pressed = true;
        }
        let mut readout = None;
        let immediate = !self.playing
            || self.timeline.mode == super::Mode::Replay
            || self.field.kind == ForceField::Impulse;
        if ((input.kind == Down && immediate) || self.field.kind == ForceField::Probe)
            && let Some(command) = self.field.command()
        {
            match self.field_command(&command) {
                Ok(value) => readout = value["message"].as_str().map(str::to_owned),
                Err(reason) => return Some(Err(reason)),
            }
        }
        Some(Ok(
            json!({"changed":true,"cursor":"crosshair","readout":readout}),
        ))
    }
}
