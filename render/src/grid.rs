//! Grid cube overlay: one cube per cell.

/// Descriptor for a 3D grid of cubes (e.g. volume visualization).
#[derive(Clone, Debug)]
pub struct GridCubeDescriptor {
    /// Resolution (nx, ny, nz).
    pub resolution: [u32; 3],
    /// Cell spacing in world units (sx, sy, sz).
    pub spacing: [f32; 3],
    /// Cube size factor in (0, 1]; 1 = no gap between cells.
    pub cube_size_factor: f32,
}

impl Default for GridCubeDescriptor {
    fn default() -> Self {
        Self {
            resolution: [4, 4, 4],
            spacing: [0.25, 0.25, 0.25],
            cube_size_factor: 0.95,
        }
    }
}

impl GridCubeDescriptor {
    /// Middle of each cell. The grid starts at the origin.
    pub fn centers(&self) -> impl Iterator<Item = [f32; 3]> + '_ {
        let [nx, ny, nz] = self.resolution;
        let cells =
            (0..nx).flat_map(move |x| (0..ny).flat_map(move |y| (0..nz).map(move |z| [x, y, z])));
        cells.map(|cell| std::array::from_fn(|k| (cell[k] as f32 + 0.5) * self.spacing[k]))
    }
}
