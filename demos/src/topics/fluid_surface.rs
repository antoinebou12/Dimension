//! Bindings of `algorithms::rendering::fluid_surface` for the page about water from particles.

use algorithms::images::noise::perlin_noise;
use algorithms::rendering::fluid_surface::{Filter, Front};
use wasm_bindgen::prelude::*;

const WIDTH: usize = 400;
const HEIGHT: usize = 225;
/// The scene has 320 × 180 units.
const SCALE: f32 = 1.25;
const FLOOR: f32 = 160.0;

/// Water in a tank with waves, and a jet that falls into it.
#[wasm_bindgen]
pub struct Splash {
    /// `x`, `y` and distance from the eye.
    particles: Vec<[f32; 3]>,
    radius: f32,
    front: Front,
    smooth: Front,
}

#[wasm_bindgen]
impl Splash {
    /// `spacing` is the distance of the particles in pixels.
    #[wasm_bindgen(constructor)]
    pub fn new(spacing: f32) -> Self {
        let radius = 0.75 * spacing.clamp(5.0, 20.0);
        let front = Front::new(WIDTH, HEIGHT, &[], radius);
        Self {
            particles: Vec::new(),
            radius,
            smooth: front.clone(),
            front,
        }
    }

    pub fn width() -> usize {
        WIDTH
    }

    pub fn height() -> usize {
        HEIGHT
    }

    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.particles.len()
    }

    /// Moves the particles to where they are after `time` seconds.
    #[wasm_bindgen(js_name = moveTo)]
    pub fn move_to(&mut self, time: f32) {
        let spacing = self.radius / (0.75 * SCALE);
        // The tank is seen from a bit above: what is farther away is higher in the picture.
        let seen = |x: f32, up: f32, back: f32| {
            [x, FLOOR - up - 0.38 * back, 60.0 + back - 0.3 * up].map(|v| SCALE * v)
        };
        self.particles.clear();
        let shake = |i: usize, slot: u32| {
            let own = perlin_noise(0.37 * i as f64, 0.4 * f64::from(time) + 0.5, slot);
            0.3 * spacing * own as f32
        };
        let (columns, rows) = ((280.0 / spacing) as usize, (130.0 / spacing) as usize);
        for i in 0..columns * rows {
            let x = 20.0 + (i % columns) as f32 * spacing;
            let back = (i / columns) as f32 * spacing;
            // Rings around the place that the jet hits, and a slow swell.
            let far = ((x - 205.0).powi(2) + (back - 45.0).powi(2)).sqrt();
            let ring = 9.0 * (0.16 * far - 6.0 * time).sin() / (1.0 + 0.045 * far);
            let swell = 5.0 * (0.035 * x + 1.7 * time).sin() + 3.0 * (0.05 * back - time).cos();
            let level = 42.0 + ring + swell;
            let layers = (level / spacing).ceil().max(1.0) as usize;
            // Only what can be seen: the upper layers, and all of them at the front.
            for layer in 0..if back < 2.0 * spacing { layers } else { 2 } {
                let k = 7 * i + layer;
                let up = (level - layer as f32 * spacing).max(0.6 * spacing);
                self.particles
                    .push(seen(x + shake(k, 1), up + shake(k, 2), back + shake(k, 3)));
            }
        }
        const DROPS: usize = 150;
        for i in 0..DROPS {
            let part = (i as f32 / DROPS as f32 + 0.7 * time).fract();
            let k = 9000 + i;
            let spread = 1.0 + 2.2 * part;
            let x = 70.0 + 135.0 * part + spread * shake(k, 1);
            let up = 128.0 + 26.0 * part - 112.0 * part * part + spread * shake(k, 2);
            self.particles
                .push(seen(x, up, 45.0 + spread * shake(k, 3)));
        }
        self.front = Front::new(WIDTH, HEIGHT, &self.particles, self.radius);
    }

    /// `filter` is 0 for a blur, 1 for the bilateral filter and 2 for the narrow range.
    pub fn smooth(&mut self, filter: u32, reach: usize) {
        let filter = match filter {
            0 => Filter::Blur,
            1 => Filter::Bilateral,
            _ => Filter::NarrowRange,
        };
        self.smooth = self.front.smoothed(filter, reach.min(40));
    }

    /// Distances along a row before and after the filter, or −1 without water.
    pub fn row(&self, y: usize) -> Vec<f32> {
        let line = |front: &Front| -> Vec<f32> {
            let y = y.min(HEIGHT - 1);
            (0..WIDTH)
                .map(|x| front.depth(x, y).unwrap_or(-1.0))
                .collect()
        };
        [line(&self.front), line(&self.smooth)].concat()
    }

    /// RGBA of one step: 0 balls, 1 distance, 2 smooth distance, 3 normals, 4 thickness, 5 water.
    pub fn picture(&self, step: u32) -> Vec<u8> {
        (0..WIDTH * HEIGHT)
            .flat_map(|i| {
                let [r, g, b] = self.pixel(step, i % WIDTH, i / WIDTH);
                [r, g, b, 1.0].map(|v| (255.0 * v.clamp(0.0, 1.0)) as u8)
            })
            .collect()
    }

    fn pixel(&self, step: u32, x: usize, y: usize) -> [f32; 3] {
        let front = if step < 2 { &self.front } else { &self.smooth };
        let place = [x, y].map(|v| v as f32 / SCALE);
        let (Some(depth), Some(n)) = (front.depth(x, y), front.normal(x, y)) else {
            return if matches!(step, 0 | 5) {
                behind(place)
            } else {
                [0.07, 0.08, 0.10]
            };
        };
        let lit = (-0.35 * n[0] - 0.65 * n[1] + 0.67 * n[2]).max(0.0);
        let gray = [1.0 - (depth / SCALE - 5.0) / 190.0; 3];
        match step {
            0 => [0.16, 0.42, 0.78].map(|v| v * (0.35 + 0.75 * lit)),
            1 | 2 => gray,
            3 => [0.5 + 0.5 * n[0], 0.5 - 0.5 * n[1], 0.5 + 0.5 * n[2]],
            4 => [self.clear(front, x, y); 3],
            _ => {
                let left = self.clear(front, x, y);
                let bend = 0.25 * (front.way(x, y) / SCALE).min(60.0);
                let below = behind([0, 1].map(|k| place[k] - bend * n[k]));
                let mirror = 0.03 + 0.97 * (1.0 - n[2]).powi(4);
                // Thin borders let the picture behind them through, and have no lights.
                let thick = front.way(x, y) / self.radius;
                let shine = lit.powi(90) * (0.45 * thick - 0.6).clamp(0.0, 1.0);
                let (cover, bare) = ((1.1 * thick).min(1.0), behind(place));
                let sky = 0.55 - 0.45 * n[1];
                let deep = [0.03, 0.27, 0.38];
                let sky = [0.75 * sky, 0.88 * sky, sky];
                [0, 1, 2].map(|k| {
                    // Red goes first.
                    let left = left.powf([1.0, 0.45, 0.32][k]);
                    let inside = below[k] * left + deep[k] * (1.0 - left);
                    let water = inside * (1.0 - mirror) + sky[k] * mirror + shine;
                    water * cover + bare[k] * (1.0 - cover)
                })
            }
        }
    }

    /// Share of red light that comes through.
    fn clear(&self, front: &Front, x: usize, y: usize) -> f32 {
        (-0.018 * front.way(x, y) / SCALE).exp()
    }
}

/// Tiles on the floor and on the wall behind the water.
fn behind([x, y]: [f32; 2]) -> [f32; 3] {
    const EDGE: f32 = 104.0;
    let (u, v, light) = if y > EDGE {
        let far = 60.0 / (y - EDGE + 26.0);
        ((x - 160.0) * far / 26.0, 7.0 * far, 0.92)
    } else {
        ((x - 160.0) * 60.0 / 26.0 / 26.0, (y - EDGE) / 11.0, 0.78)
    };
    let dark = (u.floor() + v.floor()).rem_euclid(2.0) > 0.5;
    let tone = if dark { 0.72 } else { 1.0 };
    [0.93, 0.89, 0.82].map(|c| c * tone * light)
}
