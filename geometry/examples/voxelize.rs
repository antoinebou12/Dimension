//! Turns a ring into voxels, fills it, and makes a surface and tetrahedra from it.
//!
//! Run with `cargo run -p geometry --example voxelize`.

use geometry::{flood_fill, marching_cubes, voxelize_mesh, GeometryError, TetMesh, TriMesh};

fn main() -> Result<(), GeometryError> {
    let ring = TriMesh::torus(1.0, 0.4, 48, 24);
    println!(
        "ring: {} triangles, volume {:.3}",
        ring.num_triangles(),
        ring.volume()
    );

    let mut grid = voxelize_mesh(&ring, [40, 14, 40], 0.1)?;
    println!("surface: {} voxels", grid.count_solid());
    flood_fill(&mut grid);
    println!("filled: {} voxels", grid.count_solid());

    let surface = marching_cubes(&grid);
    println!(
        "marching cubes: {} triangles, volume {:.3}, closed: {}",
        surface.num_triangles(),
        surface.volume(),
        surface.is_closed()
    );

    let (positions, solid) = TetMesh::tetrahedralize_surface(&ring, [40, 12, 40], 0.0)?;
    let volume: f32 = solid.rest_volumes.iter().flatten().sum();
    println!(
        "{} tetrahedra on {} points, volume {volume:.3}",
        solid.num_tets(),
        positions.len()
    );
    Ok(())
}
