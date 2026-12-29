//! WASM bindings for the fast 16x16x16 voxel grid with CSG booleans, smoothing, and gravity collapse.

use algorithms::shapes::fast_voxels::{FastVoxelGrid, VoxelOp};
use std::fmt::Write as _;
use wasm_bindgen::prelude::*;

/// Interactive fast voxel grid wrapper.
#[wasm_bindgen]
pub struct FastVoxelLab {
    grid: FastVoxelGrid,
}

#[wasm_bindgen]
impl FastVoxelLab {
    /// Builds a voxel CSG boolean result.
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new(op: &str, shape_a: &str, shape_b: &str, smooth_passes: usize) -> Self {
        Self {
            grid: FastVoxelGrid::build_csg(VoxelOp::from_name(op), shape_a, shape_b, smooth_passes),
        }
    }

    /// Rebuilds the CSG boolean grid with new parameters.
    pub fn rebuild(&mut self, op: &str, shape_a: &str, shape_b: &str, smooth_passes: usize) {
        self.grid =
            FastVoxelGrid::build_csg(VoxelOp::from_name(op), shape_a, shape_b, smooth_passes);
    }

    /// Runs one gravity/collapse voxel step and returns the number of moved voxels.
    #[wasm_bindgen(js_name = collapseStep)]
    pub fn collapse_step(&mut self) -> usize {
        self.grid.collapse_step()
    }

    /// Returns exposed surface voxels and solid count as JSON.
    #[wasm_bindgen(js_name = surfaceJson)]
    #[must_use]
    pub fn surface_json(&self) -> String {
        let surf = self.grid.surface_voxels();
        let mut out = String::with_capacity(surf.len() * 12 + 64);
        let _ = write!(
            out,
            "{{\"size\":{},\"solid\":{},\"surface\":{},\"voxels\":[",
            self.grid.size,
            self.grid.solid_count(),
            surf.len()
        );
        for (i, &[x, y, z]) in surf.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{x},{y},{z}]");
        }
        out.push_str("]}");
        out
    }
}
