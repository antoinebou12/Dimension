use std::time::Instant;

use winit::window::Window;

use super::input_constants::FPS_EMA_ALPHA;

/// Measures the time between the frames of a window, and shows their rate in its title.
#[derive(Debug, Default)]
pub struct FrameClock {
    last: Option<Instant>,
    shown: Option<Instant>,
    seconds: f32,
}

impl FrameClock {
    /// Starts a frame. Returns the seconds since the last one, or 0 for the first.
    pub fn next(&mut self, window: &Window, title: &str) -> f32 {
        let now = Instant::now();
        let Some(last) = self.last.replace(now) else {
            return 0.0;
        };
        let seconds = (now - last).as_secs_f32();
        let old = if self.seconds > 0.0 {
            self.seconds
        } else {
            seconds
        };
        self.seconds = FPS_EMA_ALPHA * old + (1.0 - FPS_EMA_ALPHA) * seconds;
        if self
            .shown
            .is_none_or(|shown| (now - shown).as_secs_f32() > 0.5)
        {
            self.shown = Some(now);
            let rate = 1.0 / self.seconds.max(1e-6);
            window.set_title(&format!("{title} – {rate:.0} frames per second"));
        }
        seconds
    }
}
