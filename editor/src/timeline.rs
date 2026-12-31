//! The recording of a simulation: poses by time, and which one is shown.

use parse::json::ToJson;

/// The recording may grow to this size. Then every second frame goes, and new ones are recorded
/// half as often, so that a long simulation still has all of its history.
const MOST_BYTES: usize = 192 * 1024 * 1024;
const FRAME_BYTES: usize = 32;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ToJson)]
#[json(rename_all = "snake_case")]
pub enum Mode {
    #[default]
    Live,
    Replay,
}

#[derive(Clone, Debug, PartialEq, ToJson)]
pub struct Marker {
    #[json(skip)]
    pub step: u64,
    pub frame: usize,
    /// Time of that frame.
    pub time: f32,
    pub kind: &'static str,
    pub label: String,
}

#[derive(Clone, Debug)]
pub struct Frame<P> {
    pub step: u64,
    pub time: f32,
    pub pose: P,
    bytes: usize,
    /// What it shares with its neighbors: a number, and the memory.
    shared: (usize, usize),
}

/// The end of a recording, which was cut off.
pub struct Tail<P> {
    frames: Vec<Frame<P>>,
    markers: Vec<Marker>,
}

#[derive(Clone, Debug)]
pub struct Timeline<P> {
    pub enabled: bool,
    pub looped: bool,
    pub speed: f32,
    pub mode: Mode,
    pub replays: u32,
    /// The frame that is shown during a replay.
    pub shown: usize,
    frames: Vec<Frame<P>>,
    markers: Vec<Marker>,
    /// One frame every so many steps.
    stride: u64,
    bytes: usize,
    most_bytes: usize,
}

impl<P> Default for Timeline<P> {
    fn default() -> Self {
        Self {
            enabled: true,
            looped: false,
            speed: 1.0,
            mode: Mode::Live,
            replays: 0,
            shown: 0,
            frames: Vec::new(),
            markers: Vec::new(),
            stride: 1,
            bytes: 0,
            most_bytes: MOST_BYTES,
        }
    }
}

impl<P> Timeline<P> {
    pub fn frames(&self) -> &[Frame<P>] {
        &self.frames
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    /// It keeps one of so many steps.
    pub fn stride(&self) -> u64 {
        self.stride
    }

    /// The memory that it may take.
    pub fn limit(&self) -> usize {
        self.most_bytes
    }

    /// Time of the first frame. Not 0 if the recording was switched on later.
    pub fn start(&self) -> f32 {
        self.frames.first().map_or(0.0, |f| f.time)
    }

    /// Time of the last frame.
    pub fn duration(&self) -> f32 {
        self.frames.last().map_or(0.0, |f| f.time)
    }

    fn count_bytes(&mut self) {
        let mut last = 0;
        let cost = |frame: &Frame<P>| {
            let new = std::mem::replace(&mut last, frame.shared.0) != frame.shared.0;
            frame.bytes + if new { frame.shared.1 } else { 0 }
        };
        self.bytes = self.frames.iter().map(cost).sum();
    }

    /// Number of the frame that is shown, live or in a replay.
    pub fn frame(&self) -> usize {
        match self.mode {
            Mode::Live => self.frames.len().saturating_sub(1),
            Mode::Replay => self.shown,
        }
    }

    pub fn wants(&self, step: u64) -> bool {
        self.enabled && step.is_multiple_of(self.stride)
    }

    pub fn record(&mut self, step: u64, time: f32, pose: P, bytes: usize, shared: (usize, usize)) {
        let bytes = bytes + FRAME_BYTES;
        let known = self.frames.last().is_some_and(|f| f.shared.0 == shared.0);
        self.bytes += bytes + if known { 0 } else { shared.1 };
        self.frames.push(Frame {
            step,
            time,
            pose,
            bytes,
            shared,
        });
        while self.bytes > self.most_bytes && self.frames.len() > 2 {
            self.stride *= 2;
            let stride = self.stride;
            self.frames.retain(|f| f.step.is_multiple_of(stride));
            self.count_bytes();
        }
    }

    pub fn mark(&mut self, step: u64, kind: &'static str, label: String) {
        if self.enabled
            && self
                .markers
                .last()
                .is_none_or(|m| m.step != step || m.kind != kind)
        {
            self.markers.push(Marker {
                step,
                frame: 0,
                time: 0.0,
                kind,
                label,
            });
        }
    }

    /// The markers with the numbers of the frames that are there now.
    pub fn markers(&self) -> Vec<Marker> {
        let place = |marker: &Marker| {
            let frame = self.frames.partition_point(|f| f.step < marker.step);
            let frame = frame.min(self.frames.len().saturating_sub(1));
            Marker {
                frame,
                time: self.frames.get(frame).map_or(0.0, |f| f.time),
                ..marker.clone()
            }
        };
        self.markers.iter().map(place).collect()
    }

    /// The last frame that is not later than `time`.
    pub fn at(&self, time: f32) -> usize {
        self.frames
            .partition_point(|f| f.time <= time + 1e-5)
            .saturating_sub(1)
    }

    /// The frames for a file, all of them or about `fps` per second.
    pub fn clip(&self, fps: Option<f32>) -> Vec<(f32, &P)> {
        let mut next = 0.0;
        let due = |frame: &&Frame<P>| {
            let due = frame.time + 1e-4 >= next;
            if let (true, Some(fps)) = (due, fps) {
                next = ((frame.time * fps + 1e-3).floor() + 1.0) / fps;
            }
            due
        };
        self.frames
            .iter()
            .filter(due)
            .map(|f| (f.time, &f.pose))
            .collect()
    }

    /// Takes away everything after a frame, because the simulation goes on from there.
    pub fn cut_after(&mut self, frame: usize) -> Tail<P> {
        let frames = self.frames.split_off((frame + 1).min(self.frames.len()));
        self.count_bytes();
        let last = self.frames.last().map_or(0, |f| f.step);
        let (kept, markers) = std::mem::take(&mut self.markers)
            .into_iter()
            .partition(|m| m.step <= last);
        self.markers = kept;
        self.mode = Mode::Live;
        Tail { frames, markers }
    }

    /// Takes a cut back, if the part before it is still as it was.
    pub fn join(&mut self, tail: Tail<P>) -> bool {
        let fits = self.frames.len() == self.shown + 1;
        if fits {
            self.frames.extend(tail.frames);
            self.markers.extend(tail.markers);
            self.count_bytes();
        }
        fits
    }

    pub fn clear(&mut self) {
        self.frames.clear();
        self.markers.clear();
        self.bytes = 0;
        self.stride = 1;
        self.shown = 0;
        self.mode = Mode::Live;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_recording_gets_coarser_but_keeps_its_start_and_its_end() {
        let mut timeline = Timeline::<u64> {
            most_bytes: 100 * (FRAME_BYTES + 8),
            ..Timeline::default()
        };
        timeline.mark(500, "cut", "Cut".into());
        for step in 0..=1000 {
            if timeline.wants(step) {
                timeline.record(step, step as f32 / 60.0, step, 8, (1, 0));
            }
        }
        let frames = timeline.frames();
        assert!(frames.len() <= 100 && frames.len() > 40, "{}", frames.len());
        assert_eq!(frames[0].step, 0);
        assert!(frames.last().unwrap().step > 980);
        let marked = &frames[timeline.markers()[0].frame];
        assert!(marked.step.abs_diff(500) < 20);
        assert_eq!(timeline.at(5.0), timeline.at(5.001));
    }

    #[test]
    fn what_frames_share_counts_once_also_when_some_of_them_go() {
        let mut timeline = Timeline::<u64> {
            most_bytes: 4000,
            ..Timeline::default()
        };
        for step in 0..400 {
            if timeline.wants(step) {
                let key = step as usize / 30 + 1;
                timeline.record(step, step as f32, step, 0, (key, 900));
            }
            assert!(timeline.bytes() <= 4000, "{} at {step}", timeline.bytes());
        }
        timeline.cut_after(0);
        assert_eq!(timeline.bytes(), 900 + FRAME_BYTES);
    }
}
