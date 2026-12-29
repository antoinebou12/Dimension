//! Zero-dependency fast 16x16x16 voxel grid: CSG booleans, density smoothing, and gravity collapse.

/// CSG boolean operation between primary shape A and secondary shape B.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoxelOp {
    /// `A U B`
    Union,
    /// `A \ B`
    Subtract,
    /// `A ∩ B`
    Intersect,
}

impl VoxelOp {
    /// Parses a string name (`"union"`, `"subtract"`, `"intersect"`).
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        match name {
            "subtract" => Self::Subtract,
            "intersect" => Self::Intersect,
            _ => Self::Union,
        }
    }
}

/// Compact 16x16x16 voxel volume supporting CSG booleans, iterative box smoothing, and falling sand collapse.
#[derive(Debug, Clone)]
pub struct FastVoxelGrid {
    /// Grid side length (`16`).
    pub size: usize,
    /// Occupancy values (`0` = empty, `1` = solid).
    pub cells: Vec<u8>,
}

impl FastVoxelGrid {
    /// Evaluates CSG boolean `op` between two analytic primitives centered in `[0, 16)^3`.
    #[must_use]
    pub fn build_csg(op: VoxelOp, shape_a: &str, shape_b: &str, smooth_passes: usize) -> Self {
        let size = 16usize;
        let mut cells = vec![0u8; size * size * size];
        let in_shape = |x: f64, y: f64, z: f64, kind: &str, off: [f64; 3]| -> bool {
            let dx = x - off[0];
            let dy = y - off[1];
            let dz = z - off[2];
            match kind {
                "box" => dx.abs() <= 4.3 && dy.abs() <= 4.3 && dz.abs() <= 4.3,
                "cylinder" => dx.hypot(dz) <= 3.6 && dy.abs() <= 5.5,
                "torus" => {
                    let q = dx.hypot(dz) - 3.6;
                    q.hypot(dy) <= 1.7
                }
                _ => dx * dx + dy * dy + dz * dz <= 5.2 * 5.2,
            }
        };

        for z in 0..size {
            for y in 0..size {
                for x in 0..size {
                    let xf = x as f64 + 0.5;
                    let yf = y as f64 + 0.5;
                    let zf = z as f64 + 0.5;
                    let a = in_shape(xf, yf, zf, shape_a, [7.2, 8.2, 8.0]);
                    let b = in_shape(xf, yf, zf, shape_b, [9.6, 8.2, 8.0]);
                    let hit = match op {
                        VoxelOp::Union => a || b,
                        VoxelOp::Subtract => a && !b,
                        VoxelOp::Intersect => a && b,
                    };
                    cells[z * size * size + y * size + x] = u8::from(hit);
                }
            }
        }
        let mut grid = Self { size, cells };
        for _ in 0..smooth_passes.min(4) {
            grid.smooth_step();
        }
        grid
    }

    /// Runs one 3x3x3 neighborhood majority/density smoothing pass.
    pub fn smooth_step(&mut self) {
        let s = self.size;
        let mut next = self.cells.clone();
        for z in 1..(s - 1) {
            for y in 1..(s - 1) {
                for x in 1..(s - 1) {
                    let mut sum = 0u32;
                    for dz in -1_isize..=1 {
                        for dy in -1_isize..=1 {
                            for dx in -1_isize..=1 {
                                let nx = (x as isize + dx) as usize;
                                let ny = (y as isize + dy) as usize;
                                let nz = (z as isize + dz) as usize;
                                sum += u32::from(self.cells[nz * s * s + ny * s + nx]);
                            }
                        }
                    }
                    next[z * s * s + y * s + x] = u8::from(sum >= 14);
                }
            }
        }
        self.cells = next;
    }

    /// Drops unsupported voxels downward by one cell (returns number of moved voxels).
    pub fn collapse_step(&mut self) -> usize {
        let s = self.size;
        let mut moved = 0usize;
        for y in 1..s {
            for z in 0..s {
                for x in 0..s {
                    let idx = z * s * s + y * s + x;
                    let below = z * s * s + (y - 1) * s + x;
                    if self.cells[idx] != 0 && self.cells[below] == 0 {
                        self.cells[below] = self.cells[idx];
                        self.cells[idx] = 0;
                        moved += 1;
                    }
                }
            }
        }
        moved
    }

    /// Counts solid voxels.
    #[must_use]
    pub fn solid_count(&self) -> usize {
        self.cells.iter().filter(|&&v| v != 0).count()
    }

    /// Extracts exposed surface voxel coordinates `[x, y, z]` with at least one empty face neighbor.
    #[must_use]
    pub fn surface_voxels(&self) -> Vec<[u8; 3]> {
        let s = self.size;
        let is_solid = |x: isize, y: isize, z: isize| -> bool {
            if x < 0 || y < 0 || z < 0 || x >= s as isize || y >= s as isize || z >= s as isize {
                return false;
            }
            self.cells[z as usize * s * s + y as usize * s + x as usize] != 0
        };
        let mut out = Vec::new();
        for z in 0..s {
            for y in 0..s {
                for x in 0..s {
                    if self.cells[z * s * s + y * s + x] == 0 {
                        continue;
                    }
                    let (xi, yi, zi) = (x as isize, y as isize, z as isize);
                    let exposed = !is_solid(xi - 1, yi, zi)
                        || !is_solid(xi + 1, yi, zi)
                        || !is_solid(xi, yi - 1, zi)
                        || !is_solid(xi, yi + 1, zi)
                        || !is_solid(xi, yi, zi - 1)
                        || !is_solid(xi, yi, zi + 1);
                    if exposed {
                        out.push([x as u8, y as u8, z as u8]);
                    }
                }
            }
        }
        out
    }
}
