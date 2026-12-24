//! Replaces the long triangles of a drilled block by even ones, then smooths it.
//!
//! Run with `cargo run -p geometry --example remesh_demo`.

use geometry::{csg_difference, smooth_implicit, GeometryError, Remesher, TriMesh};

fn main() -> Result<(), GeometryError> {
    let block = TriMesh::cuboid([1.0, 0.5, 1.0]);
    let part = csg_difference(&block, &TriMesh::cylinder(0.4, 2.0, 64))?;
    println!(
        "before: {} triangles, volume {:.3}",
        part.num_triangles(),
        part.volume()
    );

    let mut work = Remesher::new(&part, 0.1)?;
    for round in 1..=work.halvings() + 5 {
        let split = work.split_long_edges();
        let collapsed = work.collapse_short_edges();
        let flipped = work.flip_edges();
        work.relax();
        println!("round {round}: {split} split, {collapsed} collapsed, {flipped} flipped");
    }
    let mut even = work.mesh();
    println!(
        "after: {} triangles, volume {:.3}",
        even.num_triangles(),
        even.volume()
    );

    smooth_implicit(&mut even, 2.0, 1)?;
    println!("smoothed: volume {:.3}", even.volume());
    Ok(())
}
