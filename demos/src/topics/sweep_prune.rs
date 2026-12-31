//! Bindings of `algorithms::mechanics::sweep_prune`.

use algorithms::mechanics::sweep_prune::{Rect, Stop, SweepPrune};
use wasm_bindgen::prelude::*;

/// Boxes that fly around in a field, and the sweep over them.
#[wasm_bindgen]
pub struct SweepField {
    boxes: Vec<Rect>,
    speeds: Vec<[f64; 2]>,
    /// Half of the sides of the field.
    field: [f64; 2],
    sweep: SweepPrune,
    stops: Vec<Stop>,
}

fn list(list: &[usize]) -> Vec<u32> {
    list.iter().map(|&i| i as u32).collect()
}

#[wasm_bindgen]
impl SweepField {
    /// `count` boxes with sides near `size`, spread evenly over a field of `2 wide` by `2 high`.
    #[wasm_bindgen(constructor)]
    pub fn new(count: usize, size: f64, wide: f64, high: f64) -> Result<Self, String> {
        let sizes = [size, wide, high];
        if !(1..=2000).contains(&count) || !sizes.iter().all(|v| (1e-3..=1e3).contains(v)) {
            return Err(format!("no {count} boxes of {size} on {wide} by {high}"));
        }
        let field = [wide, high];
        // Multiples of these numbers fill the space from 0 to 1 evenly.
        let part = |i: usize, k: f64| (0.5 + k * (i + 1) as f64).fract();
        let one = |i: usize| {
            let mut b = Rect {
                low: [0.0; 2],
                high: [0.0; 2],
            };
            for (k, [long, at]) in [[0.362, 0.754_877], [0.755, 0.569_84]].iter().enumerate() {
                let half = 0.5 * size * (0.6 + 0.8 * part(i, *long));
                let middle = (field[k] - half).max(0.0) * (2.0 * part(i, *at) - 1.0);
                (b.low[k], b.high[k]) = (middle - half, middle + half);
            }
            b
        };
        let mut field = Self {
            boxes: (0..count).map(one).collect(),
            speeds: (0..count)
                .map(|i| (2.399_963 * i as f64).sin_cos().into())
                .collect(),
            field,
            sweep: SweepPrune::default(),
            stops: Vec::new(),
        };
        field.sweep();
        Ok(field)
    }

    fn sweep(&mut self) {
        self.stops = self.sweep.sweep(&self.boxes);
    }

    /// Moves all boxes by a way and sweeps again. They turn around at the border.
    pub fn step(&mut self, way: f64) {
        for (b, speed) in self.boxes.iter_mut().zip(&mut self.speeds) {
            for k in 0..2 {
                let (wall, v) = (self.field[k], &mut speed[k]);
                if (b.high[k] > wall && *v > 0.0) || (b.low[k] < -wall && *v < 0.0) {
                    *v = -*v;
                }
                b.low[k] += way * *v;
                b.high[k] += way * *v;
            }
        }
        self.sweep();
    }

    /// Puts the middle of a box somewhere else and sweeps again.
    pub fn place(&mut self, index: usize, x: f64, y: f64) {
        let Some(b) = self.boxes.get_mut(index) else {
            return;
        };
        for (k, at) in [x, y]
            .into_iter()
            .enumerate()
            .filter(|(_, v)| v.is_finite())
        {
            let half = 0.5 * (b.high[k] - b.low[k]);
            (b.low[k], b.high[k]) = (at - half, at + half);
        }
        self.sweep();
    }

    /// Four numbers for each box: left, bottom, right and top.
    pub fn boxes(&self) -> Vec<f64> {
        self.boxes
            .iter()
            .flat_map(|b| [b.low[0], b.low[1], b.high[0], b.high[1]])
            .collect()
    }

    /// The boxes in the order of their starts. The line stops once for each.
    pub fn order(&self) -> Vec<u32> {
        list(&self.sweep.order)
    }

    /// Boxes that are compared with the new one at a stop.
    pub fn open(&self, stop: usize) -> Vec<u32> {
        self.stops
            .get(stop)
            .map_or_else(Vec::new, |s| list(&s.open))
    }

    /// Boxes that overlap the new one at a stop.
    pub fn found(&self, stop: usize) -> Vec<u32> {
        self.stops
            .get(stop)
            .map_or_else(Vec::new, |s| list(&s.found))
    }

    /// Comparisons, pairs that overlap, and swaps of the last sorting.
    pub fn counts(&self) -> Vec<u32> {
        let sum = |f: fn(&Stop) -> usize| self.stops.iter().map(f).sum::<usize>() as u32;
        vec![
            sum(|s| s.open.len()),
            sum(|s| s.found.len()),
            self.sweep.swaps as u32,
        ]
    }
}
