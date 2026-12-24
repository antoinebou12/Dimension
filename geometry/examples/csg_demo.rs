//! Drills a hole through a box and gets all three results from one cut.
//!
//! Run with `cargo run -p geometry --example csg_demo`.

use geometry::{CsgCut, CsgOp, GeometryError, TriMesh};

fn main() -> Result<(), GeometryError> {
    let block = TriMesh::cuboid([1.0, 0.5, 1.0]);
    let drill = TriMesh::cylinder(0.4, 2.0, 64);
    let cut = CsgCut::new(&block, &drill)?;
    println!("the surfaces cross in {} pieces of line", cut.lines().len());
    for op in [CsgOp::Union, CsgOp::Intersection, CsgOp::Difference] {
        let mesh = cut.result(op);
        println!(
            "{op:?}: {} triangles, volume {:.3}, closed: {}",
            mesh.num_triangles(),
            mesh.volume(),
            mesh.is_closed()
        );
    }
    Ok(())
}
