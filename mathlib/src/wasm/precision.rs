//! WASM bindings for the page about `f32` and `f64`.

use wasm_bindgen::prelude::*;

use crate::precision::{EarthDrop, FrameClock, gap_f32, gap_f64, rim};

/// The bits of a number as text of 0 and 1, the sign first.
#[wasm_bindgen(js_name = numberBits)]
pub fn number_bits(x: f64, double: bool) -> String {
    if double {
        format!("{:064b}", x.to_bits())
    } else {
        format!("{:032b}", (x as f32).to_bits())
    }
}

/// The number that is stored for `x`, and the distance to the next greater one.
#[wasm_bindgen(js_name = storedNumber)]
pub fn stored_number(x: f64, double: bool) -> Vec<f64> {
    if double {
        vec![x, gap_f64(x)]
    } else {
        let stored = x as f32;
        vec![f64::from(stored), f64::from(gap_f32(stored))]
    }
}

/// Rim of a wheel that is `distance` away from the origin: x and y of each point, as seen from its
/// center.
#[wasm_bindgen(js_name = wheelRim)]
pub fn wheel_rim(distance: f64, radius: f64, turn: f64, points: usize, double: bool) -> Vec<f64> {
    rim(distance, radius, turn, points, !double)
        .into_iter()
        .flatten()
        .collect()
}

/// Clocks that add the length of a frame again and again.
#[wasm_bindgen(js_name = FrameClock)]
pub struct WasmFrameClock {
    inner: FrameClock,
}

#[wasm_bindgen(js_class = FrameClock)]
impl WasmFrameClock {
    /// Clocks at zero for a number of frames per second.
    #[wasm_bindgen(constructor)]
    pub fn new(rate: u32) -> Self {
        Self {
            inner: FrameClock::new(rate.max(1)),
        }
    }

    /// Draws some frames and returns three times in seconds: the right one, the sum in `f32`, and
    /// the sum in `f32` with Kahan summation.
    pub fn advance(&mut self, frames: u32) -> Vec<f64> {
        self.inner.advance(frames);
        vec![
            self.inner.seconds(),
            f64::from(self.inner.single()),
            f64::from(self.inner.corrected()),
        ]
    }
}

/// How far the ground falls below a flat line of some meters, in meters: as a difference in `f32`,
/// as a difference in `f64`, and in `f32` without a difference.
#[wasm_bindgen(js_name = earthDrop)]
pub fn earth_drop(way: f64) -> Vec<f64> {
    let drop = EarthDrop::new(way);
    vec![
        f64::from(drop.single),
        drop.double,
        f64::from(drop.rewritten),
    ]
}
