//! Voxel grid: surface voxelization, flood fill, and marching cubes isosurface extraction.

use crate::vec3::{cross, dot, lerp, sub, V3};
use crate::{GeometryError, TriMesh};
use collision::Aabb;
use std::sync::LazyLock;

const MAX_VOXELS: usize = 256 * 256 * 256;

/// 3D uniform voxel grid (row-major: x, then y, then z).
#[derive(Clone, Debug)]
pub struct VoxelGrid {
    /// Grid resolution along x.
    pub nx: usize,
    /// Grid resolution along y.
    pub ny: usize,
    /// Grid resolution along z.
    pub nz: usize,
    /// World-space AABB min corner.
    pub min: [f32; 3],
    /// Voxel size (same in all dimensions).
    pub cell_size: f32,
    /// Cell occupancy: `true` = solid/surface.
    pub cells: Vec<bool>,
}

impl VoxelGrid {
    /// Creates an empty grid with the given resolution and bounds.
    ///
    /// # Errors
    /// Returns `GeometryError::VoxelGridTooLarge` if `nx * ny * nz` exceeds the allowed maximum.
    pub fn new(
        nx: usize,
        ny: usize,
        nz: usize,
        min: [f32; 3],
        cell_size: f32,
    ) -> Result<Self, GeometryError> {
        let total = nx.saturating_mul(ny).saturating_mul(nz);
        if total > MAX_VOXELS {
            return Err(GeometryError::VoxelGridTooLarge {
                requested: total,
                max: MAX_VOXELS,
            });
        }
        Ok(Self {
            nx,
            ny,
            nz,
            min,
            cell_size,
            cells: vec![false; total],
        })
    }

    /// Linear index from grid coordinates.
    #[inline]
    #[must_use]
    pub fn index(&self, i: usize, j: usize, k: usize) -> usize {
        i + j * self.nx + k * self.nx * self.ny
    }

    /// World position of voxel center at (i, j, k).
    #[must_use]
    pub fn voxel_center(&self, i: usize, j: usize, k: usize) -> [f32; 3] {
        let at = |low: f32, i: usize| low + (i as f32 + 0.5) * self.cell_size;
        [at(self.min[0], i), at(self.min[1], j), at(self.min[2], k)]
    }

    /// Sets the cell at (i, j, k). No bounds check in release.
    #[inline]
    pub fn set(&mut self, i: usize, j: usize, k: usize, value: bool) {
        let idx = self.index(i, j, k);
        self.cells[idx] = value;
    }

    /// Gets the cell at (i, j, k). No bounds check in release.
    #[inline]
    #[must_use]
    pub fn get(&self, i: usize, j: usize, k: usize) -> bool {
        self.cells[self.index(i, j, k)]
    }

    /// Total number of cells.
    #[must_use]
    pub fn len(&self) -> usize {
        self.nx * self.ny * self.nz
    }

    /// `true` if the grid has no cells at all.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Number of solid cells.
    #[must_use]
    pub fn count_solid(&self) -> usize {
        self.cells.iter().filter(|c| **c).count()
    }
}

/// Voxelizes the surface of a triangle mesh: marks every voxel that intersects a triangle.
///
/// The grid starts at the corner of the mesh bounds plus `padding`. Its voxels are cubes, large
/// enough that the mesh fits along every axis.
///
/// # Errors
/// Returns `GeometryError::EmptyInput` if the mesh has no triangles.
/// Returns `GeometryError::VoxelGridTooLarge` if the grid would exceed the maximum size.
/// Returns `GeometryError::InvalidParameter` if a resolution is zero.
pub fn voxelize_mesh(
    mesh: &TriMesh,
    resolution: [usize; 3],
    padding: f32,
) -> Result<VoxelGrid, GeometryError> {
    let (min, cell_size) = grid_around(mesh, resolution, padding)?;
    let [nx, ny, nz] = resolution;
    let mut grid = VoxelGrid::new(nx, ny, nz, min, cell_size)?;
    // A little more than half, so that rounding leaves no gaps between neighbors.
    let half = 0.500_01 * cell_size;
    for i in 0..mesh.num_triangles() {
        let triangle = mesh.triangle(i);
        let bounds = crate::mesh::triangle_bounds(&triangle);
        let range = |axis: usize| {
            let cell = |v: f32| ((v - min[axis]) / cell_size) as usize;
            // One more on each side, for a triangle that lies exactly between two voxels.
            cell(bounds.min[axis]).saturating_sub(1)
                ..(cell(bounds.max[axis]) + 2).min(resolution[axis])
        };
        for z in range(2) {
            for y in range(1) {
                for x in range(0) {
                    if !grid.get(x, y, z) {
                        let hit = triangle_touches_cube(grid.voxel_center(x, y, z), half, triangle);
                        grid.set(x, y, z, hit);
                    }
                }
            }
        }
    }
    Ok(grid)
}

/// Corner and cell size of a grid of cubes that holds a mesh.
pub(crate) fn grid_around(
    mesh: &TriMesh,
    resolution: [usize; 3],
    padding: f32,
) -> Result<([f32; 3], f32), GeometryError> {
    let bounds = mesh.bounds().filter(|_| !mesh.indices.is_empty());
    let bounds = bounds.ok_or(GeometryError::EmptyInput)?.expand(padding);
    if resolution.contains(&0) {
        return Err(GeometryError::InvalidParameter(
            "the grid needs at least one cell along every axis".to_string(),
        ));
    }
    let size = |k: usize| (bounds.max[k] - bounds.min[k]).max(1e-6) / resolution[k] as f32;
    Ok((bounds.min, size(0).max(size(1)).max(size(2))))
}

/// Separating axis test for a triangle and a cube (Akenine-Möller, 2001).
fn triangle_touches_cube(center: V3, half: f32, triangle: [V3; 3]) -> bool {
    let t = triangle.map(|p| sub(p, center));
    let apart = |axis: V3| {
        let [a, b, c] = t.map(|p| dot(axis, p));
        let reach = half * (axis[0].abs() + axis[1].abs() + axis[2].abs());
        a.min(b).min(c) > reach || a.max(b).max(c) < -reach
    };
    const AXES: [V3; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let sides = [sub(t[1], t[0]), sub(t[2], t[1]), sub(t[0], t[2])];
    !(AXES.into_iter().any(apart)
        || apart(cross(sides[0], sides[1]))
        || sides
            .iter()
            .any(|&s| AXES.iter().any(|&axis| apart(cross(axis, s)))))
}

/// Makes a hollow shape solid: every empty voxel that cannot be reached from the outside is set.
///
/// The search starts at all empty voxels on the border of the grid and spreads to empty neighbors.
/// Call this after [`voxelize_mesh`]. [`flood_steps`] tells how the search spreads.
pub fn flood_fill(grid: &mut VoxelGrid) {
    let mut outside = vec![false; grid.len()];
    let mut open = empty_border(grid);
    open.iter().for_each(|&index| outside[index] = true);
    while let Some(index) = open.pop() {
        for next in neighbors(grid, index) {
            if !grid.cells[next] && !outside[next] {
                outside[next] = true;
                open.push(next);
            }
        }
    }
    for (cell, outside) in grid.cells.iter_mut().zip(outside) {
        *cell = !outside;
    }
}

/// When a flood from the border of the grid gets to each voxel: 1 for the empty ones on the border,
/// and one more for each step from there.
///
/// `None` is for all voxels that stay dry. These are the solid ones, and the empty ones that
/// [`flood_fill`] makes solid.
///
/// # Examples
///
/// ```
/// use geometry::{flood_steps, VoxelGrid};
/// let mut grid = VoxelGrid::new(5, 5, 5, [0.0; 3], 1.0)?;
/// let steps = flood_steps(&grid);
/// assert_eq!(steps[grid.index(0, 2, 2)], Some(1));
/// assert_eq!(steps[grid.index(2, 2, 2)], Some(3));
///
/// // With six walls around it, no water gets to the voxel in the middle.
/// for [i, j, k] in [[1, 2, 2], [3, 2, 2], [2, 1, 2], [2, 3, 2], [2, 2, 1], [2, 2, 3]] {
///     grid.set(i, j, k, true);
/// }
/// assert_eq!(flood_steps(&grid)[grid.index(2, 2, 2)], None);
/// # Ok::<(), geometry::GeometryError>(())
/// ```
#[must_use]
pub fn flood_steps(grid: &VoxelGrid) -> Vec<Option<u32>> {
    let mut steps = vec![None; grid.len()];
    let mut front = empty_border(grid);
    let mut step = 1;
    front.iter().for_each(|&index| steps[index] = Some(step));
    while !front.is_empty() {
        step += 1;
        let mut ahead = Vec::new();
        for next in front.iter().flat_map(|&index| neighbors(grid, index)) {
            if !grid.cells[next] && steps[next].is_none() {
                steps[next] = Some(step);
                ahead.push(next);
            }
        }
        front = ahead;
    }
    steps
}

/// All empty voxels on the border of a grid.
fn empty_border(grid: &VoxelGrid) -> Vec<usize> {
    let size = [grid.nx, grid.ny, grid.nz];
    let stride = [1, grid.nx, grid.nx * grid.ny];
    let on_border = |index: usize| {
        let at = [0, 1, 2].map(|k| index / stride[k] % size[k]);
        (0..3).any(|k| at[k] == 0 || at[k] + 1 == size[k])
    };
    let all = grid.cells.iter().enumerate();
    all.filter(|(index, cell)| !**cell && on_border(*index))
        .map(|(index, _)| index)
        .collect()
}

/// The voxels that share a side with one voxel.
fn neighbors(grid: &VoxelGrid, index: usize) -> impl Iterator<Item = usize> {
    let size = [grid.nx, grid.ny, grid.nz];
    let stride = [1, grid.nx, grid.nx * grid.ny];
    (0..3).flat_map(move |k| {
        let at = index / stride[k] % size[k];
        let back = (at > 0).then(|| index - stride[k]);
        let ahead = (at + 1 < size[k]).then(|| index + stride[k]);
        back.into_iter().chain(ahead)
    })
}

/// Marching cubes for voxels: a closed triangle mesh around all solid ones.
///
/// The corners of its cells are the centers of the voxels, and everything outside of the grid
/// counts as empty. Voxels are only full or empty, so the surface has steps; [`isosurface`] is
/// smooth, because a distance also tells how far away the surface is.
#[must_use]
pub fn marching_cubes(grid: &VoxelGrid) -> TriMesh {
    let half = 0.5 * grid.cell_size;
    polygonize(
        [grid.nx + 2, grid.ny + 2, grid.nz + 2],
        // The first corner is one voxel outside of the grid.
        |p| [0, 1, 2].map(|k| grid.min[k] - half + p[k] as f32 * grid.cell_size),
        |[i, j, k]| {
            let inside = i > 0 && j > 0 && k > 0 && i <= grid.nx && j <= grid.ny && k <= grid.nz;
            if inside && grid.get(i - 1, j - 1, k - 1) {
                -1.0
            } else {
                1.0
            }
        },
    )
}

/// Marching cubes for a function in space: the surface where `field` is zero, as triangles.
///
/// `field` is negative inside, like a signed distance, and is asked at the corners of
/// `cells` equal cells in `bounds`. The mesh is closed unless the shape leaves the bounds.
///
/// # Examples
///
/// ```
/// use collision::Aabb;
/// use geometry::isosurface;
/// let ball = |p: [f32; 3]| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt() - 1.0;
/// let mesh = isosurface(&Aabb::new([-1.2; 3], [1.2; 3]), [16; 3], ball);
/// assert!(mesh.is_closed());
/// assert!((mesh.volume() - 4.19).abs() < 0.1);
/// ```
#[must_use]
pub fn isosurface(bounds: &Aabb, cells: [usize; 3], field: impl Fn([f32; 3]) -> f32) -> TriMesh {
    let size = [0, 1, 2].map(|k| (bounds.max[k] - bounds.min[k]) / cells[k].max(1) as f32);
    let place = |p: [usize; 3]| [0, 1, 2].map(|k| bounds.min[k] + p[k] as f32 * size[k]);
    polygonize(cells.map(|n| n + 1), place, |p| field(place(p)))
}

/// The two ends of edge `e` of a cell. Bits 0, 1 and 2 of a corner are its x, y and z.
///
/// Edges 0 to 3 run along x, 4 to 7 along y and 8 to 11 along z.
const fn edge_ends(e: usize) -> [usize; 2] {
    let axis = e / 4;
    let (low, high) = (e & 1, e >> 1 & 1);
    let start = match axis {
        0 => low << 1 | high << 2,
        1 => low | high << 2,
        _ => low | high << 1,
    };
    [start, start | 1 << axis]
}

/// For each of the 256 ways to fill the corners of a cell: the triangles, as edges to put their
/// corners on.
static CASES: LazyLock<Vec<Vec<[usize; 3]>>> = LazyLock::new(|| (0..256).map(case).collect());

/// Corners of the six sides of a cell, counter-clockwise as seen from outside.
const SIDES: [[usize; 4]; 6] = [
    [0, 4, 6, 2],
    [1, 3, 7, 5],
    [0, 1, 5, 4],
    [2, 6, 7, 3],
    [0, 2, 3, 1],
    [4, 5, 7, 6],
];

/// Works out one case instead of looking it up in the usual printed table.
///
/// On each side of the cell, the surface is a line that enters a group of solid corners and leaves
/// it again. This depends on the corners of that side only, so the cell next door draws the same
/// line and there are no gaps. Together the lines form loops, which are cut into triangles.
fn case(solid: usize) -> Vec<[usize; 3]> {
    let is_solid = |c: usize| solid >> c & 1 == 1;
    let edge = |a: usize, b: usize| (0..12).find(|&e| edge_ends(e) == [a.min(b), a.max(b)]);
    let mut next = [usize::MAX; 12];
    for side in SIDES {
        for start in 0..4 {
            let corner = |k: usize| side[(start + k) % 4];
            if is_solid(corner(0)) || !is_solid(corner(1)) {
                continue;
            }
            // The group of solid corners starts at 1. Find where it ends.
            let end = (2..=4)
                .find(|&k| !is_solid(corner(k)))
                .expect("corner 0 is empty");
            if let (Some(enter), Some(leave)) = (
                edge(corner(0), corner(1)),
                edge(corner(end - 1), corner(end)),
            ) {
                next[enter] = leave;
            }
        }
    }
    let mut triangles = Vec::new();
    for start in 0..12 {
        let mut ring = Vec::new();
        let mut e = start;
        while next[e] != usize::MAX {
            ring.push(e);
            e = std::mem::replace(&mut next[e], usize::MAX);
        }
        if ring.len() >= 3 {
            triangles.extend(cut_ring(&ring).expect("every ring of a cell can be cut"));
        }
    }
    triangles
}

/// Cuts a ring of edges into triangles. A cut must not run along a side of the cell, because the
/// cell next door could have the same cut there.
fn cut_ring(ring: &[usize]) -> Option<Vec<[usize; 3]>> {
    let n = ring.len();
    if n < 3 {
        return Some(Vec::new());
    }
    let share_side = |a: usize, b: usize| {
        let on = |s: &[usize; 4], e: usize| edge_ends(e).iter().all(|c| s.contains(c));
        SIDES.iter().any(|s| on(s, a) && on(s, b))
    };
    (1..n - 1).find_map(|k| {
        let allowed = |i: usize, j: usize| j - i == 1 || !share_side(ring[i], ring[j]);
        if !allowed(0, k) || !allowed(k, n - 1) {
            return None;
        }
        let mut out = cut_ring(&ring[..=k])?;
        out.extend(cut_ring(&ring[k..])?);
        out.push([ring[0], ring[k], ring[n - 1]]);
        Some(out)
    })
}

/// Marching cubes over `size` corners. `place` gives their position and `value` is negative inside.
pub(crate) fn polygonize(
    size: [usize; 3],
    place: impl Fn([usize; 3]) -> V3,
    value: impl Fn([usize; 3]) -> f32,
) -> TriMesh {
    let [nx, ny, nz] = size;
    let mut mesh = TriMesh::new();
    if size.iter().any(|&n| n < 2) {
        return mesh;
    }
    let layer = |k: usize, out: &mut Vec<f32>| {
        out.clear();
        for j in 0..ny {
            out.extend((0..nx).map(|i| value([i, j, k])));
        }
    };
    // Two layers of corner values, and the vertices on the three edges that start at each corner.
    let mut values = [Vec::new(), Vec::new()];
    let mut vertices = [(); 2].map(|()| vec![[u32::MAX; 3]; nx * ny]);
    layer(0, &mut values[1]);
    for k in 0..nz - 1 {
        values.swap(0, 1);
        layer(k + 1, &mut values[1]);
        vertices.swap(0, 1);
        vertices[1].fill([u32::MAX; 3]);
        for j in 0..ny - 1 {
            let [low, high] = [0, 1].map(|z| &values[z][j * nx..(j + 2) * nx]);
            // The four corners of a cell at column `i`, as every other bit.
            let side = |i: usize| {
                let four = [low[i], low[i + nx], high[i], high[i + nx]];
                let [a, b, c, d] = four.map(|v| usize::from(v < 0.0));
                a | b << 2 | c << 4 | d << 6
            };
            let mut solid = side(0) << 1;
            for i in 0..nx - 1 {
                solid = solid >> 1 & 0x55 | side(i + 1) << 1;
                if solid == 0 || solid == 0xff {
                    continue;
                }
                let corner = |c: usize| [i + (c & 1), j + (c >> 1 & 1), c >> 2];
                let at = |c: usize| {
                    let [x, y, z] = corner(c);
                    values[z][y * nx + x]
                };
                for triangle in &CASES[solid] {
                    mesh.indices.push(triangle.map(|e| {
                        let [a, b] = edge_ends(e);
                        let [x, y, z] = corner(a);
                        let slot = &mut vertices[z][y * nx + x][e / 4];
                        if *slot == u32::MAX {
                            *slot = mesh.positions.len() as u32;
                            // Not quite at the ends, so that no two vertices are at one place.
                            let t = (at(a) / (at(a) - at(b))).clamp(1e-3, 1.0 - 1e-3);
                            let [p, q] = [a, b].map(|c| {
                                let [x, y, z] = corner(c);
                                place([x, y, k + z])
                            });
                            mesh.positions.push(lerp(p, q, t));
                        }
                        *slot
                    }));
                }
            }
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_case_uses_exactly_the_edges_that_the_surface_crosses() {
        for (solid, triangles) in CASES.iter().enumerate() {
            for e in 0..12 {
                let [a, b] = edge_ends(e).map(|c| solid >> c & 1);
                assert_eq!(
                    a != b,
                    triangles.iter().flatten().any(|&t| t == e),
                    "case {solid}, edge {e}"
                );
            }
        }
        // One corner needs one triangle, half a cell two.
        assert_eq!((CASES[1].len(), CASES[0b1111].len()), (1, 2));
    }

    #[test]
    fn a_triangle_beside_an_edge_of_the_cube_does_not_touch_it() {
        let far = [[1.4, 0.0, 0.8], [0.0, 1.4, 0.8], [1.4, 1.4, 0.8]];
        assert!(triangle_touches_cube([0.0; 3], 1.0, far));
        // Its box overlaps the cube, but it passes the corner outside.
        let past = [[2.2, 0.0, 0.9], [0.0, 2.2, 0.9], [2.2, 2.2, 0.9]];
        assert!(!triangle_touches_cube([0.0; 3], 1.0, past));
    }
}
