//! Bindings of `algorithms::rendering::compute`.

use algorithms::images::picture;
use algorithms::rendering::compute::{Grid, sum_rounds};
use wasm_bindgen::prelude::*;

/// A blurred picture and how often each way of working reads the large memory.
#[wasm_bindgen]
pub struct ComputeBlur {
    cells: Vec<f32>,
    alone: usize,
    in_groups: usize,
    groups: [usize; 2],
}

#[wasm_bindgen]
impl ComputeBlur {
    #[wasm_bindgen(constructor)]
    pub fn new(width: usize, height: usize, group: usize, radius: usize) -> Result<Self, String> {
        if width * height == 0 || width * height > 1 << 16 || group == 0 || group > 64 || radius > 8
        {
            return Err(format!("no blur of {width} × {height} cells"));
        }
        let input = picture::brightness(&picture::lighthouse(width, height));
        let grid = Grid {
            width,
            height,
            group,
        };
        let result = grid.blur_in_groups(&input, radius);
        Ok(Self {
            cells: result.cells,
            alone: grid.blur_alone(&input, radius).reads,
            in_groups: result.reads,
            groups: grid.groups(),
        })
    }

    /// Brightness of the blurred picture from 0 to 255.
    pub fn cells(&self) -> Vec<f32> {
        self.cells.clone()
    }

    /// Reads if every worker looks up everything alone.
    #[wasm_bindgen(getter)]
    pub fn alone(&self) -> usize {
        self.alone
    }

    /// Reads if each group shares.
    #[wasm_bindgen(getter, js_name = inGroups)]
    pub fn in_groups(&self) -> usize {
        self.in_groups
    }

    /// Groups in a row and in a column.
    #[wasm_bindgen(getter)]
    pub fn groups(&self) -> Vec<usize> {
        self.groups.to_vec()
    }
}

/// All rounds of a sum in pairs, one after the other.
#[wasm_bindgen(js_name = computeSum)]
pub fn compute_sum(numbers: &[f64]) -> Vec<f64> {
    sum_rounds(numbers).concat()
}
