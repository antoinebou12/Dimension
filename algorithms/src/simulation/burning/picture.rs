//! How the fire looks at night.

use super::{COLD, DENSITY, Fire, Wood, ramp};
use crate::rendering::glow::glow;

/// The colors of hot things start here, in kelvins, and go on in steps.
const FIRST: f32 = 650.0;
const STEP: f32 = 6.0;
/// Light that the picture shows as almost white.
const BRIGHT: f32 = 2.2;

impl Fire {
    /// Red, green, blue and opacity for each pixel, row by row from the top.
    #[must_use]
    pub fn picture(&self, width: usize, height: usize) -> Vec<u8> {
        let [columns, rows] = self.air.size();
        let table: Vec<_> = (0..256).map(|k| shine(FIRST + STEP * k as f32)).collect();
        let hot = |kelvins: f32| table[((kelvins - FIRST) / STEP).clamp(0.0, 255.0) as usize];
        let tone: Vec<u8> = (0..1024)
            .map(|k| develop(BRIGHT * (k as f32 / 1023.0).powi(2)))
            .collect();
        let shown = |light: f32| tone[(1023.0 * (light / BRIGHT).min(1.0).sqrt()) as usize];
        let firelight = (self.power() / 4e4).min(1.0);
        let mut bytes = Vec::with_capacity(4 * width * height);
        for line in (0..height).rev() {
            let y = (line as f32 + 0.5) * rows as f32 / height as f32;
            let high = y / rows as f32;
            let night = [0.0022, 0.003, 0.0065].map(|c| c * (1.5 - high));
            for pixel in 0..width {
                let x = (pixel as f32 + 0.5) * columns as f32 / width as f32;
                let near = Near::new([x, y], [columns, rows]);
                let solid = near.mix(|i| if self.wood(i).is_some() { 1.0 } else { 0.0 });
                let nearest = y as usize * columns + x as usize;
                let mut color = match near.most(|i| self.wood(i).is_some(), nearest) {
                    Some(i) if solid > 0.45 => {
                        let wood = self.wood(i).expect("there is wood");
                        let own = grain(wood, near.mix(|i| self.grain[i]));
                        let shine = hot(wood.temperature);
                        [0, 1, 2].map(|k| own[k] * (0.12 + 0.6 * firelight) + 0.8 * shine[k])
                    }
                    _ if y < 1.0 => [0.05, 0.04, 0.03].map(|c| c * (0.15 + firelight)),
                    _ => night,
                };
                let heat = near.mix(|i| self.heat[i]);
                let used = near.mix(|i| self.used[i]);
                let gas = near.mix(|i| self.gas[i]);
                let cool = 1.0 - ramp(heat, 200.0, 600.0);
                let fog = cool * (8.0 * gas + 0.8 * used);
                let smoke = fog / (1.0 + fog);
                let flame = hot(COLD + heat);
                let air = 1.0 - ramp(solid, 0.3, 0.7);
                let (smoke, thick) = (air * smoke, air * (2.5 * used).min(1.0));
                let gray = [
                    0.02 + 0.09 * firelight,
                    0.022 + 0.06 * firelight,
                    0.028 + 0.03 * firelight,
                ];
                color = [0, 1, 2].map(|k| {
                    let behind = color[k] + smoke * (gray[k] - color[k]);
                    behind + thick * flame[k]
                });
                bytes.extend(color.map(shown));
                bytes.push(255);
            }
        }
        bytes
    }
}

/// From an amount of light to the number for the screen, like film: a lot of light gets white slowly.
fn develop(light: f32) -> u8 {
    (255.0 * (1.0 - (-2.2 * light).exp()).powf(0.4545)) as u8
}

/// Color of the wood itself, with rings around the middle and with bark.
fn grain(wood: &Wood, from_middle: f32) -> [f32; 3] {
    let ring = 0.85 + 0.15 * (24.0 * from_middle).sin();
    let line = ring * (1.0 - 0.6 * ramp(from_middle, 0.85, 1.0));
    let wet = 1.0 - 0.45 * (wood.water / DENSITY).min(1.0);
    let fresh = (wood.fresh / DENSITY).powi(2);
    let (brown, black) = ([0.30, 0.15, 0.065], [0.020, 0.018, 0.017]);
    [0, 1, 2].map(|k| black[k] + fresh * (brown[k] * line * wet - black[k]))
}

/// Light of something hot, as it looks in the picture. The light of a coal and of a flame differs by
/// a factor of thousands, and a camera shows only one of them. The root keeps both.
fn shine(kelvins: f32) -> [f32; 3] {
    let [red, green, blue] = glow(f64::from(kelvins)).map(|c| c as f32);
    let bright = (red / 18.0).powf(0.36);
    [
        bright,
        1.3 * bright * (green / red).powf(0.8),
        bright * (blue / red + 0.03 * bright),
    ]
}

/// The four cells around a place, with their weights.
struct Near {
    first: usize,
    columns: usize,
    part: [f32; 2],
}

impl Near {
    fn new([x, y]: [f32; 2], [columns, rows]: [usize; 2]) -> Self {
        let x = (x - 0.5).clamp(0.0, columns as f32 - 1.001);
        let y = (y - 0.5).clamp(0.0, rows as f32 - 1.001);
        Self {
            first: y as usize * columns + x as usize,
            columns,
            part: [x.fract(), y.fract()],
        }
    }

    fn cells(&self) -> [usize; 4] {
        let i = self.first;
        [i, i + 1, i + self.columns, i + self.columns + 1]
    }

    fn mix(&self, value: impl Fn(usize) -> f32) -> f32 {
        let [a, b, c, d] = self.cells().map(value);
        let [s, t] = self.part;
        let (below, above) = (a + s * (b - a), c + s * (d - c));
        below + t * (above - below)
    }

    /// The nearest cell if it has a property, or else any of the four that has it.
    fn most(&self, has: impl Fn(usize) -> bool, nearest: usize) -> Option<usize> {
        if has(nearest) {
            return Some(nearest);
        }
        self.cells().into_iter().find(|&i| has(i))
    }
}
