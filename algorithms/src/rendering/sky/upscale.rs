//! Makes small pictures of a sky larger, with sharp borders.
//!
//! Between four pixels, the usual filters blur a border in all directions. Here the filter is long
//! along the border and narrow across it, and the result never leaves the range of the four closest
//! pixels, so that nothing rings. It works on logarithms, because the sun is thousands of times
//! brighter than its neighbors.
//!
//! Source: T. Lottes, *FidelityFX Super Resolution 1.0*, 2021, which calls it EASU.

use super::{Sky, SkyPainter, place_of};
use crate::rendering::float3::{F3, f3};

/// Smallest light that counts, so that the logarithm stays finite.
const DARK: f32 = 1e-4;

/// The logarithms of a picture, which wraps around the horizon.
pub(super) struct Small {
    width: i32,
    height: i32,
    light: Vec<F3>,
}

impl Small {
    pub fn new(sky: &Sky) -> Self {
        let log = |v: f32| v.max(DARK).ln();
        Self {
            width: sky.width as i32,
            height: sky.height as i32,
            light: (sky.rgb.as_chunks::<3>().0.iter())
                .map(|c| f3(log(c[0]), log(c[1]), log(c[2])))
                .collect(),
        }
    }

    /// The light from a direction.
    pub fn look(&self, d: F3) -> F3 {
        let [u, v] = place_of(d.into());
        let place = |part: f32, size: i32| part * size as f32 - 0.5;
        let light = self.between(place(u, self.width), place(v, self.height));
        let [r, g, b] = [light.x, light.y, light.z].map(|v| {
            let v = v.exp();
            if v <= 1.001 * DARK { 0.0 } else { v }
        });
        f3(r, g, b)
    }

    fn at(&self, x: i32, y: i32) -> F3 {
        let row = y.clamp(0, self.height - 1) * self.width;
        self.light[(row + x.rem_euclid(self.width)) as usize]
    }

    fn green(&self, x: i32, y: i32) -> f32 {
        let c = self.at(x, y);
        0.5 * c.x + c.y + 0.5 * c.z
    }

    /// The way in which the picture changes around a pixel, and how sudden it is, from 0 to 1.
    fn slope(&self, x: i32, y: i32) -> ([f32; 2], f32) {
        let here = self.green(x, y);
        let across = |a: f32, b: f32| {
            let step = b - a;
            let most = (here - a).abs().max((b - here).abs()).max(1e-6);
            (step, (step.abs() / most).min(1.0))
        };
        let (dx, sx) = across(self.green(x - 1, y), self.green(x + 1, y));
        let (dy, sy) = across(self.green(x, y - 1), self.green(x, y + 1));
        ([dx, dy], 0.5 * (sx * sx + sy * sy))
    }

    /// The light between four pixels.
    fn between(&self, x: f32, y: f32) -> F3 {
        let (left, top) = (x.floor(), y.floor());
        let (a, b) = (x - left, y - top);
        let (i, j) = (left as i32, top as i32);
        let near = [
            (i, j, (1.0 - a) * (1.0 - b)),
            (i + 1, j, a * (1.0 - b)),
            (i, j + 1, (1.0 - a) * b),
            (i + 1, j + 1, a * b),
        ];
        let (mut way, mut edge) = ([0.0; 2], 0.0);
        let (mut low, mut high) = (F3::ONE * f32::INFINITY, F3::ONE * f32::NEG_INFINITY);
        for (x, y, share) in near {
            let (slope, sudden) = self.slope(x, y);
            way = [way[0] + slope[0] * share, way[1] + slope[1] * share];
            edge += sudden * share;
            low = low.min(self.at(x, y));
            high = high.max(self.at(x, y));
        }
        let length = way[0].hypot(way[1]);
        let way = if length < 1e-4 {
            [1.0, 0.0]
        } else {
            way.map(|v| v / length)
        };
        let edge = edge * edge;
        // A square of pixels is longest along its diagonal.
        let diagonal = 1.0 / way[0].abs().max(way[1].abs());
        let narrow = 1.0 + (diagonal - 1.0) * edge;
        let long = 1.0 - 0.5 * edge;
        let lobe = 0.5 - 0.29 * edge;
        let reach = 1.0 / lobe;
        let (mut sum, mut all) = (F3::ZERO, 0.0);
        for k in -1..=2 {
            for h in -1..=2 {
                let (dx, dy) = (h as f32 - a, k as f32 - b);
                let across = (dx * way[0] + dy * way[1]) * narrow;
                let along = (dy * way[0] - dx * way[1]) * long;
                let square = (across * across + along * along).min(reach);
                // Close to the function of Lanczos, without a sine.
                let window = lobe * square - 1.0;
                let base = 0.4 * square - 1.0;
                let share = (25.0 / 16.0 * base * base - 9.0 / 16.0) * window * window;
                sum += self.at(i + h, j + k) * share;
                all += share;
            }
        }
        (sum * (1.0 / all)).max(low).min(high)
    }
}

impl Sky {
    /// The same sky with `times` as many pixels in each direction. Borders stay sharp.
    #[must_use]
    pub fn larger(&self, times: usize) -> Self {
        let mut painter = SkyPainter::enlarge(self, times.max(1) * self.width);
        painter.paint(usize::MAX);
        painter.sky().unwrap_or_else(|| self.clone())
    }
}
