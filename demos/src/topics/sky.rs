//! Bindings of `algorithms::rendering::sky` for the page about the colors of the sky.

use algorithms::rendering::sky::{SkyPainter, Weather, sunlight};
use algorithms::rendering::tone::ToneCurve;
use wasm_bindgen::prelude::*;

/// A sky that is painted a few rows at a time.
#[wasm_bindgen]
pub struct SkyLab {
    painter: SkyPainter,
    /// Whether `view` has a picture to show.
    shows: bool,
    finished: bool,
}

#[wasm_bindgen]
impl SkyLab {
    /// `sun` is the height of the sun in degrees.
    #[wasm_bindgen(constructor)]
    pub fn new(sun: f32, haze: f32, cover: f32, width: usize) -> Self {
        let width = width.clamp(16, 1024);
        let weather = Weather { sun, haze, cover };
        Self {
            painter: SkyPainter::weather(&weather, width),
            shows: false,
            finished: false,
        }
    }

    /// Paints some rows and says whether the picture is finished.
    pub fn paint(&mut self, rows: usize) -> bool {
        if !self.finished && self.painter.paint(rows) {
            self.shows = self.painter.sky().is_some();
            self.finished = true;
        }
        self.finished
    }

    /// Paints with another width. Until it is finished, `view` shows the last picture.
    pub fn restart(&mut self, width: usize) {
        self.finished = false;
        self.painter.restart(width.clamp(16, 1024));
    }

    /// The finished picture as RGBA with `width` × `height` pixels, seen toward the sun with this
    /// width of view in degrees. `exposure` counts in stops.
    pub fn view(&self, width: usize, height: usize, wide: f32, exposure: f32) -> Vec<u8> {
        if !self.shows {
            return Vec::new();
        }
        let (width, height) = (width.clamp(1, 1024), height.clamp(1, 1024));
        let half = (0.5 * wide.clamp(10.0, 150.0)).to_radians().tan();
        let disk = self.painter.disk();
        // A bit to the right and up, so that the sun and the hills are both in the picture.
        let (turn, tilt) = (12.0_f32.to_radians(), 16.0_f32.to_radians());
        let mut rgba = Vec::with_capacity(4 * width * height);
        for i in 0..width * height {
            let x = half * (2.0 * ((i % width) as f32 + 0.5) / width as f32 - 1.0);
            let y = half * (height as f32 - 2.0 * ((i / width) as f32 + 0.5)) / width as f32;
            let (up, ahead) = (y * tilt.cos() + tilt.sin(), tilt.cos() - y * tilt.sin());
            let d = [
                x * turn.cos() + ahead * turn.sin(),
                up,
                x * turn.sin() - ahead * turn.cos(),
            ];
            let length = d.iter().map(|v| v * v).sum::<f32>().sqrt();
            let d = d.map(|v| v / length);
            let mut light = self.painter.look(d);
            if let Some(disk) = &disk {
                // The sun looks larger, because a real one is only a dot at this size.
                let cos: f32 = (0..3).map(|k| d[k] * disk.direction[k]).sum();
                let off = cos.clamp(-1.0, 1.0).acos() / (2.5 * disk.radius);
                let part = (1.5 - off).clamp(0.0, 1.0) + 0.02 * (-0.35 * off).exp();
                // Hills hide it.
                if d[1] > 0.03 {
                    (0..3).for_each(|k| light[k] += 30.0 * part * disk.irradiance[k]);
                }
            }
            rgba.extend(ToneCurve::Aces.bytes(light, exposure));
            rgba.push(255);
        }
        rgba
    }
}

/// Share of red, green and blue of the sun that reaches the ground.
#[wasm_bindgen(js_name = sunColor)]
pub fn sun_color(height: f32, haze: f32) -> Vec<f32> {
    sunlight(height, haze).to_vec()
}
