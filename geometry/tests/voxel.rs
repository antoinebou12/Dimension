//! Voxels and marching cubes.

mod common;

use common::{assert_near, moved};
use geometry::{
    flood_fill, flood_steps, isosurface, marching_cubes, voxelize_mesh, GeometryError, TriMesh,
    VoxelGrid,
};
use std::f32::consts::PI;

fn count(grid: &VoxelGrid) -> usize {
    grid.cells.iter().filter(|c| **c).count()
}

fn volume(grid: &VoxelGrid) -> f32 {
    count(grid) as f32 * grid.cell_size.powi(3)
}

#[test]
fn a_new_grid_is_empty() {
    let grid = VoxelGrid::new(4, 5, 6, [0.0; 3], 1.0).unwrap();
    assert_eq!((grid.len(), count(&grid)), (120, 0));
    assert_eq!(grid.voxel_center(1, 0, 2), [1.5, 0.5, 2.5]);
    assert!(matches!(
        VoxelGrid::new(4096, 4096, 4096, [0.0; 3], 1.0),
        Err(GeometryError::VoxelGridTooLarge { .. })
    ));
}

/// A voxel is set exactly if the surface passes through it, so all of them together form a shell
/// without holes that is only one or two voxels thick.
#[test]
fn voxels_are_set_where_the_surface_passes() {
    let ball = moved(&TriMesh::icosphere(1.0, 4), [0.013, 0.021, 0.034]);
    let grid = voxelize_mesh(&ball, [32; 3], 0.1).unwrap();
    let reach = 0.5 * 3.0_f32.sqrt() * grid.cell_size;
    for k in 0..grid.nz {
        for j in 0..grid.ny {
            for i in 0..grid.nx {
                let c = grid.voxel_center(i, j, k);
                let r = ((c[0] - 0.013).powi(2) + (c[1] - 0.021).powi(2) + (c[2] - 0.034).powi(2))
                    .sqrt();
                let set = grid.get(i, j, k);
                assert!(
                    !set || (r - 1.0).abs() < reach + 0.004,
                    "{c:?} is {r} from the middle"
                );
                assert!(
                    set || (r - 1.0).abs() > 0.4 * grid.cell_size,
                    "{c:?} is {r} from the middle"
                );
            }
        }
    }
}

#[test]
fn a_thin_slanted_triangle_does_not_set_its_whole_box() {
    let corners = vec![[0.0, 0.0, 0.0], [1.0, 0.8, 0.6], [1.0, 0.8, 0.58]];
    let mesh = TriMesh::from_positions_and_indices(corners, vec![[0, 1, 2]]).unwrap();
    let grid = voxelize_mesh(&mesh, [16; 3], 0.01).unwrap();
    assert!((16..64).contains(&count(&grid)), "{}", count(&grid));
}

#[test]
fn filling_makes_the_ball_solid() {
    for resolution in [24, 48] {
        let ball = TriMesh::icosphere(1.0, 3);
        let mut grid = voxelize_mesh(&ball, [resolution; 3], 0.1).unwrap();
        flood_fill(&mut grid);
        // Every voxel that the surface touches counts in full, so the solid is a bit too large.
        let shell = ball.area() * grid.cell_size;
        assert!(
            volume(&grid) > ball.volume() && volume(&grid) < ball.volume() + shell,
            "{resolution}"
        );
    }
}

#[test]
fn filling_works_without_free_space_around_the_shape() {
    let mut grid = voxelize_mesh(&TriMesh::icosphere(1.0, 3), [20; 3], 0.0).unwrap();
    flood_fill(&mut grid);
    assert!(!grid.get(0, 0, 0) && !grid.get(19, 19, 19) && grid.get(10, 10, 10));
    // A solid voxel in the corner where the search used to start.
    let mut grid = VoxelGrid::new(5, 5, 5, [0.0; 3], 1.0).unwrap();
    grid.set(0, 0, 0, true);
    flood_fill(&mut grid);
    assert_eq!(count(&grid), 1);
}

#[test]
fn the_flood_leaves_dry_what_filling_makes_solid() {
    let ring = TriMesh::torus(1.0, 0.35, 48, 24);
    for mesh in [ring, TriMesh::icosphere(1.0, 3)] {
        let mut grid = voxelize_mesh(&mesh, [24, 14, 24], 0.1).unwrap();
        let steps = flood_steps(&grid);
        for i in 1..23 {
            for j in 1..13 {
                for k in 1..23 {
                    let around = [
                        [i - 1, j, k],
                        [i + 1, j, k],
                        [i, j - 1, k],
                        [i, j + 1, k],
                        [i, j, k - 1],
                        [i, j, k + 1],
                    ];
                    let first = around
                        .iter()
                        .filter_map(|[i, j, k]| steps[grid.index(*i, *j, *k)]);
                    // Water comes from the neighbor that it reached first.
                    let want = first.min().filter(|_| !grid.get(i, j, k)).map(|s| s + 1);
                    assert_eq!(steps[grid.index(i, j, k)], want, "{i} {j} {k}");
                }
            }
        }
        flood_fill(&mut grid);
        let dry: Vec<_> = steps.iter().map(Option::is_none).collect();
        assert_eq!(dry, grid.cells);
    }
}

#[test]
fn filling_leaves_out_the_hole_of_a_ring() {
    let ring = TriMesh::torus(1.0, 0.3, 48, 24);
    let mut grid = voxelize_mesh(&ring, [48, 24, 48], 0.1).unwrap();
    flood_fill(&mut grid);
    let at = |p: [f32; 3]| [0, 1, 2].map(|k| ((p[k] - grid.min[k]) / grid.cell_size) as usize);
    let get = |p| {
        let [i, j, k] = at(p);
        grid.get(i, j, k)
    };
    assert!(get([1.0, 0.0, 0.0]) && !get([0.0, 0.0, 0.0]));
}

/// All 256 ways to fill the corners of one cell: the surface is closed and separates the corners.
#[test]
fn every_case_of_marching_cubes_is_closed() {
    for case in 0..256 {
        let mut grid = VoxelGrid::new(2, 2, 2, [0.0; 3], 1.0).unwrap();
        for (i, cell) in grid.cells.iter_mut().enumerate() {
            *cell = case >> i & 1 == 1;
        }
        let mesh = marching_cubes(&grid);
        assert_eq!(mesh.open_edges(), 0, "case {case}");
        let solid = count(&grid) as f32;
        if case == 0 {
            assert_eq!(mesh.num_triangles(), 0);
        } else {
            assert!(
                mesh.volume() > 0.1 * solid && mesh.volume() <= solid,
                "case {case}: {}",
                mesh.volume()
            );
        }
    }
}

#[test]
fn random_voxels_give_a_closed_surface() {
    for seed in 0..20 {
        let mut grid = VoxelGrid::new(9, 8, 7, [0.0; 3], 0.5).unwrap();
        for (i, cell) in grid.cells.iter_mut().enumerate() {
            *cell = common::noise(i + 1000 * seed) > 0.1;
        }
        let mesh = marching_cubes(&grid);
        assert_eq!(mesh.open_edges(), 0, "seed {seed}");
        assert!(mesh.volume() > 0.0);
        assert!(
            geometry::HalfEdgeMesh::from_tri_mesh(&mesh).is_ok(),
            "seed {seed}"
        );
    }
}

#[test]
fn a_solid_block_keeps_its_place_and_size() {
    let mut grid = VoxelGrid::new(10, 10, 10, [1.0, 2.0, 3.0], 0.1).unwrap();
    grid.cells.fill(true);
    let mesh = marching_cubes(&grid);
    let b = mesh.bounds().unwrap();
    for k in 0..3 {
        assert_near("low side", b.min[k], grid.min[k], 1e-5);
        assert_near("high side", b.max[k], grid.min[k] + 1.0, 1e-5);
    }
}

#[test]
fn a_distance_field_becomes_a_smooth_ball() {
    let ball = |p: [f32; 3]| (p[0] * p[0] + p[1] * p[1] + p[2] * p[2]).sqrt() - 1.0;
    let bounds = collision::Aabb::new([-1.3; 3], [1.3; 3]);
    let mut last = f32::INFINITY;
    for cells in [8, 16, 32] {
        let mesh = isosurface(&bounds, [cells; 3], ball);
        assert_eq!(mesh.open_edges(), 0);
        let error = (mesh.volume() - 4.0 / 3.0 * PI).abs();
        assert!(error < 0.4 * last, "{cells} cells: {error} after {last}");
        last = error;
        let off = mesh
            .positions
            .iter()
            .map(|p| ball(*p).abs())
            .fold(0.0, f32::max);
        assert!(
            off < 0.6 / (cells * cells) as f32 * 2.6,
            "{cells} cells: {off}"
        );
    }
}
